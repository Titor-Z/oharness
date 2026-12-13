//! 配置相关接口：读写 `~/.oharness/config.json` 与供应商/模型名册。
//!
//! 只做数据与校验，不碰 HTTP；路由在 `main.rs`。

use serde_json::Value;
use serde_json::json;

use oharness_core::config::Config;
use oharness_core::discover;
use oharness_core::model;

/// 脱敏后的完整配置：`apiKey` 一律替换为是否已配置。
pub fn masked_config() -> Result<Value, String> {
    let config = Config::load()?;
    let mut value =
        serde_json::to_value(&config).map_err(|error| format!("配置序列化失败：{error}"))?;
    if let Some(providers) = value.get_mut("providers").and_then(Value::as_object_mut) {
        for provider in providers.values_mut() {
            let configured = provider
                .get("apiKey")
                .and_then(Value::as_str)
                .is_some_and(|key| !key.trim().is_empty());
            if let Some(map) = provider.as_object_mut() {
                map.remove("apiKey");
                map.insert("apiKeyConfigured".to_string(), json!(configured));
            }
        }
    }
    Ok(value)
}

/// 校验并保存配置。请求体里省略的 `apiKey` 保留原值，避免前端回写时丢凭证。
pub fn save_config(body: &[u8]) -> Result<Config, String> {
    let mut config: Config =
        serde_json::from_slice(body).map_err(|error| format!("配置解析失败：{error}"))?;
    let existing = Config::load().unwrap_or_default();
    for (id, patch) in config.providers.iter_mut() {
        if patch.api_key.is_none()
            && let Some(old) = existing.providers.get(id)
        {
            patch.api_key = old.api_key.clone();
        }
    }
    config.validate()?;
    config.save()?;
    Ok(config)
}

/// 审批策略取值。
///
/// 只暴露真正生效的三档；`ask` 没有交互审批通道，不做成假开关。
const POLICIES: [&str; 3] = ["read-only", "workspace-write", "full-access"];

/// 读取当前审批策略。
pub fn policy() -> Result<Value, String> {
    let config = Config::load()?;
    Ok(json!({ "policy": serde_json::to_value(config.agent.policy).unwrap_or_default() }))
}

/// 切换审批策略。下一轮对话生效，不打断正在跑的轮次。
pub fn set_policy(body: &[u8]) -> Result<Value, String> {
    let request: Value =
        serde_json::from_slice(body).map_err(|error| format!("请求解析失败：{error}"))?;
    let name = request
        .get("policy")
        .and_then(Value::as_str)
        .ok_or_else(|| "缺少 policy".to_string())?;
    if !POLICIES.contains(&name) {
        return Err(format!("未知审批策略：{name}"));
    }
    let mut config = Config::load()?;
    config.agent.policy = serde_json::from_value(json!(name))
        .map_err(|error| format!("审批策略解析失败：{error}"))?;
    config.validate()?;
    config.save()?;
    policy()
}

/// 供应商与模型名册，不含凭证。
///
/// 行源就是用户配置里的供应商：不内置任何目录，没添加时是空数组。
pub fn providers() -> Result<Value, String> {
    let config = Config::load()?;
    let table = model::provider_table(&config)?;
    let items: Vec<Value> = table.values().map(provider_json).collect();
    Ok(Value::Array(items))
}

/// 一家供应商的对外视图。
fn provider_json(provider: &model::Provider) -> Value {
    json!({
        "id": provider.id,
        "name": provider.name,
        "baseUrl": provider.base_url,
        "api": provider.api,
        "apiKeyConfigured": !provider.api_key.trim().is_empty(),
        "models": provider.models.iter().map(|item| json!({
            "id": item.id,
            "name": item.name,
            "reasoning": item.reasoning,
            "efforts": efforts(item),
            "defaultEffort": default_effort(item),
            "contextWindow": item.context_window,
            "maxTokens": item.max_tokens,
            "pricingModel": item.pricing_model,
        })).collect::<Vec<Value>>(),
    })
}

