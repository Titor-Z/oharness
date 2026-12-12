//! 从 pi 的 `~/.pi/agent/models.json` 导入供应商与模型定义。
//!
//! 字段同名同义，直接映射；pi 里我们不支持的项（`cost`、`oauth`、扩展兼容开关）
//! 忽略。`cost` 不进配置，改为按计价表补充 `pricingModel`，匹配不到的进入未定价清单。

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::Path;
use std::path::PathBuf;

use serde::Deserialize;

use crate::config::Config;
use crate::model::Api;
use crate::model::Compat;
use crate::model::Effort;
use crate::model::InputModality;
use crate::model::ModelPatch;

/// 把 pi 的 `thinkingLevelMap` 换成我们的档位声明。
///
/// 规则：映射里有字符串的档保留（字符串即 wire）；映射为 `null` 的档丢弃（不支持）；
/// `off` 归一为 `none`，`minimal` 归一为 `low`；没有映射时按「支持推理就给全档」处理，
/// 否则只给 `none`。
fn pi_levels(
    map: Option<&BTreeMap<String, Option<String>>>,
    reasoning: Option<bool>,
) -> Option<Vec<Effort>> {
    let Some(map) = map else {
        return match reasoning.unwrap_or(false) {
            true => Some(
                ["none", "low", "medium", "high"]
                    .iter()
                    .map(|level| Effort::level(level))
                    .collect(),
            ),
            false => None,
        };
    };
    let mut levels: Vec<Effort> = Vec::new();
    for (level, wire) in map {
        let normalized = match level.as_str() {
            "off" => "none",
            "minimal" => "low",
            other => other,
        };
        if wr_is_absent(wire) {
            continue;
        }
        if !crate::model::is_effort_level(normalized) {
            continue;
        }
        let effort = match wire {
            Some(value) => Effort {
                level: normalized.to_string(),
                wire: Some(value.clone()),
            },
            None => Effort::level(normalized),
        };
        // 归一后可能撞档（minimal 与 low 同时存在）：先到者为准。
        if levels.iter().all(|item| item.level != effort.level) {
            levels.push(effort);
        }
    }
    levels.sort_by_key(|item| {
        crate::model::EFFORTS
            .iter()
            .position(|level| *level == item.level)
            .unwrap_or(usize::MAX)
    });
    (!levels.is_empty()).then_some(levels)
}

/// `null` 表示该档不支持，需要丢弃。
fn wr_is_absent(wire: &Option<String>) -> bool {
    matches!(wire, None)
}

/// pi 没给默认档：优先 `low`，否则第一个非 `none` 档。
fn pi_default_level(map: Option<&BTreeMap<String, Option<String>>>) -> Option<String> {
    let map = map?;
    if map.contains_key("low") {
        return Some("low".to_string());
    }
    map.keys()
        .find(|level| level.as_str() != "off")
        .map(|level| match level.as_str() {
            "off" => "none".to_string(),
            "minimal" => "low".to_string(),
            other => other.to_string(),
        })
}
use crate::model::ProviderPatch;
use crate::model::ThinkingFormat;

/// 导入结果。
#[derive(Debug, Default, Clone)]
pub struct Report {
    /// 导入的供应商 id。
    pub providers: Vec<String>,
    /// 导入的模型总数。
    pub models: usize,
    /// 计价表里找不到的模型，格式为 `provider/model`。
    pub unpriced: Vec<String>,
}

/// pi 配置文件里的顶层结构。
#[derive(Debug, Deserialize)]
struct PiFile {
    /// 供应商表。
    #[serde(default)]
    providers: BTreeMap<String, PiProvider>,
}

/// pi 的供应商定义。
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PiProvider {
    /// 显示名。
    name: Option<String>,
    /// 接口基地址。
    base_url: Option<String>,
    /// 协议形态。
    api: Option<String>,
    /// 凭证。
    api_key: Option<String>,
    /// 额外请求头。
    headers: Option<BTreeMap<String, String>>,
    /// 兼容开关。
    compat: Option<PiCompat>,
    /// 模型列表。
    #[serde(default)]
    models: Vec<PiModel>,
}

/// pi 的模型定义。仅取本仓库支持的字段。
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PiModel {
    /// 模型 ID。
    id: String,
    /// 显示名。
    name: Option<String>,
    /// 单模型协议。
    api: Option<String>,
    /// 单模型地址。
    base_url: Option<String>,
    /// 是否支持思考。
    reasoning: Option<bool>,
    /// pi 的思考档位映射：键是档位，值是 API 取值或 `null`（该档不支持）。
    thinking_level_map: Option<BTreeMap<String, Option<String>>>,
    /// 输入模态。
    input: Option<Vec<String>>,
    /// 上下文窗口。
    context_window: Option<u64>,
    /// 输出上限。
    max_tokens: Option<u64>,
    /// 兼容开关。
    compat: Option<PiCompat>,
}

