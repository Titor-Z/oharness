//! 能力层接口：技能、MCP 与预设的清单与操作。
//!
//! 只做数据与校验，不碰 HTTP；路由在 `main.rs`。能力全部是文件，这里只读写文件与探测。

use std::path::Path;
use std::path::PathBuf;

use serde_json::Value;
use serde_json::json;

use oharness_core::capabilities::builtin;
use oharness_core::capabilities::mcp;
use oharness_core::capabilities::mcp_client;
use oharness_core::capabilities::presets;
use oharness_core::capabilities::skills;
use oharness_core::config;

/// 当前工作目录；取不到时退回 `.`。
fn cwd() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// 一次取回三组清单。
pub fn list() -> Result<Value, String> {
    let home = config::home();
    let directory = cwd();
    let skill_scan = skills::scan(&home, Some(&directory));
    let skill_rows: Vec<Value> = skill_scan
        .skills
        .iter()
        .map(|entry| {
            json!({
                "name": entry.name,
                "description": entry.description,
                "path": entry.path,
                "baseDir": entry.base_dir,
                "source": entry.source,
                "disabled": entry.disabled,
                "modelInvocable": entry.model_invocable,
                "updatedAt": entry.updated_at,
                "userEdited": builtin::user_edited(&home, &format!("skills/{}", entry.name)),
            })
        })
        .collect();
    let preset_table = presets::load(&home, Some(&directory));
    let preset_rows: Vec<Value> = preset_table
        .presets
        .iter()
        .map(|entry| {
            let mut value = serde_json::to_value(entry).unwrap_or_default();
            if let Some(map) = value.as_object_mut() {
                map.insert(
                    "userEdited".to_string(),
                    json!(builtin::user_edited(
                        &home,
                        &format!("presets/{}.toml", entry.id)
                    )),
                );
            }
            value
        })
        .collect();
    let mcp_config = mcp::load(&home, Some(&directory));
    Ok(json!({
        "skills": skill_rows,
        "presets": preset_rows,
        "mcp": {
            "servers": mcp_config.servers,
            "diagnostics": mcp_config.diagnostics,
            "file": oharness_core::capabilities::paths::mcp_file(&home).to_string_lossy(),
        },
        "diagnostics": skill_scan.diagnostics,
        "paths": {
            "home": home.to_string_lossy(),
            "skills": oharness_core::capabilities::paths::skills(&home).to_string_lossy(),
            "presets": oharness_core::capabilities::paths::presets(&home).to_string_lossy(),
        },
    }))
}

/// 技能正文（只读查看）。
pub fn skill_body(name: &str) -> Result<Value, String> {
    let home = config::home();
    let directory = cwd();
    let body = skills::body(&home, Some(&directory), name)?;
    let entry = skills::find(&home, Some(&directory), name);
    Ok(json!({
        "name": name,
        "body": body,
        "path": entry.map(|item| item.path).unwrap_or_default(),
    }))
}

/// 设置技能启停。
pub fn set_disabled(body: &[u8]) -> Result<Value, String> {
    let value: Value =
        serde_json::from_slice(body).map_err(|error| format!("请求解析失败：{error}"))?;
    let names: Vec<String> = value
        .get("disabled")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .map(|item| item.to_string())
                .collect()
        })
        .unwrap_or_default();
    skills::set_disabled(&config::home(), &names)?;
    Ok(json!({ "disabled": names }))
}

/// 探测一个 MCP 服务器。
pub fn probe(body: &[u8]) -> Result<Value, String> {
    let value: Value =
        serde_json::from_slice(body).map_err(|error| format!("请求解析失败：{error}"))?;
    let name = value
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| "缺少 name".to_string())?;
    let home = config::home();
    let config = mcp::load(&home, Some(&cwd()));
    let entry = config
        .servers
        .iter()
        .find(|item| item.name == name)
        .ok_or_else(|| format!("未配置的服务器：{name}"))?;
    let result = mcp_client::probe(entry, &home);
    serde_json::to_value(result).map_err(|error| format!("序列化失败：{error}"))
}

/// 把内置项恢复成种子内容。
pub fn reset(body: &[u8]) -> Result<Value, String> {
    let value: Value =
        serde_json::from_slice(body).map_err(|error| format!("请求解析失败：{error}"))?;
    let unit = value
        .get("unit")
        .and_then(Value::as_str)
        .ok_or_else(|| "缺少 unit".to_string())?;
    let home = config::home();
    builtin::reset(&home, unit)?;
    Ok(json!({ "reset": unit }))
}

/// 内置项是否被改过，供界面标记。
pub fn edited(unit: &str) -> bool {
    builtin::user_edited(&config::home(), unit)
}

/// 技能目录路径，供「打开目录」用。
pub fn skills_dir() -> PathBuf {
    oharness_core::capabilities::paths::skills(&config::home())
}

/// 确保路径存在（打开目录前调用）。
pub fn ensure_dir(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path)
        .map_err(|error| format!("目录创建失败（{}）：{error}", path.display()))
}
