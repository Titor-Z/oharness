//! 上下文压缩。
//!
//! 压缩是唯一一次被允许的前缀重写：日常请求的 system + tools + 历史前缀保持逐字不变，
//! 才能持续命中缓存。压缩本身付一次重建成新前缀的钱，之后每轮省一点，回本期约几十轮。
//!
//! 摘要调用优先复用上次请求的真实前缀（system + tools + 压缩区间），
//! 这样输入 token 按命中价计费；前缀已冷时改走文本化序列化，避免白付全量未命中。

use serde_json::Value;
use serde_json::json;

use crate::cache::CacheProbe;
use crate::cache::CacheTemperature;
use crate::config::Compaction as CompactionSettings;
use crate::event::CompactionDetails;
use crate::event::ContentBlock;
use crate::event::Message;
use crate::event::SessionEntry;
use crate::event::Usage;
use crate::event::now_millis;
use crate::history;
use crate::llm;
use crate::llm::ProviderConfig;

/// 摘要开标签。
pub const SUMMARY_OPEN_TAG: &str = "<compacted-summary>";
/// 摘要闭标签。
pub const SUMMARY_CLOSE_TAG: &str = "</compacted-summary>";

/// 摘要正文的固定标题；缺标题不算硬失败，但要求模型逐段填写。
pub const FORMAT_HEADINGS: &str = "## Goal\n## Constraints & Preferences\n## Progress\n## Key Decisions\n## Next Steps\n## Critical Context";

/// 摘要正文前的定性说明：让后续模型把它当背景而不是新指令。
pub const SUMMARY_PREAMBLE: &str =
    "早期对话已被压缩为以下检查点，视为既定背景，不要复述、不要致谢，直接从后续消息继续。";

/// 压缩前引导模型产出一份可继续工作的检查点。
pub const INSTRUCTION: &str = "请把以上对话压缩成一份可在后续继续工作的检查点摘要。严格使用以下 Markdown 标题，逐段填写，不得省略任何标题：\n\n## Goal\n## Constraints & Preferences\n## Progress（用 Done / In Progress / Blocked 三小节）\n## Key Decisions\n## Next Steps\n## Critical Context\n\n要求：只输出摘要正文；不要调用任何工具；不要寒暄或复述原文；路径、命令、数字、文件改动必须原样保留；若上面已存在更早的摘要，在其基础上更新，不要重复抄写未变的部分。";

/// 拼接带侧重说明的指令。
pub fn instruction(focus: Option<&str>) -> String {
    match focus.map(str::trim).filter(|text| !text.is_empty()) {
        Some(focus) => format!("{INSTRUCTION}\n\n本次压缩请特别保留：{focus}"),
        None => INSTRUCTION.to_string(),
    }
}

/// 冷缓存时的独立摘要系统提示词。
const SUMMARIZER_SYSTEM: &str =
    "你是一个上下文压缩器。只输出 Markdown 摘要正文，不解释、不寒暄、不调用工具。";

/// 一次压缩的规划结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// 保留区间的起点（事件下标，含）。
    pub keep_from: usize,
    /// 被摘要覆盖的区间 `[from, to)`。
    pub shadowed: (usize, usize),
    /// 压缩前估算的上下文 token。
    pub tokens_before: u64,
    /// 压缩后估算的上下文 token（摘要按字符估）。
    pub tokens_after: u64,
}

/// 一次压缩的产物，由调用方落成 `SessionEntry::Compaction`。
pub struct Outcome {
    /// 摘要正文（已带包装）。
    pub summary: String,
    /// 规划结果。
    pub plan: Plan,
    /// 摘要调用用量。
    pub usage: Usage,
    /// 压缩前的缓存温度。
    pub cache: CacheTemperature,
    /// 缓存温度的判定理由。
    pub cache_reason: String,
    /// 从被压缩区间派生的文件操作。
    pub details: CompactionDetails,
}

/// 按字符估 token：英文约 4 字符/token，中文约 1 字符/token，取 3 字符/token 居中。
fn estimate_chars(chars: usize) -> u64 {
    (chars as u64).div_ceil(3)
}

/// 一条消息的字符数。
fn message_chars(message: &Message) -> usize {
    match message {
        Message::User { content } | Message::Assistant { content, .. } => content_chars(content),
        Message::ToolResult { content, .. } => content_chars(content),
    }
}

