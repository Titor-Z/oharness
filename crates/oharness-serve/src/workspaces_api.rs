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

use crate::paths::backup_root;
use crate::paths::default_root;
use crate::paths::drive_label;
use crate::paths::drives;
use crate::paths::normalize_input;
use crate::paths::shown;

/// 用户主目录。
///
/// 顺序是 `HOME`、`USERPROFILE`、`HOMEDRIVE` + `HOMEPATH`，见 `config::home_directory`。
/// 取不到时回落到进程当前目录，不再用 `~/.oharness` 的上一级（Windows 上那会得到一个空路径）。
fn os_home() -> PathBuf {
    oharness_core::config::home_directory()
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// 把 `~` 展开成用户主目录；`~/x` 与 Windows 的 `~\x` 同样认。
fn expand(path: &str) -> PathBuf {
    match path {
        "~" => os_home(),
        _ => match path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\")) {
            Some(rest) => os_home().join(rest),
            None => PathBuf::from(path),
        },
    }
}

/// 目录浏览左栏的快捷位；不存在的目录不返回（Windows 上文稿/下载有时被重定向）。
fn places(home: &Path) -> Value {
    let rows: Vec<Value> = [
        ("主目录", home.to_path_buf()),
        ("桌面", home.join("Desktop")),
        ("文稿", home.join("Documents")),
        ("下载", home.join("Downloads")),
    ]
    .into_iter()
    .filter(|(_, path)| path.is_dir())
    .map(|(name, path)| json!({ "name": name, "path": shown(&path) }))
    .collect();
    Value::Array(rows)
}

