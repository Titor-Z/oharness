//! 模型调用：请求构造、流式解析、工具调用拼装。
//!
//! 请求体字段与 Pi 实录一致（见 `docs/spec/alignment.md`）。
//! 流式解析只依赖 SSE 的 `data:` 行，不依赖 provider SDK。

use std::collections::BTreeMap;
use std::io::Read;

use serde_json::{Value, json};

use crate::config_value;
use crate::event::{ContentBlock, Message, SessionEntry, Usage};
use crate::model::Api;
use crate::model::Compat;
use crate::model::ResolvedModel;
use crate::model::ThinkingFormat;
use crate::sse;
use crate::turn_event::TurnEvent;

/// provider 连接配置。
#[derive(Clone)]
pub struct ProviderConfig {
    /// 供应商 id。
    pub provider_id: String,
    /// 接口基地址，例如 `https://api.deepseek.com/v1`。
    pub base_url: String,
    /// API Key。
    pub api_key: String,
    /// 模型 ID。
    pub model: String,
    /// 输出上限。
    pub max_tokens: u64,
    /// 推理强度。
    pub reasoning_effort: String,
    /// 是否开启推理。
    pub thinking: bool,
    /// 协议形态。
    pub api: Api,
    /// 兼容开关。
    pub compat: Compat,
    /// 额外请求头（已解析）。
    pub headers: BTreeMap<String, String>,
    /// 该模型支持的思考档（已按阶梯排序）。
    pub levels: Vec<crate::model::Effort>,
    /// 模型声明的默认档。
    pub default_level: Option<String>,
    /// 前缀缓存保留时长（毫秒）；0 表示该供应商不缓存。
    pub cache_ttl_millis: u64,
    /// 模型的上下文窗口。
    pub context_window: u64,
}

impl ProviderConfig {
    /// 由已合并的模型定义组装；凭证在这里才解析。
    pub fn from_resolved(
        resolved: &ResolvedModel,
        reasoning_effort: &str,
    ) -> Result<ProviderConfig, String> {
        let raw_key = resolved.provider.api_key.trim();
        // 未配凭证不在这里失败：新建会话与切模型都允许先行（与 pi 一致），
        // 真正的错误在第一次请求时由 `stream_completion` 报出，同样带供应商 id。
        let api_key = match raw_key.is_empty() {
            true => String::new(),
            false => config_value::resolve(raw_key)?,
        };

        let mut headers = BTreeMap::new();
        for (name, value) in &resolved.provider.headers {
            headers.insert(name.clone(), config_value::resolve(value)?);
        }

        Ok(ProviderConfig {
            provider_id: resolved.provider_id.clone(),
            base_url: resolved.base_url().to_string(),
            api_key,
            model: resolved.model.id.clone(),
            max_tokens: resolved.model.max_tokens,
            reasoning_effort: reasoning_effort.to_string(),
            // 思考档为 off 时不下发推理，即使模型支持。
            thinking: resolved.model.reasoning && reasoning_effort.trim() != "off",
            api: resolved.api(),
            compat: resolved.compat.clone(),
            headers,
            levels: resolved.model.levels.clone(),
            default_level: resolved.model.default_level.clone(),
            cache_ttl_millis: resolved.provider.cache_ttl_seconds.saturating_mul(1000),
            context_window: resolved.model.context_window,
        })
    }
}

/// 一次模型调用的结果。
pub struct Completion {
    /// 内容块（thinking、text、toolCall）。
    pub content: Vec<ContentBlock>,
    /// 用量。
    pub usage: Usage,
    /// 停止原因。
    pub stop_reason: Option<String>,
}

impl Completion {
    /// 是否为工具调用轮。
    pub fn has_tool_calls(&self) -> bool {
        self.content
            .iter()
            .any(|block| matches!(block, ContentBlock::ToolCall { .. }))
    }
}

/// 把会话事件转换成 provider 的 `messages` 数组。
///
/// 会话内的 system 消息不发送：系统提示词由请求体单独提供。
/// 发生过压缩时，摘要作为第一条 user 消息插在系统提示词之后，
/// 其后只取保留区间内的消息；早于保留起点的消息不再进入请求。
pub fn build_messages(entries: &[SessionEntry], system_prompt: &str) -> Vec<Value> {
    let mut messages = vec![json!({ "role": "system", "content": system_prompt })];
    let (start, summary) = match crate::history::effective_start(entries) {
        Some((start, summary)) => (start, Some(summary)),
        None => (0, None),
    };
    if let Some(text) = summary {
        messages.push(json!({ "role": "user", "content": text }));
    }
    for entry in entries.get(start..).unwrap_or_default() {
        let SessionEntry::Message { message, .. } = entry else {
            continue;
        };
        if let Some(converted) = to_provider_message(message) {
            messages.push(converted);
        }
    }
    messages
}

