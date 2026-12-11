//! 请求体组装。
//!
//! 形状以 Pi 实际发出的请求体为准（已用 `oharness emit` 与 Pi 录制的
//! 请求体逐字段核对，见 `docs/spec/alignment.md`）。

use serde_json::{Value, json};

use crate::pi_session::PiSession;
use crate::prompt::{PromptConfig, build_sections, render_sections};
use crate::tools::{builtin_tools, render_tools};

/// 组装请求体所需的配置。
pub struct PayloadConfig {
    /// 模型 ID。为空时取会话中最后一次模型变更。
    pub model: Option<String>,
    /// 系统提示词配置。
    pub prompt: PromptConfig,
    /// 是否流式。
    pub stream: bool,
    /// 输出 token 上限（对应 provider 的 `max_tokens`）。
    pub max_tokens: u64,
    /// 推理强度（对应 provider 的 `reasoning_effort`）。
    pub reasoning_effort: String,
    /// 是否开启推理（对应 provider 的 `thinking`）。
    pub thinking: bool,
    /// 只取会话的前 N 条消息。用于逐轮对齐历史请求体。
    pub limit: Option<usize>,
}

/// 组装请求体的结果。
pub struct BuiltPayload {
    /// 请求体。
    pub payload: Value,
    /// 系统消息字符数，用于报告。
    pub system_chars: usize,
    /// 消息条数（含系统消息）。
    pub message_count: usize,
    /// 被跳过的消息条数（角色未知）。
    pub skipped_messages: usize,
    /// 实际参与拼接的分段名称，按拼接顺序。
    pub section_names: Vec<String>,
    /// 系统提示词全文，便于对比差异。
    pub system_text: String,
}

/// 组装请求体。
pub fn build(session: &PiSession, config: &PayloadConfig) -> BuiltPayload {
    let messages = session.messages();
    let built_sections = build_sections(&config.prompt);
    let system_text = render_sections(&built_sections);

    let mut provider_messages: Vec<Value> = Vec::new();
    provider_messages.push(json!({ "role": "system", "content": system_text }));

    let mut skipped_messages = 0;
    let selected = match config.limit {
        Some(limit) => &messages[..limit.min(messages.len())],
        None => &messages[..],
    };
    for message in selected {
        match to_provider_message(message) {
            Some(converted) => provider_messages.push(converted),
            None => skipped_messages += 1,
        }
    }

    let model = config
        .model
        .clone()
        .or_else(|| session.last_model())
        .unwrap_or_else(|| "unknown".to_string());
    let tools = builtin_tools();

    let payload = json!({
        "model": model,
        "messages": provider_messages,
        "stream": config.stream,
        "stream_options": { "include_usage": true },
        "max_tokens": config.max_tokens,
        "tools": render_tools(&tools, true),
        "thinking": { "type": match config.thinking { true => "enabled", false => "disabled" } },
        "reasoning_effort": config.reasoning_effort
    });

    BuiltPayload {
        payload,
        system_chars: system_text.chars().count(),
        message_count: provider_messages.len(),
        skipped_messages,
        section_names: built_sections
            .iter()
            .map(|(name, _)| name.clone())
            .collect(),
        system_text,
    }
}

/// 把一条 Pi 消息转换成 provider 消息。无法识别的角色返回 `None`。
fn to_provider_message(message: &Value) -> Option<Value> {
    let role = message.get("role").and_then(Value::as_str)?;
    match role {
        "user" => Some(json!({
            "role": "user",
            "content": text_blocks(message.get("content"))
        })),
        // 会话内的 system 消息是 Pi 的系统提示词更新事件，已由系统提示词本身表达，
        // 不作为独立的 provider 消息发送。
        "system" => None,
        "toolResult" => Some(to_tool_message(message)),
        "assistant" => Some(to_assistant_message(message)),
        _ => None,
    }
}

/// 工具结果消息。
fn to_tool_message(message: &Value) -> Value {
    json!({
        "role": "tool",
        "content": collect_text(message.get("content"), "\n"),
        "tool_call_id": message.get("toolCallId").cloned().unwrap_or(Value::Null)
    })
}

/// assistant 消息：文本拼成 content，toolCall 块转成 tool_calls。
///
/// 无文本时 `content` 为 null；`reasoning_content` 固定为空串，
/// 与 Pi 不重放推理内容的行为一致。
fn to_assistant_message(message: &Value) -> Value {
    let text = collect_text(message.get("content"), "\n");
    let tool_calls = collect_tool_calls(message.get("content"));

    let content = match text.is_empty() {
        true => Value::Null,
        false => json!(text),
    };
    match tool_calls.is_empty() {
        true => json!({ "role": "assistant", "content": content, "reasoning_content": "" }),
        false => json!({
            "role": "assistant",
            "content": content,
            "tool_calls": tool_calls,
            "reasoning_content": ""
        }),
    }
}