/// 登记表的规范形态：绝对路径、保留传入顺序、名称去掉首尾空白。
fn normalized(entries: Vec<WorkspaceEntry>) -> Vec<WorkspaceEntry> {
    let mut list: Vec<WorkspaceEntry> = Vec::new();
    for entry in entries {
        let path = shown(&expand(entry.path.trim()));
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

/// 把旧版本写进登记表的 verbatim 路径换成规范形态；有改动时返回 true。
fn normalize_stored(entries: &mut [WorkspaceEntry]) -> bool {
    let mut changed = false;
    for entry in entries.iter_mut() {
        let path = shown(Path::new(&entry.path));
        if path != entry.path {
            entry.path = path;
            changed = true;
        }
    }
    changed
}

/// 读出目录的规范路径；不存在或不是目录时给中文错误（路径已去 verbatim）。
fn resolve_dir(path: &Path) -> Result<PathBuf, String> {
    let canonical = fs::canonicalize(path)
        .map_err(|error| format!("目录不存在（{}）：{error}", shown(path)))?;
    match canonical.is_dir() {
        true => Ok(canonical),
        false => Err(format!("不是目录：{}", shown(&canonical))),
    }
}

/// 已登记的工作区列表，附带显示名、目录是否还在、会话数（由前端从会话列表算）。
///
/// 旧版本可能把 `\\?\C:\x` 这种 verbatim 形态写进了登记表，读到就回写成规范形态。
pub fn list() -> Result<Value, String> {
    let mut config = Config::load()?;
    if normalize_stored(&mut config.workspaces) {
        config.save()?;
    }
    let items: Vec<Value> = config
        .workspaces
        .iter()
        .map(|entry| {
            let path = PathBuf::from(&entry.path);
            json!({
                "path": shown(&path),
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
    let path = expand(&normalize_input(raw));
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
                path: shown(&path),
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
    let target = shown(&expand(&normalize_input(raw)));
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
        .map(|item| shown(&expand(&normalize_input(item))))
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
    let target = shown(&expand(&normalize_input(path)));
    let mut config = Config::load()?;
    let before = config.workspaces.len();
    config.workspaces.retain(|item| item.path != target);
    if config.workspaces.len() == before {
        return Err(format!("工作区未登记：{target}"));
    }
    config.save()?;
    list()
}

/// 单层最多返回的条目数：挡住 `node_modules` 这类目录把界面与传输撑爆。
const MAX_ENTRIES: usize = 2000;

/// 列一层目录，供工作区目录浏览器用。
///
/// 同时返回子目录与文件（文件只作展示，选择语义仍然只认目录）；
/// 默认跳过点开头的隐藏项与符号链接，`hidden=1` 才显示。
pub fn browse(path: Option<&str>, show_hidden: bool) -> Result<Value, String> {
    let home = os_home();
    let drive_rows: Vec<Value> = drives()
        .iter()
        .map(|item| {
            json!({
                "name": drive_label(item.letter, item.kind),
                "path": item.path,
                "kind": item.kind.as_str(),
            })
        })
        .collect();
    let requested = path.map(str::trim).filter(|value| !value.is_empty());
    let current = match requested {
        Some(value) => expand(&normalize_input(value)),
        None => default_root(),
    };
    // 缺省层读不通时退到第一个盘符根（Windows）/ `/`，至少左栏与列表不是空的；
    // 显式路径失败仍然报错，地址栏手输要靠它给反馈。
    let canonical = match resolve_dir(&current) {
        Ok(found) => found,
        Err(error) => match requested {
            Some(_) => return Err(error),
            None => resolve_dir(&backup_root())?,
        },
    };
    let mut dirs: Vec<Value> = Vec::new();
    let mut files: Vec<Value> = Vec::new();
    let mut truncated = false;
    let read = fs::read_dir(&canonical).map_err(|error| format!("目录读取失败：{error}"))?;
    for entry in read.flatten() {
        if dirs.len() + files.len() >= MAX_ENTRIES {
            truncated = true;
            break;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let file_type = match entry.file_type() {
            Ok(kind) => kind,
            Err(_) => continue,
        };
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        if file_type.is_symlink() {
            continue;
        }
        let child = shown(&path);
        if file_type.is_dir() {
            dirs.push(json!({ "name": name, "path": child }));
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        let size = entry.metadata().ok().map(|meta| meta.len());
        files.push(json!({ "name": name, "path": child, "size": size }));
    }
    Ok(json!({
        "path": shown(&canonical),
        "parent": canonical.parent().map(|item| shown(&item)),
        "home": shown(&home),
        "places": places(&home),
        "drives": drive_rows,
        "dirs": dirs,
        "files": files,
        "truncated": truncated,
    }))
}

/// 在系统资源管理器里打开一个目录。
///
/// 只接受已存在的目录，命令与参数分开传，不经过 shell。
pub fn reveal(body: &[u8]) -> Result<Value, String> {
    let request: Value =
        serde_json::from_slice(body).map_err(|error| format!("请求解析失败：{error}"))?;
    let raw = request
        .get("path")
        .and_then(Value::as_str)
        .ok_or_else(|| "缺少目录路径".to_string())?;
    let target = expand(raw.trim());
    let canonical = fs::canonicalize(&target)
        .map_err(|error| format!("目录不存在（{}）：{error}", target.display()))?;
    if !canonical.is_dir() {
        return Err(format!("不是目录：{}", canonical.display()));
    }
    let mut command = opener();
    let status = command
        .arg(&canonical)
        .status()
        .map_err(|error| format!("无法打开系统资源管理器：{error}"))?;
    if !status.success() {
        return Err(format!("系统资源管理器返回失败：{status}"));
    }
    Ok(json!({ "opened": shown(&canonical) }))
}

/// 平台对应的「打开目录」命令。
fn opener() -> std::process::Command {
    #[cfg(target_os = "macos")]
    return std::process::Command::new("open");
    #[cfg(target_os = "windows")]
    return std::process::Command::new("explorer");
    #[cfg(all(unix, not(target_os = "macos")))]
    return std::process::Command::new("xdg-open");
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
    let parent = expand(&normalize_input(raw));
    if !parent.is_dir() {
        return Err(format!("父目录不存在：{}", parent.display()));
    }
    let target = parent.join(name);
    fs::create_dir(&target).map_err(|error| format!("新建目录失败：{error}"))?;
    Ok(json!({ "path": shown(&target) }))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::browse;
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

    /// 隐藏项默认不显示，`hidden=1` 才显示；隐藏规则对目录与文件一致。
    #[test]
    fn browse_hides_dot_entries_unless_asked() {
        let root = std::env::temp_dir().join("oharness-browse-hidden");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join(".git")).expect("建测试目录");
        fs::create_dir_all(root.join("src")).expect("建测试目录");
        fs::write(root.join(".env"), b"x").expect("写测试文件");
        fs::write(root.join("main.rs"), b"fn main() {}").expect("写测试文件");
        let path = root.display().to_string();
        let plain = browse(Some(path.as_str()), false).expect("列目录");
        let hidden = browse(Some(path.as_str()), true).expect("列目录");
        let plain_names: Vec<&str> = plain["dirs"]
            .as_array()
            .expect("dirs")
            .iter()
            .filter_map(|item| item["name"].as_str())
            .collect();
        let hidden_names: Vec<&str> = hidden["dirs"]
            .as_array()
            .expect("dirs")
            .iter()
            .filter_map(|item| item["name"].as_str())
            .collect();
        assert_eq!(plain_names, vec!["src"]);
        assert_eq!(hidden_names, vec![".git", "src"]);
        assert_eq!(plain["files"].as_array().map(Vec::len), Some(1));
        assert_eq!(hidden["files"].as_array().map(Vec::len), Some(2));
        assert_eq!(hidden["truncated"], false);
        // 快捷位总是带「主目录」，且每一项都指向真实存在的目录。
        let places = plain["places"].as_array().expect("places");
        assert_eq!(
            places.first().map(|item| item["name"].as_str()),
            Some(Some("主目录"))
        );
        assert!(
            places
                .iter()
                .all(|item| Path::new(item["path"].as_str().expect("path")).is_dir())
        );
        let _ = fs::remove_dir_all(&root);
    }
}
