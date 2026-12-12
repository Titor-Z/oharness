//! 从事件日志派生模型历史。
//!
//! 派生是纯函数：同样的日志永远得到同样的历史。这是前缀稳定、缓存命中
//! 与崩溃恢复三件事共同的前提。

use crate::event::{Message, SessionEntry};

/// 取最后一次压缩的起点与摘要：更早的压缩都被它吸收。
///
/// 返回的起点是事件下标（含），调用方从那里开始取消息；摘要本身作为
/// 第一条 user 消息插在系统提示词之后。
pub fn effective_start(entries: &[SessionEntry]) -> Option<(usize, &str)> {
    entries
        .iter()
        .enumerate()
        .rev()
        .find_map(|(index, entry)| match entry {
            SessionEntry::Compaction {
                keep_from, summary, ..
            } if *keep_from <= index => Some((*keep_from, summary.as_str())),
            _ => None,
        })
}

/// 按日志顺序取出全部消息。
pub fn derive_messages(entries: &[SessionEntry]) -> Vec<&Message> {
    let start = effective_start(entries)
        .map(|(start, _)| start)
        .unwrap_or(0);
    entries
        .get(start..)
        .unwrap_or_default()
        .iter()
        .filter_map(|entry| match entry {
            SessionEntry::Message { message, .. } => Some(message),
            _ => None,
        })
        .collect()
}

/// 取最后一次记录的模型 ID。
pub fn current_model(entries: &[SessionEntry]) -> Option<String> {
    let mut current: Option<String> = None;
    for entry in entries {
        match entry {
            SessionEntry::ModelChange { model_id, .. } => current = Some(model_id.clone()),
            SessionEntry::Message {
                message: Message::Assistant { model, .. },
                ..
            } => current = Some(model.clone()),
            _ => {}
        }
    }
    current
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{ContentBlock, SessionEntry};

    /// 测试用消息事件。
    fn user_entry(text: &str) -> SessionEntry {
        SessionEntry::Message {
            timestamp: "1".to_string(),
            message: Message::User {
                content: vec![ContentBlock::Text {
                    text: text.to_string(),
                }],
            },
        }
    }

    /// 只有消息事件进入历史，其余事件被忽略。
    #[test]
    fn only_messages_are_derived() {
        let entries = vec![
            SessionEntry::Session {
                id: "s".to_string(),
                version: 1,
                timestamp: "0".to_string(),
                cwd: "/tmp".to_string(),
                workspace: "w".to_string(),
                provider: "deepseek".to_string(),
                model: "deepseek-flash".to_string(),
                reasoning_effort: "low".to_string(),
                parent_session: None,
            },
            user_entry("a"),
            SessionEntry::ModelChange {
                timestamp: "1".to_string(),
                provider: "deepseek".to_string(),
                model_id: "deepseek-v4-flash".to_string(),
            },
            user_entry("b"),
        ];
        assert_eq!(derive_messages(&entries).len(), 2);
        assert_eq!(
            current_model(&entries).as_deref(),
            Some("deepseek-v4-flash")
        );
    }
}
