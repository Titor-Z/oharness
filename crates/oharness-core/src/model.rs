//! 供应商与模型定义：内置目录、用户覆盖、合并与解析。
//!
//! 分三层：内置目录（`catalog.rs` 的编译期常量）→ 用户配置（`config.json`）→ 会话绑定。
//! 字段命名与 pi 的 `~/.pi/agent/models.json` 一致（camelCase）。

use std::collections::BTreeMap;

use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;

use crate::config::Config;

/// 未声明缓存时长时的默认值：5 分钟。
pub const DEFAULT_CACHE_TTL_SECONDS: u64 = 300;

/// 协议形态，决定请求体与流式解析器。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Api {
    /// OpenAI 兼容的 chat completions。
    #[serde(rename = "openai-completions")]
    OpenAiCompletions,
    /// Anthropic Messages。
    #[serde(rename = "anthropic-messages")]
    AnthropicMessages,
}

/// 思考参数的形状。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThinkingFormat {
    /// 不发送思考参数。
    #[serde(rename = "none")]
    None,
    /// `thinking.type` + 可选的 `reasoning_effort`。
    #[serde(rename = "deepseek")]
    Deepseek,
    /// pi 里 `ant-ling` 是 `deepseek` 的旧别名，解析时归一。
    #[serde(rename = "ant-ling")]
    AntLing,
    /// `thinking.type` 且支持 `clear_thinking` 语义。
    #[serde(rename = "zai")]
    Zai,
    /// 只发 `reasoning_effort`。
    #[serde(rename = "openai")]
    OpenAi,
}

impl ThinkingFormat {
    /// 归一旧别名。
    pub fn normalized(self) -> ThinkingFormat {
        match self {
            ThinkingFormat::AntLing => ThinkingFormat::Deepseek,
            other => other,
        }
    }
}

/// 输入模态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputModality {
    /// 文本。
    #[serde(rename = "text")]
    Text,
    /// 图片。
    #[serde(rename = "image")]
    Image,
}

/// 供应商/模型级兼容开关。全部为 `Option`，未写即「未指定」，由合并决定最终值。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Compat {
    /// 输出上限的字段名。
    pub max_tokens_field: Option<String>,
    /// 思考参数形状。
    pub thinking_format: Option<ThinkingFormat>,
    /// 是否发送 `store`。
    pub supports_store: Option<bool>,
    /// 是否允许 `developer` 角色。
    pub supports_developer_role: Option<bool>,
    /// 是否发送 `reasoning_effort`。
    pub supports_reasoning_effort: Option<bool>,
    /// assistant 历史是否回放 `reasoning_content`。
    pub requires_reasoning_content_on_assistant_messages: Option<bool>,
    /// 工具 schema 是否带 `strict` 与 `additionalProperties: false`。
    pub supports_strict_mode: Option<bool>,
}

impl Compat {
    /// 输出上限字段名，默认 `max_tokens`。
    pub fn max_tokens_field(&self) -> &str {
        self.max_tokens_field.as_deref().unwrap_or("max_tokens")
    }

    /// 思考参数形状，默认关闭。
    pub fn thinking_format(&self) -> ThinkingFormat {
        self.thinking_format
            .unwrap_or(ThinkingFormat::None)
            .normalized()
    }

    /// 是否发送 `store`，默认否。
    pub fn supports_store(&self) -> bool {
        self.supports_store.unwrap_or(false)
    }

    /// 是否允许 `developer` 角色，默认否。
    pub fn supports_developer_role(&self) -> bool {
        self.supports_developer_role.unwrap_or(false)
    }

    /// 是否发送 `reasoning_effort`，默认否。
    pub fn supports_reasoning_effort(&self) -> bool {
        self.supports_reasoning_effort.unwrap_or(false)
    }

    /// 是否回放 `reasoning_content`，默认否。
    pub fn requires_reasoning_content(&self) -> bool {
        self.requires_reasoning_content_on_assistant_messages
            .unwrap_or(false)
    }