/// 内容块的字符数。
fn content_chars(content: &[ContentBlock]) -> usize {
    content
        .iter()
        .map(|block| match block {
            ContentBlock::Text { text } => text.chars().count(),
            ContentBlock::Thinking { thinking } => thinking.chars().count(),
            ContentBlock::ToolCall {
                id,
                name,
                arguments,
            } => id.chars().count() + name.chars().count() + arguments.to_string().chars().count(),
        })
        .sum()
}

/// 估算当前可见历史的 token 量。
///
/// 有上一次请求的用量时优先信它，再加其后的新增消息；没有时按字符估。
pub fn context_tokens(entries: &[SessionEntry]) -> u64 {
    let start = history::effective_start(entries)
        .map(|(start, _)| start)
        .unwrap_or(0);
    let mut used: Option<u64> = None;
    let mut last_message_index = start;
    for (index, entry) in entries.iter().enumerate().skip(start) {
        if let SessionEntry::Message {
            message: Message::Assistant { usage, .. },
            ..
        } = entry
        {
            // 全零用量（旧日志或测试夹具）不可信，退回字符估算。
            let total = usage.input + usage.output + usage.cache_read + usage.cache_write;
            if total > 0 {
                used = Some(total);
                last_message_index = index + 1;
            }
        }
    }
    let mut total = used.unwrap_or(0);
    for entry in entries.iter().skip(last_message_index.max(start)) {
        if let SessionEntry::Message { message, .. } = entry {
            total += estimate_chars(message_chars(message));
        }
    }
    total
}

/// 规划压缩切点。
///
/// 从末尾反向累计到 `keep_recent_tokens`，再退到安全边界：
/// 切点绝不停在工具结果上，也不把一条用户消息劈成两半——遇到这两种情况就整段保留。
/// 保留区间之外没有任何消息、或保留全部内容时不压缩，返回 `None`。
pub fn plan(entries: &[SessionEntry], keep_recent_tokens: u64) -> Option<Plan> {
    let mut kept = 0u64;
    let mut keep_from = entries.len();
    for (index, entry) in entries.iter().enumerate().rev() {
        let SessionEntry::Message { message, .. } = entry else {
            continue;
        };
        kept += estimate_chars(message_chars(message));
        keep_from = index;
        if kept >= keep_recent_tokens {
            break;
        }
    }
    // 退到安全边界：保留区间的第一条必须是 user 消息。
    while keep_from > 0 {
        match &entries[keep_from] {
            SessionEntry::Message {
                message: Message::User { .. },
                ..
            } => break,
            _ => keep_from -= 1,
        }
    }
    if keep_from == 0 {
        return None;
    }
    let tokens_before = context_tokens(entries);
    let mut tokens_after = estimate_chars(SUMMARY_PREAMBLE.chars().count() + 2048);
    for entry in entries.iter().skip(keep_from) {
        if let SessionEntry::Message { message, .. } = entry {
            tokens_after += estimate_chars(message_chars(message));
        }
    }
    Some(Plan {
        keep_from,
        shadowed: (0, keep_from),
        tokens_before,
        tokens_after,
    })
}

/// 从被压缩区间派生的文件操作：只认工具调用里的真实参数，不采信模型自述。
pub fn details_of(entries: &[SessionEntry], to: usize) -> CompactionDetails {
    let mut read_files: Vec<String> = Vec::new();
    let mut modified_files: Vec<String> = Vec::new();
    for entry in entries.iter().take(to) {
        let SessionEntry::Message {
            message: Message::Assistant { content, .. },
            ..
        } = entry
        else {
            continue;
        };
        for block in content {
            let ContentBlock::ToolCall {
                name, arguments, ..
            } = block
            else {
                continue;
            };
            let path = arguments
                .get("path")
                .or_else(|| arguments.get("file_path"))
                .and_then(Value::as_str);
            let Some(path) = path else {
                continue;
            };
            match name.as_str() {
                "read" => push_once(&mut read_files, path),
                "write" | "edit" => push_once(&mut modified_files, path),
                _ => {}
            }
        }
    }
    read_files.retain(|path| !modified_files.contains(path));
    CompactionDetails {
        read_files,
        modified_files,
    }
}

/// 去重追加。
fn push_once(target: &mut Vec<String>, value: &str) {
    if !target.iter().any(|item| item == value) {
        target.push(value.to_string());
    }
}

