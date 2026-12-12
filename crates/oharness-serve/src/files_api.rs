//! 引用候选接口：列出工作区内的文件与目录，供 composer 的 `@` 菜单用。
//!
//! 只有一条硬约定：**cwd 必须落在已登记的工作区里**，工作区之外一律拒绝。
//! 枚举优先走 `git ls-files -co --exclude-standard`（天然尊重 `.gitignore`），
//! 非 git 目录回落为有界遍历。路由在 `main.rs`。

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;
use serde_json::json;

use oharness_core::config::Config;

/// 候选条数的缺省上限。
const DEFAULT_LIMIT: usize = 500;
/// 回落遍历的最大深度（相对 cwd）。
const MAX_DEPTH: usize = 8;
/// 回落遍历的扫描上限，防止在巨型目录里卡死。
const SCAN_LIMIT: usize = 20_000;
/// 回落遍历跳过的目录名；`.git` 与常见的产物目录不属于该被引用的内容。
const SKIP_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".venv",
    "__pycache__",
    ".next",
    ".svelte-kit",
];

/// 已登记工作区的规范根路径（符号链接已解开）。
fn roots() -> Result<Vec<PathBuf>, String> {
    let config = Config::load()?;
    Ok(config
        .workspaces
        .iter()
        .map(|entry| {
            let path = PathBuf::from(&entry.path);
            fs::canonicalize(&path).unwrap_or(path)
        })
        .collect())
}

/// cwd 是否落在某个根之内（含根本身）。
fn contained(roots: &[PathBuf], cwd: &Path) -> bool {
    roots
        .iter()
        .any(|root| cwd == root || cwd.starts_with(root))
}

/// 该目录名是否被跳过。
fn skipped(name: &str) -> bool {
    SKIP_DIRS.contains(&name)
}

/// 由文件路径的父级链推出目录集合（`a/b/c.ts` 给出 `a` 与 `a/b`）。
fn parent_dirs(paths: &[String]) -> BTreeSet<String> {
    let mut dirs: BTreeSet<String> = BTreeSet::new();
    for path in paths {
        let mut head: &str = path;
        while let Some(index) = head.rfind('/') {
            head = &head[..index];
            if head.is_empty() {
                break;
            }
            dirs.insert(head.to_string());
        }
    }
    dirs
}

