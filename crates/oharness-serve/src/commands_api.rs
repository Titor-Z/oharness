//! 指令目录接口：客户端指令表 + 技能清单。
//!
//! 两边并列返回，前端按 `/` 之后的查询串一起匹配；同名时指令优先，
//! 技能行由前端标注为「被同名指令遮蔽」。

use std::path::PathBuf;

use serde_json::Value;
use serde_json::json;

use oharness_core::capabilities::skills;
use oharness_core::command;
use oharness_core::config;

/// 当前工作目录；取不到时退回 `.`。
fn cwd() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// 指令与技能的合并清单。
pub fn list() -> Result<Value, String> {
    let home = config::home();
    let directory = cwd();
    let scan = skills::scan(&home, Some(&directory));
    let skills: Vec<Value> = scan
        .skills
        .iter()
        .map(|entry| {
            json!({
                "name": entry.name,
                "title": entry.name,
                "description": entry.description,
                "disabled": entry.disabled,
                "source": entry.source,
            })
        })
        .collect();
    Ok(json!({
        "commands": command::commands(),
        "skills": skills,
    }))
}
