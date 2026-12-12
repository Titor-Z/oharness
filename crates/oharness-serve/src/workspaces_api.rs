//! 工作区接口：登记、改名、移除登记，以及新建工作区时的目录浏览。
//!
//! 语义只有一条硬约定：**移除登记不动磁盘上的目录，也不动会话日志**。
//! 那些会话在左栏会掉进「未分组」，仍可打开。路由在 `main.rs`。

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use serde_json::Value;
use serde_json::json;

use oharness_core::config::Config;
use oharness_core::config::WorkspaceEntry;

/// 用户主目录。
///
/// 用进程环境里的 `HOME`，不是 `~/.oharness`：目录浏览器要看到用户真正的家目录。
/// 取不到时回落到 `~/.oharness` 的上一级。
fn os_home() -> PathBuf {
    match std::env::var_os("HOME") {
        Some(value) => PathBuf::from(value),
        None => oharness_core::config::home()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("/")),
    }
}

/// 把 `~` 展开成用户主目录。
fn expand(path: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => os_home().join(rest),
        None if path == "~" => os_home(),
        None => PathBuf::from(path),
    }
}

/// 登记表的规范形态：绝对路径、保留传入顺序、名称去掉首尾空白。
fn normalized(entries: Vec<WorkspaceEntry>) -> Vec<WorkspaceEntry> {
    let mut list: Vec<WorkspaceEntry> = Vec::new();
    for entry in entries {
        let path = expand(entry.path.trim()).display().to_string();
        let name = entry
            .name
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        match list.iter_mut().find(|item| item.path == path) {
            Some(existing) => existing.name = name,
            None => list.push(WorkspaceEntry { path, name }),
        }
    }
    list
}

/// 目录名，作为缺省显示名。
fn dir_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

/// 已登记的工作区列表，附带显示名、目录是否还在、会话数（由前端从会话列表算）。
pub fn list() -> Result<Value, String> {
    let config = Config::load()?;
    let items: Vec<Value> = config
        .workspaces
        .iter()
        .map(|entry| {
            let path = PathBuf::from(&entry.path);
            json!({
                "path": entry.path,
                "name": entry.name.clone().unwrap_or_else(|| dir_name(&entry.path)),
                "exists": path.is_dir(),
            })
        })
        .collect();
    Ok(json!(items))
}

/// 登记一个工作区；路径已存在时只更新名字。
pub fn add(body: &[u8]) -> Result<Value, String> {
    let request: Value =
        serde_json::from_slice(body).map_err(|error| format!("请求解析失败：{error}"))?;
    let raw = request
        .get("path")
        .and_then(Value::as_str)
        .ok_or_else(|| "缺少工作区路径".to_string())?;
    let path = expand(raw.trim());
    if !path.is_absolute() {
        return Err(format!("工作区路径必须是绝对路径：{}", path.display()));
    }
    if !path.is_dir() {
        return Err(format!("工作目录不存在：{}", path.display()));
    }
    let name = request
        .get("name")
        .and_then(Value::as_str)
        .map(str::to_string);
    let mut config = Config::load()?;
    config.workspaces = normalized(
        config
            .workspaces
            .into_iter()
            .chain(std::iter::once(WorkspaceEntry {
                path: path.display().to_string(),
                name,
            }))
            .collect(),
    );
    config.save()?;
    list()
}

/// 只改显示名。
pub fn rename(body: &[u8]) -> Result<Value, String> {
    let request: Value =
        serde_json::from_slice(body).map_err(|error| format!("请求解析失败：{error}"))?;
    let raw = request
        .get("path")
        .and_then(Value::as_str)
        .ok_or_else(|| "缺少工作区路径".to_string())?;
    let target = expand(raw.trim()).display().to_string();
    let name = request
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let mut config = Config::load()?;
    let Some(entry) = config
        .workspaces
        .iter_mut()
        .find(|item| item.path == target)
    else {
        return Err(format!("工作区未登记：{target}"));
    };
    entry.name = name;
    config.save()?;
    list()
}