/// 按兼容开关构造消息：不支持回放的 provider 去掉 `reasoning_content`。
pub fn build_messages_for(
    entries: &[SessionEntry],
    system_prompt: &str,
    compat: &Compat,
) -> Vec<Value> {
    let mut messages = build_messages(entries, system_prompt);
    if !compat.requires_reasoning_content() {
        for message in &mut messages {
            if let Some(map) = message.as_object_mut() {
                map.remove("reasoning_content");
            }
        }
    }
    messages
}

/// 单条消息转换。
fn to_provider_message(message: &Message) -> Option<Value> {
    match message {
        Message::User { content } => Some(json!({
            "role": "user",
            "content": text_blocks(content)
        })),
        Message::Assistant { content, .. } => {
            let text = collect_text(content);
            let calls = collect_tool_calls(content);
            let body = match text.is_empty() {
                true => Value::Null,
                false => json!(text),
            };
            match calls.is_empty() {
                true => Some(json!({
                    "role": "assistant",
                    "content": body,
                    "reasoning_content": ""
                })),
                false => Some(json!({
                    "role": "assistant",
                    "content": body,
                    "tool_calls": calls,
                    "reasoning_content": ""
                })),
            }
        }
        Message::ToolResult {
            tool_call_id,
            content,
            ..
        } => Some(json!({
            "role": "tool",
            "content": collect_text(content),
            "tool_call_id": tool_call_id
        })),
    }
}

/// 文本块数组。
fn text_blocks(content: &[ContentBlock]) -> Value {
    Value::Array(
        content
            .iter()
            .filter_map(|block| match block {
                ContentBlock::Text { text } => Some(json!({ "type": "text", "text": text })),
                _ => None,
            })
            .collect(),
    )
}

/// 拼接文本块。
fn collect_text(content: &[ContentBlock]) -> String {
    content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<&str>>()
        .join("\n")
}

/// 转换工具调用块。
fn collect_tool_calls(content: &[ContentBlock]) -> Vec<Value> {
    content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::ToolCall {
                id,
                name,
                arguments,
            } => Some(json!({
                "id": id,
                "type": "function",
                "function": {
                    "name": name,
                    "arguments": serde_json::to_string(arguments).unwrap_or_else(|_| "{}".to_string())
                }
            })),
            _ => None,
        })
        .collect()
}

/// 按兼容开关组装请求体。
pub fn build_body(config: &ProviderConfig, messages: &[Value], tools: &Value) -> Value {
    let mut body = json!({
        "model": config.model,
        "messages": messages,
        "stream": true,
        "stream_options": { "include_usage": true },
        "tools": tools,
    });
    body[config.compat.max_tokens_field()] = json!(config.max_tokens);
    apply_thinking(&mut body, config);
    body
}

/// 按思考格式写入 `thinking` 与 `reasoning_effort`。
///
/// 档位要先过模型的 `thinkingLevelMap`：映射到 `null` 说明该档不支持，此时既不发
/// `reasoning_effort` 也不把思考开起来，交给模型自己决定（与 pi 的 `openai-completions` 一致）。
fn apply_thinking(body: &mut Value, config: &ProviderConfig) {
    let level = config.reasoning_effort.trim();
    let effort = wire_effort(config, level);
    match config.compat.thinking_format() {
        ThinkingFormat::Deepseek | ThinkingFormat::Zai => {
            let type_name = if config.thinking {
                "enabled"
            } else {
                "disabled"
            };
            body["thinking"] = match config.compat.thinking_format() {
                ThinkingFormat::Zai => json!({ "type": type_name, "clear_thinking": false }),
                _ => json!({ "type": type_name }),
            };
            if config.compat.supports_reasoning_effort()
                && let Some(effort) = effort
            {
                body["reasoning_effort"] = json!(effort);
            }
        }
        ThinkingFormat::OpenAi => {
            if config.compat.supports_reasoning_effort()
                && let Some(effort) = effort
            {
                body["reasoning_effort"] = json!(effort);
            }
        }
        ThinkingFormat::None | ThinkingFormat::AntLing => {}
    }
}