    /// 是否带 `strict`，默认否。
    pub fn supports_strict_mode(&self) -> bool {
        self.supports_strict_mode.unwrap_or(false)
    }

    /// 用 `over` 的已指定字段覆盖自身。
    pub fn merge(&mut self, over: &Compat) {
        assign(&mut self.max_tokens_field, &over.max_tokens_field);
        assign(&mut self.thinking_format, &over.thinking_format);
        assign(&mut self.supports_store, &over.supports_store);
        assign(
            &mut self.supports_developer_role,
            &over.supports_developer_role,
        );
        assign(
            &mut self.supports_reasoning_effort,
            &over.supports_reasoning_effort,
        );
        assign(
            &mut self.requires_reasoning_content_on_assistant_messages,
            &over.requires_reasoning_content_on_assistant_messages,
        );
        assign(&mut self.supports_strict_mode, &over.supports_strict_mode);
    }
}

/// 用可选覆盖值替换目标。
fn assign<T: Clone>(target: &mut Option<T>, source: &Option<T>) {
    if let Some(value) = source {
        *target = Some(value.clone());
    }
}

/// 用户配置里的模型定义。用作 `models` 条目时 `id` 必填，用作覆盖时 `id` 忽略。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelPatch {
    /// 模型 ID。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// 显示名。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// 单模型覆盖协议。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api: Option<Api>,
    /// 单模型覆盖地址。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    /// 是否支持思考。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<bool>,
    /// 支持的思考档，按阶梯顺序；每项给出真正的 API 取值（缺省等于档位名）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub levels: Option<Vec<Effort>>,
    /// 默认思考档；必须出现在 `levels` 里。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_level: Option<String>,
    /// 输入模态。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<Vec<InputModality>>,
    /// 上下文窗口。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u64>,
    /// 输出上限。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u64>,
    /// 兼容开关。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compat: Option<Compat>,
    /// 合并进请求体的额外字段。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sampling_params: Option<BTreeMap<String, Value>>,
    /// 计价表里的模型名；未写表示按 provider + model 查找。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pricing_model: Option<String>,
}

/// 合并完成后的模型。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    /// 模型 ID。
    pub id: String,
    /// 显示名。
    pub name: String,
    /// 单模型协议覆盖。
    pub api: Option<Api>,
    /// 单模型地址覆盖。
    pub base_url: Option<String>,
    /// 是否支持思考。
    pub reasoning: bool,
    /// 支持的思考档。
    pub levels: Vec<Effort>,
    /// 默认思考档。
    pub default_level: Option<String>,
    /// 输入模态。
    pub input: Vec<InputModality>,
    /// 上下文窗口。
    pub context_window: u64,
    /// 输出上限。
    pub max_tokens: u64,
    /// 兼容开关。
    pub compat: Compat,
    /// 合并进请求体的额外字段。
    pub sampling_params: BTreeMap<String, Value>,
    /// 计价表里的模型名。
    pub pricing_model: Option<String>,
}

impl Default for Model {
    fn default() -> Model {
        Model {
            id: String::new(),
            name: String::new(),
            api: None,
            base_url: None,
            reasoning: false,
            levels: Vec::new(),
            default_level: None,
            input: vec![InputModality::Text],
            context_window: 128_000,
            max_tokens: 16_384,
            compat: Compat::default(),
            sampling_params: BTreeMap::new(),
            pricing_model: None,
        }
    }
}