/// pi 的兼容开关。比本仓库多，按字段挑。
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PiCompat {
    /// 输出上限字段名。
    max_tokens_field: Option<String>,
    /// 思考参数形状。
    thinking_format: Option<String>,
    /// 是否发送 `store`。
    supports_store: Option<bool>,
    /// 是否允许 `developer` 角色。
    supports_developer_role: Option<bool>,
    /// 是否发送 `reasoning_effort`。
    supports_reasoning_effort: Option<bool>,
    /// 是否回放 `reasoning_content`。
    requires_reasoning_content_on_assistant_messages: Option<bool>,
    /// 是否带 `strict`。
    supports_strict_mode: Option<bool>,
}

impl PiCompat {
    /// 转成本仓库的兼容开关；不认识的项丢弃。
    fn to_compat(&self) -> Compat {
        Compat {
            max_tokens_field: self.max_tokens_field.clone(),
            thinking_format: self
                .thinking_format
                .as_deref()
                .and_then(parse_thinking_format),
            supports_store: self.supports_store,
            supports_developer_role: self.supports_developer_role,
            supports_reasoning_effort: self.supports_reasoning_effort,
            requires_reasoning_content_on_assistant_messages: self
                .requires_reasoning_content_on_assistant_messages,
            supports_strict_mode: self.supports_strict_mode,
        }
    }
}

/// 解析思考参数形状；未知值返回 `None`，由默认值兜底。
fn parse_thinking_format(value: &str) -> Option<ThinkingFormat> {
    match value {
        "none" => Some(ThinkingFormat::None),
        "deepseek" => Some(ThinkingFormat::Deepseek),
        "ant-ling" => Some(ThinkingFormat::AntLing),
        "zai" => Some(ThinkingFormat::Zai),
        "openai" => Some(ThinkingFormat::OpenAi),
        _ => None,
    }
}

/// 解析协议形态；未知值返回 `None`，继承供应商。
fn parse_api(value: &str) -> Option<Api> {
    match value {
        "openai-completions" => Some(Api::OpenAiCompletions),
        "anthropic-messages" => Some(Api::AnthropicMessages),
        _ => None,
    }
}

/// 解析输入模态，未知项忽略。
fn parse_input(values: &[String]) -> Vec<InputModality> {
    let modalities: Vec<InputModality> = values
        .iter()
        .filter_map(|value| match value.as_str() {
            "text" => Some(InputModality::Text),
            "image" => Some(InputModality::Image),
            _ => None,
        })
        .collect();
    match modalities.is_empty() {
        true => vec![InputModality::Text],
        false => modalities,
    }
}

/// pi 配置默认路径。
pub fn pi_models_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join(".pi").join("agent").join("models.json")
}

/// 导入 pi 配置到 `config`，并按计价表补 `pricingModel`。
pub fn import_from(
    pi_path: &Path,
    pricing_path: &Path,
    config: &mut Config,
) -> Result<Report, String> {
    let text = std::fs::read_to_string(pi_path)
        .map_err(|error| format!("读取 pi 配置失败（{}）：{error}", pi_path.display()))?;
    let file: PiFile = serde_json::from_str(&text)
        .map_err(|error| format!("pi 配置解析失败（{}）：{error}", pi_path.display()))?;

    let priced = read_priced_models(pricing_path)?;
    let mut report = Report::default();

    for (id, provider) in file.providers {
        let mut models = Vec::new();
        for model in &provider.models {
            let key = (id.clone(), model.id.clone());
            let pricing_model = match priced.contains(&key) {
                true => Some(model.id.clone()),
                false => {
                    report.unpriced.push(format!("{}/{}", id, model.id));
                    None
                }
            };
            let patch = ModelPatch {
                id: Some(model.id.clone()),
                name: model.name.clone(),
                api: model.api.as_deref().and_then(parse_api),
                base_url: model.base_url.clone(),
                reasoning: model.reasoning,
                levels: pi_levels(model.thinking_level_map.as_ref(), model.reasoning),
                default_level: pi_default_level(model.thinking_level_map.as_ref()),
                input: model.input.as_deref().map(parse_input),
                context_window: model.context_window,
                max_tokens: model.max_tokens,
                compat: model.compat.as_ref().map(PiCompat::to_compat),
                pricing_model,
                ..ModelPatch::default()
            };
            models.push(patch);
            report.models += 1;
        }

        let patch = ProviderPatch {
            name: provider.name,
            base_url: provider.base_url,
            api: provider.api.as_deref().and_then(parse_api),
            api_key: provider.api_key,
            headers: provider.headers,
            compat: provider.compat.as_ref().map(PiCompat::to_compat),
            models: Some(models),
            ..ProviderPatch::default()
        };
        let patch = fill_from_catalog(&id, patch);
        report.providers.push(id.clone());
        config.providers.insert(id, patch);
    }

    Ok(report)
}

