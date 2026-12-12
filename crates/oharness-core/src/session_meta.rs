//! 会话摘要：从 JSONL 事件日志派生索引需要的字段。
//!
//! 摘要一律由日志算出，索引只是缓存；索引被删掉也能重算。

use std::collections::BTreeMap;
use std::path::Path;
use std::path::PathBuf;

use serde::Deserialize;
use serde::Serialize;

use crate::agent::binding_from;
use crate::event::Message;
use crate::event::SessionEntry;
use crate::event::SessionLog;
use crate::event::Usage;

/// 当前索引文档版本。
pub const SCHEMA_VERSION: u32 = 1;

/// 单个模型在会话里的累计用量。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelUsage {
    /// 供应商 id。
    pub provider: String,
    /// 模型 id。
    pub model: String,
    /// 步数（assistant 消息条数）。
    pub steps: usize,
    /// 该模型的累计用量。
    pub usage: Usage,
}

/// 会话摘要，也是索引集合 `sessions` 的文档形状。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionMeta {
    /// 会话 id。
    pub id: String,
    /// 工作区键。
    pub workspace_key: String,
    /// 工作区绝对路径。
    pub workspace_path: String,
    /// 显示标题。
    pub title: String,
    /// 标题来源：`derived`（首条用户消息）或 `user`（手工改名）。
    pub title_source: String,
    /// 创建时间，epoch 毫秒。
    pub created_at: u64,
    /// 最后活动时间，epoch 毫秒。
    pub updated_at: u64,
    /// 消息条数。
    pub message_count: usize,
    /// 轮数（用户输入次数）。
    pub turns: usize,
    /// 当前供应商。
    pub provider: String,
    /// 当前模型。
    pub model: String,
    /// 当前思考档。
    pub thinking_level: String,
    /// 当前审批策略；空串表示沿用配置默认。
    #[serde(default)]
    pub policy: String,
    /// 预设 id；空表示沿用配置默认。老索引文档没有这个字段，按空串读。
    #[serde(default)]
    pub preset: String,
    /// 会话累计用量。
    pub usage: Usage,
    /// 按模型分组的累计用量。
    pub models: Vec<ModelUsage>,
    /// 是否已归档（隐藏）。
    pub archived: bool,
    /// 是否置顶；置顶会话在列表里排在本组最前。
    #[serde(default)]
    pub pinned: bool,
    /// 手动排序序号，从 1 起；`0` 表示未排序（仍按最近更新排）。
    #[serde(default)]
    pub order: u64,
    /// 索引文档版本。
    pub schema_version: u32,
}

/// 扫描一份会话日志，得到摘要。
///
/// `workspace_key` 与 `workspace_path` 由调用方从目录与 `workspaces.json` 得到。
pub fn scan(path: &Path, workspace_key: &str, workspace_path: &str) -> Result<SessionMeta, String> {
    let entries = SessionLog::read(path)?;
    let id = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_string();
    let fallback_time = modified_millis(path);

    let mut meta = SessionMeta {
        id: id.clone(),
        workspace_key: workspace_key.to_string(),
        workspace_path: workspace_path.to_string(),
        title_source: "derived".to_string(),
        created_at: fallback_time,
        updated_at: fallback_time,
        provider: String::new(),
        model: String::new(),
        thinking_level: crate::model::default_thinking_level(),
        policy: String::new(),
        preset: String::new(),
        schema_version: SCHEMA_VERSION,
        archived: is_archived(path),
        pinned: is_pinned(path),
        order: read_order(path),
        ..SessionMeta::default()
    };

    let mut models: BTreeMap<(String, String), ModelUsage> = BTreeMap::new();
    for entry in &entries {
        match entry {
            SessionEntry::Session { timestamp, .. } => {
                meta.created_at = parse_millis(timestamp).unwrap_or(fallback_time);
            }
            SessionEntry::Message { timestamp, message } => {
                meta.updated_at = parse_millis(timestamp).unwrap_or(meta.updated_at);
                meta.message_count += 1;
                match message {
                    Message::User { content } => {
                        meta.turns += 1;
                        if meta.title.is_empty() {
                            meta.title = title_of(content);
                        }
                    }
                    Message::Assistant {
                        provider,
                        model,
                        usage,
                        ..
                    } => {
                        accumulate(&mut meta.usage, usage);
                        let slot = models
                            .entry((provider.clone(), model.clone()))
                            .or_insert_with(|| ModelUsage {
                                provider: provider.clone(),
                                model: model.clone(),
                                ..ModelUsage::default()
                            });
                        slot.steps += 1;
                        accumulate(&mut slot.usage, usage);
                    }
                    Message::ToolResult { .. } => {}
                }
            }
            SessionEntry::ModelChange { timestamp, .. }
            | SessionEntry::ThinkingLevelChange { timestamp, .. }
            | SessionEntry::PolicyChange { timestamp, .. }
            | SessionEntry::PresetChange { timestamp, .. }
            | SessionEntry::Command { timestamp, .. }
            | SessionEntry::Compaction { timestamp, .. } => {
                meta.updated_at = parse_millis(timestamp).unwrap_or(meta.updated_at);
            }
        }
    }

    if let Some(policy) = crate::agent::policy_from(&entries) {
        meta.policy = policy.name().to_string();
    }

    if let Some((preset, _, _, _)) = crate::agent::preset_from(&entries) {
        meta.preset = preset;
    }

    if let Some(binding) = binding_from(&entries) {
        meta.provider = binding.provider;
        meta.model = binding.model;
        meta.thinking_level = binding.thinking_level;
    } else if let Some(last) = models.keys().next_back() {
        meta.provider = last.0.clone();
        meta.model = last.1.clone();
    }

    meta.models = models.into_values().collect();
    if let Some(title) = read_user_title(path) {
        meta.title = title;
        meta.title_source = "user".to_string();
    } else if meta.title.is_empty() {
        meta.title = "新会话".to_string();
    }
    Ok(meta)
}