/// 把摘要正文包成落日志的形态，并附上派生出的文件清单。
pub fn format_summary(body: &str, details: &CompactionDetails) -> String {
    let mut text = format!(
        "{SUMMARY_OPEN_TAG}\n{SUMMARY_PREAMBLE}\n\n{}\n",
        body.trim()
    );
    if !details.read_files.is_empty() {
        text.push_str("<read-files>\n");
        for path in &details.read_files {
            text.push_str(&format!("- {path}\n"));
        }
        text.push_str("</read-files>\n");
    }
    if !details.modified_files.is_empty() {
        text.push_str("<modified-files>\n");
        for path in &details.modified_files {
            text.push_str(&format!("- {path}\n"));
        }
        text.push_str("</modified-files>\n");
    }
    text.push_str(SUMMARY_CLOSE_TAG);
    text
}

/// 构造摘要请求：复用真实前缀，末尾追加一条指令。
///
/// 前缀必须与上次请求的对应部分逐字一致，否则缓存不复用，这条路径就失去意义。
pub fn build_summary_messages(
    entries: &[SessionEntry],
    plan: &Plan,
    system_prompt: &str,
    compat: &crate::model::Compat,
    focus: Option<&str>,
) -> Vec<Value> {
    let mut messages = llm::build_messages_for(
        entries.get(..plan.keep_from).unwrap_or_default(),
        system_prompt,
        compat,
    );
    messages.push(json!({ "role": "user", "content": instruction(focus) }));
    messages
}

/// 冷缓存兜底：把压缩区间序列化成纯文本，配独立系统提示词。
pub fn build_fallback_messages(
    entries: &[SessionEntry],
    plan: &Plan,
    focus: Option<&str>,
) -> Vec<Value> {
    let mut transcript = String::new();
    for entry in entries.iter().take(plan.keep_from) {
        let SessionEntry::Message { message, .. } = entry else {
            continue;
        };
        match message {
            Message::User { content } => {
                transcript.push_str(&format!("[User]\n{}\n\n", text_of(content)))
            }
            Message::Assistant { content, .. } => {
                let calls = tool_call_names(content);
                let text = text_of(content);
                if !target_is_empty(&text) {
                    transcript.push_str(&format!("[Assistant]\n{text}\n\n"));
                }
                if !calls.is_empty() {
                    transcript
                        .push_str(&format!("[Assistant tool calls]\n{}\n\n", calls.join(", ")));
                }
            }
            Message::ToolResult {
                tool_name, content, ..
            } => {
                let text = text_of(content);
                let clipped: String = text.chars().take(2000).collect();
                transcript.push_str(&format!("[Tool result: {tool_name}]\n{clipped}\n\n"));
            }
        }
    }
    vec![
        json!({ "role": "system", "content": SUMMARIZER_SYSTEM }),
        json!({
            "role": "user",
            "content": format!("{transcript}\n{}", instruction(focus))
        }),
    ]
}

/// 拼接文本块，忽略思考内容。
fn text_of(content: &[ContentBlock]) -> String {
    content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<&str>>()
        .join("\n")
}

/// 工具调用名列表。
fn tool_call_names(content: &[ContentBlock]) -> Vec<String> {
    content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::ToolCall {
                name, arguments, ..
            } => Some(format!("{name}({arguments})")),
            _ => None,
        })
        .collect()
}

/// 空串判断。
fn target_is_empty(text: &str) -> bool {
    text.trim().is_empty()
}

/// 摘要失败原因归类：溢出与其它错误都要能区分，便于决定是否兜底重试。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// 供应商报上下文溢出。
    Overflow,
    /// 其它错误（网络、鉴权、被中断）。
    Other(String),
}

impl Failure {
    /// 错误原文。
    pub fn message(&self) -> &str {
        match self {
            Failure::Overflow => "上下文溢出",
            Failure::Other(text) => text,
        }
    }
}

/// 摘要路径：热缓存复用前缀，冷缓存走文本化兜底。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SummaryPath {
    /// 复用上次请求的真实前缀。
    PrefixReuse,
    /// 独立的文本化摘要请求。
    Fallback,
}

/// 按缓存温度选路径。
pub fn summary_path(cache: CacheTemperature) -> SummaryPath {
    match cache {
        CacheTemperature::Warm => SummaryPath::PrefixReuse,
        CacheTemperature::Cold | CacheTemperature::Unknown => SummaryPath::Fallback,
    }
}