/// 读取一家供应商的最新视图。
fn provider_view(config: &Config, id: &str) -> Result<Value, String> {
    let table = model::provider_table(config)?;
    let provider = table.get(id).ok_or_else(|| format!("未知供应商 {id}"))?;
    Ok(provider_json(provider))
}

/// 模型支持的思考档，按阶梯顺序；不支持思考时为空数组。
///
/// 每一项都带真正写进请求体的取值（`wire`）：`none` 为 null（不下发参数），
/// 其余缺省等于档位名。名称由客户端决定（`none` 显示为「关闭思考」）。
fn efforts(model: &model::Model) -> Vec<Value> {
    model
        .levels
        .iter()
        .map(|item| {
            json!({
                "level": item.level,
                "wire": match item.level.as_str() {
                    "none" => Value::Null,
                    other => item.wire.clone().map(Value::String).unwrap_or_else(|| json!(other)),
                },
            })
        })
        .collect()
}

/// 模型声明的默认档；没写时取第一个非 `none` 档，再退到 `none`。
fn default_effort(model: &model::Model) -> String {
    if let Some(level) = &model.default_level {
        return level.clone();
    }
    model
        .levels
        .iter()
        .find(|item| item.level != "none")
        .map(|item| item.level.clone())
        .unwrap_or_else(|| "none".to_string())
}

/// 扁平模型列表，附 `default` 标记。
pub fn models() -> Result<Value, String> {
    let config = Config::load()?;
    let items: Vec<Value> = model::list(&config)?
        .into_iter()
        .map(|resolved| {
            let is_default = resolved.provider_id == config.default_provider
                && resolved.model.id == config.default_model;
            json!({
                "provider": resolved.provider_id,
                "id": resolved.model.id,
                "name": resolved.model.name,
                "reasoning": resolved.model.reasoning,
                "efforts": efforts(&resolved.model),
                "defaultEffort": default_effort(&resolved.model),
                "contextWindow": resolved.model.context_window,
                "maxTokens": resolved.model.max_tokens,
                "pricingModel": resolved.model.pricing_model,
                "default": is_default,
            })
        })
        .collect();
    Ok(Value::Array(items))
}

/// 修改单个模型的容量与思考档，写进 `providers[provider].modelOverrides[model]`。
///
/// 接受 `contextWindow`、`maxTokens`、`levels`、`defaultLevel`。
/// 档位由模型自己声明：`none` 是「不发推理参数」的一档，必须显式列出；
/// `defaultLevel` 必须在 `levels` 里。
pub fn patch_model(provider: &str, model: &str, body: &[u8]) -> Result<Value, String> {
    let patch: Value =
        serde_json::from_slice(body).map_err(|error| format!("请求体解析失败：{error}"))?;
    let context_window = patch.get("contextWindow").and_then(Value::as_u64);
    let max_tokens = patch.get("maxTokens").and_then(Value::as_u64);
    // `levels: null` 表示清掉用户覆盖，回到内置声明。
    let clears_levels = matches!(patch.get("levels"), Some(Value::Null));
    let levels = match patch.get("levels") {
        None | Some(Value::Null) => None,
        Some(value) => Some(parse_levels(value)?),
    };
    let default_level = patch
        .get("defaultLevel")
        .and_then(Value::as_str)
        .map(str::to_string);
    if context_window.is_none() && max_tokens.is_none() && levels.is_none() && !clears_levels {
        return Err("需要 contextWindow、maxTokens 或 levels".to_string());
    }
    if context_window == Some(0) || max_tokens == Some(0) {
        return Err("容量必须为正数".to_string());
    }
    if let (Some(levels), Some(default)) = (&levels, &default_level)
        && levels.iter().all(|item| &item.level != default)
    {
        return Err(format!("默认档 {default} 不在档位列表里"));
    }

    let mut config = Config::load()?;
    let table = model::provider_table(&config)?;
    let entry = table
        .get(provider)
        .ok_or_else(|| format!("未知供应商 {provider}"))?;
    if entry.models.iter().all(|item| item.id != model) {
        return Err(format!("供应商 {provider} 没有模型 {model}"));
    }

    let mut overrides = config
        .providers
        .get(provider)
        .and_then(|item| item.model_overrides.clone())
        .unwrap_or_default();
    let mut model_patch = overrides.remove(model).unwrap_or_default();
    if let Some(value) = context_window {
        model_patch.context_window = Some(value);
    }
    if let Some(value) = max_tokens {
        model_patch.max_tokens = Some(value);
    }
    if clears_levels {
        // 覆盖里去掉档位声明，内置目录重新接管。
        model_patch.levels = None;
        model_patch.default_level = None;
    }
    if let Some(value) = levels {
        model_patch.levels = Some(value);
    }
    if let Some(value) = default_level {
        model_patch.default_level = Some(value);
    }
    overrides.insert(model.to_string(), model_patch);

    let provider_patch = config.providers.entry(provider.to_string()).or_default();
    provider_patch.model_overrides = Some(overrides);
    config.validate()?;
    config.save()?;

    let updated = model::provider_table(&Config::load()?)?
        .get(provider)
        .and_then(|item| item.models.iter().find(|item| item.id == model).cloned())
        .ok_or_else(|| format!("读取更新后的模型失败：{provider}/{model}"))?;
    Ok(json!({
        "id": updated.id,
        "name": updated.name,
        "reasoning": updated.reasoning,
        "levels": updated.levels,
        "defaultLevel": updated.default_level,
        "contextWindow": updated.context_window,
        "maxTokens": updated.max_tokens,
    }))
}