/// 用户改名标记文件路径。
pub fn title_marker(path: &Path) -> PathBuf {
    path.with_extension("title")
}

/// 读取用户改名字；无标记或标记为空时返回 `None`。
pub fn read_user_title(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(title_marker(path)).ok()?;
    let trimmed = text.trim();
    match trimmed.is_empty() {
        true => None,
        false => Some(trimmed.chars().take(60).collect()),
    }
}

/// 写入或清除用户改名字。
pub fn set_user_title(path: &Path, title: Option<&str>) -> Result<(), String> {
    let marker = title_marker(path);
    match title.map(str::trim) {
        Some(value) if !value.is_empty() => std::fs::write(&marker, value)
            .map_err(|error| format!("写入标题标记失败（{}）：{error}", marker.display())),
        _ => match std::fs::remove_file(&marker) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("删除标题标记失败（{}）：{error}", marker.display())),
        },
    }
}

/// 标题：首条用户文本，压空白后截 30 字。
fn title_of(content: &[crate::event::ContentBlock]) -> String {
    let text = content
        .iter()
        .filter_map(|block| match block {
            crate::event::ContentBlock::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<&str>>()
        .join(" ");
    let collapsed = text.split_whitespace().collect::<Vec<&str>>().join(" ");
    let mut title: String = collapsed.chars().take(30).collect();
    if collapsed.chars().count() > 30 {
        title.push('…');
    }
    title
}

/// 会话头里记录的工作目录；老文件或坏文件返回 `None`。
pub fn session_cwd(path: &Path) -> Option<String> {
    let entries = SessionLog::read(path).ok()?;
    entries.into_iter().find_map(|entry| match entry {
        SessionEntry::Session { cwd, .. } if !cwd.is_empty() => Some(cwd),
        _ => None,
    })
}

/// 置顶标记文件路径。
pub fn pin_marker(path: &Path) -> PathBuf {
    path.with_extension("pin")
}

/// 是否置顶。
pub fn is_pinned(path: &Path) -> bool {
    pin_marker(path).exists()
}

/// 写入或移除置顶标记。
pub fn set_pinned(path: &Path, pinned: bool) -> Result<(), String> {
    let marker = pin_marker(path);
    match pinned {
        true => std::fs::write(&marker, "")
            .map_err(|error| format!("写入置顶标记失败（{}）：{error}", marker.display())),
        false => match std::fs::remove_file(&marker) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("删除置顶标记失败（{}）：{error}", marker.display())),
        },
    }
}

/// 归档标记文件路径。
pub fn archive_marker(path: &Path) -> PathBuf {
    path.with_extension("archived")
}

/// 是否已归档。
pub fn is_archived(path: &Path) -> bool {
    archive_marker(path).exists()
}

/// 写入或移除归档标记。
pub fn set_archived(path: &Path, archived: bool) -> Result<(), String> {
    let marker = archive_marker(path);
    match archived {
        true => std::fs::write(&marker, "")
            .map_err(|error| format!("写入归档标记失败（{}）：{error}", marker.display())),
        false => match std::fs::remove_file(&marker) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("删除归档标记失败（{}）：{error}", marker.display())),
        },
    }
}

/// 手动排序标记文件路径。
pub fn order_marker(path: &Path) -> PathBuf {
    path.with_extension("order")
}

/// 手动排序序号；无标记或标记损坏时返回 0。
pub fn read_order(path: &Path) -> u64 {
    std::fs::read_to_string(order_marker(path))
        .ok()
        .and_then(|text| text.trim().parse().ok())
        .unwrap_or(0)
}

