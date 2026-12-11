//! 内置供应商目录（编译期常量）。
//!
//! 只放非机器特定信息：地址、协议、模型元数据与兼容开关。不含密钥，
//! 不含指向本机网关的供应商（那类由 `import-pi` 写入用户配置）。
//! 数据取自 pi 的 `packages/ai/catalog/providers/` 与本地 `models-store.json`。


use crate::model::Api;
use crate::model::Effort;
use crate::model::Compat;
use crate::model::InputModality;
use crate::model::Model;
use crate::model::Provider;
use crate::model::ThinkingFormat;

/// 构造内置目录。
pub fn builtin() -> Vec<Provider> {
    vec![deepseek(), zai(), xiaomi(), ant_ling()]
}

/// DeepSeek。
fn deepseek() -> Provider {
    let compat = deepseek_compat();
    Provider {
        id: "deepseek".to_string(),
        name: "DeepSeek".to_string(),
        base_url: "https://api.deepseek.com".to_string(),
        api: Api::OpenAiCompletions,
        compat,
        models: vec![
            Model {
                id: "deepseek-flash".to_string(),
                name: "DeepSeek V4.1 Flash".to_string(),
                reasoning: true,
                input: vec![InputModality::Text, InputModality::Image],
                levels: efforts(&["none", "low", "high", "max"]),
                default_level: Some("low".to_string()),
                context_window: 1_000_000,
                max_tokens: 384_000,
                ..Model::default()
            },
            Model {
                id: "deepseek-v4-pro".to_string(),
                name: "DeepSeek V4 Pro".to_string(),
                reasoning: true,
                levels: efforts(&["none", "high", "max"]),
                default_level: Some("high".to_string()),
                context_window: 1_000_000,
                max_tokens: 384_000,
                ..Model::default()
            },
        ],
        ..Provider::default()
    }
}

/// DeepSeek 的兼容开关，逐项对应当前写死的行为。
fn deepseek_compat() -> Compat {
    Compat {
        max_tokens_field: Some("max_tokens".to_string()),
        thinking_format: Some(ThinkingFormat::Deepseek),
        supports_store: Some(false),
        supports_developer_role: Some(false),
        supports_reasoning_effort: Some(true),
        requires_reasoning_content_on_assistant_messages: Some(true),
        supports_strict_mode: Some(true),
    }
}

/// 智谱 Z.AI。
fn zai() -> Provider {
    Provider {
        id: "zai".to_string(),
        name: "Z.AI".to_string(),
        base_url: "https://api.z.ai/api/coding/paas/v4".to_string(),
        api: Api::OpenAiCompletions,
        compat: Compat {
            max_tokens_field: Some("max_tokens".to_string()),
            thinking_format: Some(ThinkingFormat::Zai),
            supports_store: Some(false),
            supports_developer_role: Some(false),
            supports_reasoning_effort: Some(true),
            supports_strict_mode: Some(true),
            ..Compat::default()
        },
        models: vec![
            Model {
                id: "glm-5.3-flash".to_string(),
                name: "GLM-5.3-Flash".to_string(),
                reasoning: true,
                input: vec![InputModality::Text, InputModality::Image],
                levels: efforts(&["none", "low", "high", "max"]),
                default_level: Some("low".to_string()),
                context_window: 1_000_000,
                max_tokens: 131_072,
                ..Model::default()
            },
            Model {
                id: "glm-5.3".to_string(),
                name: "GLM-5.3".to_string(),
                reasoning: true,
                levels: efforts(&["none", "low", "high", "max"]),
                default_level: Some("low".to_string()),
                context_window: 1_000_000,
                max_tokens: 131_072,
                ..Model::default()
            },
        ],
        ..Provider::default()
    }
}

/// 小米 MiMo。
fn xiaomi() -> Provider {
    Provider {
        id: "xiaomi".to_string(),
        name: "Xiaomi MiMo".to_string(),
        base_url: "https://api.xiaomimimo.com/v1".to_string(),
        api: Api::OpenAiCompletions,
        compat: Compat {
            max_tokens_field: Some("max_tokens".to_string()),
            thinking_format: Some(ThinkingFormat::Deepseek),
            supports_reasoning_effort: Some(false),
            requires_reasoning_content_on_assistant_messages: Some(true),
            supports_strict_mode: Some(true),
            ..Compat::default()
        },
        models: vec![Model {
            id: "mimo-v2.6-flash".to_string(),
            name: "MiMo-V2.6-Flash".to_string(),
            reasoning: true,
            input: vec![InputModality::Text, InputModality::Image],
            levels: efforts(&["none", "high"]),
            default_level: Some("high".to_string()),
            context_window: 1_048_576,
            max_tokens: 131_072,
            ..Model::default()
        }],
        ..Provider::default()
    }
}

/// 蚂蚁 Ant Ling。
fn ant_ling() -> Provider {
    Provider {
        id: "ant-ling".to_string(),
        name: "Ant Ling".to_string(),
        base_url: "https://api.ant-ling.com/v1".to_string(),
        api: Api::OpenAiCompletions,
        compat: Compat {
            max_tokens_field: Some("max_tokens".to_string()),
            thinking_format: Some(ThinkingFormat::Deepseek),
            supports_store: Some(false),
            supports_developer_role: Some(false),
            supports_reasoning_effort: Some(false),
            supports_strict_mode: Some(true),
            ..Compat::default()
        },
        models: vec![Model {
            id: "Ling-3.2-flash".to_string(),
            name: "Ling 3.2 Flash · 多模态 1M（限时免费）".to_string(),
            reasoning: true,
            input: vec![InputModality::Text, InputModality::Image],
            levels: efforts(&["none", "high"]),
            default_level: Some("high".to_string()),
            context_window: 1_048_576,
            max_tokens: 65_536,
            ..Model::default()
        }],
        ..Provider::default()
    }
}

/// 由档位表构造思考映射；未列出的档位表示不可用。
/// 按台阶顺序声明档位；`none` 的 wire 恒为「不发参数」。
fn efforts(levels: &[&str]) -> Vec<Effort> {
    levels.iter().map(|level| Effort::level(level)).collect()
}

#[cfg(test)]
mod tests {
    use super::builtin;

    #[test]
    fn builtin_has_expected_providers() {
        let providers = builtin();
        let ids: Vec<&str> = providers
            .iter()
            .map(|provider| provider.id.as_str())
            .collect();
        assert_eq!(ids, ["deepseek", "zai", "xiaomi", "ant-ling"]);
    }

    #[test]
    fn deepseek_model_matches_parity_defaults() {
        let deepseek = builtin().into_iter().next().expect("deepseek 必在目录里");
        let model = deepseek.model("deepseek-flash").expect("模型应存在");
        assert!(model.reasoning);
        assert_eq!(model.max_tokens, 384_000);
        assert!(deepseek.compat.supports_strict_mode());
    }
}
