//! 四个内置工具的定义。
//!
//! 名称、描述与参数 schema 逐字取自 Pi 的实际请求体（MIT，见 THIRD_PARTY_NOTICES.md）。
//! 关键形状：对象一律 `additionalProperties: false`；可选参数以
//! `anyOf: [<类型>, {"type":"null"}]` 表达，并列入 `required`；工具带 `strict: true`。

use serde_json::{Value, json};

/// 截断行数上限，与 Pi 的 `DEFAULT_MAX_LINES` 一致。
pub const DEFAULT_MAX_LINES: usize = 2000;

/// 截断字节上限，与 Pi 的 `DEFAULT_MAX_BYTES` 一致。
pub const DEFAULT_MAX_BYTES: usize = 50 * 1024;

/// 一个工具的对外定义。
///
/// 名字与描述用 `String`：内置工具是静态文本，MCP 工具的名字来自运行时探测。
#[derive(Clone)]
pub struct ToolDefinition {
    /// 工具名。
    pub name: String,
    /// 工具描述，进入请求的 `description` 字段。
    pub description: String,
    /// 参数 schema。
    pub parameters: Value,
}

/// 按 Pi 的默认顺序返回四个工具。parity 基线以此为准，不随预设变化。
pub fn builtin_tools() -> Vec<ToolDefinition> {
    vec![read_tool(), bash_tool(), edit_tool(), write_tool()]
}

/// 内置工具的装配顺序；扩展工具（`skill`、MCP）排在后面。
pub const ORDER: [&str; 5] = ["read", "bash", "edit", "write", "skill"];

/// 按白名单装配工具定义。
///
/// 顺序固定为 [`ORDER`]，与预设里的书写顺序无关：前缀必须确定，否则缓存失效。
/// 扩展工具（MCP）由调用方按名字排好序后传进来，追加在最后。
/// @param names 预设允许的内置工具名。
/// @param extra 额外工具定义（MCP）。
pub fn assemble_tools(names: &[&str], extra: &[ToolDefinition]) -> Vec<ToolDefinition> {
    let all = builtin_tools();
    let mut out: Vec<ToolDefinition> = Vec::new();
    for name in ORDER {
        if !names.contains(&name) {
            continue;
        }
        match name {
            "skill" => out.push(skill_tool()),
            _ => {
                if let Some(tool) = all.iter().find(|tool| tool.name == name) {
                    out.push(tool.clone());
                }
            }
        }
    }
    out.extend(extra.iter().cloned());
    out
}

/// skill 工具：按名字加载一个技能的正文。
///
/// 只在预设显式允许时才装配；`standard` 现在也允许它（技能是模型可自加载的一维），
/// 因此 parity 基线的四工具装配只在「快照为空的老会话」上成立。
pub fn skill_tool() -> ToolDefinition {
    ToolDefinition {
        name: "skill".to_string(),
        description: "Load a skill's instructions by name. A skill is a short procedural guide stored as SKILL.md in the skills directory; call this when the request names a skill or matches one you know exists.".to_string(),
        parameters: json!({
            "type": "object",
            "required": ["name"],
            "properties": {
                "name": { "type": "string", "description": "Skill name, lowercase letters, digits and hyphens" }
            },
            "additionalProperties": false
        }),
    }
}

/// 可选数值参数：`anyOf: [number, null]`。
fn optional_number(description: &str) -> Value {
    json!({
        "anyOf": [
            { "type": "number", "description": description },
            { "type": "null" }
        ]
    })
}

/// read 工具：按行读取文件，支持图片。
fn read_tool() -> ToolDefinition {
    ToolDefinition {
        name: "read".to_string(),
        description: "Read the contents of a file. Supports text files and images (jpg, png, gif, webp, bmp). Images are sent as attachments. For text files, output is truncated to 2000 lines or 50KB (whichever is hit first). Use offset/limit for large files. When you need the full file, continue with offset until complete.".to_string(),
        parameters: json!({
            "type": "object",
            "required": ["path", "offset", "limit"],
            "properties": {
                "path": { "type": "string", "description": "Path to the file to read (relative or absolute)" },
                "offset": optional_number("Line number to start reading from (1-indexed)"),
                "limit": optional_number("Maximum number of lines to read")
            },
            "additionalProperties": false
        }),
    }
}

/// bash 工具：执行 shell 命令，输出尾部截断。
fn bash_tool() -> ToolDefinition {
    ToolDefinition {
        name: "bash".to_string(),
        description: "Execute a bash command in the current working directory. Returns stdout and stderr. Output is truncated to last 2000 lines or 50KB (whichever is hit first). If truncated, full output is saved to a temp file. Optionally provide a timeout in seconds.".to_string(),
        parameters: json!({
            "type": "object",
            "required": ["command", "timeout"],
            "properties": {
                "command": { "type": "string", "description": "Shell command to execute" },
                "timeout": optional_number("Timeout in seconds (optional, no default timeout)")
            },
            "additionalProperties": false
        }),
    }
}

