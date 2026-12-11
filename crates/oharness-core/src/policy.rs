//! 审批策略。
//!
//! 规则以 TOML 声明，按书写顺序匹配，首个命中者生效；都不命中时使用
//! `default_allow`。目标是让「只读自动、写入与执行需授权」成为默认行为。

use serde::Deserialize;
use serde_json::Value;

/// 审批结论。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// 放行。
    Allow,
    /// 拒绝并给出原因，原因会作为工具结果回给模型。
    Deny(String),
}

/// 一条规则。
#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    /// 工具名。
    pub tool: String,
    /// 命令匹配模式，仅对 bash 生效。支持 `*` 通配。
    #[serde(default)]
    pub command: Option<String>,
    /// 是否放行。
    #[serde(default)]
    pub allow: bool,
}

/// 策略文件。
#[derive(Debug, Clone, Deserialize, Default)]
pub struct PolicyFile {
    /// 规则都不命中时是否放行。
    #[serde(default)]
    pub default_allow: bool,
    /// 规则列表。
    #[serde(default, rename = "rule")]
    pub rules: Vec<Rule>,
}

/// 审批策略。
#[derive(Debug, Clone)]
pub struct Policy {
    /// 规则列表。
    pub rules: Vec<Rule>,
    /// 默认是否放行。
    pub default_allow: bool,
}

impl Policy {
    /// 从 TOML 文本解析。
    pub fn parse(text: &str) -> Result<Self, String> {
        let file: PolicyFile =
            toml::from_str(text).map_err(|error| format!("解析审批策略失败：{error}"))?;
        Ok(Self {
            rules: file.rules,
            default_allow: file.default_allow,
        })
    }

    /// 全部放行。用于成本对照实验，不用于日常。
    pub fn permissive() -> Self {
        Self {
            rules: Vec::new(),
            default_allow: true,
        }
    }

    /// 默认策略：只读自动放行，其余需显式授权。
    pub fn read_only() -> Self {
        Self {
            rules: vec![Rule {
                tool: "read".to_string(),
                command: None,
                allow: true,
            }],
            default_allow: false,
        }
    }

    /// 工作区内修改：放行读写文件的工具，命令执行仍需显式规则。
    pub fn workspace_write() -> Self {
        Self {
            rules: vec![
                Rule {
                    tool: "read".to_string(),
                    command: None,
                    allow: true,
                },
                Rule {
                    tool: "write".to_string(),
                    command: None,
                    allow: true,
                },
                Rule {
                    tool: "edit".to_string(),
                    command: None,
                    allow: true,
                },
            ],
            default_allow: false,
        }
    }

    /// 由配置里的策略取值构造。
    pub fn for_choice(choice: &crate::config::Policy) -> Self {
        match choice {
            crate::config::Policy::ReadOnly => Self::read_only(),
            crate::config::Policy::WorkspaceWrite => Self::workspace_write(),
            crate::config::Policy::FullAccess => Self::permissive(),
        }
    }

    /// 判断一次工具调用是否放行。
    pub fn decide(&self, tool: &str, input: &Value) -> Decision {
        for rule in &self.rules {
            if rule.tool != tool {
                continue;
            }
            if !self.command_matches(rule, input) {
                continue;
            }
            return match rule.allow {
                true => Decision::Allow,
                false => Decision::Deny(format!("策略拒绝：{tool}")),
            };
        }
        match self.default_allow {
            true => Decision::Allow,
            false => Decision::Deny(format!(
                "策略未授权 {tool}。如确需执行，请在策略文件中添加对应规则。"
            )),
        }
    }

    /// 命令匹配。规则未写 command 时对任意命令生效。
    fn command_matches(&self, rule: &Rule, input: &Value) -> bool {
        let Some(pattern) = &rule.command else {
            return true;
        };
        let command = input
            .get("command")
            .and_then(Value::as_str)
            .unwrap_or_default();
        glob_match(pattern, command)
    }
}

/// 极简通配匹配：`*` 匹配任意长度字符序列，其余字符精确匹配。
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == text;
    }

    let mut cursor = 0usize;
    for (index, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        match index {
            0 => {
                if !text[cursor..].starts_with(part) {
                    return false;
                }
                cursor += part.len();
            }
            _ => match text[cursor..].find(part) {
                Some(found) => cursor += found + part.len(),
                None => return false,
            },
        }
    }

    let last = parts.last().copied().unwrap_or_default();
    pattern.ends_with('*') || text.ends_with(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 只读策略放行 read，拒绝 bash。
    #[test]
    fn read_only_policy() {
        let policy = Policy::read_only();
        assert_eq!(policy.decide("read", &json!({})), Decision::Allow);
        assert!(matches!(
            policy.decide("bash", &json!({"command": "ls"})),
            Decision::Deny(_)
        ));
    }

    /// 命令模式必须生效。
    #[test]
    fn command_pattern_limits_bash() {
        let policy = Policy::parse(
            r#"
default_allow = false
[[rule]]
tool = "bash"
command = "git *"
allow = true
"#,
        )
        .expect("解析策略");
        assert_eq!(
            policy.decide("bash", &json!({"command": "git status"})),
            Decision::Allow
        );
        assert!(matches!(
            policy.decide("bash", &json!({"command": "rm -rf /"})),
            Decision::Deny(_)
        ));
    }

    /// 通配匹配的基本行为。
    #[test]
    fn glob_matching() {
        assert!(glob_match("git *", "git commit -m x"));
        assert!(glob_match("*status", "git status"));
        assert!(!glob_match("git *", "npm install"));
    }
}
