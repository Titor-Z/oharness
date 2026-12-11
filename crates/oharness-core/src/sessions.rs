//! 会话目录布局：按工作区分列，并把旧位置的会话搬过来。
//!
//! 布局：`<root>/<workspaceKey>/*.jsonl`，`<root>/workspaces.json` 记录
//! `workspaceKey → 绝对路径`。旧位置 `<cwd>/.oharness/sessions` 只在首次加载时搬运，
//! 原文件保留，并在旧目录写 `.migrated` 标记避免重复搬。

use std::collections::BTreeMap;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::Hash;
use std::hash::Hasher;
use std::path::Path;
use std::path::PathBuf;

/// 工作区键：绝对路径的短哈希，避免目录名里的特殊字符。
pub fn workspace_key(cwd: &Path) -> String {
    let resolved = fs::canonicalize(cwd).unwrap_or_else(|_| cwd.to_path_buf());
    let mut hasher = DefaultHasher::new();
    resolved.to_string_lossy().hash(&mut hasher);
    format!("{:08x}", hasher.finish() as u32)
}

/// 某工作区的会话目录。
pub fn workspace_dir(root: &Path, cwd: &Path) -> PathBuf {
    root.join(workspace_key(cwd))
}

/// 写入 `workspaces.json` 的键值映射，返回该工作区的会话目录。
pub fn prepare(root: &Path, cwd: &Path) -> Result<PathBuf, String> {
    let directory = workspace_dir(root, cwd);
    fs::create_dir_all(&directory)
        .map_err(|error| format!("会话目录创建失败（{}）：{error}", directory.display()))?;
    record_workspace(root, cwd)?;
    Ok(directory)
}

/// 记录工作区键到可读路径的映射；已存在且一致时不重写。
fn record_workspace(root: &Path, cwd: &Path) -> Result<(), String> {
    let path = root.join("workspaces.json");
    let resolved = fs::canonicalize(cwd).unwrap_or_else(|_| cwd.to_path_buf());
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => "{}".to_string(),
        Err(error) => return Err(format!("读取工作区索引失败（{}）：{error}", path.display())),
    };
    let mut mapping: BTreeMap<String, String> =
        serde_json::from_str(&text).unwrap_or_else(|_| BTreeMap::new());
    let key = workspace_key(cwd);
    let value = resolved.to_string_lossy().to_string();
    if mapping.get(&key) == Some(&value) {
        return Ok(());
    }
    mapping.insert(key, value);
    let body = serde_json::to_string_pretty(&mapping)
        .map_err(|error| format!("工作区索引序列化失败：{error}"))?;
    fs::write(&path, body)
        .map_err(|error| format!("工作区索引写入失败（{}）：{error}", path.display()))
}

/// 读取 `workspaces.json` 的键值映射；文件缺失时返回空表。
pub fn read_workspaces(root: &Path) -> Result<BTreeMap<String, String>, String> {
    let path = root.join("workspaces.json");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(format!("读取工作区索引失败（{}）：{error}", path.display())),
    };
    Ok(serde_json::from_str(&text).unwrap_or_default())
}

/// 按会话 id 在所有工作区目录里找日志，返回（路径, 工作区键, 工作区路径）。
pub fn find_log(root: &Path, id: &str) -> Result<Option<(PathBuf, String, String)>, String> {
    let workspaces = read_workspaces(root)?;
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("读取会话根目录失败（{}）：{error}", root.display())),
    };
    for entry in entries {
        let directory = entry
            .map_err(|error| format!("遍历会话根目录失败：{error}"))?
            .path();
        if !directory.is_dir() {
            continue;
        }
        let path = directory.join(format!("{id}.jsonl"));
        if !path.is_file() {
            continue;
        }
        let key = directory
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_string();
        let workspace_path = workspaces.get(&key).cloned().unwrap_or_default();
        return Ok(Some((path, key, workspace_path)));
    }
    Ok(None)
}

/// 把旧位置 `cwd/.oharness/sessions` 的会话复制到新目录。
///
/// 返回搬过来的文件数；旧目录不存在或已搬过时返回 0。
pub fn migrate_legacy(root: &Path, cwd: &Path) -> Result<usize, String> {
    let legacy = cwd.join(".oharness").join("sessions");
    if !legacy.is_dir() || legacy.join(".migrated").exists() {
        return Ok(0);
    }

    let target = prepare(root, cwd)?;
    let mut moved = 0;
    let entries = fs::read_dir(&legacy)
        .map_err(|error| format!("读取旧会话目录失败（{}）：{error}", legacy.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("遍历旧会话目录失败：{error}"))?;
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("jsonl") {
            continue;
        }
        let Some(name) = path.file_name() else {
            continue;
        };
        let destination = target.join(name);
        if destination.exists() {
            continue;
        }
        fs::copy(&path, &destination).map_err(|error| {
            format!(
                "会话复制失败（{} → {}）：{error}",
                path.display(),
                destination.display()
            )
        })?;
        moved += 1;
    }

    fs::write(legacy.join(".migrated"), format!("{moved}"))
        .map_err(|error| format!("迁移标记写入失败（{}）：{error}", legacy.display()))?;
    Ok(moved)
}

#[cfg(test)]
mod tests {
    use super::migrate_legacy;
    use super::prepare;
    use super::workspace_key;

    #[test]
    fn workspace_key_is_stable() {
        let cwd = std::env::temp_dir();
        assert_eq!(workspace_key(&cwd), workspace_key(&cwd));
        assert_eq!(workspace_key(&cwd).len(), 8);
    }

    #[test]
    fn prepare_creates_directory_and_index() {
        let root = std::env::temp_dir().join(format!("oharness-sessions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let cwd = std::env::temp_dir();
        let directory = prepare(&root, &cwd).expect("应创建成功");
        assert!(directory.is_dir());
        assert!(root.join("workspaces.json").is_file());
    }

    #[test]
    fn legacy_sessions_are_copied_once() {
        let root = std::env::temp_dir().join(format!("oharness-legacy-{}", std::process::id()));
        let cwd = root.join("project");
        let legacy = cwd.join(".oharness").join("sessions");
        std::fs::create_dir_all(&legacy).expect("旧目录应可创建");
        std::fs::write(legacy.join("s1.jsonl"), "{}\n").expect("写会话应成功");

        let moved = migrate_legacy(&root, &cwd).expect("迁移应成功");
        assert_eq!(moved, 1);
        assert!(legacy.join("s1.jsonl").is_file(), "原文件应保留");
        assert!(legacy.join(".migrated").is_file());

        let again = migrate_legacy(&root, &cwd).expect("重复迁移应成功");
        assert_eq!(again, 0);
    }
}
