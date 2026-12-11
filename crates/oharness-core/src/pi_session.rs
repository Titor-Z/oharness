//! Pi 会话日志读取。
//!
//! Pi 将会话存为 JSONL：首行为会话头，其后每行一条事件。事件类型包括
//! `message`、`model_change`、`thinking_level_change`、`compaction`、`context_edit`。
//! 本模块只负责忠实读取与筛选，不做语义改写，以保证与 Pi 的请求体可对齐。

use std::path::Path;

use serde_json::Value;

/// 一条 Pi 会话。
pub struct PiSession {
    /// 会话头（`type` 为 `session` 的那一行）。文件为空时为 `Null`。
    pub header: Value,
    /// 会话头之后的所有事件，保持文件顺序。
    pub entries: Vec<Value>,
    /// 无法解析而跳过的行数。用于提示文件损坏而非静默丢弃。
    pub skipped_lines: usize,
}

impl PiSession {
    /// 读取会话文件。逐行解析，遇到坏行只计数不中断。
    pub fn load(path: &Path) -> Result<Self, String> {
        let text =
            std::fs::read_to_string(path).map_err(|error| format!("读取会话文件失败：{error}"))?;

        let mut values: Vec<Value> = Vec::new();
        let mut skipped_lines = 0;
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            match serde_json::from_str::<Value>(line) {
                Ok(value) => values.push(value),
                Err(_) => skipped_lines += 1,
            }
        }

        let is_header =
            |value: &Value| value.get("type").and_then(Value::as_str) == Some("session");
        let header = match values.first() {
            Some(first) if is_header(first) => values.remove(0),
            _ => Value::Null,
        };

        Ok(Self {
            header,
            entries: values,
            skipped_lines,
        })
    }

    /// 取出全部消息体（`type` 为 `message` 的条目中的 `message` 字段），保持顺序。
    ///
    /// 这是请求消息序列的原始来源。传递字典序不做任何重排或改写。
    pub fn messages(&self) -> Vec<&Value> {
        self.entries
            .iter()
            .filter(|entry| entry.get("type").and_then(Value::as_str) == Some("message"))
            .filter_map(|entry| entry.get("message"))
            .collect()
    }

    /// 压缩事件数量。压缩会改变历史起点，对齐前必须先确认。
    pub fn compaction_count(&self) -> usize {
        self.count_of_type("compaction")
    }

    /// 会话中最后一次模型变更指定的模型 ID。
    pub fn last_model(&self) -> Option<String> {
        self.entries
            .iter()
            .filter(|entry| entry.get("type").and_then(Value::as_str) == Some("model_change"))
            .filter_map(|entry| entry.get("modelId").and_then(Value::as_str))
            .next_back()
            .map(str::to_string)
    }

    /// 统计指定类型的事件数量。
    fn count_of_type(&self, wanted: &str) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.get("type").and_then(Value::as_str) == Some(wanted))
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// 写入临时会话文件，返回其路径。
    fn write_session(name: &str, lines: &[&str]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("oharness-test");
        std::fs::create_dir_all(&dir).expect("创建临时目录");
        let path = dir.join(name);
        let mut file = std::fs::File::create(&path).expect("创建会话文件");
        for line in lines {
            writeln!(file, "{line}").expect("写入会话文件");
        }
        path
    }

    /// 会话头与消息必须分离，消息保持文件顺序。
    #[test]
    fn header_and_messages_are_split() {
        let path = write_session(
            "session-basic.jsonl",
            &[
                r#"{"type":"session","id":"s1","cwd":"/tmp"}"#,
                r#"{"type":"model_change","modelId":"deepseek-v4-flash"}"#,
                r#"{"type":"message","message":{"role":"user","content":[]}}"#,
                r#"{"type":"message","message":{"role":"assistant","content":[]}}"#,
            ],
        );
        let session = PiSession::load(&path).expect("读取会话");
        assert_eq!(session.header.get("id").and_then(Value::as_str), Some("s1"));
        assert_eq!(session.messages().len(), 2);
        assert_eq!(session.last_model().as_deref(), Some("deepseek-v4-flash"));
    }

    /// 坏行只计数，不中断读取。
    #[test]
    fn broken_line_is_counted() {
        let path = write_session(
            "session-broken.jsonl",
            &[
                r#"{"type":"session","id":"s2"}"#,
                "{不是合法 JSON",
                r#"{"type":"message","message":{"role":"user","content":[]}}"#,
            ],
        );
        let session = PiSession::load(&path).expect("读取会话");
        assert_eq!(session.skipped_lines, 1);
        assert_eq!(session.messages().len(), 1);
    }

    /// 压缩事件数量必须可查。
    #[test]
    fn compaction_is_counted() {
        let path = write_session(
            "session-compaction.jsonl",
            &[
                r#"{"type":"session","id":"s3"}"#,
                r#"{"type":"compaction","summary":"x"}"#,
            ],
        );
        let session = PiSession::load(&path).expect("读取会话");
        assert_eq!(session.compaction_count(), 1);
    }
}
