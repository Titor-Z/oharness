//! Pi 系统提示词复现。
//!
//! 文本、分段顺序与拼接方式逐字取自 Pi（MIT，见 THIRD_PARTY_NOTICES.md）。
//! 目的是让 `parity` 轨的请求体与 Pi 一致，因此本模块不做任何措辞改写。

/// 四工具默认集合下的固定 preamble 文本。
const PREAMBLE: &str = "You are a coding assistant running inside pi, a coding agent harness. Help users inspect files, run commands, and modify code.";

/// 工具顺序，与 Pi 的默认工具选择顺序一致。
pub const TOOL_ORDER: [&str; 4] = ["read", "bash", "edit", "write"];

/// 工具在 tools 分段中的一行摘要。
const TOOL_SNIPPETS: [(&str, &str); 4] = [
    ("read", "Read file contents"),
    ("bash", "Execute bash commands (ls, grep, find, etc.)"),
    (
        "edit",
        "Make precise file edits with exact text replacement, including multiple disjoint edits in one call",
    ),
    ("write", "Create or overwrite files"),
];

/// 各工具贡献的 rules 条目。
const TOOL_GUIDELINES: [(&str, &[&str]); 4] = [
    (
        "read",
        &["Use read to examine files instead of cat or sed."],
    ),
    (
        "bash",
        &["You can inspect PI_* environment variables for current model and session details."],
    ),
    (
        "edit",
        &[
            "Use edit for targeted changes. Batch changes to one file in a single call.",
            "Each edits[].oldText must exactly and uniquely match the original file. Keep matches short and non-overlapping; merge nearby changes without including large unchanged regions.",
        ],
    ),
    (
        "write",
        &["Use write only for new files or complete rewrites."],
    ),
];

/// 固定追加在 rules 末尾的两条。
const TRAILING_RULES: [&str; 2] = [
    "Be concise in your responses",
    "Show file paths clearly when working with files",
];

/// 仅当只挂 bash 而未挂 grep/find/ls 时追加的规则。
const BASH_ONLY_RULE: &str = "Use bash for file operations like ls, rg, find";

/// 分段名称。
pub mod sections {
    /// 无标签前缀段。
    pub const PREAMBLE: &str = "preamble";
    /// 工具列表段。
    pub const TOOLS: &str = "tools";
    /// 行为规则段。
    pub const RULES: &str = "rules";
    /// 预设追加段（预设自带的提示词）。
    pub const PRESET: &str = "preset";
    /// 文档路径段。
    pub const DOCS: &str = "docs";
    /// 当前模型段。
    pub const MODEL: &str = "model";
    /// 工作目录段。
    pub const CWD: &str = "cwd";
}

/// 模型身份，对应 Pi 的 `SystemPromptModel`。
pub struct ModelIdentity {
    /// 模型 ID。
    pub id: String,
    /// 模型展示名。
    pub name: String,
    /// provider 名称。
    pub provider: String,
}

/// Pi 文档路径，对应 Pi 的 Readme / Docs / Examples 三个路径。
pub struct DocsPaths {
    /// 主 README 路径。
    pub readme: String,
    /// 文档目录。
    pub docs: String,
    /// 示例目录。
    pub examples: String,
}

/// 组装系统提示词所需的输入。
pub struct PromptConfig {
    /// 工作目录。
    pub cwd: String,
    /// 文档路径。
    pub docs: DocsPaths,
    /// 可选模型身份。存在时追加 model 段。
    pub model: Option<ModelIdentity>,
    /// 是否包含 docs 段。`gains` 轨的实验开关，默认包含以保持与 Pi 一致。
    pub include_docs: bool,
}

/// 有序分段：名称为标签名，内容为段体。
pub type PromptSections = Vec<(String, String)>;

/// 按 Pi 的顺序组装分段。
///
/// 顺序固定为 preamble、tools、rules、docs、model、cwd。顺序稳定是缓存命中的前提：
/// 任何一次顺序变化都会让前缀缓存整体失效。
pub fn build_sections(config: &PromptConfig) -> PromptSections {
    let mut result: PromptSections = vec![
        (sections::PREAMBLE.to_string(), PREAMBLE.to_string()),
        (sections::TOOLS.to_string(), build_tools_section()),
        (sections::RULES.to_string(), build_rules_section()),
    ];
    if config.include_docs {
        result.push((sections::DOCS.to_string(), build_docs_section(&config.docs)));
    }
    if let Some(model) = &config.model {
        result.push((sections::MODEL.to_string(), render_model(model)));
    }
    result.push((sections::CWD.to_string(), render_cwd(&config.cwd)));
    result
}

/// 渲染段体。preamble 不加标签，其余包成同名标签。
pub fn render_sections(built: &PromptSections) -> String {
    let parts: Vec<String> = built
        .iter()
        .map(|(name, body)| match name.as_str() {
            sections::PREAMBLE => body.clone(),
            other => format!("<{other}>\n{body}\n</{other}>"),
        })
        .filter(|part| !part.is_empty())
        .collect();
    parts.join("\n\n")
}

