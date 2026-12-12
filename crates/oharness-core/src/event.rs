//! 会话事件模型与追加式日志。
//!
//! 事件日志是模型可见上下文的唯一来源。历史一律由日志派生，不就地改写，
//! 以保证前缀稳定与缓存命中。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 新建会话时写入会话头的字段。
pub struct NewSession {
    /// 工作目录（真实 cwd，不是会话目录）。
    pub cwd: String,
    /// 工作区键。
    pub workspace: String,
    /// 初始供应商 id。
    pub provider: String,
    /// 初始模型 id。
    pub model: String,
    /// 初始思考档。
    pub reasoning_effort: String,
}

/// 一条会话事件。序列化后每行一条，追加写入 JSONL 文件。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SessionEntry {
    /// 会话头，文件的唯一首行。
    Session {
        /// 会话 ID。
        id: String,
        /// 存档版本，供将来迁移识别。
        #[serde(default)]
        version: u32,
        /// 创建时间，epoch 毫秒字符串。
        timestamp: String,
        /// 工作目录。
        cwd: String,
        /// 工作区键。
        #[serde(default)]
        workspace: String,
        /// 初始供应商 id。
        #[serde(default)]
        provider: String,
        /// 初始模型 id。
        #[serde(default)]
        model: String,
        /// 初始思考档。
        #[serde(rename = "reasoningEffort", default)]
        reasoning_effort: String,
        /// 父会话 id，预留给将来的分支。
        #[serde(rename = "parentSession", default)]
        parent_session: Option<String>,
    },
    /// 模型变更。会话内可多次发生，从下一次请求起生效。
    ModelChange {
        /// 发生时间。
        timestamp: String,
        /// provider 名称。
        provider: String,
        /// 模型 ID。
        #[serde(rename = "modelId")]
        model_id: String,
    },
    /// 审批策略变更。会话内可多次发生，下一轮生效。
    PolicyChange {
        /// 发生时间。
        timestamp: String,
        /// 策略：`read-only` / `workspace-write` / `full-access`。
        policy: String,
    },
    /// 预设变更。会话内可多次发生，快照随之更新。
    PresetChange {
        /// 发生时间。
        timestamp: String,
        /// 预设 id。
        preset: String,
        /// 该预设允许的工具名（快照）。
        #[serde(default)]
        tools: Vec<String>,
        /// 该预设追加的提示词段（快照）。
        #[serde(rename = "promptSection", default)]
        prompt_section: String,
        /// 该预设挂的 MCP 工具快照（名字 + schema）；建会话时冻结。
        #[serde(rename = "mcpTools", default)]
        mcp_tools: Vec<crate::capabilities::mcp::ToolSchema>,
    },
    /// 思考档变更。
    ThinkingLevelChange {
        /// 发生时间。
        timestamp: String,
        /// 档位：off / minimal / low / medium / high / max。
        level: String,
    },
    /// 一条消息。
    Message {
        /// 发生时间。
        timestamp: String,
        /// 消息体。
        message: Message,
    },
    /// 一条指令执行结果。只进日志与回放，不进模型请求。
    Command {
        /// 发生时间。
        timestamp: String,
        /// 指令名（不含斜杠）。
        name: String,
        /// 去掉指令名之后的原始输入。
        #[serde(default)]
        input: String,
        /// `ok` 或 `error`。
        #[serde(default)]
        status: String,
        /// 给用户看的结果文本。
        #[serde(default)]
        text: String,
    },
    /// 一次上下文压缩。最后一个压缩事件决定派生历史从哪里开始。
    Compaction {
        /// 发生时间。
        timestamp: String,
        /// 摘要正文（已带 `<compacted-summary>` 包装）。
        summary: String,
        /// 保留从哪个事件下标开始的原文；之前的内容由摘要代表。
        #[serde(rename = "keepFrom", default)]
        keep_from: usize,
        /// 被摘要覆盖的下标区间 `[from, to)`，仅用于审计与报表。
        #[serde(default)]
        shadowed: ShadowedRange,
        /// 压缩前估算的上下文 token。
        #[serde(rename = "tokensBefore", default)]
        tokens_before: u64,
        /// 压缩后估算的上下文 token。
        #[serde(rename = "tokensAfter", default)]
        tokens_after: u64,
        /// 摘要用的 provider。
        #[serde(default)]
        provider: String,
        /// 摘要用的模型。
        #[serde(default)]
        model: String,
        /// 摘要调用本身的用量。
        #[serde(default)]
        usage: Usage,
        /// 压缩前的缓存温度：`warm` / `cold` / `unknown`。
        #[serde(default)]
        cache: String,
        /// 从被压缩区间派生的文件操作。
        #[serde(default)]
        details: CompactionDetails,
    },
}