/// 校验并解析前端提交的档位列表。
fn parse_levels(value: &Value) -> Result<Vec<model::Effort>, String> {
    let items = value
        .as_array()
        .ok_or_else(|| "levels 必须是数组".to_string())?;
    let mut levels: Vec<model::Effort> = Vec::new();
    for item in items {
        let level = item
            .get("level")
            .and_then(Value::as_str)
            .ok_or_else(|| "每个档位都需要 level".to_string())?;
        if !model::is_effort_level(level) {
            return Err(format!(
                "未知档位 {level}，可选：{}",
                model::EFFORTS.join("、")
            ));
        }
        if levels.iter().any(|existing| existing.level == level) {
            return Err(format!("档位 {level} 重复"));
        }
        let wire = match item.get("wire") {
            None | Some(Value::Null) => None,
            Some(Value::String(text)) if text.trim().is_empty() => {
                return Err(format!("档位 {level} 的参数值不能为空"));
            }
            Some(Value::String(text)) => Some(text.clone()),
            Some(_) => return Err(format!("档位 {level} 的参数值必须是字符串或 null")),
        };
        if level == "none" && wire.is_some() {
            return Err("none 档不下发推理参数，不能填参数值".to_string());
        }
        levels.push(model::Effort {
            level: level.to_string(),
            wire,
        });
    }
    if levels.is_empty() {
        return Err("档位列表不能为空".to_string());
    }
    levels.sort_by_key(|item| {
        model::EFFORTS
            .iter()
            .position(|level| *level == item.level)
            .unwrap_or(usize::MAX)
    });
    Ok(levels)
}

/// 设置某个供应商的凭证；空字符串等同清除。
pub fn set_key(provider_id: &str, body: &[u8]) -> Result<Value, String> {
    let value: Value =
        serde_json::from_slice(body).map_err(|error| format!("请求体解析失败：{error}"))?;
    let key = value
        .get("apiKey")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    if key.is_empty() {
        return Err("apiKey 不能为空；清除请用 DELETE".to_string());
    }

    let mut config = Config::load()?;
    let patch = config
        .providers
        .entry(provider_id.to_string())
        .or_insert_with(Default::default);
    patch.api_key = Some(key);
    config.validate()?;
    config.save()?;
    Ok(json!({ "provider": provider_id, "apiKeyConfigured": true }))
}

/// 清除某个供应商的凭证。
pub fn clear_key(provider_id: &str) -> Result<Value, String> {
    let mut config = Config::load()?;
    let Some(patch) = config.providers.get_mut(provider_id) else {
        return Err(format!("未知供应商 {provider_id}"));
    };
    patch.api_key = Some(String::new());
    config.validate()?;
    config.save()?;
    Ok(json!({ "provider": provider_id, "apiKeyConfigured": false }))
}

