//! 预设：`~/.oharness/presets/<id>.toml`（项目级 `.oharness/presets/` 覆盖同名）。
//!
//! 一个预设 = 工具白名单 + 策略 + 系统提示词追加段。内置三条随程序发布并物化到用户目录，
//! 因此内置预设也能被用户修改。

use std::path::Path;
use std::path::PathBuf;

use serde::Deserialize;
use serde::Serialize;

use super::paths;
use super::skills::Source;

/// 允许出现在预设里的工具名。
pub const TOOLS: [&str; 4] = ["read", "bash", "edit", "write"];

/// 预设文件的原始形状。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Doc {
    /// 预设 id，与文件名一致。
    id: String,
    /// 显示名。
    name: String,
    /// 描述。
    #[serde(default)]
    description: String,
    /// 工具白名单。
    #[serde(default)]
    tools: Vec<String>,
    /// 策略名。
    #[serde(default = "default_policy")]
    policy: String,
    /// 系统提示词追加段。
    #[serde(default)]
    prompt_section: String,
}

/// 缺省策略：工作区内可写。
fn default_policy() -> String {
    "workspace-write".to_string()
}

/// 一个可用的预设。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    /// 预设 id。
    pub id: String,
    /// 显示名。
    pub name: String,
    /// 描述。
    pub description: String,
    /// 工具白名单。
    pub tools: Vec<String>,
    /// 策略名。
    pub policy: String,
    /// 系统提示词追加段。
    pub prompt_section: String,
    /// 来源。
    pub source: Source,
    /// 文件路径。
    pub path: String,
    /// 不可用的原因；为空表示可用。
    pub error: Option<String>,
}

impl Preset {
    /// 是否可用。
    pub fn usable(&self) -> bool {
        self.error.is_none()
    }
}

/// 读出的全部预设。
pub struct Table {
    /// 预设列表，按 id 排序。
    pub presets: Vec<Preset>,
    /// 坏文件与坏字段的原因。
    pub diagnostics: Vec<String>,
}

impl Table {
    /// 按 id 取一个预设。
    pub fn get(&self, id: &str) -> Option<&Preset> {
        self.presets.iter().find(|item| item.id == id)
    }
}

/// 读用户级与项目级预设，同名 id 项目级优先。
/// @param home 用户根目录。
/// @param cwd 工作目录；`None` 表示只读用户级。
pub fn load(home: &Path, cwd: Option<&Path>) -> Table {
    let mut merged: Vec<Preset> = Vec::new();
    let mut diagnostics: Vec<String> = Vec::new();
    let mut roots: Vec<(PathBuf, Source)> = Vec::new();
    if let Some(directory) = cwd {
        roots.push((paths::project_presets(directory), Source::Project));
    }
    roots.push((paths::presets(home), Source::User));
    // 优先级高的先读；同名 id 后到的丢弃。
    for (root, source) in roots {
        for (preset, error) in read_root(home, &root, source) {
            if merged.iter().any(|item| item.id == preset.id) {
                diagnostics.push(format!("{}：同名预设已由更高优先级的来源提供", preset.id));
                continue;
            }
            if let Some(reason) = error {
                diagnostics.push(format!("{}：{reason}", preset.id));
            }
            merged.push(preset);
        }
    }
    merged.sort_by(|left, right| left.id.cmp(&right.id));
    Table {
        presets: merged,
        diagnostics,
    }
}

/// 读一个预设根目录。
fn read_root(home: &Path, root: &Path, source: Source) -> Vec<(Preset, Option<String>)> {
    let entries = match std::fs::read_dir(root) {
        Ok(value) => value,
        Err(_) => return Vec::new(),
    };
    let seed = seed_ids(home, root);
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("toml") {
            continue;
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(value) => value,
            Err(error) => {
                let id = stem(&path);
                out.push((
                    placeholder(&id, source, &path),
                    Some(format!("读失败：{error}")),
                ));
                continue;
            }
        };
        let doc: Doc = match toml::from_str(&text) {
            Ok(value) => value,
            Err(error) => {
                let id = stem(&path);
                out.push((
                    placeholder(&id, source, &path),
                    Some(format!("TOML 解析失败：{error}")),
                ));
                continue;
            }
        };
        let error = validate(&doc, &path);
        let builtin = seed.contains(&doc.id);
        out.push((
            Preset {
                id: doc.id.clone(),
                name: doc.name,
                description: doc.description,
                tools: doc.tools,
                policy: doc.policy,
                prompt_section: doc.prompt_section,
                source: if builtin { Source::Builtin } else { source },
                path: path.to_string_lossy().to_string(),
                error,
            },
            None,
        ));
    }
    out
}

/// 校验预设字段。
fn validate(doc: &Doc, path: &Path) -> Option<String> {
    if !path
        .file_stem()
        .map(|value| value == doc.id.as_str())
        .unwrap_or(false)
    {
        return Some(format!("id 与文件名不一致：{}", doc.id));
    }
    if let Some(unknown) = doc
        .tools
        .iter()
        .find(|name| !TOOLS.contains(&name.as_str()) && !name.starts_with("mcp:"))
    {
        return Some(format!("未知工具：{unknown}"));
    }
    if crate::config::Policy::by_name(&doc.policy).is_none() {
        return Some(format!("未知策略：{}", doc.policy));
    }
    None
}

/// 解析失败时的占位，让界面能显示坏条目。
fn placeholder(id: &str, source: Source, path: &Path) -> Preset {
    Preset {
        id: id.to_string(),
        name: id.to_string(),
        description: String::new(),
        tools: Vec::new(),
        policy: default_policy(),
        prompt_section: String::new(),
        source,
        path: path.to_string_lossy().to_string(),
        error: None,
    }
}

/// 文件名（不含扩展名）。
fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// 读种子记录里的预设 id 集合。
fn seed_ids(home: &Path, root: &Path) -> Vec<String> {
    if root != paths::presets(home) {
        return Vec::new();
    }
    crate::capabilities::builtin::seed_record_ids(home, "presets")
}