/// edit 工具：精确文本替换，一次可提交多处不重叠改动。
fn edit_tool() -> ToolDefinition {
    ToolDefinition {
        name: "edit".to_string(),
        description: "Edit a single file using exact text replacement. Every edits[].oldText must match a unique, non-overlapping region of the original file. If two changes affect the same block or nearby lines, merge them into one edit instead of emitting overlapping edits. Do not include large unchanged regions just to connect distant changes.".to_string(),
        parameters: json!({
            "type": "object",
            "required": ["path", "edits"],
            "properties": {
                "path": { "type": "string", "description": "Path to the file to edit (relative or absolute)" },
                "edits": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "required": ["oldText", "newText"],
                        "properties": {
                            "oldText": { "type": "string", "description": "Exact text for one targeted replacement. It must be unique in the original file and must not overlap with any other edits[].oldText in the same call." },
                            "newText": { "type": "string", "description": "Replacement text for this targeted edit." }
                        },
                        "additionalProperties": false
                    },
                    "description": "One or more targeted replacements. Each edit is matched against the original file, not incrementally. Do not include overlapping or nested edits. If two changes touch the same block or nearby lines, merge them into one edit instead."
                }
            },
            "additionalProperties": false
        }),
    }
}

/// write 工具：新建或整体覆盖文件。
fn write_tool() -> ToolDefinition {
    ToolDefinition {
        name: "write".to_string(),
        description: "Write content to a file. Creates the file if it doesn't exist, overwrites if it does. Automatically creates parent directories.".to_string(),
        parameters: json!({
            "type": "object",
            "required": ["path", "content"],
            "properties": {
                "path": { "type": "string", "description": "Path to the file to write (relative or absolute)" },
                "content": { "type": "string", "description": "Content to write to the file" }
            },
            "additionalProperties": false
        }),
    }
}

/// 渲染成请求体的 `tools` 数组；`strict` 决定是否带严格模式声明。
pub fn render_tools(tools: &[ToolDefinition], strict: bool) -> Value {
    let items: Vec<Value> = tools
        .iter()
        .map(|tool| {
            let mut function = json!({
                "name": tool.name,
                "description": tool.description,
                "parameters": tool.parameters,
            });
            if strict {
                function["strict"] = json!(true);
            }
            json!({ "type": "function", "function": function })
        })
        .collect();
    Value::Array(items)
}

/// 按名称查找工具。
pub fn find_tool<'a>(tools: &'a [ToolDefinition], name: &str) -> Option<&'a ToolDefinition> {
    tools.iter().find(|tool| tool.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 预设白名单决定装配结果，顺序仍按固定表走，与书写顺序无关。
    #[test]
    fn assemble_follows_whitelist_and_fixed_order() {
        let tools = assemble_tools(&["write", "read"], &[]);
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0].name, "read");
        assert_eq!(tools[1].name, "write");

        // standard 预设（四项全开）与 parity 基线的四处工具逐项一致。
        let standard = assemble_tools(&["read", "bash", "edit", "write"], &[]);
        let baseline = builtin_tools();
        assert_eq!(standard.len(), baseline.len());
        for (left, right) in standard.iter().zip(baseline.iter()) {
            assert_eq!(left.name, right.name);
            assert_eq!(left.description, right.description);
        }

        // skill 工具只在预设显式允许时出现。
        assert!(
            assemble_tools(&["read"], &[])
                .iter()
                .all(|tool| tool.name != "skill")
        );
        assert_eq!(
            assemble_tools(&["read", "skill"], &[])
                .last()
                .map(|tool| tool.name.as_str()),
            Some("skill")
        );

        // 扩展工具追加在最后。
        let extra = vec![ToolDefinition {
            name: "mcp__x__y".to_string(),
            description: "扩展".to_string(),
            parameters: json!({ "type": "object" }),
        }];
        let merged = assemble_tools(&["read"], &extra);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[1].name, "mcp__x__y");
    }

    /// 工具顺序必须固定，顺序变化会导致前缀缓存失效。
    #[test]
    fn tool_order_is_fixed() {
        let names: Vec<String> = builtin_tools()
            .iter()
            .map(|tool| tool.name.clone())
            .collect();
        assert_eq!(names, ["read", "bash", "edit", "write"]);
    }

    /// 可选参数必须列入 required 且允许 null，与 provider 的严格模式一致。
    #[test]
    fn optional_parameters_are_nullable_and_required() {
        let tools = builtin_tools();
        let read = find_tool(&tools, "read").expect("存在 read");
        let required = read.parameters.get("required").expect("存在 required");
        assert_eq!(required, &json!(["path", "offset", "limit"]));
        let offset = &read.parameters["properties"]["offset"];
        assert!(offset.get("anyOf").is_some());
    }

    /// 渲染结果必须带 strict 与 additionalProperties。
    #[test]
    fn rendered_tools_are_strict() {
        let rendered = render_tools(&builtin_tools(), true);
        assert_eq!(rendered[0]["function"]["strict"], json!(true));
        assert_eq!(
            rendered[0]["function"]["parameters"]["additionalProperties"],
            json!(false)
        );
    }
}