impl Model {
    /// 用补丁覆盖自身。
    pub fn apply(&mut self, patch: &ModelPatch) {
        if let Some(name) = &patch.name {
            self.name = name.clone();
        }
        assign(&mut self.api, &patch.api);
        assign(&mut self.base_url, &patch.base_url);
        if let Some(reasoning) = patch.reasoning {
            self.reasoning = reasoning;
        }
        if let Some(levels) = &patch.levels {
            self.levels = levels.clone();
        }
        if let Some(level) = &patch.default_level {
            self.default_level = Some(level.clone());
        }
        if let Some(input) = &patch.input {
            self.input = input.clone();
        }
        if let Some(window) = patch.context_window {
            self.context_window = window;
        }
        if let Some(max_tokens) = patch.max_tokens {
            self.max_tokens = max_tokens;
        }
        if let Some(params) = &patch.sampling_params {
            self.sampling_params = params.clone();
        }
        if let Some(pricing_model) = &patch.pricing_model {
            self.pricing_model = Some(pricing_model.clone());
        }
        if let Some(compat) = &patch.compat {
            self.compat.merge(compat);
        }
    }

    /// 由补丁构造模型，`id` 缺失且补丁未给名时返回错误。
    pub fn from_patch(id: &str, patch: &ModelPatch) -> Model {
        let mut model = Model {
            id: id.to_string(),
            name: id.to_string(),
            ..Model::default()
        };
        model.apply(patch);
        model
    }

    /// 计价表查找用的模型名。
    pub fn pricing_key(&self) -> &str {
        self.pricing_model.as_deref().unwrap_or(&self.id)
    }
}

/// 用户配置里的供应商定义。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderPatch {
    /// 显示名。
    pub name: Option<String>,
    /// 接口基地址。
    pub base_url: Option<String>,
    /// 协议形态。
    pub api: Option<Api>,
    /// 凭证，支持字面量 / `$NAME` / `!command`。
    pub api_key: Option<String>,
    /// 是否以 `Authorization` 头发送凭证。
    pub auth_header: Option<bool>,
    /// 额外请求头。
    pub headers: Option<BTreeMap<String, String>>,
    /// 供应商级兼容开关。
    pub compat: Option<Compat>,
    /// 前缀缓存保留时长（秒）；0 表示该供应商不缓存。
    pub cache_ttl_seconds: Option<u64>,
    /// 模型定义。
    pub models: Option<Vec<ModelPatch>>,
    /// 按模型 id 局部覆盖。
    pub model_overrides: Option<BTreeMap<String, ModelPatch>>,
}

/// 合并完成后的供应商。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Provider {
    /// 供应商 id。
    pub id: String,
    /// 显示名。
    pub name: String,
    /// 接口基地址。
    pub base_url: String,
    /// 协议形态。
    pub api: Api,
    /// 凭证原文，使用时才解析。
    pub api_key: String,
    /// 是否以 `Authorization` 头发送凭证。
    pub auth_header: bool,
    /// 额外请求头。
    pub headers: BTreeMap<String, String>,
    /// 供应商级兼容开关。
    pub compat: Compat,
    /// 前缀缓存保留时长（秒）；0 表示该供应商不缓存。
    pub cache_ttl_seconds: u64,
    /// 模型列表。
    pub models: Vec<Model>,
}

impl Default for Provider {
    fn default() -> Provider {
        Provider {
            id: String::new(),
            name: String::new(),
            base_url: String::new(),
            api: Api::OpenAiCompletions,
            api_key: String::new(),
            auth_header: true,
            headers: BTreeMap::new(),
            compat: Compat::default(),
            cache_ttl_seconds: DEFAULT_CACHE_TTL_SECONDS,
            models: Vec::new(),
        }
    }
}

impl Provider {
    /// 由补丁构造供应商。
    pub fn from_patch(id: &str, patch: &ProviderPatch) -> Result<Provider, String> {
        let mut provider = Provider {
            id: id.to_string(),
            name: id.to_string(),
            ..Provider::default()
        };
        provider.apply(id, patch)?;
        Ok(provider)
    }

