//! Anthropic Messages 协议：请求组装与流式解析。
//!
//! 与 OpenAI 通道的区别：
//! - 系统提示词放顶层 `system`，不进 `messages`；
//! - 工具用 `input_schema`，工具结果用 `tool_result` 块；
//! - 流式事件是 `message_start` / `content_block_delta` / `message_delta` 等具名事件，
//!   事件类型在负载的 `type` 字段里。

use serde_json::{Value, json};

use crate::event::{ContentBlock, Usage};
use crate::llm::Completion;
use crate::llm::ProviderConfig;
use crate::sse;
use crate::turn_event::TurnEvent;

/// 当前使用的 Anthropic 版本头。
const ANTHROPIC_VERSION: &str = "2023-06-01";

/// 一次 Anthropic 流式调用。`cancelled` 每读一段流都问一次，返回真时立即停止读取。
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
    let body = build_body(config, messages, tools);
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|error| format!("创建 HTTP 客户端失败：{error}"))?;
    let url = format!("{}/v1/messages", config.base_url.trim_end_matches('/'));

    let mut request = client
        .post(url)
        .header("Content-Type", "application/json")
        .header("anthropic-version", ANTHROPIC_VERSION);
    if !config.api_key.is_empty() {
        request = request.header("x-api-key", config.api_key.clone());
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
        let text: String = response
            .text()
            .unwrap_or_default()
            .chars()
            .take(4096)
            .collect();
        return Err(format!("HTTP {status}：{text}"));
    }

    let mut assembler = Assembler::default();
    sse::for_each_event(response, |payload| {
        if cancelled() {
            return Err(crate::llm::CANCELLED.to_string());
        }
        assembler.absorb(payload, on_event)
    })?;
    assembler.finish()
}

/// 组装 Anthropic 请求体。
pub fn build_body(config: &ProviderConfig, messages: &[Value], tools: &Value) -> Value {
    let (system, conversation) = split_system(messages);

    let mut body = json!({
        "model": config.model,
        "max_tokens": config.max_tokens,
        "messages": to_anthropic_messages(conversation),
        "stream": true,
        "tools": to_anthropic_tools(tools),
    });
    if !system.is_empty() {
        body["system"] = json!(system);
    }
    if config.thinking {
        body["thinking"] = json!({
            "type": "enabled",
            "budget_tokens": thinking_budget(&config.reasoning_effort, config.max_tokens),
        });
    }
    body
}

/// 思考预算：按强度档给固定值，且不超过输出上限的一半。
fn thinking_budget(effort: &str, max_tokens: u64) -> u64 {
    let requested = match effort.trim() {
        "minimal" => 1024,
        "low" => 2048,
        "medium" => 4096,
        "high" => 8192,
        "max" => 16384,
        _ => 4096,
    };
    requested.min(max_tokens / 2)
}

/// 拆出系统提示词与其余消息。
fn split_system(messages: &[Value]) -> (String, &[Value]) {
    match messages.first() {
        Some(first) if first.get("role").and_then(Value::as_str) == Some("system") => (
            first
                .get("content")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            &messages[1..],
        ),
        _ => (String::new(), messages),
    }
}

/// 转换消息数组，连续的工具结果合并为一条 user 消息。
fn to_anthropic_messages(messages: &[Value]) -> Vec<Value> {
    let mut converted: Vec<Value> = Vec::new();
    for message in messages {
        match message.get("role").and_then(Value::as_str) {
            Some("user") => push_user(&mut converted, user_blocks(message)),
            Some("assistant") => converted.push(json!({
                "role": "assistant",
                "content": assistant_blocks(message),
            })),
            Some("tool") => push_user(&mut converted, vec![tool_result_block(message)]),
            _ => {}
        }
    }
    converted
}

/// 追加 user 消息；上一条也是 user 时合并内容块。
fn push_user(converted: &mut Vec<Value>, blocks: Vec<Value>) {
    if let Some(last) = converted.last_mut()
        && last.get("role").and_then(Value::as_str) == Some("user")
        && let Some(content) = last.get_mut("content").and_then(Value::as_array_mut)
    {
        content.extend(blocks);
        return;
    }
    converted.push(json!({ "role": "user", "content": blocks }));
}

/// user 消息的内容块。
fn user_blocks(message: &Value) -> Vec<Value> {
    match message.get("content") {
        Some(Value::String(text)) => vec![json!({ "type": "text", "text": text })],
        Some(Value::Array(blocks)) => blocks.clone(),
        _ => Vec::new(),
    }
}

