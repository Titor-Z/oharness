//! 配置相关接口：读写 `~/.oharness/config.json` 与供应商/模型名册。
//!
//! 只做数据与校验，不碰 HTTP；路由在 `main.rs`。

use serde_json::Value;
use serde_json::json;

use oharness_core::config::Config;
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
pub fn providers() -> Result<Value, String> {
    let config = Config::load()?;
    let table = model::provider_table(&config)?;
    let builtin: Vec<String> = oharness_core::catalog::builtin()
        .into_iter()
        .map(|provider| provider.id)
        .collect();
    let items: Vec<Value> = table
        .values()
        .map(|provider| {
            json!({
                "id": provider.id,
                "name": provider.name,
                "builtIn": builtin.contains(&provider.id),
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
        })
        .collect();
    Ok(Value::Array(items))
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

#[cfg(test)]
mod tests {
    use super::masked_config;
    use super::providers;
    use std::sync::Mutex;
    use std::sync::OnceLock;

    /// 环境变量是进程级的，测试必须串行。
    fn lock() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    /// 测试用配置目录，避免碰真实 `~/.oharness`。
    fn with_home<T>(run: impl FnOnce() -> T) -> T {
        let _guard = lock();
        let home = std::env::temp_dir().join(format!("oharness-api-{}", std::process::id()));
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
    fn providers_list_includes_builtin() {
        with_home(|| {
            let value = providers().expect("读取应成功");
            let items = value.as_array().expect("应为数组");
            assert!(items.iter().any(|item| item["id"] == "deepseek"));
            for item in items {
                assert!(item.get("apiKey").is_none());
            }
        });
    }
}