    /// 用补丁覆盖自身；`models` 里 id 缺失时报错。
    pub fn apply(&mut self, id: &str, patch: &ProviderPatch) -> Result<(), String> {
        if let Some(name) = &patch.name {
            self.name = name.clone();
        }
        if let Some(base_url) = &patch.base_url {
            self.base_url = base_url.clone();
        }
        if let Some(api) = patch.api {
            self.api = api;
        }
        if let Some(api_key) = &patch.api_key {
            self.api_key = api_key.clone();
        }
        if let Some(auth_header) = patch.auth_header {
            self.auth_header = auth_header;
        }
        if let Some(headers) = &patch.headers {
            self.headers = headers.clone();
        }
        if let Some(compat) = &patch.compat {
            self.compat.merge(compat);
        }
        if let Some(seconds) = patch.cache_ttl_seconds {
            self.cache_ttl_seconds = seconds.min(86_400);
        }

        for model_patch in patch.models.as_deref().unwrap_or_default() {
            let Some(model_id) = model_patch.id.as_deref() else {
                return Err(format!("供应商 {id} 的模型定义缺少 id"));
            };
            match self.model_mut(model_id) {
                Some(model) => model.apply(model_patch),
                None => self.models.push(Model::from_patch(model_id, model_patch)),
            }
        }

        if let Some(overrides) = &patch.model_overrides {
            for (model_id, override_patch) in overrides {
                let Some(model) = self.model_mut(model_id) else {
                    return Err(format!("供应商 {id} 没有模型 {model_id}，无法覆盖"));
                };
                model.apply(override_patch);
            }
        }

        Ok(())
    }

    /// 按 id 取模型。
    pub fn model(&self, id: &str) -> Option<&Model> {
        self.models.iter().find(|model| model.id == id)
    }

    /// 按 id 取可变模型。
    fn model_mut(&mut self, id: &str) -> Option<&mut Model> {
        self.models.iter_mut().find(|model| model.id == id)
    }
}

/// 一次请求所用的供应商与模型组合。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelBinding {
    /// 供应商 id。
    pub provider: String,
    /// 模型 id。
    pub model: String,
}

/// 会话当前的模型与思考档绑定。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Binding {
    /// 供应商 id。
    pub provider: String,
    /// 模型 id。
    pub model: String,
    /// 思考档：`off` / `minimal` / `low` / `medium` / `high` / `max`。
    pub thinking_level: String,
}

/// 思考档阶梯，由弱到强；`none` 表示不下发推理参数。
///
/// 取值与顺序取自 Microsoft FreeHand 的 `modelmetadata.LEVELS`（去掉 `minimal`，
/// 因为它只出现在 pi 的旧档位里，DeepSeek / GLM / OpenAI 都不认）。
pub const EFFORTS: [&str; 6] = ["none", "low", "medium", "high", "xhigh", "max"];

/// 一个可选思考档。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Effort {
    /// 档位 id，必须在 [`EFFORTS`] 里。
    pub level: String,
    /// 真正写进请求体的取值；`None` 表示该档不发推理参数（`none` 的语义）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wire: Option<String>,
}

impl Effort {
    /// 构造一个档位；`wire` 省略时等于档位名。
    /// @param level 档位 id。
    pub fn level(level: &str) -> Effort {
        Effort {
            level: level.to_string(),
            wire: match level {
                "none" => None,
                other => Some(other.to_string()),
            },
        }
    }
}

/// 档位是否在阶梯内。
pub fn is_effort_level(level: &str) -> bool {
    EFFORTS.contains(&level.trim())
}

/// 会话绑定默认思考档。
pub fn default_thinking_level() -> String {
    "low".to_string()
}

/// 解析结果：已合并的供应商、模型与最终兼容开关。
#[derive(Debug, Clone)]
pub struct ResolvedModel {
    /// 供应商 id。
    pub provider_id: String,
    /// 已合并的供应商。
    pub provider: Provider,
    /// 已合并的模型。
    pub model: Model,
    /// 供应商级与模型级合并后的兼容开关。
    pub compat: Compat,
}