/// 新建一家 OpenAI 兼容的提供商。
///
/// 地址是基址（到 `/v1` 为止），`api` 由服务端固定为 `openai-completions`；
/// 默认绑定为空时顺手指向新提供商的第一条模型。
pub fn create_provider(body: &[u8]) -> Result<Value, String> {
    let value: Value =
        serde_json::from_slice(body).map_err(|error| format!("请求体解析失败：{error}"))?;
    let id = value
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default()
        .to_string();
    validate_provider_id(&id)?;

    let mut config = Config::load()?;
    if config.providers.contains_key(&id) {
        return Err(format!("供应商 {id} 已存在"));
    }
    let patch = parse_provider(&value, &id, None)?;
    let first_model = patch
        .models
        .as_ref()
        .and_then(|models| models.first())
        .and_then(|model| model.id.clone());
    config.providers.insert(id.clone(), patch);
    if config.default_provider.trim().is_empty() {
        config.default_provider = id.clone();
        config.default_model = first_model.unwrap_or_default();
    }
    config.validate()?;
    config.save()?;
    provider_view(&config, &id)
}

/// 整份覆盖一家提供商：显示名、地址、模型列表；密钥省略则保留原值。
///
/// 请求体里的 `id` 与路径不同时视为改名：旧 id 的记录搬过去，默认绑定跟着改。
pub fn update_provider(provider_id: &str, body: &[u8]) -> Result<Value, String> {
    let value: Value =
        serde_json::from_slice(body).map_err(|error| format!("请求体解析失败：{error}"))?;
    let next_id = value
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .unwrap_or(provider_id)
        .to_string();
    validate_provider_id(&next_id)?;

    let mut config = Config::load()?;
    let existing = config
        .providers
        .get(provider_id)
        .cloned()
        .ok_or_else(|| format!("未知供应商 {provider_id}"))?;
    if next_id != provider_id && config.providers.contains_key(&next_id) {
        return Err(format!("供应商 {next_id} 已存在"));
    }
    let patch = parse_provider(&value, &next_id, Some(&existing))?;
    config.providers.insert(next_id.clone(), patch);
    if next_id != provider_id {
        config.providers.remove(provider_id);
        if config.default_provider == provider_id {
            config.default_provider = next_id.clone();
        }
    }
    config.repair_default();
    config.validate()?;
    config.save()?;
    provider_view(&config, &next_id)
}

/// 删除一家提供商；默认绑定指向它时回落到剩下的第一家。
pub fn delete_provider(provider_id: &str) -> Result<Value, String> {
    let mut config = Config::load()?;
    if config.providers.remove(provider_id).is_none() {
        return Err(format!("未知供应商 {provider_id}"));
    }
    config.repair_default();
    config.validate()?;
    config.save()?;
    Ok(json!({ "id": provider_id }))
}

/// 向提供商索取可用模型列表。
///
/// 地址与密钥优先用请求里的（表单尚未保存的那份）；缺了就用已存配置。
pub fn discover_models(body: &[u8]) -> Result<Value, String> {
    let value: Value =
        serde_json::from_slice(body).map_err(|error| format!("请求体解析失败：{error}"))?;
    let config = Config::load()?;
    let table = model::provider_table(&config)?;
    let provider_id = value
        .get("provider")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let stored = table.get(provider_id);

    let typed_base = value
        .get("baseUrl")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    let base_url = match typed_base.is_empty() {
        true => stored
            .map(|provider| provider.base_url.clone())
            .ok_or_else(|| "需要 baseUrl".to_string())?,
        false => typed_base.to_string(),
    };
    let base_url = validate_base_url(&base_url)?;

    let typed_key = value
        .get("apiKey")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .map(str::to_string);
    let api_key = typed_key.or_else(|| {
        stored
            .map(|provider| provider.api_key.clone())
            .filter(|key| !key.trim().is_empty())
    });

    let found = discover::models(&base_url, api_key.as_deref())?;
    let models: Vec<Value> = found
        .into_iter()
        .map(|item| {
            let mut object = serde_json::Map::new();
            object.insert("id".to_string(), json!(item.id));
            if let Some(name) = item.name {
                object.insert("name".to_string(), json!(name));
            }
            if let Some(window) = item.context_window {
                object.insert("contextWindow".to_string(), json!(window));
            }
            if let Some(tokens) = item.max_tokens {
                object.insert("maxTokens".to_string(), json!(tokens));
            }
            Value::Object(object)
        })
        .collect();
    Ok(json!({ "models": models }))
}