/// 被压缩覆盖的事件下标区间。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShadowedRange {
    /// 起点（含）。
    #[serde(default)]
    pub from: usize,
    /// 终点（不含）。
    #[serde(default)]
    pub to: usize,
}

/// 压缩附带的文件操作摘要，从事件日志里的工具调用派生，不取自模型自述。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactionDetails {
    /// 被读过的文件。
    #[serde(rename = "readFiles", default)]
    pub read_files: Vec<String>,
    /// 被改过的文件。
    #[serde(rename = "modifiedFiles", default)]
    pub modified_files: Vec<String>,
}

/// 消息体。角色命名与 Pi 的会话存档一致，便于后续对齐。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "role", rename_all = "camelCase")]
pub enum Message {
    /// 用户输入。
    User {
        /// 内容块。
        content: Vec<ContentBlock>,
    },
    /// 模型输出。
    Assistant {
        /// 内容块。
        content: Vec<ContentBlock>,
        /// provider 名称。
        provider: String,
        /// 模型 ID。
        model: String,
        /// 用量。
        usage: Usage,
        /// 停止原因。
        #[serde(rename = "stopReason", default)]
        stop_reason: Option<String>,
        /// 该步使用的思考档。
        #[serde(rename = "thinkingLevel", default)]
        thinking_level: Option<String>,
        /// 该步的时间事实；旧日志没有该字段。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timing: Option<StepTiming>,
        /// 该步请求的字符构成：system、tools、history、tool_outputs、user；旧日志没有该字段。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        composition: Option<[usize; 5]>,
    },
    /// 工具结果。
    ToolResult {
        /// 对应的工具调用 ID。
        #[serde(rename = "toolCallId")]
        tool_call_id: String,
        /// 工具名。
        #[serde(rename = "toolName")]
        tool_name: String,
        /// 内容块。
        content: Vec<ContentBlock>,
        /// 是否为错误结果。
        #[serde(rename = "isError", default)]
        is_error: bool,
        /// 工具分派时刻（epoch 毫秒），与结果时间配对算工具耗时；旧日志没有该字段。
        #[serde(rename = "callTime", default, skip_serializing_if = "Option::is_none")]
        call_time: Option<u64>,
    },
}

/// 一步的时间事实，折叠方式与 dsh `session-stats` 的 `sessionStats` 投影一致：
/// `llmMs` 取 `completed - start`，`ttftMs` 取 `firstToken - start`，
/// `decodeMs` 取 `completed - firstToken`（只在有首 token 与用量的步上累计）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepTiming {
    /// 发起请求时刻（epoch 毫秒）。
    pub start: u64,
    /// 消息组装完成时刻（epoch 毫秒）。
    pub completed: u64,
    /// 首个非空增量到达时刻；整步没有输出时为 None。
    pub first_token: Option<u64>,
}

/// 内容块。类型名与 Pi 一致：`text`、`thinking`、`toolCall`。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ContentBlock {
    /// 纯文本。
    Text {
        /// 文本内容。
        text: String,
    },
    /// 推理内容。仅存档，是否回放由请求构造决定。
    Thinking {
        /// 推理文本。
        thinking: String,
    },
    /// 工具调用。
    ToolCall {
        /// 调用 ID。
        id: String,
        /// 工具名。
        name: String,
        /// 已解析的参数。
        arguments: Value,
    },
}

/// 用量。字段名与 Pi 一致，便于直接对比账本。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Usage {
    /// 未命中缓存的输入 token。
    pub input: u64,
    /// 输出 token。
    pub output: u64,
    /// 命中缓存的输入 token。
    #[serde(rename = "cacheRead", default)]
    pub cache_read: u64,
    /// 写入缓存的 token。
    #[serde(rename = "cacheWrite", default)]
    pub cache_write: u64,
}

/// 追加式会话日志。
#[derive(Clone)]
pub struct SessionLog {
    path: PathBuf,
}

impl SessionLog {
    /// 在指定目录创建新会话日志，返回日志对象与会话头事件。
    pub fn create(directory: &Path, spec: &NewSession) -> Result<(Self, SessionEntry), String> {
        std::fs::create_dir_all(directory).map_err(|error| format!("创建目录失败：{error}"))?;
        let timestamp = now_millis();
        let id = next_id(directory, &timestamp);
        let path = directory.join(format!("{id}.jsonl"));
        let header = SessionEntry::Session {
            id,
            version: 1,
            timestamp: timestamp.clone(),
            cwd: spec.cwd.clone(),
            workspace: spec.workspace.clone(),
            provider: spec.provider.clone(),
            model: spec.model.clone(),
            reasoning_effort: spec.reasoning_effort.clone(),
            parent_session: None,
        };
        let log = Self { path };
        log.append(&header)?;
        Ok((log, header))
    }

