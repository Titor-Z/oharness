//! JSON 规范化与结构化差异比较。
//!
//! 用于请求体对齐：两侧 JSON 在键顺序、空白上的差异不应算作差异，
//! 而数组顺序、字段取值、字段存在性必须严格比较。

use serde_json::{Map, Value};

/// 单条差异：路径 + 两侧的紧凑文本。
#[derive(Debug, PartialEq, Eq)]
pub struct Difference {
    /// 差异位置，点号分隔，数组下标直接作为一段，例如 `messages.3.content.0.text`。
    pub path: String,
    /// 左侧取值。字段缺失时为 `<缺失>`。
    pub left: String,
    /// 右侧取值。字段缺失时为 `<缺失>`。
    pub right: String,
}

/// 递归排序对象键，得到可稳定比较的规范形式。数组顺序保持不变。
pub fn normalize(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let sorted: Map<String, Value> = keys
                .into_iter()
                .map(|key| (key.clone(), normalize(&map[key])))
                .collect();
            Value::Object(sorted)
        }
        Value::Array(items) => Value::Array(items.iter().map(normalize).collect()),
        other => other.clone(),
    }
}

/// 比较两个 JSON 值，返回全部差异。空结果表示结构等价。
pub fn compare(left: &Value, right: &Value) -> Vec<Difference> {
    let mut found = Vec::new();
    walk("", left, right, &mut found);
    found
}

/// 递归遍历。对象按键并集比较，数组按下标比较，其余按取值比较。
fn walk(path: &str, left: &Value, right: &Value, found: &mut Vec<Difference>) {
    match (left, right) {
        (Value::Object(left_map), Value::Object(right_map)) => {
            let mut keys: Vec<&String> = left_map.keys().chain(right_map.keys()).collect();
            keys.sort();
            keys.dedup();
            for key in keys {
                let child = join_path(path, key);
                match (left_map.get(key), right_map.get(key)) {
                    (Some(left_value), Some(right_value)) => {
                        walk(&child, left_value, right_value, found)
                    }
                    (left_value, right_value) => found.push(Difference {
                        path: child,
                        left: render_option(left_value),
                        right: render_option(right_value),
                    }),
                }
            }
        }
        (Value::Array(left_items), Value::Array(right_items)) => {
            if left_items.len() != right_items.len() {
                found.push(Difference {
                    path: join_path(path, "length"),
                    left: left_items.len().to_string(),
                    right: right_items.len().to_string(),
                });
            }
            let shared = left_items.len().min(right_items.len());
            for index in 0..shared {
                let child = join_path(path, &index.to_string());
                walk(&child, &left_items[index], &right_items[index], found);
            }
        }
        (left_value, right_value) if left_value == right_value => {}
        (left_value, right_value) => found.push(Difference {
            path: path.to_string(),
            left: render_value(left_value),
            right: render_value(right_value),
        }),
    }
}

/// 拼接差异路径。空父路径不产生前导点号。
fn join_path(path: &str, segment: &str) -> String {
    match path.is_empty() {
        true => segment.to_string(),
        false => format!("{path}.{segment}"),
    }
}

/// 渲染可能缺失的一侧。
fn render_option(value: Option<&Value>) -> String {
    match value {
        Some(inner) => render_value(inner),
        None => "<缺失>".to_string(),
    }
}

/// 渲染紧凑文本，超长截断，避免终端输出被大字段淹没。
fn render_value(value: &Value) -> String {
    let text = serde_json::to_string(value).unwrap_or_else(|_| "<不可序列化>".to_string());
    match text.chars().count() > 120 {
        true => {
            let head: String = text.chars().take(120).collect();
            format!("{head}…")
        }
        false => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 键顺序不同不应算作差异。
    #[test]
    fn key_order_is_ignored() {
        let left = json!({ "b": 1, "a": 2 });
        let right = json!({ "a": 2, "b": 1 });
        assert!(compare(&left, &right).is_empty());
    }

    /// 数组顺序不同必须算作差异。
    #[test]
    fn array_order_matters() {
        let left = json!([1, 2]);
        let right = json!([2, 1]);
        assert!(!compare(&left, &right).is_empty());
    }

    /// 字段缺失与字段为 null 必须区分。
    #[test]
    fn missing_field_is_reported() {
        let left = json!({ "a": null });
        let right = json!({});
        let found = compare(&left, &right);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, "a");
        assert_eq!(found[0].right, "<缺失>");
    }

    /// 嵌套路径必须完整。
    #[test]
    fn nested_path_is_precise() {
        let left = json!({ "messages": [{ "content": "x" }] });
        let right = json!({ "messages": [{ "content": "y" }] });
        let found = compare(&left, &right);
        assert_eq!(found[0].path, "messages.0.content");
    }

    /// 数组长度差异单独报告。
    #[test]
    fn array_length_is_reported() {
        let found = compare(&json!([1]), &json!([1, 2]));
        assert_eq!(found[0].path, "length");
    }
}