/// tools 分段：一行一个工具，末尾追加固定提示。
fn build_tools_section() -> String {
    let lines: Vec<String> = TOOL_SNIPPETS
        .iter()
        .map(|(name, snippet)| format!("- {name}: {snippet}"))
        .collect();
    format!("{}\n\nAdditional tools may be available.", lines.join("\n"))
}

/// rules 分段：bash 专有规则、各工具规则、固定两条。
fn build_rules_section() -> String {
    let mut rules: Vec<String> = Vec::new();
    rules.push(BASH_ONLY_RULE.to_string());

    for (name, guidelines) in TOOL_GUIDELINES {
        let selected = TOOL_ORDER.contains(&name);
        if !selected {
            continue;
        }
        for guideline in guidelines {
            rules.push((*guideline).to_string());
        }
    }

    for rule in TRAILING_RULES {
        rules.push(rule.to_string());
    }

    rules
        .iter()
        .map(|rule| format!("- {rule}"))
        .collect::<Vec<String>>()
        .join("\n")
}

/// docs 分段：固定文案加三个路径。
fn build_docs_section(paths: &DocsPaths) -> String {
    [
        "Pi documentation (read only when the user asks about the harness itself, its SDK, extensions, themes, skills, or TUI):".to_string(),
        format!("- Main documentation: {}", paths.readme),
        format!("- Additional docs: {}", paths.docs),
        format!("- Examples: {} (extensions, custom tools, SDK)", paths.examples),
        "- When reading pi docs or examples, resolve docs/... under Additional docs and examples/... under Examples, not the current working directory".to_string(),
        "- When asked about: extensions (docs/extensions.md, examples/extensions/), themes (docs/themes.md), skills (docs/skills.md), prompt templates (docs/prompt-templates.md), TUI components (docs/tui.md), keybindings (docs/keybindings.md), SDK integrations (docs/sdk.md), custom providers (docs/custom-provider.md), adding models (docs/models.md), packages (docs/packages.md), environment variables (docs/environment-variables.md), MCP servers (docs/mcp.md), codemode scripts and non-LLM models such as classifiers and image models (docs/codemode.md)".to_string(),
        "- Before implementing harness changes, read the relevant docs and examples in full, following related cross-references.".to_string(),
    ]
    .join("\n")
}

/// model 分段。名称与 ID 相同时省略 ID。
fn render_model(model: &ModelIdentity) -> String {
    let details = match model.name == model.id {
        true => format!("provider: {}", model.provider),
        false => format!("id: {}, provider: {}", model.id, model.provider),
    };
    format!("You are powered by the model {} ({}).", model.name, details)
}

/// cwd 分段。反斜杠统一为正斜杠，避免 Windows 路径转义。
fn render_cwd(cwd: &str) -> String {
    cwd.replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 测试用配置。
    fn config() -> PromptConfig {
        PromptConfig {
            cwd: "/tmp/work".to_string(),
            docs: DocsPaths {
                readme: "/pi/README.md".to_string(),
                docs: "/pi/docs".to_string(),
                examples: "/pi/examples".to_string(),
            },
            model: None,
            include_docs: true,
        }
    }

    /// 分段顺序必须固定，且 preamble 不带标签。
    #[test]
    fn section_order_is_fixed() {
        let built = build_sections(&config());
        let names: Vec<&str> = built.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["preamble", "tools", "rules", "docs", "cwd"]);
    }

    /// 段之间用两个换行拼接。
    #[test]
    fn sections_are_joined_by_blank_line() {
        let text = render_sections(&build_sections(&config()));
        assert!(text.starts_with(PREAMBLE));
        assert!(text.contains("\n\n<tools>\n"));
    }

    /// rules 的顺序与条数必须稳定。
    #[test]
    fn rules_are_stable() {
        let text = build_rules_section();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 8);
        assert_eq!(lines[0], "- Use bash for file operations like ls, rg, find");
        assert_eq!(
            lines[7],
            "- Show file paths clearly when working with files"
        );
    }

    /// 名称与 ID 相同时 model 段省略 ID。
    #[test]
    fn model_section_omits_duplicate_id() {
        let model = ModelIdentity {
            id: "deepseek-v4-flash".to_string(),
            name: "deepseek-v4-flash".to_string(),
            provider: "deepseek".to_string(),
        };
        assert_eq!(
            render_model(&model),
            "You are powered by the model deepseek-v4-flash (provider: deepseek)."
        );
    }

    /// cwd 段把反斜杠换成正斜杠。
    #[test]
    fn cwd_normalizes_backslash() {
        assert_eq!(render_cwd(r"C:\work"), "C:/work");
    }
}