    /// 打开已存在的日志用于继续追加。
    pub fn open(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
        }
    }

    /// 追加一条事件。每次追加立即落盘，保证崩溃后只可能丢最后一条。
    pub fn append(&self, entry: &SessionEntry) -> Result<(), String> {
        let line = serde_json::to_string(entry).map_err(|error| format!("序列化失败：{error}"))?;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|error| format!("打开日志失败：{error}"))?;
        writeln!(file, "{line}").map_err(|error| format!("写入日志失败：{error}"))
    }

    /// 日志路径。
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 读取已有日志。坏行跳过，不中断。
    pub fn read(path: &Path) -> Result<Vec<SessionEntry>, String> {
        let text =
            std::fs::read_to_string(path).map_err(|error| format!("读取日志失败：{error}"))?;
        let mut entries = Vec::new();
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            if let Ok(entry) = serde_json::from_str::<SessionEntry>(line) {
                entries.push(entry);
            }
        }
        Ok(entries)
    }
}

/// 当前时间，epoch 毫秒字符串。
pub fn now_millis() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis().to_string())
        .unwrap_or_else(|_| "0".to_string())
}

/// 生成 `oh-<毫秒>-<4 hex>` 形式的会话 id，同毫秒撞名时递推。
fn next_id(directory: &Path, timestamp: &str) -> String {
    for attempt in 0..0x10000u32 {
        let id = format!("oh-{timestamp}-{:04x}", suffix(timestamp, attempt));
        if !directory.join(format!("{id}.jsonl")).exists() {
            return id;
        }
    }
    format!("oh-{timestamp}-{:08x}", suffix(timestamp, 0xffff))
}

/// 取一个进程间足够分散的 16 位后缀。
fn suffix(timestamp: &str, attempt: u32) -> u16 {
    use std::collections::hash_map::RandomState;
    use std::hash::BuildHasher;
    use std::hash::Hasher;

    let mut hasher = RandomState::new().build_hasher();
    hasher.write(timestamp.as_bytes());
    hasher.write_u32(attempt);
    (hasher.finish() & 0xffff) as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 测试用会话头字段。
    fn spec() -> NewSession {
        NewSession {
            cwd: "/tmp/project".to_string(),
            workspace: "1a2b3c4d".to_string(),
            provider: "deepseek".to_string(),
            model: "deepseek-flash".to_string(),
            reasoning_effort: "low".to_string(),
        }
    }

    /// 事件序列化必须带 type 标签，消息必须带 role 标签。
    #[test]
    fn serialization_uses_tags() {
        let entry = SessionEntry::Message {
            timestamp: "1".to_string(),
            message: Message::User {
                content: vec![ContentBlock::Text {
                    text: "你好".to_string(),
                }],
            },
        };
        let value = serde_json::to_value(&entry).expect("序列化");
        assert_eq!(value["type"], json!("message"));
        assert_eq!(value["message"]["role"], json!("user"));
        assert_eq!(value["message"]["content"][0]["type"], json!("text"));
    }

    /// 工具调用块必须命名为 toolCall。
    #[test]
    fn tool_call_block_is_camel_case() {
        let block = ContentBlock::ToolCall {
            id: "call_1".to_string(),
            name: "bash".to_string(),
            arguments: json!({"command":"ls"}),
        };
        let value = serde_json::to_value(&block).expect("序列化");
        assert_eq!(value["type"], json!("toolCall"));
    }

    /// 追加后重新读取，内容与顺序必须保持。
    #[test]
    fn append_and_read_round_trip() {
        let directory = std::env::temp_dir().join("oharness-test-log");
        let _ = std::fs::remove_dir_all(&directory);
        let (log, header) = SessionLog::create(&directory, &spec()).expect("创建日志");
        log.append(&SessionEntry::Message {
            timestamp: now_millis(),
            message: Message::User {
                content: vec![ContentBlock::Text {
                    text: "第一条".to_string(),
                }],
            },
        })
        .expect("追加");
        let entries = SessionLog::read(log.path()).expect("读取");
        assert_eq!(entries.len(), 2);
        assert!(matches!(entries[0], SessionEntry::Session { .. }));
        assert!(matches!(header, SessionEntry::Session { .. }));
    }
}