/// 手动排序：按传入路径重排登记表；未列到的登记项按原相对顺序附在后。
pub fn reorder(body: &[u8]) -> Result<Value, String> {
    let request: Value =
        serde_json::from_slice(body).map_err(|error| format!("请求解析失败：{error}"))?;
    let paths: Vec<String> = request
        .get("paths")
        .and_then(Value::as_array)
        .ok_or_else(|| "缺少字段 paths".to_string())?
        .iter()
        .filter_map(Value::as_str)
        .map(|item| expand(item.trim()).display().to_string())
        .collect();
    let mut config = Config::load()?;
    let mut ordered: Vec<WorkspaceEntry> = Vec::new();
    for path in &paths {
        if let Some(position) = config.workspaces.iter().position(|item| &item.path == path) {
            ordered.push(config.workspaces.remove(position));
        }
    }
    ordered.append(&mut config.workspaces);
    config.workspaces = ordered;
    config.save()?;
    list()
}

/// 移除登记；会话与磁盘目录都保留。
pub fn remove(path: &str) -> Result<Value, String> {
    let target = expand(path.trim()).display().to_string();
    let mut config = Config::load()?;
    let before = config.workspaces.len();
    config.workspaces.retain(|item| item.path != target);
    if config.workspaces.len() == before {
        return Err(format!("工作区未登记：{target}"));
    }
    config.save()?;
    list()
}

/// 列一层目录，供新建工作区的目录浏览器用。
///
/// 只出目录，不出文件；跳过点开头的隐藏目录与符号链接，避免绕圈。
pub fn browse(query: Option<&str>) -> Result<Value, String> {
    let home = os_home();
    let requested = query.map(str::trim).filter(|value| !value.is_empty());
    let current = match requested {
        Some(value) => expand(value),
        None => home.clone(),
    };
    let canonical = fs::canonicalize(&current)
        .map_err(|error| format!("目录不存在（{}）：{error}", current.display()))?;
    if !canonical.is_dir() {
        return Err(format!("不是目录：{}", canonical.display()));
    }
    let mut dirs: Vec<Value> = Vec::new();
    let read = fs::read_dir(&canonical).map_err(|error| format!("目录读取失败：{error}"))?;
    for entry in read.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.')
            || entry
                .file_type()
                .map(|kind| kind.is_symlink())
                .unwrap_or(true)
        {
            continue;
        }
        if !path.is_dir() {
            continue;
        }
        dirs.push(json!({ "name": name, "path": path.display().to_string() }));
    }
    dirs.sort_by(|left, right| {
        left["name"]
            .as_str()
            .unwrap_or_default()
            .to_lowercase()
            .cmp(&right["name"].as_str().unwrap_or_default().to_lowercase())
    });
    Ok(json!({
        "path": canonical.display().to_string(),
        "parent": canonical.parent().map(|item| item.display().to_string()),
        "home": home.display().to_string(),
        "dirs": dirs,
    }))
}

/// 在指定目录下建一个子目录，名字由界面给。
pub fn mkdir(body: &[u8]) -> Result<Value, String> {
    let request: Value =
        serde_json::from_slice(body).map_err(|error| format!("请求解析失败：{error}"))?;
    let raw = request
        .get("path")
        .and_then(Value::as_str)
        .ok_or_else(|| "缺少父目录".to_string())?;
    let name = request
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "缺少目录名".to_string())?;
    if name.contains('/') || name == "." || name == ".." {
        return Err(format!("目录名不合法：{name}"));
    }
    let parent = expand(raw.trim());
    if !parent.is_dir() {
        return Err(format!("父目录不存在：{}", parent.display()));
    }
    let target = parent.join(name);
    fs::create_dir(&target).map_err(|error| format!("新建目录失败：{error}"))?;
    Ok(json!({ "path": target.display().to_string() }))
}

#[cfg(test)]
mod tests {
    use super::dir_name;
    use super::normalized;
    use oharness_core::config::WorkspaceEntry;

    /// 同一路径只留一条，后来的名字覆盖先前的；顺序按传入顺序。
    #[test]
    fn normalized_dedupes_by_path() {
        let entries = vec![
            WorkspaceEntry {
                path: "/b".to_string(),
                name: Some("乙".to_string()),
            },
            WorkspaceEntry {
                path: "/a".to_string(),
                name: None,
            },
            WorkspaceEntry {
                path: "/b".to_string(),
                name: Some("  丙  ".to_string()),
            },
        ];
        let list = normalized(entries);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].path, "/b");
        assert_eq!(list[0].name.as_deref(), Some("丙"));
        assert_eq!(list[1].path, "/a");
    }

    /// 缺省显示名取路径最后一段。
    #[test]
    fn dir_name_takes_last_segment() {
        assert_eq!(dir_name("/Users/titor/harness/oharness"), "oharness");
        assert_eq!(dir_name("/"), "/");
    }
}