/// assistant 消息的内容块：文本 + 工具调用。
fn assistant_blocks(message: &Value) -> Vec<Value> {
    let mut blocks = Vec::new();
    match message.get("content") {
        Some(Value::String(text)) if !text.is_empty() => {
            blocks.push(json!({ "type": "text", "text": text }));
        }
        Some(Value::Array(items)) => blocks.extend(items.iter().cloned()),
        _ => {}
    }
    for call in message
        .get("tool_calls")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let function = call.get("function");
        let name = function
            .and_then(|item| item.get("name"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let arguments = function
            .and_then(|item| item.get("arguments"))
            .and_then(Value::as_str)
            .unwrap_or("{}");
        blocks.push(json!({
            "type": "tool_use",
            "id": call.get("id").and_then(Value::as_str).unwrap_or_default(),
            "name": name,
            "input": serde_json::from_str::<Value>(arguments).unwrap_or_else(|_| json!({})),
        }));
    }
    blocks
}

/// 工具结果块。
fn tool_result_block(message: &Value) -> Value {
    json!({
        "type": "tool_result",
        "tool_use_id": message.get("tool_call_id").and_then(Value::as_str).unwrap_or_default(),
        "content": message.get("content").cloned().unwrap_or(Value::Null),
    })
}

/// OpenAI 形状的工具定义转 Anthropic。
fn to_anthropic_tools(tools: &Value) -> Value {
    let items = tools.as_array().cloned().unwrap_or_default();
    Value::Array(
        items
            .iter()
            .filter_map(|item| {
                let function = item.get("function")?;
                Some(json!({
                    "name": function.get("name")?.as_str()?,
                    "description": function.get("description").and_then(Value::as_str).unwrap_or_default(),
                    "input_schema": function.get("parameters").cloned().unwrap_or_else(|| json!({"type": "object"})),
                }))
            })
            .collect(),
    )
}

/// 流式事件拼装器。
#[derive(Default)]
struct Assembler {
    /// 累计文本。
    text: String,
    /// 累计思考文本。
    thinking: String,
    /// 按内容块索引记录的工具调用。
    calls: Vec<PendingCall>,
    /// 用量。
    usage: Usage,
    /// 停止原因。
    stop_reason: Option<String>,
}

/// 尚未闭合的工具调用。
#[derive(Default, Clone)]
struct PendingCall {
    /// 调用 id。
    id: String,
    /// 工具名。
    name: String,
    /// 参数 JSON 片段。
    arguments: String,
}

impl Assembler {
    /// 吸收一条 SSE 负载。
    fn absorb(
        &mut self,
        payload: &str,
        on_event: &mut dyn FnMut(TurnEvent<'_>),
    ) -> Result<(), String> {
        let value: Value =
            serde_json::from_str(payload).map_err(|error| format!("解析流数据失败：{error}"))?;

        match value.get("type").and_then(Value::as_str) {
            Some("message_start") => self.absorb_start(&value),
            Some("content_block_start") => self.absorb_block_start(&value),
            Some("content_block_delta") => self.absorb_delta(&value, on_event),
            Some("message_delta") => self.absorb_message_delta(&value),
            _ => {}
        }
        Ok(())
    }

    /// `message_start` 带输入侧用量。
    fn absorb_start(&mut self, value: &Value) {
        let Some(usage) = value
            .get("message")
            .and_then(|message| message.get("usage"))
        else {
            return;
        };
        self.usage.input = usage
            .get("input_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        self.usage.cache_read = usage
            .get("cache_read_input_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        self.usage.cache_write = usage
            .get("cache_creation_input_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0);
    }

    /// `content_block_start` 标记一个工具调用块的开始。
    fn absorb_block_start(&mut self, value: &Value) {
        let block = value.get("content_block");
        if block
            .and_then(|item| item.get("type"))
            .and_then(Value::as_str)
            != Some("tool_use")
        {
            return;
        }
        let index = value.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
        while self.calls.len() <= index {
            self.calls.push(PendingCall::default());
        }
        let slot = &mut self.calls[index];
        slot.id = block
            .and_then(|item| item.get("id"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        slot.name = block
            .and_then(|item| item.get("name"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        if let Some(input) = block.and_then(|item| item.get("input"))
            && input.as_object().is_some_and(|map| !map.is_empty())
        {
            slot.arguments = input.to_string();
        }
    }

    /// 文本、思考与工具参数增量。
    fn absorb_delta(&mut self, value: &Value, on_event: &mut dyn FnMut(TurnEvent<'_>)) {
        let Some(delta) = value.get("delta") else {
            return;
        };
        match delta.get("type").and_then(Value::as_str) {
            Some("text_delta") => {
                if let Some(text) = delta.get("text").and_then(Value::as_str) {
                    self.text.push_str(text);
                    on_event(TurnEvent::Text(text));
                }
            }
            Some("thinking_delta") => {
                if let Some(text) = delta.get("thinking").and_then(Value::as_str) {
                    self.thinking.push_str(text);
                    on_event(TurnEvent::Reasoning(text));
                }
            }
            Some("input_json_delta") => {
                let index = value.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                while self.calls.len() <= index {
                    self.calls.push(PendingCall::default());
                }
                if let Some(fragment) = delta.get("partial_json").and_then(Value::as_str) {
                    self.calls[index].arguments.push_str(fragment);
                }
            }
            _ => {}
        }
    }

    /// `message_delta` 带输出侧用量与停止原因。
    fn absorb_message_delta(&mut self, value: &Value) {
        if let Some(reason) = value
            .get("delta")
            .and_then(|delta| delta.get("stop_reason"))
            .and_then(Value::as_str)
        {
            self.stop_reason = Some(reason.to_string());
        }
        if let Some(output) = value
            .get("usage")
            .and_then(|usage| usage.get("output_tokens"))
            .and_then(Value::as_u64)
        {
            self.usage.output = output;
        }
    }

    /// 组装最终结果。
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::Assembler;
    use super::build_body;
    use crate::llm::ProviderConfig;
    use crate::model::Api;
    use crate::model::Compat;
    use crate::turn_event::TurnEvent;

    /// 构造一份最小配置。
    fn config() -> ProviderConfig {
        ProviderConfig {
            provider_id: "anthropic".to_string(),
            base_url: "https://example.com".to_string(),
            api_key: "key".to_string(),
            model: "claude".to_string(),
            max_tokens: 1000,
            reasoning_effort: "low".to_string(),
            thinking: true,
            api: Api::AnthropicMessages,
            compat: Compat::default(),
            headers: Default::default(),
            levels: Default::default(),
            default_level: None,
            cache_ttl_millis: crate::cache::DEFAULT_CACHE_TTL_MILLIS,
            context_window: 128_000,
        }
    }

    #[test]
    fn system_moves_to_top_level() {
        let messages = vec![
            json!({ "role": "system", "content": "你是助手" }),
            json!({ "role": "user", "content": [{ "type": "text", "text": "你好" }] }),
        ];
        let body = build_body(&config(), &messages, &json!([]));
        assert_eq!(body["system"], "你是助手");
        assert_eq!(body["messages"].as_array().expect("消息应为数组").len(), 1);
    }

    #[test]
    fn tool_call_becomes_tool_use_block() {
        let messages = vec![json!({
            "role": "assistant",
            "content": null,
            "tool_calls": [{
                "id": "call-1",
                "type": "function",
                "function": { "name": "read", "arguments": "{\"path\":\"a\"}" }
            }]
        })];
        let body = build_body(&config(), &messages, &json!([]));
        let blocks = body["messages"][0]["content"]
            .as_array()
            .expect("内容块应为数组");
        assert_eq!(blocks[0]["type"], "tool_use");
        assert_eq!(blocks[0]["name"], "read");
        assert_eq!(blocks[0]["input"]["path"], "a");
    }

    #[test]
    fn consecutive_tool_results_merge_into_one_user_message() {
        let messages = vec![
            json!({ "role": "tool", "tool_call_id": "a", "content": "1" }),
            json!({ "role": "tool", "tool_call_id": "b", "content": "2" }),
        ];
        let body = build_body(&config(), &messages, &json!([]));
        let messages = body["messages"].as_array().expect("消息应为数组");
        assert_eq!(messages.len(), 1);
        let blocks = messages[0]["content"].as_array().expect("内容块应为数组");
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[1]["tool_use_id"], "b");
    }

    #[test]
    fn tools_use_input_schema() {
        let tools = json!([{
            "type": "function",
            "function": {
                "name": "read",
                "description": "读文件",
                "parameters": { "type": "object" }
            }
        }]);
        let body = build_body(
            &config(),
            &json!([])
                .as_array()
                .map_or(Vec::new(), |items| items.clone()),
            &tools,
        );
        assert_eq!(body["tools"][0]["name"], "read");
        assert_eq!(body["tools"][0]["input_schema"]["type"], "object");
    }

    #[test]
    fn thinking_budget_is_capped_by_max_tokens() {
        let empty: Vec<serde_json::Value> = Vec::new();
        let body = build_body(&config(), &empty, &json!([]));
        assert_eq!(body["thinking"]["budget_tokens"], 500);
    }

    #[test]
    fn stream_events_are_assembled() {
        let mut assembler = Assembler::default();
        let mut text = String::new();
        assembler
            .absorb(
                &json!({
                    "type": "content_block_delta",
                    "index": 0,
                    "delta": { "type": "text_delta", "text": "hi" }
                })
                .to_string(),
                &mut |event| {
                    if let TurnEvent::Text(chunk) = event {
                        text.push_str(chunk);
                    }
                },
            )
            .expect("应吸收成功");
        assembler
            .absorb(
                &json!({
                    "type": "message_delta",
                    "delta": { "stop_reason": "end_turn" },
                    "usage": { "output_tokens": 2 }
                })
                .to_string(),
                &mut |_| {},
            )
            .expect("应吸收成功");

        assert_eq!(text, "hi");
        let completion = assembler.finish().expect("应组装成功");
        assert_eq!(completion.stop_reason.as_deref(), Some("end_turn"));
        assert_eq!(completion.usage.output, 2);
    }
}
