//! 技能扫描：`<root>/<name>/SKILL.md`。
//!
//! 格式遵循 Agent Skills 规范：目录内 `SKILL.md`，frontmatter 取 `name` / `description` /
//! `disable-model-invocation`。含 `SKILL.md` 的目录即技能根，不再向下递归。

use std::collections::BTreeMap;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;
use std::time::Instant;
use std::time::SystemTime;

use serde::Deserialize;
use serde::Serialize;

use super::paths;

/// 技能来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// 内置（物化到用户目录、带摘要记录）。
    Builtin,
    /// 用户级 `~/.oharness/skills`。
    User,
    /// 项目级 `<cwd>/.oharness/skills`。
    Project,
}

impl Source {
    /// 展示名。
    pub fn label(&self) -> &'static str {
        match self {
            Source::Builtin => "内置",
            Source::User => "用户",
            Source::Project => "项目",
        }
    }
}

/// 一个技能。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillEntry {
    /// 技能名（frontmatter 的 `name`，缺失时取目录名）。
    pub name: String,
    /// 一句话描述。
    pub description: String,
    /// `SKILL.md` 的绝对路径。
    pub path: String,
    /// 技能根目录。
    pub base_dir: String,
    /// 来源。
    pub source: Source,
    /// 是否被用户停用。
    pub disabled: bool,
    /// 目录内容摘要。
    pub digest: String,
    /// 是否暴露给模型（`disable-model-invocation: true` 时只对用户开放）。
    pub model_invocable: bool,
    /// 最近修改时间（epoch 秒），供界面排序。
    pub updated_at: u64,
}

/// 一次扫描的结果。
pub struct Scan {
    /// 按优先级去重后的技能。
    pub skills: Vec<SkillEntry>,
    /// 被跳过的条目的原因，供设置页展示。
    pub diagnostics: Vec<String>,
}

/// 索引缓存有效期：窗口内重复查询不重扫目录。
const CACHE_TTL: Duration = Duration::from_secs(15);

/// 缓存条目：根目录组合与时间戳。
struct Cache {
    /// 缓存键（根目录的集合）。
    key: Vec<PathBuf>,
    /// 生成时间。
    at: Instant,
    /// 结果。
    scan: (Vec<SkillEntry>, Vec<String>),
}

/// 进程内缓存；`None` 表示还没扫过或已过期。
static CACHE: std::sync::Mutex<Option<Cache>> = std::sync::Mutex::new(None);

/// 扫描技能：项目级优先于用户级，同名取前者。
/// @param home 用户根目录。
/// @param cwd 工作目录；`None` 表示只有用户级。
/// @returns 技能列表与诊断。
pub fn scan(home: &Path, cwd: Option<&Path>) -> Scan {
    let mut roots: Vec<(PathBuf, Source)> = Vec::new();
    if let Some(directory) = cwd {
        roots.push((paths::project_skills(directory), Source::Project));
    }
    roots.push((paths::skills(home), Source::User));
    let key: Vec<PathBuf> = roots.iter().map(|(path, _)| path.clone()).collect();
    if let Some(cached) = cached(&key) {
        return Scan {
            skills: cached.0,
            diagnostics: cached.1,
        };
    }
    let disabled = disabled_names(home);
    let builtin = super::builtin::seed_record_ids(home, "skills");
    let mut skills: Vec<SkillEntry> = Vec::new();
    let mut diagnostics: Vec<String> = Vec::new();
    for (root, source) in &roots {
        collect_root(
            root,
            *source,
            &disabled,
            &builtin,
            &mut skills,
            &mut diagnostics,
        );
    }
    remember(key, &skills, &diagnostics);
    Scan {
        skills,
        diagnostics,
    }
}

/// 取有效缓存。
fn cached(key: &[PathBuf]) -> Option<(Vec<SkillEntry>, Vec<String>)> {
    let guard = CACHE.lock().ok()?;
    let cache = guard.as_ref()?;
    if cache.key != key || cache.at.elapsed() > CACHE_TTL {
        return None;
    }
    Some(cache.scan.clone())
}

/// 写入缓存。
fn remember(key: Vec<PathBuf>, skills: &[SkillEntry], diagnostics: &[String]) {
    let mut guard = match CACHE.lock() {
        Ok(value) => value,
        Err(poisoned) => poisoned.into_inner(),
    };
    *guard = Some(Cache {
        key,
        at: Instant::now(),
        scan: (skills.to_vec(), diagnostics.to_vec()),
    });
}

/// 清掉缓存，供写操作后立即生效。
pub fn invalidate() {
    let mut guard = match CACHE.lock() {
        Ok(value) => value,
        Err(poisoned) => poisoned.into_inner(),
    };
    *guard = None;
}

/// 扫描一个根目录。
fn collect_root(
    root: &Path,
    source: Source,
    disabled: &[String],
    builtin: &[String],
    out: &mut Vec<SkillEntry>,
    diagnostics: &mut Vec<String>,
) {
    if !root.is_dir() {
        return;
    }
    let mut found: Vec<PathBuf> = Vec::new();
    walk(root, &mut found);
    for directory in found {
        match read_skill(&directory, source, disabled, builtin) {
            Ok(entry) => match out.iter().any(|item| item.name == entry.name) {
                true => diagnostics.push(format!(
                    "{}：同名技能已由更高优先级的来源提供，忽略 {}",
                    entry.name,
                    directory.display()
                )),
                false => out.push(entry),
            },
            Err(error) => diagnostics.push(error),
        }
    }
}