/// 提供商 id：小写字母开头，之后小写字母、数字与单个短横线。
fn validate_provider_id(id: &str) -> Result<(), String> {
    let bytes = id.as_bytes();
    let starts = bytes.first().is_some_and(u8::is_ascii_lowercase);
    let allowed = bytes
        .iter()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-');
    let edges = !id.contains("--") && !id.starts_with('-') && !id.ends_with('-');
    match starts && allowed && edges {
        true => Ok(()),
        false => Err(format!(
            "供应商 ID 需以小写字母开头，之后只能用小写字母、数字和单个短横线：{id}"
        )),
    }
}

/// 地址：http(s)、去尾斜杠、不得带 `/chat/completions` 后缀。
fn validate_base_url(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err("需要 baseUrl".to_string());
    }
    let normalized = trimmed.trim_end_matches('/').to_string();
    if normalized
        .to_ascii_lowercase()
        .ends_with("/chat/completions")
    {
        return Err("地址请填到 /v1 为止，不要带 /chat/completions 后缀".to_string());
    }
    if !(normalized.starts_with("http://") || normalized.starts_with("https://")) {
        return Err("地址必须是 http 或 https".to_string());
    }
    Ok(normalized)
}

/// 把请求体里的一份供应商定义解析成补丁；`existing` 用于保留未提交的字段。
fn parse_provider(
    value: &Value,
    id: &str,
    existing: Option<&model::ProviderPatch>,
) -> Result<model::ProviderPatch, String> {
    let name = value
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| id.to_string());
    let base_url = validate_base_url(
        value
            .get("baseUrl")
            .and_then(Value::as_str)
            .unwrap_or_default(),
    )?;
    let models = parse_models(value.get("models"))?;
    let kept: Vec<&str> = models
        .iter()
        .filter_map(|item| item.id.as_deref())
        .collect();
    let overrides = existing
        .and_then(|patch| patch.model_overrides.as_ref())
        .map(|overrides| {
            overrides
                .iter()
                .filter(|(model_id, _)| kept.contains(&model_id.as_str()))
                .map(|(model_id, patch)| (model_id.clone(), patch.clone()))
                .collect::<std::collections::BTreeMap<String, model::ModelPatch>>()
        })
        .filter(|overrides| !overrides.is_empty());
    let api_key = value
        .get("apiKey")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .map(str::to_string)
        .or_else(|| {
            existing
                .and_then(|patch| patch.api_key.clone())
                .filter(|key| !key.trim().is_empty())
        });
    Ok(model::ProviderPatch {
        name: Some(name),
        base_url: Some(base_url),
        api: Some(model::Api::OpenAiCompletions),
        api_key,
        auth_header: existing.and_then(|patch| patch.auth_header),
        headers: existing.and_then(|patch| patch.headers.clone()),
        compat: existing.and_then(|patch| patch.compat.clone()),
        cache_ttl_seconds: existing.and_then(|patch| patch.cache_ttl_seconds),
        models: Some(models),
        model_overrides: overrides,
    })
}

