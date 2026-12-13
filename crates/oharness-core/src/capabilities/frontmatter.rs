//! Markdown frontmatter 读取（技能与智能体共用）。
//!
//! 格式与 opencode / Agent Skills 一致：文件以 `---` 开头，紧跟一段 YAML，再以 `---` 收尾，
//! 其余为正文。字段取值一律先用 `serde_norway` 解析成 `Value`，再由调用方按需读取，
//! 因此既支持标量，也支持列表与对象数组。

use std::collections::BTreeMap;

use serde_norway::Value;

/// 一份拆好的文档。
pub struct Document {
    /// frontmatter 字段。
    pub fields: BTreeMap<String, Value>,
    /// 正文（已去掉 frontmatter）。
    pub body: String,
}

/// 拆分 frontmatter 与正文；没有 frontmatter 时返回空字段与原文。
/// @param text 文件全文。
pub fn split(text: &str) -> Result<Document, String> {
    let trimmed = text.strip_prefix('\u{feff}').unwrap_or(text);
    if !trimmed.starts_with("---") {
        return Ok(Document {
            fields: BTreeMap::new(),
            body: trimmed.to_string(),
        });
    }
    let rest = &trimmed[3..];
    let rest = rest.strip_prefix('\r').unwrap_or(rest);
    let rest = rest.strip_prefix('\n').unwrap_or(rest);
    let end = match rest.find("\n---") {
        Some(value) => value,
        None => return Err("frontmatter 没有收尾的 ---".to_string()),
    };
    let head = &rest[..end];
    let body = rest[end + 4..].trim_start_matches(['\r', '\n']).to_string();
    let fields: BTreeMap<String, Value> = match head.trim().is_empty() {
        true => BTreeMap::new(),
        false => serde_norway::from_str(head).map_err(|error| format!("YAML 解析失败：{error}"))?,
    };
    Ok(Document { fields, body })
}

/// 取标量文本；非标量返回 None。
/// @param value 字段值。
pub fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

/// 取字符串列表：既接受逗号分隔的标量，也接受 YAML 列表。
/// @param value 字段值。
pub fn list(value: &Value) -> Vec<String> {
    match value {
        Value::Sequence(items) => items.iter().filter_map(text).collect(),
        Value::String(_) => text(value)
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}