/// 把界面档位翻成 API 取值。
///
/// 只用模型声明过的档：`none` 或声明里没有这一档时不下发参数。夹取由
/// [`ProviderConfig::fit_level`] 负责，这里不猜。
fn wire_effort(config: &ProviderConfig, level: &str) -> Option<String> {
    let level = config.fit_level(level);
    let effort = config.levels.iter().find(|item| item.level == level)?;
    match effort.level.as_str() {
        "none" => None,
        _ => effort.wire.clone().or_else(|| Some(effort.level.clone())),
    }
}

impl ProviderConfig {
    /// 把任意档位夹到模型支持的档上。
    ///
    /// 规则取自 FreeHand `session.fit_effort`：取阶梯上最近的可用档，平局取更强的一档；
    /// 自动夹取**不会**落到 `none`——省钱由读者显式选择，不由程序替人决定。
    /// @param level 期望的档位。
    pub fn fit_level(&self, level: &str) -> String {
        let level = level.trim();
        if self.levels.iter().any(|item| item.level == level) {
            return level.to_string();
        }
        let offered: Vec<&crate::model::Effort> = self
            .levels
            .iter()
            .filter(|item| item.level != "none")
            .collect();
        let pool = match offered.is_empty() {
            true => self.levels.iter().collect::<Vec<_>>(),
            false => offered,
        };
        let target = crate::model::EFFORTS
            .iter()
            .position(|item| *item == level)
            .unwrap_or(1);
        pool.iter()
            .min_by_key(|item| {
                let rank = crate::model::EFFORTS
                    .iter()
                    .position(|candidate| *candidate == item.level)
                    .unwrap_or(target);
                let distance = rank.abs_diff(target);
                // 平局取更强的一档（距离相同时 rank 更大者优先）。
                (distance, std::cmp::Reverse(rank))
            })
            .map(|item| item.level.clone())
            .unwrap_or_else(|| "none".to_string())
    }
}

/// 中断标记：用户主动停止时用它作为错误文本，入口层按它区分「出错」与「已中断」。
pub const CANCELLED: &str = "已中断";

/// 发起一次流式调用。`on_event` 收到正文与思考的增量，用于前台实时输出；
/// `cancelled` 每读一段流都问一次，返回真时立即停止读取（`sse::for_each_event` 遇错即断）。
pub fn stream_completion(
    config: &ProviderConfig,
    messages: &[Value],
    tools: &Value,
    cancelled: &dyn Fn() -> bool,
    on_event: &mut dyn FnMut(TurnEvent<'_>),
) -> Result<Completion, String> {
    if config.api_key.is_empty() {
        return Err(format!(
            "供应商 {} 缺少 apiKey，请在设置里配置",
            config.provider_id
        ));
    }
    if config.api == Api::AnthropicMessages {
        return crate::llm_anthropic::stream_completion(
            config, messages, tools, cancelled, on_event,
        );
    }

    let body = build_body(config, messages, tools);

    let client = reqwest::blocking::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|error| format!("创建 HTTP 客户端失败：{error}"))?;
    let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));

    let mut request = client.post(url).header("Content-Type", "application/json");
    if !config.api_key.is_empty() {
        request = request.header("Authorization", format!("Bearer {}", config.api_key));
    }
    for (name, value) in &config.headers {
        request = request.header(name, value);
    }

    let response = request
        .body(serde_json::to_vec(&body).map_err(|error| format!("序列化请求失败：{error}"))?)
        .send()
        .map_err(|error| format!("请求失败：{error}"))?;

    if !response.status().is_success() {
        let status = response.status();
        let mut text = String::new();
        let _ = response.take(4096).read_to_string(&mut text);
        return Err(format!("HTTP {status}：{text}"));
    }

    let mut assembler = StreamAssembler::default();
    sse::for_each_event(response, |payload| {
        if cancelled() {
            return Err(CANCELLED.to_string());
        }
        if sse::is_done(payload) {
            return Ok(());
        }
        assembler.absorb(payload, on_event)
    })?;
    assembler.finish()
}

/// 流式增量拼装器。
#[derive(Default)]
struct StreamAssembler {
    thinking: String,
    text: String,
    calls: Vec<PendingCall>,
    usage: Usage,
    stop_reason: Option<String>,
}

/// 尚未闭合的工具调用。
#[derive(Default, Clone)]
struct PendingCall {
    id: String,
    name: String,
    arguments: String,
}