/// 模型列表：至少一条、ID 非空且不重复。
fn parse_models(value: Option<&Value>) -> Result<Vec<model::ModelPatch>, String> {
    let items = value
        .and_then(Value::as_array)
        .ok_or_else(|| "需要 models 数组".to_string())?;
    if items.is_empty() {
        return Err("至少需要一个模型".to_string());
    }
    let mut models: Vec<model::ModelPatch> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for item in items {
        let id = item
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or_default()
            .to_string();
        if id.is_empty() {
            return Err("模型 ID 不能为空".to_string());
        }
        if seen.contains(&id) {
            return Err(format!("模型 {id} 重复"));
        }
        seen.push(id.clone());
        let levels = parse_model_levels(item.get("levels"))?;
        let default_level = match levels.is_empty() {
            true => None,
            false => Some(fit_default_level(item, &levels)?),
        };
        models.push(model::ModelPatch {
            id: Some(id),
            name: value_text(item, "name"),
            context_window: item.get("contextWindow").and_then(Value::as_u64),
            max_tokens: item.get("maxTokens").and_then(Value::as_u64),
            reasoning: Some(!levels.is_empty()),
            levels: match levels.is_empty() {
                true => None,
                false => Some(levels),
            },
            default_level,
            ..model::ModelPatch::default()
        });
    }
    Ok(models)
}

/// 模型声明的推理档；缺字段或空数组表示不支持思考。
fn parse_model_levels(value: Option<&Value>) -> Result<Vec<model::Effort>, String> {
    let items = match value.and_then(Value::as_array) {
        Some(items) => items,
        None => return Ok(Vec::new()),
    };
    let mut levels: Vec<model::Effort> = Vec::new();
    for item in items {
        let level = item
            .get("level")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or_default()
            .to_string();
        if !model::is_effort_level(&level) {
            return Err(format!("未知推理档 {level}"));
        }
        if levels.iter().any(|existing| existing.level == level) {
            return Err(format!("推理档 {level} 重复"));
        }
        let wire = match item.get("wire") {
            None | Some(Value::Null) => None,
            Some(Value::String(text)) if text.trim().is_empty() => {
                return Err(format!("推理档 {level} 的参数值不能为空"));
            }
            Some(Value::String(text)) => Some(text.clone()),
            Some(_) => return Err(format!("推理档 {level} 的参数值必须是字符串或 null")),
        };
        if level == "none" && wire.is_some() {
            return Err("none 档不下发推理参数，不能填参数值".to_string());
        }
        levels.push(model::Effort { level, wire });
    }
    levels.sort_by_key(|item| {
        model::EFFORTS
            .iter()
            .position(|level| *level == item.level)
            .unwrap_or(usize::MAX)
    });
    Ok(levels)
}

/// 默认档：请求里给了且存在就用它，否则取第一个非 `none` 档，再退到第一档。
fn fit_default_level(item: &Value, levels: &[model::Effort]) -> Result<String, String> {
    let wanted = item
        .get("defaultLevel")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|level| !level.is_empty());
    if let Some(level) = wanted {
        if !levels.iter().any(|item| item.level == level) {
            return Err(format!("默认档 {level} 不在推理档列表里"));
        }
        return Ok(level.to_string());
    }
    Ok(levels
        .iter()
        .find(|item| item.level != "none")
        .map(|item| item.level.clone())
        .unwrap_or_else(|| "none".to_string()))
}