/// 检查摘要输出是否可用：非空、无工具调用、未被输出上限截断。
pub fn accept_summary(completion: &llm::Completion) -> Result<String, Failure> {
    if completion.has_tool_calls() {
        return Err(Failure::Other("摘要请求返回了工具调用".to_string()));
    }
    if completion.stop_reason.as_deref() == Some("max_tokens") {
        return Err(Failure::Other("摘要被输出上限截断".to_string()));
    }
    let body = completion
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<&str>>()
        .join("")
        .trim()
        .to_string();
    match body.is_empty() {
        true => Err(Failure::Other("摘要为空".to_string())),
        false => Ok(body),
    }
}

/// 判断一条错误文本是否是上下文溢出。
pub fn is_overflow(message: &str) -> bool {
    let lowered = message.to_lowercase();
    [
        "context length",
        "context_length_exceeded",
        "context window",
        "maximum context",
        "too many tokens",
        "input is too long",
        "prompt is too long",
        "请求过大",
        "上下文过长",
    ]
    .iter()
    .any(|needle| lowered.contains(needle))
}

/// 执行一次压缩。
///
/// 缓存热时复用前缀，冷时走文本化兜底；摘要为空、含工具调用、没有变短、
/// 或撞上输出上限都算失败——宁可不压缩，也不写一个坏事件进日志。
#[allow(clippy::too_many_arguments)]
pub fn compact(
    entries: &[SessionEntry],
    settings: &CompactionSettings,
    provider: &ProviderConfig,
    system_prompt: &str,
    tools: &Value,
    focus: Option<&str>,
    cancelled: &dyn Fn() -> bool,
) -> Result<Outcome, Failure> {
    let plan = match plan(entries, settings.keep_recent_tokens) {
        Some(plan) => plan,
        None => {
            return Err(Failure::Other(
                "没有可压缩的内容：历史里没有更早的消息".to_string(),
            ));
        }
    };
    let probe = CacheProbe::from_entries(entries, provider.cache_ttl_millis);
    let (cache, cache_reason) = crate::cache::judge(now_millis().parse().unwrap_or(0), &probe);
    // 缓存热才值得复用前缀；冷缓存复用等于照付全量未命中，还多带一份工具 schema。
    let (messages, tools_value) = match summary_path(cache) {
        SummaryPath::PrefixReuse => (
            build_summary_messages(entries, &plan, system_prompt, &provider.compat, focus),
            tools.clone(),
        ),
        SummaryPath::Fallback => (build_fallback_messages(entries, &plan, focus), json!([])),
    };
    let mut sink = |_event: crate::turn_event::TurnEvent<'_>| {};
    let completion =
        match llm::stream_completion(provider, &messages, &tools_value, cancelled, &mut sink) {
            Ok(value) => value,
            Err(error) => {
                return Err(match is_overflow(&error) {
                    true => Failure::Overflow,
                    false => Failure::Other(error),
                });
            }
        };
    let body = accept_summary(&completion)?;
    let details = details_of(entries, plan.keep_from);
    let summary = format_summary(&body, &details);
    let mut plan = plan;
    plan.tokens_after = estimate_chars(summary.chars().count())
        + entries
            .iter()
            .skip(plan.keep_from)
            .filter_map(|entry| match entry {
                SessionEntry::Message { message, .. } => {
                    Some(estimate_chars(message_chars(message)))
                }
                _ => None,
            })
            .sum::<u64>();
    if plan.tokens_after >= plan.tokens_before {
        return Err(Failure::Other(format!(
            "压缩没有变短：{} → {} token",
            plan.tokens_before, plan.tokens_after
        )));
    }
    Ok(Outcome {
        summary,
        plan,
        usage: completion.usage,
        cache,
        cache_reason,
        details,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 一条 user 消息事件。
    fn user(text: &str) -> SessionEntry {
        SessionEntry::Message {
            timestamp: "1".to_string(),
            message: Message::User {
                content: vec![ContentBlock::Text {
                    text: text.to_string(),
                }],
            },
        }
    }

    /// 一条 assistant 消息事件。
    fn assistant(text: &str, model: &str) -> SessionEntry {
        SessionEntry::Message {
            timestamp: "2".to_string(),
            message: Message::Assistant {
                content: vec![ContentBlock::Text {
                    text: text.to_string(),
                }],
                provider: "deepseek".to_string(),
                model: model.to_string(),
                usage: Usage::default(),
                stop_reason: None,
                thinking_level: None,
                timing: None,
                composition: None,
            },
        }
    }

    /// 一条工具结果事件。
    fn tool_result(text: &str) -> SessionEntry {
        SessionEntry::Message {
            timestamp: "3".to_string(),
            message: Message::ToolResult {
                tool_call_id: "c1".to_string(),
                tool_name: "read".to_string(),
                content: vec![ContentBlock::Text {
                    text: text.to_string(),
                }],
                is_error: false,
                call_time: None,
            },
        }
    }

    /// 一条带工具调用的 assistant 事件。
    fn assistant_call(name: &str, path: &str) -> SessionEntry {
        SessionEntry::Message {
            timestamp: "2".to_string(),
            message: Message::Assistant {
                content: vec![ContentBlock::ToolCall {
                    id: "c1".to_string(),
                    name: name.to_string(),
                    arguments: json!({ "path": path }),
                }],
                provider: "deepseek".to_string(),
                model: "deepseek-flash".to_string(),
                usage: Usage::default(),
                stop_reason: None,
                thinking_level: None,
                timing: None,
                composition: None,
            },
        }
    }

    /// 切点停在工具结果上时向前退到产生它的用户消息。
    #[test]
    fn cut_point_never_lands_on_tool_result() {
        let entries = vec![
            user("第一轮，内容很长，需要被压缩掉一大段"),
            assistant("好的", "m"),
            user("第二轮"),
            assistant_call("read", "/tmp/a.rs"),
            tool_result("文件内容"),
        ];
        let plan = plan(&entries, 5).expect("应当有切点");
        assert!(
            matches!(
                entries[plan.keep_from],
                SessionEntry::Message {
                    message: Message::User { .. },
                    ..
                }
            ),
            "切点必须落在 user 消息上"
        );
    }

    /// 保留量够大时不压缩。
    #[test]
    fn nothing_to_compact_when_all_kept() {
        let entries = vec![user("a"), assistant("b", "m")];
        assert!(plan(&entries, 1_000_000).is_none());
    }

    /// 压缩后估算必须包含摘要本身。
    #[test]
    fn plan_estimates_both_sides() {
        let entries = vec![
            user(&"长".repeat(3_000)),
            assistant(&"回".repeat(3_000), "m"),
            user(&"新".repeat(3_000)),
            assistant("新的回答", "m"),
        ];
        let plan = plan(&entries, 100).expect("应当有切点");
        assert!(plan.tokens_before > plan.tokens_after);
    }

    /// 文件操作只认工具参数，且读过的文件被改过之后只算改动。
    #[test]
    fn details_come_from_tool_calls() {
        let entries = vec![
            assistant_call("read", "/tmp/a.rs"),
            assistant_call("edit", "/tmp/a.rs"),
            assistant_call("write", "/tmp/b.rs"),
        ];
        let details = details_of(&entries, entries.len());
        assert_eq!(details.read_files, Vec::<String>::new());
        assert_eq!(
            details.modified_files,
            vec!["/tmp/a.rs".to_string(), "/tmp/b.rs".to_string()]
        );
    }

    /// 摘要包装带固定前言与文件块。
    #[test]
    fn summary_is_wrapped() {
        let details = CompactionDetails {
            read_files: vec!["/tmp/a".to_string()],
            modified_files: vec![],
        };
        let text = format_summary("## Goal\n做点事", &details);
        assert!(text.starts_with(SUMMARY_OPEN_TAG));
        assert!(text.ends_with(SUMMARY_CLOSE_TAG));
        assert!(text.contains(SUMMARY_PREAMBLE));
        assert!(text.contains("<read-files>"));
    }

    /// 派生历史：最后一个压缩之前的消息被摘要取代。
    #[test]
    fn derived_history_starts_at_keep_from() {
        use crate::history;
        let entries = vec![
            user("旧的一轮"),
            assistant("旧的回答", "m"),
            user("新的一轮"),
            SessionEntry::Compaction {
                timestamp: "9".to_string(),
                summary: "<compacted-summary>摘要</compacted-summary>".to_string(),
                keep_from: 2,
                shadowed: crate::event::ShadowedRange { from: 0, to: 2 },
                tokens_before: 100,
                tokens_after: 20,
                provider: "deepseek".to_string(),
                model: "deepseek-flash".to_string(),
                usage: Usage::default(),
                cache: "warm".to_string(),
                details: CompactionDetails::default(),
            },
        ];
        let derived = history::derive_messages(&entries);
        assert_eq!(derived.len(), 1, "压缩前的消息不再派生");
        let messages = llm::build_messages(&entries, "sys");
        assert_eq!(messages[0]["role"], "system");
        assert_eq!(messages[1]["role"], "user");
        assert!(
            messages[1]["content"]
                .as_str()
                .unwrap_or_default()
                .contains("摘要")
        );
    }

    /// 连续压缩时以最后一条为准。
    #[test]
    fn last_compaction_wins() {
        let make = |keep_from: usize, summary: &str| SessionEntry::Compaction {
            timestamp: "9".to_string(),
            summary: summary.to_string(),
            keep_from,
            shadowed: crate::event::ShadowedRange::default(),
            tokens_before: 100,
            tokens_after: 20,
            provider: String::new(),
            model: String::new(),
            usage: Usage::default(),
            cache: String::new(),
            details: CompactionDetails::default(),
        };
        let entries = vec![
            user("一"),
            make(1, "第一份"),
            user("二"),
            make(3, "第二份"),
            user("三"),
        ];
        let (start, summary) = history::effective_start(&entries).expect("应当有压缩");
        assert_eq!(start, 3);
        assert_eq!(summary, "第二份");
    }

    /// 摘要请求的前缀与真实请求逐字相同，只多末尾一条指令。
    #[test]
    fn summary_request_reuses_exact_prefix() {
        let entries = vec![
            user("第一问"),
            assistant("第一答", "m"),
            user("第二问"),
            assistant("第二答", "m"),
        ];
        let plan = Plan {
            keep_from: 2,
            shadowed: (0, 2),
            tokens_before: 10,
            tokens_after: 5,
        };
        let compat = crate::model::Compat::default();
        let summary = build_summary_messages(&entries, &plan, "sys", &compat, None);
        let real = llm::build_messages_for(&entries[..2], "sys", &compat);
        assert_eq!(&summary[..real.len()], &real[..]);
        assert_eq!(summary.len(), real.len() + 1);
        assert!(
            summary.last().unwrap()["content"]
                .as_str()
                .unwrap_or_default()
                .contains("## Goal")
        );
    }

    /// 空摘要、带工具调用、被输出上限截断都判失败。
    #[test]
    fn bad_summaries_are_rejected() {
        let empty = llm::Completion {
            content: vec![],
            usage: Usage::default(),
            stop_reason: Some("stop".to_string()),
        };
        assert!(accept_summary(&empty).is_err());

        let call = llm::Completion {
            content: vec![ContentBlock::ToolCall {
                id: "c1".to_string(),
                name: "read".to_string(),
                arguments: json!({}),
            }],
            usage: Usage::default(),
            stop_reason: Some("tool_calls".to_string()),
        };
        assert!(accept_summary(&call).is_err());

        let truncated = llm::Completion {
            content: vec![ContentBlock::Text {
                text: "半截".to_string(),
            }],
            usage: Usage::default(),
            stop_reason: Some("max_tokens".to_string()),
        };
        assert!(accept_summary(&truncated).is_err());

        let fine = llm::Completion {
            content: vec![ContentBlock::Text {
                text: "## Goal\n做点事".to_string(),
            }],
            usage: Usage::default(),
            stop_reason: Some("stop".to_string()),
        };
        assert_eq!(accept_summary(&fine).unwrap(), "## Goal\n做点事");
    }

    /// 冷缓存与未知都走文本化兜底，热缓存才复用前缀。
    #[test]
    fn path_follows_temperature() {
        assert_eq!(
            summary_path(CacheTemperature::Warm),
            SummaryPath::PrefixReuse
        );
        assert_eq!(summary_path(CacheTemperature::Cold), SummaryPath::Fallback);
        assert_eq!(
            summary_path(CacheTemperature::Unknown),
            SummaryPath::Fallback
        );
    }

    /// 压缩默认关闭。
    #[test]
    fn compaction_is_off_by_default() {
        assert!(!CompactionSettings::default().enabled);
        assert_eq!(CompactionSettings::default().reserve_tokens, 16_384);
        assert_eq!(CompactionSettings::default().keep_recent_tokens, 20_000);
    }

    /// 溢出识别覆盖常见供应商措辞。
    #[test]
    fn overflow_detection() {
        assert!(is_overflow(
            "HTTP 400: This model's maximum context length is 65536 tokens"
        ));
        assert!(is_overflow("context_length_exceeded"));
        assert!(!is_overflow("HTTP 401: invalid api key"));
    }
}