impl ResolvedModel {
    /// 实际使用的协议。
    pub fn api(&self) -> Api {
        self.model.api.unwrap_or(self.provider.api)
    }

    /// 实际使用的地址。
    pub fn base_url(&self) -> &str {
        self.model
            .base_url
            .as_deref()
            .unwrap_or(&self.provider.base_url)
    }

    /// 计价表查找键：`(provider, model)`。
    pub fn pricing_key(&self) -> (String, String) {
        (
            self.provider_id.clone(),
            self.model.pricing_key().to_string(),
        )
    }
}

/// 合并用户配置，得到完整供应商表。
///
/// 不内置任何供应商或模型：名册完全来自 `config.providers`，用户没添加时为空表。
pub fn provider_table(config: &Config) -> Result<BTreeMap<String, Provider>, String> {
    let mut table: BTreeMap<String, Provider> = BTreeMap::new();
    for (id, patch) in &config.providers {
        table.insert(id.clone(), Provider::from_patch(id, patch)?);
    }
    Ok(table)
}

/// 把 `provider/model` 引用解析成已合并的模型。
pub fn resolve(config: &Config, binding: &ModelBinding) -> Result<ResolvedModel, String> {
    let table = provider_table(config)?;
    let provider = table.get(&binding.provider).ok_or_else(|| {
        format!(
            "未知供应商 {}，可选：{}",
            binding.provider,
            table.keys().cloned().collect::<Vec<_>>().join("、")
        )
    })?;

    let model = provider.model(&binding.model).ok_or_else(|| {
        format!(
            "供应商 {} 没有模型 {}，可选：{}",
            binding.provider,
            binding.model,
            provider
                .models
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>()
                .join("、")
        )
    })?;

    ensure_enabled(config, binding)?;

    let mut compat = provider.compat.clone();
    compat.merge(&model.compat);

    Ok(ResolvedModel {
        provider_id: provider.id.clone(),
        provider: provider.clone(),
        model: model.clone(),
        compat,
    })
}

/// 解析新会话默认模型；默认值缺失时回落到表里的第一个可用项。
pub fn resolve_default(config: &Config) -> Result<ResolvedModel, String> {
    let table = provider_table(config)?;
    let provider = match table.get(&config.default_provider) {
        Some(provider) => provider,
        None => table
            .values()
            .next()
            .ok_or("尚未添加任何模型，请先在 设置 → 模型 里添加")?,
    };
    let model = match provider.model(&config.default_model) {
        Some(model) => model,
        None => provider.models.first().ok_or_else(|| {
            format!(
                "供应商 {} 没有任何模型，请先在 设置 → 模型 里添加",
                provider.id
            )
        })?,
    };

    resolve(
        config,
        &ModelBinding {
            provider: provider.id.clone(),
            model: model.id.clone(),
        },
    )
}

/// 把 `provider/model` 或裸模型 id 引用解析成已合并的模型。
pub fn resolve_reference(config: &Config, text: &str) -> Result<ResolvedModel, String> {
    let reference = text.trim();
    if reference.is_empty() {
        return resolve_default(config);
    }
    if let Some((provider, model)) = reference.split_once('/') {
        return resolve(
            config,
            &ModelBinding {
                provider: provider.to_string(),
                model: model.to_string(),
            },
        );
    }

    let table = provider_table(config)?;
    let matches: Vec<ModelBinding> = table
        .values()
        .filter(|provider| provider.model(reference).is_some())
        .map(|provider| ModelBinding {
            provider: provider.id.clone(),
            model: reference.to_string(),
        })
        .collect();

    match matches.as_slice() {
        [] => Err(format!("未找到模型 {reference}")),
        [single] => resolve(config, single),
        many => {
            let names: Vec<String> = many
                .iter()
                .map(|binding| format!("{}/{}", binding.provider, binding.model))
                .collect();
            Err(format!(
                "模型 {reference} 有多个来源，请写成 provider/model：{}",
                names.join("、")
            ))
        }
    }
}