/// 取一个非空文本字段。
fn value_text(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::masked_config;
    use super::providers;
    use oharness_core::config::Config;
    use std::sync::Mutex;
    use std::sync::OnceLock;

    /// 环境变量是进程级的，测试必须串行。
    fn lock() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    /// 测试用配置目录，避免碰真实 `~/.oharness`；每个用例从空目录开跑。
    fn with_home<T>(run: impl FnOnce() -> T) -> T {
        let _guard = lock();
        let home = std::env::temp_dir().join(format!("oharness-api-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).expect("临时目录应可创建");
        // SAFETY: 测试串行使用同一进程环境变量，且只在本函数作用域内设置。
        unsafe {
            std::env::set_var("OHARNESS_HOME", &home);
        }
        let result = run();
        unsafe {
            std::env::remove_var("OHARNESS_HOME");
        }
        result
    }

    #[test]
    fn masked_config_hides_key() {
        with_home(|| {
            let mut config = oharness_core::config::Config::default();
            config.providers.insert(
                "demo".to_string(),
                oharness_core::model::ProviderPatch {
                    base_url: Some("https://example.com".to_string()),
                    api_key: Some("secret".to_string()),
                    models: Some(vec![oharness_core::model::ModelPatch {
                        id: Some("m1".to_string()),
                        ..Default::default()
                    }]),
                    ..Default::default()
                },
            );
            config.save().expect("保存应成功");

            let value = masked_config().expect("读取应成功");
            let provider = &value["providers"]["demo"];
            assert!(provider.get("apiKey").is_none());
            assert_eq!(provider["apiKeyConfigured"], true);
        });
    }

    #[test]
    fn providers_list_is_empty_without_user_config() {
        with_home(|| {
            let value = providers().expect("读取应成功");
            let items = value.as_array().expect("应为数组");
            assert!(items.is_empty(), "不内置任何供应商：{items:?}");
        });
    }

    #[test]
    fn create_provider_writes_roster_and_default() {
        with_home(|| {
            let created = super::create_provider(
                br#"{"id":"acme","name":"Acme","baseUrl":"https://acme.example/v1/",
                     "apiKey":"sk-1","models":[{"id":"m1","contextWindow":1000}]}"#,
            )
            .expect("创建应成功");
            assert_eq!(
                created["baseUrl"], "https://acme.example/v1",
                "尾斜杠应去掉"
            );
            assert_eq!(
                created["api"], "openai-completions",
                "协议固定为 OpenAI 兼容"
            );
            assert_eq!(created["apiKeyConfigured"], true);

            let config = Config::load().expect("读取应成功");
            assert_eq!(config.default_provider, "acme", "首次创建顺带定默认");
            assert_eq!(config.default_model, "m1");

            let value = providers().expect("读取应成功");
            assert_eq!(value.as_array().map(Vec::len), Some(1));
        });
    }

    #[test]
    fn create_rejects_completions_suffix_and_bad_ids() {
        with_home(|| {
            let error = super::create_provider(
                br#"{"id":"acme","baseUrl":"https://acme.example/v1/chat/completions",
                     "models":[{"id":"m1"}]}"#,
            )
            .expect_err("带后缀应被拒");
            assert!(error.contains("chat/completions"), "{error}");

            let error = super::create_provider(
                br#"{"id":"Acme","baseUrl":"https://acme.example/v1","models":[{"id":"m1"}]}"#,
            )
            .expect_err("大写 id 应被拒");
            assert!(error.contains("供应商 ID"), "{error}");

            let error = super::create_provider(
                br#"{"id":"acme","baseUrl":"https://acme.example/v1","models":[]}"#,
            )
            .expect_err("空模型列表应被拒");
            assert!(error.contains("至少需要一个模型"), "{error}");
        });
    }

    #[test]
    fn update_and_delete_provider_keep_key_and_default() {
        with_home(|| {
            let created = super::create_provider(
                br#"{"id":"acme","baseUrl":"https://acme.example/v1","apiKey":"sk-1",
                     "models":[{"id":"m1"},{"id":"m2"}]}"#,
            )
            .expect("创建应成功");
            assert_eq!(created["models"].as_array().map(Vec::len), Some(2));

            let updated = super::update_provider(
                "acme",
                br#"{"name":"Acme 2","baseUrl":"https://acme.example/v2","models":[{"id":"m2"}]}"#,
            )
            .expect("修改应成功");
            assert_eq!(updated["name"], "Acme 2");
            assert_eq!(updated["models"].as_array().map(Vec::len), Some(1));
            assert_eq!(
                updated["apiKeyConfigured"], true,
                "省略 apiKey 时应保留原凭证"
            );

            // 改名：请求体里的 id 与路径不同时搬过去，默认绑定跟着改。
            let renamed = super::update_provider(
                "acme",
                br#"{"id":"acme-two","baseUrl":"https://acme.example/v2","models":[{"id":"m2"}]}"#,
            )
            .expect("改名应成功");
            assert_eq!(renamed["id"], "acme-two");
            let config = Config::load().expect("读取应成功");
            assert!(config.providers.contains_key("acme-two"));
            assert!(!config.providers.contains_key("acme"));
            assert_eq!(config.default_provider, "acme-two");

            super::delete_provider("acme-two").expect("删除应成功");
            let config = Config::load().expect("读取应成功");
            assert!(config.providers.is_empty());
            assert_eq!(config.default_provider, "", "默认绑定应顺带清空");
        });
    }
}