/// 写入手动排序序号；0 表示清除标记，回到未排序。
pub fn set_order(path: &Path, order: u64) -> Result<(), String> {
    let marker = order_marker(path);
    if order > 0 {
        return std::fs::write(&marker, order.to_string())
            .map_err(|error| format!("写入排序标记失败（{}）：{error}", marker.display()));
    }
    match std::fs::remove_file(&marker) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("删除排序标记失败（{}）：{error}", marker.display())),
    }
}

/// 累加用量。
fn accumulate(total: &mut Usage, usage: &Usage) {
    total.input += usage.input;
    total.output += usage.output;
    total.cache_read += usage.cache_read;
    total.cache_write += usage.cache_write;
}

/// 毫秒时间戳字符串转数字。
fn parse_millis(value: &str) -> Option<u64> {
    value.parse::<u64>().ok()
}

/// 文件最后修改时间（毫秒）；取不到时返回 0。
fn modified_millis(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// 写一份测试日志，返回路径。
    fn write_log(name: &str, lines: &[&str]) -> PathBuf {
        let directory = std::env::temp_dir().join(format!("oharness-meta-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("建目录");
        let path = directory.join(format!("{name}.jsonl"));
        std::fs::write(&path, lines.join("\n")).expect("写日志");
        path
    }

    #[test]
    fn derives_title_usage_and_models() {
        let path = write_log(
            "oh-1",
            &[
                r#"{"type":"session","id":"oh-1","timestamp":"1000","cwd":"/tmp/p","workspace":"w","provider":"deepseek","model":"deepseek-flash","reasoningEffort":"low"}"#,
                r#"{"type":"message","timestamp":"1100","message":{"role":"user","content":[{"type":"text","text":"把 numbers.txt 里的 1 改成 2"}]}}"#,
                r#"{"type":"message","timestamp":"1200","message":{"role":"assistant","provider":"deepseek","model":"deepseek-flash","usage":{"input":10,"output":5,"cacheRead":90,"cacheWrite":0},"content":[{"type":"text","text":"好"}]}}"#,
                r#"{"type":"thinking_level_change","timestamp":"1300","level":"high"}"#,
            ],
        );
        let meta = scan(&path, "w", "/tmp/p").expect("扫描");
        assert_eq!(meta.id, "oh-1");
        assert_eq!(meta.title, "把 numbers.txt 里的 1 改成 2");
        assert_eq!(meta.message_count, 2);
        assert_eq!(meta.turns, 1);
        assert_eq!(meta.usage.input, 10);
        assert_eq!(meta.usage.cache_read, 90);
        assert_eq!(meta.models.len(), 1);
        assert_eq!(meta.models[0].steps, 1);
        assert_eq!(meta.provider, "deepseek");
        assert_eq!(meta.thinking_level, "high");
        assert_eq!(meta.updated_at, 1300);
    }

    #[test]
    fn last_model_change_wins() {
        let path = write_log(
            "oh-2",
            &[
                r#"{"type":"session","id":"oh-2","timestamp":"1000","cwd":"/tmp/p","provider":"deepseek","model":"deepseek-flash","reasoningEffort":"low"}"#,
                r#"{"type":"model_change","timestamp":"1100","provider":"zcode","modelId":"GLM-5.3"}"#,
                r#"{"type":"message","timestamp":"1200","message":{"role":"assistant","provider":"zcode","model":"GLM-5.3","usage":{"input":1,"output":1},"content":[]}}"#,
            ],
        );
        let meta = scan(&path, "w", "/tmp/p").expect("扫描");
        assert_eq!(meta.provider, "zcode");
        assert_eq!(meta.model, "GLM-5.3");
        assert_eq!(meta.thinking_level, "low");
        assert_eq!(meta.title, "新会话");
    }

    #[test]
    fn old_header_without_model_falls_back_to_messages() {
        let path = write_log(
            "oh-3",
            &[
                r#"{"type":"session","id":"oh-3","timestamp":"1000","cwd":"/Users/x/.oharness/sessions/ab12"}"#,
                r#"{"type":"message","timestamp":"1100","message":{"role":"assistant","provider":"deepseek","model":"deepseek-v4-flash","usage":{"input":2,"output":3},"content":[]}}"#,
            ],
        );
        let meta = scan(&path, "w", "/tmp/p").expect("扫描");
        assert_eq!(meta.provider, "deepseek");
        assert_eq!(meta.model, "deepseek-v4-flash");
    }

    #[test]
    fn archive_marker_round_trip() {
        let path = write_log("oh-4", &[]);
        assert!(!is_archived(&path));
        set_archived(&path, true).expect("归档");
        assert!(is_archived(&path));
        let meta = scan(&path, "w", "/tmp/p").expect("扫描");
        assert!(meta.archived);
        assert!(!meta.pinned);
        set_archived(&path, false).expect("取消归档");
        assert!(!is_archived(&path));
    }
}