/// 用内置目录补全 pi 配置里省略的供应商字段（pi 依赖它自己的内置目录）。
fn fill_from_catalog(id: &str, mut patch: ProviderPatch) -> ProviderPatch {
    let Some(builtin) = crate::catalog::builtin()
        .into_iter()
        .find(|provider| provider.id == id)
    else {
        return patch;
    };
    if patch.base_url.is_none() {
        patch.base_url = Some(builtin.base_url);
    }
    if patch.api.is_none() {
        patch.api = Some(builtin.api);
    }
    if patch.name.is_none() {
        patch.name = Some(builtin.name);
    }
    patch
}

/// 读取计价表里已定价的 `(provider, model)` 集合。
fn read_priced_models(path: &Path) -> Result<BTreeSet<(String, String)>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(error) => return Err(format!("读取计价表失败（{}）：{error}", path.display())),
    };

    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| format!("计价表解析失败（{}）：{error}", path.display()))?;
    let entries = value.get("models").and_then(|models| models.as_array());

    let mut priced = BTreeSet::new();
    for entry in entries.into_iter().flatten() {
        let provider = entry.get("provider").and_then(|item| item.as_str());
        let model = entry.get("model").and_then(|item| item.as_str());
        if let (Some(provider), Some(model)) = (provider, model) {
            priced.insert((provider.to_string(), model.to_string()));
        }
    }
    Ok(priced)
}

#[cfg(test)]
mod tests {
    use super::import_from;

    #[test]
    fn import_maps_provider_and_models() {
        let directory =
            std::env::temp_dir().join(format!("oharness-import-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("临时目录应可创建");
        let pi_path = directory.join("models.json");
        let pricing_path = directory.join("pricing.json");

        std::fs::write(
            &pi_path,
            r#"{
            "providers": {
                "zcode": {
                    "baseUrl": "http://127.0.0.1:8787",
                    "api": "anthropic-messages",
                    "apiKey": "zcode",
                    "models": [
                        {
                            "id": "GLM-5.3",
                            "name": "GLM-5.3",
                            "reasoning": true,
                            "contextWindow": 1000000,
                            "maxTokens": 128000,
                            "compat": { "thinkingFormat": "zai", "unknownFlag": true }
                        }
                    ]
                }
            }
        }"#,
        )
        .expect("写 pi 配置应成功");
        std::fs::write(
            &pricing_path,
            r#"{"models":[{"provider":"zcode","model":"GLM-5.3"}]}"#,
        )
        .expect("写计价表应成功");

        let mut config = crate::config::Config::default();
        let report = import_from(&pi_path, &pricing_path, &mut config).expect("导入应成功");

        assert_eq!(report.providers, ["zcode"]);
        assert_eq!(report.models, 1);
        assert!(report.unpriced.is_empty());

        let provider = config.providers.get("zcode").expect("供应商应写入");
        assert_eq!(provider.api, Some(super::Api::AnthropicMessages));
        let model = provider
            .models
            .as_ref()
            .expect("模型应写入")
            .first()
            .expect("模型应存在");
        assert_eq!(model.id.as_deref(), Some("GLM-5.3"));
        assert_eq!(model.pricing_model.as_deref(), Some("GLM-5.3"));
    }

    #[test]
    fn unpriced_model_is_reported() {
        let directory =
            std::env::temp_dir().join(format!("oharness-import2-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("临时目录应可创建");
        let pi_path = directory.join("models.json");
        std::fs::write(
            &pi_path,
            r#"{"providers":{"demo":{"models":[{"id":"m1"}]}}}"#,
        )
        .expect("写 pi 配置应成功");

        let mut config = crate::config::Config::default();
        let report = import_from(&pi_path, &directory.join("missing.json"), &mut config)
            .expect("导入应成功");
        assert_eq!(report.unpriced, ["demo/m1"]);
    }

    #[test]
    fn missing_provider_fields_are_filled_from_catalog() {
        let directory =
            std::env::temp_dir().join(format!("oharness-import3-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("临时目录应可创建");
        let pi_path = directory.join("models.json");
        std::fs::write(
            &pi_path,
            r#"{"providers":{"ant-ling":{"models":[{"id":"Ling-3.2-flash"}]}}}"#,
        )
        .expect("写 pi 配置应成功");

        let mut config = crate::config::Config::default();
        import_from(&pi_path, &directory.join("missing.json"), &mut config).expect("导入应成功");
        let provider = config.providers.get("ant-ling").expect("供应商应写入");
        assert_eq!(
            provider.base_url.as_deref(),
            Some("https://api.ant-ling.com/v1")
        );
        assert_eq!(provider.api, Some(super::Api::OpenAiCompletions));
    }
}