/// 按查询串过滤并按上限截断；返回 (结果, 是否截断)。
fn narrow(
    entries: Vec<(String, &'static str)>,
    query: &str,
    limit: usize,
) -> (Vec<(String, &'static str)>, bool) {
    let needle = query.trim().to_lowercase();
    let mut hits: Vec<(String, &'static str)> = entries
        .into_iter()
        .filter(|(path, _)| needle.is_empty() || path.to_lowercase().contains(&needle))
        .collect();
    hits.sort_by(|left, right| left.0.cmp(&right.0));
    let truncated = hits.len() > limit;
    hits.truncate(limit);
    (hits, truncated)
}

/// git 清单；不是 git 仓库或 git 不可用时给出 None。
fn git_paths(cwd: &Path) -> Option<Vec<String>> {
    let output = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(["ls-files", "-co", "--exclude-standard", "-z"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let paths: Vec<String> = text
        .split('\0')
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect();
    match paths.is_empty() {
        true => None,
        false => Some(paths),
    }
}

/// 有界回落遍历：返回 (相对路径, 是否目录)。
fn walk(cwd: &Path) -> Vec<(String, bool)> {
    let mut found: Vec<(String, bool)> = Vec::new();
    let mut queue: Vec<(PathBuf, String, usize)> = vec![(cwd.to_path_buf(), String::new(), 0)];
    while let Some((dir, prefix, depth)) = queue.pop() {
        if depth > MAX_DEPTH || found.len() >= SCAN_LIMIT {
            continue;
        }
        let Ok(read) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in read.flatten() {
            if found.len() >= SCAN_LIMIT {
                break;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let path = match prefix.is_empty() {
                true => name.clone(),
                false => format!("{prefix}/{name}"),
            };
            let is_dir = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
            if is_dir {
                found.push((path.clone(), true));
                if skipped(&name) {
                    continue;
                }
                queue.push((entry.path(), path, depth + 1));
                continue;
            }
            found.push((path, false));
        }
    }
    found
}

/// 列出候选。
///
/// * `cwd` —— 工作区里的绝对路径，会话的工作目录。
/// * `query` —— 过滤串，空串表示全列。
/// * `limit` —— 条数上限，缺省 500。
pub fn list(cwd: &str, query: &str, limit: Option<usize>) -> Result<Value, String> {
    let raw = PathBuf::from(cwd.trim());
    if !raw.is_absolute() {
        return Err(format!("工作目录必须是绝对路径：{}", raw.display()));
    }
    let base = fs::canonicalize(&raw)
        .map_err(|error| format!("工作目录不存在（{}）：{error}", raw.display()))?;
    if !base.is_dir() {
        return Err(format!("不是目录：{}", base.display()));
    }
    if !contained(&roots()?, &base) {
        return Err(format!("该路径不在已登记的工作区内：{}", base.display()));
    }

    let entries: Vec<(String, &'static str)> = match git_paths(&base) {
        Some(paths) => {
            let dirs = parent_dirs(&paths);
            let mut rows: Vec<(String, &'static str)> =
                paths.into_iter().map(|path| (path, "file")).collect();
            rows.extend(dirs.into_iter().map(|path| (path, "dir")));
            rows
        }
        None => walk(&base)
            .into_iter()
            .map(|(path, is_dir)| match is_dir {
                true => (path, "dir"),
                false => (path, "file"),
            })
            .collect(),
    };

    let (hits, truncated) = narrow(entries, query, limit.unwrap_or(DEFAULT_LIMIT));
    let files: Vec<Value> = hits
        .into_iter()
        .map(|(path, kind)| json!({ "path": path, "kind": kind }))
        .collect();
    Ok(json!({ "files": files, "truncated": truncated }))
}

#[cfg(test)]
mod tests {
    use super::contained;
    use super::narrow;
    use super::parent_dirs;
    use super::skipped;
    use std::path::Path;
    use std::path::PathBuf;

    /// 根外路径一律判为不在工作区内。
    #[test]
    fn contained_rejects_outside_root() {
        let roots = vec![PathBuf::from("/w/one")];
        assert!(contained(&roots, Path::new("/w/one")));
        assert!(contained(&roots, Path::new("/w/one/src")));
        assert!(!contained(&roots, Path::new("/w/one-two")));
        assert!(!contained(&roots, Path::new("/w")));
        assert!(!contained(&roots, Path::new("/etc")));
    }

    /// 目录由文件路径的父级链推出，不含根级空串。
    #[test]
    fn parent_dirs_derive_from_files() {
        let paths = vec!["a/b/c.ts".to_string(), "d.ts".to_string()];
        let dirs = parent_dirs(&paths);
        assert_eq!(
            dirs.iter().cloned().collect::<Vec<_>>(),
            vec!["a".to_string(), "a/b".to_string()]
        );
    }

    /// 过滤大小写不敏感，超上限时截断并给出标记。
    #[test]
    fn narrow_filters_sorts_and_truncates() {
        let entries = vec![
            ("src/b.ts".to_string(), "file"),
            ("SRC/A.ts".to_string(), "file"),
            ("docs/x.md".to_string(), "file"),
        ];
        let (hits, truncated) = narrow(entries.clone(), "src", 10);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].0, "SRC/A.ts");
        assert!(!truncated);

        let (hits, truncated) = narrow(entries.clone(), "", 2);
        assert_eq!(hits.len(), 2);
        assert!(truncated);

        let (hits, _) = narrow(entries, "没有", 10);
        assert!(hits.is_empty());
    }

    /// 噪声目录被跳过。
    #[test]
    fn noise_dirs_are_skipped() {
        assert!(skipped("node_modules"));
        assert!(skipped(".git"));
        assert!(!skipped("src"));
    }
}
