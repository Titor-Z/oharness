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
pub struct ToolDefinition {
    /// 工具名。
    pub name: &'static str,
    /// 工具描述，进入请求的 `description` 字段。
    pub description: &'static str,
    /// 参数 schema。
    pub parameters: Value,
}

/// 按 Pi 的默认顺序返回四个工具。
pub fn builtin_tools() -> Vec<ToolDefinition> {
    vec![read_tool(), bash_tool(), edit_tool(), write_tool()]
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
        name: "read",
        description: "Read the contents of a file. Supports text files and images (jpg, png, gif, webp, bmp). Images are sent as attachments. For text files, output is truncated to 2000 lines or 50KB (whichever is hit first). Use offset/limit for large files. When you need the full file, continue with offset until complete.",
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
        name: "bash",
        description: "Execute a bash command in the current working directory. Returns stdout and stderr. Output is truncated to last 2000 lines or 50KB (whichever is hit first). If truncated, full output is saved to a temp file. Optionally provide a timeout in seconds.",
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
        name: "edit",
        description: "Edit a single file using exact text replacement. Every edits[].oldText must match a unique, non-overlapping region of the original file. If two changes affect the same block or nearby lines, merge them into one edit instead of emitting overlapping edits. Do not include large unchanged regions just to connect distant changes.",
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
        name: "write",
        description: "Write content to a file. Creates the file if it doesn't exist, overwrites if it does. Automatically creates parent directories.",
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

    /// 工具顺序必须固定，顺序变化会导致前缀缓存失效。
    #[test]
    fn tool_order_is_fixed() {
        let names: Vec<&str> = builtin_tools().iter().map(|tool| tool.name).collect();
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
