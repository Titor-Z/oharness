//! 向模型厂商索取可用模型列表（OpenAI 兼容的 `GET {baseUrl}/models`）。
//!
//! 地址是用户填进模型页的基址（到 `/v1` 为止）；这里只把它拼成 `/models`，
//! 不猜 `/chat/completions`。响应按 OpenAI 的形状读 `data[].id`，顺带取厂商
//! 自愿给的名字与容量，缺了就不填。

use std::time::Duration;

use serde_json::Value;

/// 请求超时：模型列表很轻，十秒足够，等太久只是让人干等。
const TIMEOUT: Duration = Duration::from_secs(10);

/// 一个候选模型。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredModel {
    /// 模型 ID。
    pub id: String,
    /// 显示名；厂商未给时不填。
    pub name: Option<String>,
    /// 上下文窗口；厂商未给时不填。
    pub context_window: Option<u64>,
    /// 输出上限；厂商未给时不填。
    pub max_tokens: Option<u64>,
}

/// 拉取模型列表。
/// @param base_url `http(s)://host[/path]` 形式的基地址。
/// @param api_key 可选密钥；给了就以 `Authorization: Bearer` 发出。
pub fn models(base_url: &str, api_key: Option<&str>) -> Result<Vec<DiscoveredModel>, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(TIMEOUT)
        .build()
        .map_err(|error| format!("HTTP 客户端创建失败：{error}"))?;
    let url = format!("{}/models", base_url.trim_end_matches('/'));
    let mut request = client.get(&url).header("accept", "application/json");
    if let Some(key) = api_key.filter(|key| !key.trim().is_empty()) {
        request = request.header("authorization", format!("Bearer {key}"));
    }
    let response = request
        .send()
        .map_err(|error| format!("请求 {url} 失败：{error}"))?;
    let status = response.status();
    let text = response
        .text()
        .map_err(|error| format!("读取 {url} 的响应失败：{error}"))?;
    if !status.is_success() {
        return Err(format!("HTTP {}：{}", status.as_u16(), snippet(&text)));
    }
    parse(&text)
}

/// 解析 OpenAI 形状的模型列表体。
fn parse(text: &str) -> Result<Vec<DiscoveredModel>, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|error| format!("响应不是 JSON：{error}"))?;
    let entries = value
        .get("data")
        .or_else(|| value.get("models"))
        .and_then(Value::as_array)
        .ok_or_else(|| "响应里没有 data 数组".to_string())?;
    let mut models: Vec<DiscoveredModel> = Vec::new();
    for entry in entries {
        let id = match entry.get("id").and_then(Value::as_str) {
            Some(id) if !id.trim().is_empty() => id.trim().to_string(),
            _ => match entry.get("name").and_then(Value::as_str) {
                Some(name) if !name.trim().is_empty() => name.trim().to_string(),
                _ => continue,
            },
        };
        if models.iter().any(|item| item.id == id) {
            continue;
        }
        models.push(DiscoveredModel {
            name: entry
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_string)
                .filter(|name| !name.trim().is_empty() && name != &id),
            context_window: capacity(
                entry,
                &["context_length", "context_window", "max_context_length"],
            ),
            max_tokens: capacity(
                entry,
                &["max_output_tokens", "max_completion_tokens", "max_tokens"],
            ),
            id,
        });
    }
    Ok(models)
}

/// 从若干候选键里取第一个正整数。
fn capacity(entry: &Value, keys: &[&str]) -> Option<u64> {
    keys.iter().find_map(|key| {
        entry
            .get(*key)
            .and_then(Value::as_u64)
            .filter(|value| *value > 0)
    })
}

/// 响应体前 200 字，用于错误文案。
fn snippet(text: &str) -> String {
    let trimmed = text.trim();
    match trimmed.chars().count() > 200 {
        true => format!("{}…", trimmed.chars().take(200).collect::<String>()),
        false => trimmed.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn reads_openai_model_list() {
        let models = parse(
            r#"{"object":"list","data":[
                {"id":"Qwen/Qwen3-8B","context_length":32768},
                {"id":"deepseek-ai/DeepSeek-V3","name":"DeepSeek V3","max_output_tokens":8192},
                {"id":"Qwen/Qwen3-8B"},
                {"name":"no-id"}
            ]}"#,
        )
        .expect("应可解析");
        let ids: Vec<&str> = models.iter().map(|model| model.id.as_str()).collect();
        assert_eq!(
            ids,
            ["Qwen/Qwen3-8B", "deepseek-ai/DeepSeek-V3", "no-id"],
            "重复 id 只留一条"
        );
        assert_eq!(models[0].context_window, Some(32_768));
        assert_eq!(models[1].name.as_deref(), Some("DeepSeek V3"));
        assert_eq!(models[1].max_tokens, Some(8_192));
    }

    #[test]
    fn rejects_body_without_data() {
        let error = parse(r#"{"error":"bad key"}"#).expect_err("没有 data 应报错");
        assert!(error.contains("data"));
    }
}