/// 递归找含 `SKILL.md` 的目录；命中的目录不再向下走。
fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    if dir.join("SKILL.md").is_file() {
        out.push(dir.to_path_buf());
        return;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(value) => value,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if !path.is_dir() || name.starts_with('.') || name == "node_modules" {
            continue;
        }
        walk(&path, out);
    }
}

/// 读一个技能目录。
fn read_skill(
    directory: &Path,
    source: Source,
    disabled: &[String],
    builtin: &[String],
) -> Result<SkillEntry, String> {
    let file = directory.join("SKILL.md");
    let text = std::fs::read_to_string(&file)
        .map_err(|error| format!("读失败（{}）：{error}", file.display()))?;
    let (front, _body) = split_frontmatter(&text);
    let fallback = directory
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_default();
    let name = match front.get("name") {
        Some(value) if !value.is_empty() => value.clone(),
        _ => fallback,
    };
    if let Err(reason) = validate_name(&name) {
        return Err(format!("{}：{reason}", file.display()));
    }
    let description = front.get("description").cloned().unwrap_or_default();
    let model_invocable = front
        .get("disable-model-invocation")
        .map(|value| value != "true")
        .unwrap_or(true);
    let updated_at = std::fs::metadata(&file)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|value| value.as_secs())
        .unwrap_or(0);
    let digest = super::digest_of(directory).unwrap_or_default();
    Ok(SkillEntry {
        name: name.clone(),
        description,
        path: file.to_string_lossy().to_string(),
        base_dir: directory.to_string_lossy().to_string(),
        source: match source == Source::User && builtin.iter().any(|item| item == &name) {
            true => Source::Builtin,
            false => source,
        },
        disabled: disabled.iter().any(|item| item == &name),
        digest,
        model_invocable,
        updated_at,
    })
}

/// 按 Agent Skills 规范校验技能名。
fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > 64 {
        return Err(format!("技能名长度必须在 1~64 之间：{name}"));
    }
    if !name
        .chars()
        .all(|item| item.is_ascii_lowercase() || item.is_ascii_digit() || item == '-')
    {
        return Err(format!("技能名只能用小写字母、数字与连字符：{name}"));
    }
    if name.starts_with('-') || name.ends_with('-') || name.contains("--") {
        return Err(format!("技能名不能以连字符开头结尾或有连续连字符：{name}"));
    }
    Ok(())
}

/// 拆 frontmatter 与正文；没有 frontmatter 时返回空表与原文。
fn split_frontmatter(text: &str) -> (BTreeMap<String, String>, &str) {
    let trimmed = text.strip_prefix('\u{feff}').unwrap_or(text);
    if !trimmed.starts_with("---") {
        return (BTreeMap::new(), trimmed);
    }
    let rest = &trimmed[3..];
    let rest = rest.strip_prefix('\r').unwrap_or(rest);
    let rest = rest.strip_prefix('\n').unwrap_or(rest);
    let end = match rest.find("\n---") {
        Some(value) => value,
        None => return (BTreeMap::new(), trimmed),
    };
    let head = &rest[..end];
    let body = rest[end + 4..].trim_start_matches(['\r', '\n']);
    let mut map = BTreeMap::new();
    for line in head.lines() {
        let (key, value) = match line.split_once(':') {
            Some((key, value)) => (key.trim(), value.trim()),
            None => continue,
        };
        if key.is_empty() {
            continue;
        }
        map.insert(key.to_string(), unquote(value));
    }
    (map, body)
}

/// 去掉 YAML 里的成对引号。
fn unquote(value: &str) -> String {
    for quote in ['"', '\''] {
        if value.len() >= 2 && value.starts_with(quote) && value.ends_with(quote) {
            return value[1..value.len() - 1].to_string();
        }
    }
    value.to_string()
}

/// 读启停状态文件；坏文件按「没有停用」处理。
#[derive(Deserialize)]
struct SkillsState {
    /// 被停用的技能名。
    #[serde(default)]
    disabled: Vec<String>,
}

/// 取停用列表。
fn disabled_names(home: &Path) -> Vec<String> {
    let text = match std::fs::read_to_string(paths::skills_state(home)) {
        Ok(value) => value,
        Err(_) => return Vec::new(),
    };
    serde_json::from_str::<SkillsState>(&text)
        .map(|state| state.disabled)
        .unwrap_or_default()
}

/// 写入停用列表。
/// @param home 用户根目录。
/// @param names 要停用的技能名。
pub fn set_disabled(home: &Path, names: &[String]) -> Result<(), String> {
    let path = paths::skills_state(home);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("目录创建失败（{}）：{error}", parent.display()))?;
    }
    let body = serde_json::json!({ "disabled": names });
    let text =
        serde_json::to_string_pretty(&body).map_err(|error| format!("序列化失败：{error}"))?;
    std::fs::write(&path, format!("{text}\n"))
        .map_err(|error| format!("写失败（{}）：{error}", path.display()))?;
    invalidate();
    Ok(())
}

/// 按名字取一个技能（含已停用的，便于查看）。
pub fn find(home: &Path, cwd: Option<&Path>, name: &str) -> Option<SkillEntry> {
    scan(home, cwd)
        .skills
        .into_iter()
        .find(|item| item.name == name)
}

/// 读技能正文（去掉 frontmatter）。
/// @param home 用户根目录。
/// @param cwd 工作目录。
/// @param name 技能名。
pub fn body(home: &Path, cwd: Option<&Path>, name: &str) -> Result<String, String> {
    let entry = find(home, cwd, name).ok_or_else(|| format!("技能不存在：{name}"))?;
    let text = std::fs::read_to_string(&entry.path)
        .map_err(|error| format!("读失败（{}）：{error}", entry.path))?;
    let (_, body) = split_frontmatter(&text);
    Ok(body.to_string())
}