impl StreamAssembler {
    /// 吸收一条 SSE 负载。
    fn absorb(
        &mut self,
        payload: &str,
        on_event: &mut dyn FnMut(TurnEvent<'_>),
    ) -> Result<(), String> {
        let value: Value =
            serde_json::from_str(payload).map_err(|error| format!("解析流数据失败：{error}"))?;

        if let Some(usage) = value.get("usage")
            && !usage.is_null()
        {
            self.usage = parse_usage(usage);
        }

        let Some(choice) = value.get("choices").and_then(|choices| choices.get(0)) else {
            return Ok(());
        };
        if let Some(reason) = choice.get("finish_reason").and_then(Value::as_str) {
            self.stop_reason = Some(reason.to_string());
        }
        let Some(delta) = choice.get("delta") else {
            return Ok(());
        };

        if let Some(text) = delta.get("content").and_then(Value::as_str) {
            self.text.push_str(text);
            on_event(TurnEvent::Text(text));
        }
        if let Some(thinking) = delta.get("reasoning_content").and_then(Value::as_str) {
            self.thinking.push_str(thinking);
            on_event(TurnEvent::Reasoning(thinking));
        }
        if let Some(calls) = delta.get("tool_calls").and_then(Value::as_array) {
            for call in calls {
                self.absorb_tool_call(call);
            }
        }
        Ok(())
    }

    /// 拼接一个工具调用增量。
    fn absorb_tool_call(&mut self, call: &Value) {
        let index = call.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
        while self.calls.len() <= index {
            self.calls.push(PendingCall::default());
        }
        let slot = &mut self.calls[index];
        if let Some(id) = call.get("id").and_then(Value::as_str) {
            slot.id = id.to_string();
        }
        if let Some(function) = call.get("function") {
            if let Some(name) = function.get("name").and_then(Value::as_str) {
                slot.name.push_str(name);
            }
            if let Some(arguments) = function.get("arguments").and_then(Value::as_str) {
                slot.arguments.push_str(arguments);
            }
        }
    }

    /// 收尾，产出完整结果。
    fn finish(self) -> Result<Completion, String> {
        let mut content = Vec::new();
        if !self.thinking.is_empty() {
            content.push(ContentBlock::Thinking {
                thinking: self.thinking,
            });
        }
        if !self.text.is_empty() {
            content.push(ContentBlock::Text { text: self.text });
        }
        for call in self.calls {
            if call.name.is_empty() {
                continue;
            }
            let arguments = match call.arguments.trim().is_empty() {
                true => json!({}),
                false => serde_json::from_str(&call.arguments)
                    .map_err(|error| format!("工具参数不是合法 JSON（{}）：{error}", call.name))?,
            };
            content.push(ContentBlock::ToolCall {
                id: call.id,
                name: call.name,
                arguments,
            });
        }
        Ok(Completion {
            content,
            usage: self.usage,
            stop_reason: self.stop_reason,
        })
    }
}

/// 解析 usage。DeepSeek 提供缓存命中/未命中拆分。
fn parse_usage(usage: &Value) -> Usage {
    let prompt = usage
        .get("prompt_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let hit = usage
        .get("prompt_cache_hit_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let miss = usage
        .get("prompt_cache_miss_tokens")
        .and_then(Value::as_u64)
        .unwrap_or_else(|| prompt.saturating_sub(hit));
    Usage {
        input: miss,
        output: usage
            .get("completion_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        cache_read: hit,
        cache_write: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// system 消息只出现一次，且会话内 system 事件被忽略。
    #[test]
    fn system_message_is_not_duplicated() {
        let entries = vec![SessionEntry::Message {
            timestamp: "1".to_string(),
            message: Message::User {
                content: vec![ContentBlock::Text {
                    text: "hi".to_string(),
                }],
            },
        }];
        let messages = build_messages(&entries, "系统提示");
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0]["role"], json!("system"));
    }

    /// 工具调用增量按 index 拼接。
    #[test]
    fn tool_call_deltas_are_joined() {
        let mut assembler = StreamAssembler::default();
        let mut sink = |_: TurnEvent<'_>| {};
        assembler
            .absorb(
                r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"bash","arguments":"{\"comm"}}]}}]}"#,
                &mut sink,
            )
            .expect("吸收");
        assembler
            .absorb(
                r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"and\":\"ls\"}"}}]}}]}"#,
                &mut sink,
            )
            .expect("吸收");
        let completion = assembler.finish().expect("收尾");
        match &completion.content[0] {
            ContentBlock::ToolCall { arguments, .. } => {
                assert_eq!(arguments["command"], json!("ls"));
            }
            other => panic!("意外的内容块：{other:?}"),
        }
    }

    /// usage 必须区分缓存命中与未命中。
    #[test]
    fn usage_splits_cache() {
        let usage = parse_usage(&json!({
            "prompt_tokens": 100,
            "prompt_cache_hit_tokens": 80,
            "completion_tokens": 7
        }));
        assert_eq!(usage.cache_read, 80);
        assert_eq!(usage.input, 20);
        assert_eq!(usage.output, 7);
    }

    /// parity 门禁：DeepSeek 请求体必须与现有行为逐字段一致。
    #[test]
    fn deepseek_body_matches_parity_golden() {
        let deepseek = crate::catalog::builtin()
            .into_iter()
            .find(|provider| provider.id == "deepseek")
            .expect("内置目录必有 deepseek");
        let config = ProviderConfig {
            provider_id: "deepseek".to_string(),
            base_url: "https://api.deepseek.com".to_string(),
            api_key: "key".to_string(),
            model: "deepseek-flash".to_string(),
            max_tokens: 384_000,
            reasoning_effort: "low".to_string(),
            thinking: true,
            api: Api::OpenAiCompletions,
            compat: deepseek.compat.clone(),
            headers: Default::default(),
            levels: deepseek
                .models
                .iter()
                .find(|model| model.id == "deepseek-flash")
                .map(|model| model.levels.clone())
                .unwrap_or_default(),
            default_level: None,
            cache_ttl_millis: crate::cache::DEFAULT_CACHE_TTL_MILLIS,
            context_window: 128_000,
        };
        let messages = json!([{ "role": "user", "content": "hi" }]);
        let tools = json!([{ "type": "function", "function": { "name": "read" } }]);
        let body = build_body(&config, messages.as_array().expect("数组"), &tools);

        assert_eq!(body["model"], "deepseek-flash");
        assert_eq!(body["stream"], true);
        assert_eq!(body["stream_options"]["include_usage"], true);
        assert_eq!(body["max_tokens"], 384_000);
        assert_eq!(body["thinking"], json!({ "type": "enabled" }));
        assert_eq!(body["reasoning_effort"], "low");
        assert_eq!(body["tools"], tools);
        assert_eq!(body["messages"], messages);
    }
}