/// 内容块数组原样转换：保留块结构，只保留文本块。
fn text_blocks(content: Option<&Value>) -> Value {
    match content {
        Some(Value::String(text)) => json!([{ "type": "text", "text": text }]),
        Some(Value::Array(blocks)) => Value::Array(
            blocks
                .iter()
                .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
                .map(|block| {
                    json!({
                        "type": "text",
                        "text": block.get("text").and_then(Value::as_str).unwrap_or_default()
                    })
                })
                .collect(),
        ),
        _ => Value::Array(Vec::new()),
    }
}

/// 拼接内容块中的文本。内容为字符串时直接返回。
fn collect_text(content: Option<&Value>, separator: &str) -> String {
    match content {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(blocks)) => blocks
            .iter()
            .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|block| block.get("text").and_then(Value::as_str))
            .collect::<Vec<&str>>()
            .join(separator),
        _ => String::new(),
    }
}

/// 把 toolCall 内容块转换成 OpenAI 形状的 tool_calls。
fn collect_tool_calls(content: Option<&Value>) -> Vec<Value> {
    let Some(Value::Array(blocks)) = content else {
        return Vec::new();
    };
    blocks
        .iter()
        .filter(|block| block.get("type").and_then(Value::as_str) == Some("toolCall"))
        .map(|block| {
            let arguments = block.get("arguments").cloned().unwrap_or_else(|| json!({}));
            json!({
                "id": block.get("id").cloned().unwrap_or(Value::Null),
                "type": "function",
                "function": {
                    "name": block.get("name").cloned().unwrap_or(Value::Null),
                    "arguments": serde_json::to_string(&arguments).unwrap_or_else(|_| "{}".to_string())
                }
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prompt::DocsPaths;
    use crate::tools::find_tool;

    /// 测试用配置。
    fn config() -> PayloadConfig {
        PayloadConfig {
            model: Some("deepseek-flash".to_string()),
            prompt: PromptConfig {
                cwd: "/tmp/work".to_string(),
                docs: DocsPaths {
                    readme: "/pi/README.md".to_string(),
                    docs: "/pi/docs".to_string(),
                    examples: "/pi/examples".to_string(),
                },
                model: None,
                include_docs: true,
            },
            stream: true,
            max_tokens: 384_000,
            reasoning_effort: "low".to_string(),
            thinking: true,
            limit: None,
        }
    }

    /// 空会话的请求体必须带 provider 的固定字段。
    #[test]
    fn empty_session_yields_provider_fields() {
        let session = PiSession {
            header: Value::Null,
            entries: Vec::new(),
            skipped_lines: 0,
        };
        let built = build(&session, &config());
        assert_eq!(built.message_count, 1);
        assert_eq!(
            built.payload["stream_options"]["include_usage"],
            json!(true)
        );
        assert_eq!(built.payload["thinking"]["type"], json!("enabled"));
        assert_eq!(built.payload["max_tokens"], json!(384_000));
    }

    /// 用户消息内容必须保持数组形状。
    #[test]
    fn user_content_stays_array() {
        let converted = to_provider_message(&json!({
            "role": "user",
            "content": [{ "type": "text", "text": "嗨" }]
        }))
        .expect("转换成功");
        assert!(converted["content"].is_array());
        assert_eq!(converted["content"][0]["text"], json!("嗨"));
    }

    /// 工具调用必须转成 tool_calls，且 arguments 为 JSON 字符串。
    #[test]
    fn tool_call_is_converted() {
        let converted = to_provider_message(&json!({
            "role": "assistant",
            "content": [
                { "type": "toolCall", "id": "call_1", "name": "bash", "arguments": { "command": "ls", "timeout": 10 } }
            ]
        }))
        .expect("转换成功");
        assert_eq!(converted["content"], Value::Null);
        assert_eq!(converted["reasoning_content"], json!(""));
        let arguments = converted["tool_calls"][0]["function"]["arguments"]
            .as_str()
            .expect("arguments 为字符串");
        assert!(arguments.contains("\"command\""));
    }

    /// 工具结果必须映射为 role=tool。
    #[test]
    fn tool_result_is_converted() {
        let converted = to_provider_message(&json!({
            "role": "toolResult",
            "toolCallId": "call_1",
            "toolName": "bash",
            "content": [{ "type": "text", "text": "ok" }]
        }))
        .expect("转换成功");
        assert_eq!(converted["role"], json!("tool"));
        assert_eq!(converted["content"], json!("ok"));
        assert_eq!(converted["tool_call_id"], json!("call_1"));
    }

    /// 未知角色必须跳过。
    #[test]
    fn unknown_role_is_skipped() {
        assert!(to_provider_message(&json!({"role": "tool"})).is_none());
    }

    /// 工具 schema 中的可选参数必须可空。
    #[test]
    fn optional_parameter_is_nullable() {
        let tools = builtin_tools();
        let bash = find_tool(&tools, "bash").expect("存在 bash");
        assert!(bash.parameters["properties"]["timeout"]["anyOf"].is_array());
    }
}
