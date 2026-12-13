//! 智能体（原「预设」）：`~/.oharness/agents/<id>.md`。
//!
//! 格式对齐 opencode 的 agent 文件：YAML frontmatter 描述这个人格（`description` /
//! `mode` / `model` / `system` / `permissions` …），正文即追加的系统提示词段。
//! 旧 `presets/<id>.md` 与更早的 `.toml` 仍可读，读到就给一条迁移诊断。

use std::path::Path;
use std::path::PathBuf;

use serde::Serialize;
use serde_norway::Value;

use super::paths;
use super::skills::Source;

/// 允许出现在智能体里的工具名。
pub const TOOLS: [&str; 5] = ["read", "bash", "edit", "write", "skill"];

/// opencode 的 agent 模式；本轮只支持 `primary`。
const MODES: [&str; 3] = ["primary", "subagent", "all"];

/// 一条权限规则，照 opencode 的三段式。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionRule {
    /// 动作，如 `read` / `edit` / `shell` / `skill` / `mcp`。
    pub action: String,
    /// 资源模式（当前只保存，判定留给权限表）。
    pub resource: String,
    /// 效果：`allow` / `deny` / `ask`（`ask` 按 `deny` 处理）。
    pub effect: String,
}

/// 一个可用的智能体。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    /// 智能体 id（文件名派生，`name` 可覆盖）。
    pub id: String,
    /// 显示名（`name` 字段，缺省取 id）。
    pub name: String,
    /// 描述。
    pub description: String,
    /// 模式：`primary`（本轮只接受它）。
    pub mode: String,
    /// 模型：`provider/model` 或 `provider/model#level`；`None` 表示跟随会话。
    pub model: Option<String>,
    /// `system` 字段的追加段。
    pub system: String,
    /// 权限规则，按书写顺序取最后命中。
    pub permissions: Vec<PermissionRule>,
    /// 单轮步数上限（只保存，未接入）。
    pub steps: Option<u32>,
    /// 是否在界面隐藏。
    pub hidden: bool,
    /// 展示色。
    pub color: Option<String>,
    /// 是否停用。
    pub disabled: bool,
    /// 由权限规则派生的工具名，供装配使用。
    pub tools: Vec<String>,
    /// 追加的系统提示词段（正文 + `system`）。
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

/// 读出的全部智能体。
pub struct Table {
    /// 智能体列表，按 id 排序。
    pub presets: Vec<Preset>,
    /// 坏文件与坏字段的原因。
    pub diagnostics: Vec<String>,
}

impl Table {
    /// 按 id 取一个智能体。
    pub fn get(&self, id: &str) -> Option<&Preset> {
        self.presets.iter().find(|item| item.id == id)
    }
}