/// 检查模型是否在 `enabledModels` 允许范围内。空列表表示不限制。
fn ensure_enabled(config: &Config, binding: &ModelBinding) -> Result<(), String> {
    if config.enabled_models.is_empty() {
        return Ok(());
    }
    let reference = format!("{}/{}", binding.provider, binding.model);
    let allowed = config
        .enabled_models
        .iter()
        .any(|pattern| match pattern.strip_suffix("/*") {
            Some(provider) => provider == binding.provider,
            None => pattern == &reference,
        });
    match allowed {
        true => Ok(()),
        false => Err(format!("模型 {reference} 不在 enabledModels 里")),
    }
}

/// 列出所有可解析的模型，供接口与前端使用。
pub fn list(config: &Config) -> Result<Vec<ResolvedModel>, String> {
    let table = provider_table(config)?;
    let mut models = Vec::new();
    for provider in table.values() {
        for model in &provider.models {
            let binding = ModelBinding {
                provider: provider.id.clone(),
                model: model.id.clone(),
            };
            if ensure_enabled(config, &binding).is_ok() {
                models.push(ResolvedModel {
                    provider_id: provider.id.clone(),
                    provider: provider.clone(),
                    model: model.clone(),
                    compat: merge_compat(provider, model),
                });
            }
        }
    }
    Ok(models)
}

/// 合并供应商与模型的兼容开关。
fn merge_compat(provider: &Provider, model: &Model) -> Compat {
    let mut compat = provider.compat.clone();
    compat.merge(&model.compat);
    compat
}

#[cfg(test)]
mod tests {
    use super::Api;
    use super::Compat;
    use super::Model;
    use super::ModelBinding;
    use super::ModelPatch;
    use super::Provider;
    use super::ProviderPatch;
    use super::ThinkingFormat;
    use super::resolve;
    use crate::config::Config;

    #[test]
    fn patch_overrides_only_given_fields() {
        let provider = Provider::from_patch(
            "demo",
            &ProviderPatch {
                base_url: Some("https://example.com".to_string()),
                models: Some(vec![ModelPatch {
                    id: Some("m1".to_string()),
                    max_tokens: Some(1000),
                    ..ModelPatch::default()
                }]),
                ..ProviderPatch::default()
            },
        )
        .expect("构造应成功");

        let model = provider.model("m1").expect("模型应存在");
        assert_eq!(model.max_tokens, 1000);
        assert_eq!(model.context_window, 128_000);
        assert_eq!(model.name, "m1");
    }

    #[test]
    fn cache_ttl_defaults_and_clamps() {
        let fresh = Provider::from_patch("demo", &ProviderPatch::default()).expect("构造应成功");
        assert_eq!(fresh.cache_ttl_seconds, super::DEFAULT_CACHE_TTL_SECONDS);

        let set = Provider::from_patch(
            "demo",
            &ProviderPatch {
                cache_ttl_seconds: Some(600),
                ..ProviderPatch::default()
            },
        )
        .expect("构造应成功");
        assert_eq!(set.cache_ttl_seconds, 600);

        let clamped = Provider::from_patch(
            "demo",
            &ProviderPatch {
                cache_ttl_seconds: Some(10_000_000),
                ..ProviderPatch::default()
            },
        )
        .expect("构造应成功");
        assert_eq!(clamped.cache_ttl_seconds, 86_400);
    }

    #[test]
    fn override_without_model_reports_error() {
        let mut provider =
            Provider::from_patch("demo", &ProviderPatch::default()).expect("构造应成功");
        let mut overrides = std::collections::BTreeMap::new();
        overrides.insert("missing".to_string(), ModelPatch::default());
        let result = provider.apply(
            "demo",
            &ProviderPatch {
                model_overrides: Some(overrides),
                ..ProviderPatch::default()
            },
        );
        assert!(result.is_err());
    }