#[cfg(test)]
mod effort_tests {
    use super::ProviderConfig;
    use crate::model::Api;
    use crate::model::Compat;
    use crate::model::Effort;
    use std::collections::BTreeMap;

    /// 造一份只关心档位的配置。
    fn config(levels: &[&str]) -> ProviderConfig {
        ProviderConfig {
            provider_id: "p".to_string(),
            base_url: "https://example.com".to_string(),
            api_key: "k".to_string(),
            model: "m".to_string(),
            max_tokens: 1024,
            reasoning_effort: "low".to_string(),
            thinking: true,
            api: Api::OpenAiCompletions,
            compat: Compat::default(),
            headers: BTreeMap::new(),
            levels: levels.iter().map(|level| Effort::level(level)).collect(),
            default_level: None,
            cache_ttl_millis: crate::cache::DEFAULT_CACHE_TTL_MILLIS,
            context_window: 128_000,
        }
    }

    /// 支持的档原样返回。
    #[test]
    fn fit_keeps_supported_level() {
        assert_eq!(config(&["none", "low", "high"]).fit_level("low"), "low");
    }

    /// 不支持的档夹到阶梯上最近的一档。
    #[test]
    fn fit_clamps_to_nearest() {
        assert_eq!(config(&["none", "high", "max"]).fit_level("low"), "high");
        assert_eq!(config(&["none", "low"]).fit_level("max"), "low");
    }

    /// 平局取更强的一档。
    #[test]
    fn fit_prefers_stronger_on_tie() {
        assert_eq!(config(&["low", "medium"]).fit_level("high"), "medium");
    }

    /// 自动夹取不落到 `none`：省钱要人自己选。
    #[test]
    fn fit_never_falls_to_none() {
        assert_eq!(config(&["none", "high"]).fit_level("low"), "high");
    }

    /// 只有 none 时只能给 none。
    #[test]
    fn fit_returns_none_when_only_none() {
        assert_eq!(config(&["none"]).fit_level("high"), "none");
    }
}