/// 读全部智能体：`agents/` 为主，`presets/` 是旧目录。
/// @param home 用户根目录（程序保留目录）。
pub fn load(home: &Path) -> Table {
    let mut merged: Vec<Preset> = Vec::new();
    let mut diagnostics: Vec<String> = Vec::new();
    let legacy = paths::presets(home);
    let roots: Vec<(PathBuf, Source)> = vec![
        (paths::agents(home), Source::User),
        (legacy.clone(), Source::User),
    ];
    for (root, source) in roots {
        if root == legacy && !root.is_dir() {
            continue;
        }
        if root == legacy {
            diagnostics.push(format!(
                "旧目录 {} 已改名为 agents/，建议把文件挪过去",
                root.display()
            ));
        }
        for (preset, error) in read_root(home, &root, source) {
            if merged.iter().any(|item| item.id == preset.id) {
                diagnostics.push(format!("{}：同名智能体已由 agents/ 提供", preset.id));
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

/// 读一个目录；`.toml` 是旧格式先读，`.md` 后读并覆盖同名 id。
fn read_root(home: &Path, root: &Path, source: Source) -> Vec<(Preset, Option<String>)> {
    let entries = match std::fs::read_dir(root) {
        Ok(value) => value,
        Err(_) => return Vec::new(),
    };
    let seed = seed_ids(home, root);
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .filter(|path| matches!(extension(path).as_deref(), Some("toml" | "md")))
        .collect();
    paths.sort_by_key(|path| extension(path).as_deref() == Some("md"));
    let mut out: Vec<(Preset, Option<String>)> = Vec::new();
    for path in paths {
        let (preset, error) = read_one(&path, source, &seed);
        match out.iter().position(|(item, _)| item.id == preset.id) {
            Some(index) => out[index] = (preset, error),
            None => out.push((preset, error)),
        }
    }
    out
}

/// 读一个文件；失败时返回带原因的占位项。
fn read_one(path: &Path, source: Source, seed: &[String]) -> (Preset, Option<String>) {
    let fallback_id = stem(path);
    let text = match std::fs::read_to_string(path) {
        Ok(value) => value,
        Err(error) => {
            return (
                placeholder(&fallback_id, source, path),
                Some(format!("读失败：{error}")),
            );
        }
    };
    let mut migrated = false;
    let mut doc = match extension(path).as_deref() {
        Some("md") => match doc_from_markdown(&fallback_id, &text, &mut migrated) {
            Ok(value) => value,
            Err(error) => return (placeholder(&fallback_id, source, path), Some(error)),
        },
        _ => match toml::from_str::<LegacyDoc>(&text) {
            Ok(value) => {
                migrated = true;
                doc_from_legacy(value)
            }
            Err(error) => {
                return (
                    placeholder(&fallback_id, source, path),
                    Some(format!("TOML 解析失败：{error}")),
                );
            }
        },
    };
    if doc.id.is_empty() {
        doc.id = fallback_id;
    }
    let mut error = validate(&doc, path);
    if error.is_none() && migrated {
        error = None;
    }
    let notes = if migrated {
        Some("旧格式（tools/policy 列表）已按权限规则读入，建议迁移到 opencode 形状".to_string())
    } else {
        None
    };
    let builtin = seed.contains(&doc.id);
    let tools = tools_of(&doc);
    let prompt_section = join_sections(&doc.body, &doc.system);
    (
        Preset {
            id: doc.id.clone(),
            name: match doc.name.is_empty() {
                true => doc.id.clone(),
                false => doc.name,
            },
            description: doc.description,
            mode: doc.mode,
            model: doc.model,
            system: doc.system.clone(),
            permissions: doc.permissions.clone(),
            steps: doc.steps,
            hidden: doc.hidden,
            color: doc.color,
            disabled: doc.disabled,
            tools,
            prompt_section,
            source: match builtin {
                true => Source::Builtin,
                false => source,
            },
            path: path.to_string_lossy().to_string(),
            error,
        },
        notes,
    )
}

/// 解析后的文档（字段已归一）。
struct Doc {
    id: String,
    name: String,
    description: String,
    mode: String,
    model: Option<String>,
    system: String,
    permissions: Vec<PermissionRule>,
    steps: Option<u32>,
    hidden: bool,
    color: Option<String>,
    disabled: bool,
    body: String,
}

/// 旧 TOML 形状。
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyDoc {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    tools: Vec<String>,
    #[serde(default)]
    prompt_section: String,
}

/// 旧 TOML → 新形状（旧 `tools` 列表译成 allow 规则）。
fn doc_from_legacy(doc: LegacyDoc) -> Doc {
    let permissions = doc
        .tools
        .iter()
        .map(|tool| PermissionRule {
            action: action_of(tool).to_string(),
            resource: "*".to_string(),
            effect: "allow".to_string(),
        })
        .collect();
    Doc {
        id: doc.id,
        name: doc.name,
        description: doc.description,
        mode: "primary".to_string(),
        model: None,
        system: String::new(),
        permissions,
        steps: None,
        hidden: false,
        color: None,
        disabled: false,
        body: doc.prompt_section,
    }
}

/// 从 Markdown frontmatter 构造文档；正文即提示词段。
fn doc_from_markdown(fallback_id: &str, text: &str, migrated: &mut bool) -> Result<Doc, String> {
    let document = super::frontmatter::split(text)?;
    let fields = document.fields;
    if fields.is_empty() {
        return Err("缺少 YAML frontmatter".to_string());
    }
    // 旧字段与未实现的字段：读到就记一条迁移提示，不阻断。
    for key in ["policy", "allow", "deny", "promptSection"] {
        if fields.contains_key(key) {
            *migrated = true;
        }
    }
    let text = |key: &str| fields.get(key).and_then(super::frontmatter::text);
    let id = match text("name") {
        Some(value) if !value.is_empty() => value,
        _ => match text("id") {
            Some(value) if !value.is_empty() => value,
            _ => fallback_id.to_string(),
        },
    };
    let permissions = match fields.get("permissions") {
        Some(Value::Sequence(items)) => items.iter().filter_map(rule_of).collect(),
        Some(_) => return Err("permissions 必须是规则数组".to_string()),
        None => legacy_permissions(&fields),
    };
    Ok(Doc {
        id,
        name: text("name").unwrap_or_default(),
        description: text("description").unwrap_or_default(),
        mode: text("mode").unwrap_or_else(|| "primary".to_string()),
        model: text("model").filter(|value| !value.is_empty()),
        system: text("system").unwrap_or_default(),
        permissions,
        steps: fields
            .get("steps")
            .and_then(super::frontmatter::text)
            .and_then(|value| value.parse::<u32>().ok()),
        hidden: flag(&fields, "hidden"),
        color: text("color"),
        disabled: flag(&fields, "disabled"),
        body: document.body.trim().to_string(),
    })
}

/// 旧写法：`tools` 逗号串 + `policy` / `allow` / `deny`。
fn legacy_permissions(fields: &std::collections::BTreeMap<String, Value>) -> Vec<PermissionRule> {
    let mut out: Vec<PermissionRule> = fields
        .get("tools")
        .map(super::frontmatter::list)
        .unwrap_or_default()
        .iter()
        .map(|tool| PermissionRule {
            action: action_of(tool).to_string(),
            resource: "*".to_string(),
            effect: "allow".to_string(),
        })
        .collect();
    for name in fields
        .get("deny")
        .map(super::frontmatter::list)
        .unwrap_or_default()
    {
        out.push(PermissionRule {
            action: action_of(&name).to_string(),
            resource: "*".to_string(),
            effect: "deny".to_string(),
        });
    }
    out
}

/// 读一条权限规则；形状不对时忽略。
fn rule_of(value: &Value) -> Option<PermissionRule> {
    let map = value.as_mapping()?;
    let get = |key: &str| {
        map.get(Value::String(key.to_string()))
            .and_then(super::frontmatter::text)
    };
    Some(PermissionRule {
        action: get("action")?,
        resource: get("resource").unwrap_or_else(|| "*".to_string()),
        effect: get("effect").unwrap_or_else(|| "deny".to_string()),
    })
}

/// 读布尔字段；非布尔时按 false。
fn flag(fields: &std::collections::BTreeMap<String, Value>, key: &str) -> bool {
    match fields.get(key) {
        Some(Value::Bool(value)) => *value,
        Some(other) => super::frontmatter::text(other).as_deref() == Some("true"),
        None => false,
    }
}

/// 工具名 → 权限动作。
fn action_of(tool: &str) -> &str {
    match tool {
        "bash" => "shell",
        "write" => "edit",
        "read" => "read",
        "edit" => "edit",
        "skill" => "skill",
        other => other,
    }
}

/// 权限动作 → 工具名（一个动作可能对应多个工具）。
fn tools_of_action(action: &str) -> &'static [&'static str] {
    match action {
        "read" => &["read"],
        "edit" => &["edit", "write"],
        "shell" => &["bash"],
        "skill" => &["skill"],
        _ => &[],
    }
}

/// 由权限规则派生工具名：按顺序取最后一条命中该动作的规则。
fn tools_of(doc: &Doc) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for tool in TOOLS {
        let action = action_of(tool);
        let effect = doc
            .permissions
            .iter()
            .rev()
            .find(|rule| rule.action == action)
            .map(|rule| rule.effect.as_str());
        if effect == Some("allow") {
            out.push(tool.to_string());
        }
    }
    out
}

/// 正文与 `system` 都是追加段：正文在前。
fn join_sections(body: &str, system: &str) -> String {
    match (body.is_empty(), system.is_empty()) {
        (true, true) => String::new(),
        (false, true) => body.to_string(),
        (true, false) => system.to_string(),
        (false, false) => format!("{body}\n\n{system}"),
    }
}

/// 校验字段。
fn validate(doc: &Doc, path: &Path) -> Option<String> {
    if !MODES.contains(&doc.mode.as_str()) {
        return Some(format!("未知 mode：{}（可选 primary）", doc.mode));
    }
    if doc.mode != "primary" {
        return Some(format!("mode: {} 暂不支持（只有 primary 可用）", doc.mode));
    }
    if let Some(model) = &doc.model
        && model != "default"
        && !model.contains('/')
    {
        return Some(format!("model 必须写成 provider/model：{model}"));
    }
    if let Some(bad) = doc
        .permissions
        .iter()
        .find(|rule| !matches!(rule.effect.as_str(), "allow" | "deny" | "ask"))
    {
        return Some(format!("未知 effect：{}", bad.effect));
    }
    if !path
        .file_stem()
        .map(|value| value == doc.id.as_str())
        .unwrap_or(false)
        && doc.name.is_empty()
    {
        return Some(format!("id 与文件名不一致：{}", doc.id));
    }
    None
}

/// 解析失败时的占位，让界面能显示坏条目。
fn placeholder(id: &str, source: Source, path: &Path) -> Preset {
    Preset {
        id: id.to_string(),
        name: id.to_string(),
        description: String::new(),
        mode: "primary".to_string(),
        model: None,
        system: String::new(),
        permissions: Vec::new(),
        steps: None,
        hidden: false,
        color: None,
        disabled: false,
        tools: Vec::new(),
        prompt_section: String::new(),
        source,
        path: path.to_string_lossy().to_string(),
        error: Some("解析失败".to_string()),
    }
}

/// 文件扩展名。
fn extension(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_string())
}

/// 文件名（不含扩展名）。
fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// 读种子记录里的智能体 id 集合；旧目录的种子也算内置。
fn seed_ids(home: &Path, root: &Path) -> Vec<String> {
    let scope = if root == paths::agents(home) {
        "agents"
    } else {
        "presets"
    };
    crate::capabilities::builtin::seed_record_ids(home, scope)
}

/// 权限动作对应的工具集，供界面展示。
pub fn tools_for_action(action: &str) -> &'static [&'static str] {
    tools_of_action(action)
}