    #[test]
    fn thinking_alias_is_normalized() {
        let compat = Compat {
            thinking_format: Some(ThinkingFormat::AntLing),
            ..Compat::default()
        };
        assert_eq!(compat.thinking_format(), ThinkingFormat::Deepseek);
    }

    #[test]
    fn model_without_id_is_rejected() {
        let result = Provider::from_patch(
            "demo",
            &ProviderPatch {
                models: Some(vec![ModelPatch::default()]),
                ..ProviderPatch::default()
            },
        );
        assert!(result.is_err());
    }

    /// 测试用的最小名册：一家供应商、两个模型。
    fn demo_config() -> Config {
        let mut config = Config::default();
        config.providers.insert(
            "demo".to_string(),
            ProviderPatch {
                base_url: Some("https://example.com/v1".to_string()),
                compat: Some(Compat {
                    thinking_format: Some(ThinkingFormat::Deepseek),
                    ..Compat::default()
                }),
                models: Some(vec![
                    ModelPatch {
                        id: Some("m1".to_string()),
                        ..ModelPatch::default()
                    },
                    ModelPatch {
                        id: Some("m2".to_string()),
                        ..ModelPatch::default()
                    },
                ]),
                ..ProviderPatch::default()
            },
        );
        config.default_provider = "demo".to_string();
        config.default_model = "m1".to_string();
        config
    }

    #[test]
    fn resolve_uses_configured_provider() {
        let config = demo_config();
        let resolved = resolve(
            &config,
            &ModelBinding {
                provider: "demo".to_string(),
                model: "m1".to_string(),
            },
        )
        .expect("已配置的模型应可解析");
        assert_eq!(resolved.api(), Api::OpenAiCompletions);
        assert_eq!(resolved.base_url(), "https://example.com/v1");
        assert_eq!(resolved.compat.thinking_format(), ThinkingFormat::Deepseek);
    }

    #[test]
    fn empty_catalog_reports_how_to_add_models() {
        let config = Config::default();
        let error = super::resolve_default(&config).expect_err("空名册应报错");
        assert!(
            error.contains("设置 → 模型"),
            "错误文案应指向模型页：{error}"
        );
    }

    #[test]
    fn unknown_provider_lists_candidates() {
        let config = demo_config();
        let error = resolve(
            &config,
            &ModelBinding {
                provider: "missing".to_string(),
                model: "x".to_string(),
            },
        )
        .expect_err("未知供应商应报错");
        assert!(error.contains("demo"));
    }

    #[test]
    fn disabled_model_is_rejected() {
        let config = Config {
            enabled_models: vec!["demo/m1".to_string()],
            ..demo_config()
        };
        let result = resolve(
            &config,
            &ModelBinding {
                provider: "demo".to_string(),
                model: "m1".to_string(),
            },
        );
        assert!(result.is_ok());

        let result = resolve(
            &config,
            &ModelBinding {
                provider: "demo".to_string(),
                model: "m2".to_string(),
            },
        );
        assert!(result.is_err());
    }

    #[test]
    fn model_inherits_provider_compat() {
        let provider = Provider::from_patch(
            "demo",
            &ProviderPatch {
                compat: Some(Compat {
                    thinking_format: Some(ThinkingFormat::Zai),
                    supports_strict_mode: Some(true),
                    ..Compat::default()
                }),
                models: Some(vec![ModelPatch {
                    id: Some("m".to_string()),
                    ..ModelPatch::default()
                }]),
                ..ProviderPatch::default()
            },
        )
        .expect("构造应成功");
        let model: &Model = provider.model("m").expect("模型应存在");
        assert_eq!(model.compat.thinking_format(), ThinkingFormat::None);
        assert_eq!(provider.compat.thinking_format(), ThinkingFormat::Zai);
        assert!(provider.compat.supports_strict_mode());
    }
}
