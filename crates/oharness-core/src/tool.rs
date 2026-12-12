//! 工具执行。
//!
//! 工具定义（名称、描述、schema）来自 [`crate::tools`]，本模块只负责执行与审批。
//! 输出遵循 Pi 的截断约定：2000 行或 50KB，先到者胜；超限时全文写入临时文件。

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::policy::{Decision, Policy};
use crate::tools::{DEFAULT_MAX_BYTES, DEFAULT_MAX_LINES};

/// 一次工具执行的结果。
pub struct ToolOutcome {
    /// 回给模型的文本。
    pub content: String,
    /// 是否为错误结果。错误同样回给模型，不中断循环。
    pub is_error: bool,
}

impl ToolOutcome {
    /// 成功结果。
    pub fn ok(content: String) -> Self {
        Self {
            content,
            is_error: false,
        }
    }

    /// 错误结果。
    pub fn error(content: String) -> Self {
        Self {
            content,
            is_error: true,
        }
    }
}

/// 工具执行接口。
///
/// 要求 `Send + Sync`：agent 会被放进多线程宿主（HTTP 桥、桌面 IPC）里跑，
/// 工具注册表随 agent 一起跨线程持有。
pub trait Tool: Send + Sync {
    /// 工具名，与定义一致。
    fn name(&self) -> &str;
    /// 执行一次。`cwd` 为工作目录。
    fn execute(&self, input: &Value, cwd: &Path) -> ToolOutcome;
}

/// bash 工具：执行 shell 命令。
pub struct BashTool;

impl Tool for BashTool {
    fn name(&self) -> &str {
        "bash"
    }

    fn execute(&self, input: &Value, cwd: &Path) -> ToolOutcome {
        let Some(command) = input.get("command").and_then(Value::as_str) else {
            return ToolOutcome::error("缺少 command 参数".to_string());
        };
        let timeout = input.get("timeout").and_then(Value::as_f64);
        run_shell(command, cwd, timeout)
    }
}

/// read 工具：按行读取文件。
pub struct ReadTool;

impl Tool for ReadTool {
    fn name(&self) -> &str {
        "read"
    }

    fn execute(&self, input: &Value, cwd: &Path) -> ToolOutcome {
        let Some(path) = input.get("path").and_then(Value::as_str) else {
            return ToolOutcome::error("缺少 path 参数".to_string());
        };
        let target = resolve_path(cwd, path);
        let text = match std::fs::read_to_string(&target) {
            Ok(text) => text,
            Err(error) => return ToolOutcome::error(format!("读取失败 {path}：{error}")),
        };

        let offset = input
            .get("offset")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            .max(1) as usize;
        let limit = input
            .get("limit")
            .and_then(Value::as_u64)
            .map(|value| value as usize);
        let selected: Vec<&str> = text
            .lines()
            .skip(offset - 1)
            .take(limit.unwrap_or(usize::MAX))
            .collect();
        let joined = selected.join("\n");
        let (content, truncated) = truncate_head(&joined, DEFAULT_MAX_LINES, DEFAULT_MAX_BYTES);
        match truncated {
            true => ToolOutcome::ok(format!("{content}\n\n[输出已截断，请用 offset 继续读取]")),
            false => ToolOutcome::ok(content),
        }
    }
}

/// write 工具：新建或整体覆盖文件。
pub struct WriteTool;

impl Tool for WriteTool {
    fn name(&self) -> &str {
        "write"
    }

    fn execute(&self, input: &Value, cwd: &Path) -> ToolOutcome {
        let Some(path) = input.get("path").and_then(Value::as_str) else {
            return ToolOutcome::error("缺少 path 参数".to_string());
        };
        let Some(content) = input.get("content").and_then(Value::as_str) else {
            return ToolOutcome::error("缺少 content 参数".to_string());
        };
        let target = resolve_path(cwd, path);
        if let Some(parent) = target.parent()
            && let Err(error) = std::fs::create_dir_all(parent)
        {
            return ToolOutcome::error(format!("创建目录失败：{error}"));
        }
        match std::fs::write(&target, content) {
            Ok(()) => ToolOutcome::ok(format!("已写入 {path}（{} 字节）", content.len())),
            Err(error) => ToolOutcome::error(format!("写入失败 {path}：{error}")),
        }
    }
}

/// edit 工具：精确文本替换，一次可提交多处不重叠改动。
pub struct EditTool;

impl Tool for EditTool {
    fn name(&self) -> &str {
        "edit"
    }

    fn execute(&self, input: &Value, cwd: &Path) -> ToolOutcome {
        let Some(path) = input.get("path").and_then(Value::as_str) else {
            return ToolOutcome::error("缺少 path 参数".to_string());
        };
        let Some(edits) = input.get("edits").and_then(Value::as_array) else {
            return ToolOutcome::error("缺少 edits 参数".to_string());
        };
        let target = resolve_path(cwd, path);
        let original = match std::fs::read_to_string(&target) {
            Ok(text) => text,
            Err(error) => return ToolOutcome::error(format!("读取失败 {path}：{error}")),
        };

        let mut pairs: Vec<(String, String)> = Vec::new();
        for (index, edit) in edits.iter().enumerate() {
            let old_text = edit
                .get("oldText")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let new_text = edit
                .get("newText")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if old_text.is_empty() {
                return ToolOutcome::error(format!("第 {} 处 edits[].oldText 为空", index + 1));
            }
            pairs.push((old_text.to_string(), new_text.to_string()));
        }

        match apply_edits(&original, &pairs) {
            Ok(updated) => match std::fs::write(&target, &updated) {
                Ok(()) => ToolOutcome::ok(format!("已修改 {path}（{} 处）", pairs.len())),
                Err(error) => ToolOutcome::error(format!("写入失败 {path}：{error}")),
            },
            Err(reason) => ToolOutcome::error(reason),
        }
    }
}

/// 应用多处替换。要求每处唯一命中，且各处不重叠。
pub fn apply_edits(original: &str, edits: &[(String, String)]) -> Result<String, String> {
    let mut ranges: Vec<(usize, usize, &str)> = Vec::new();
    for (index, (old_text, new_text)) in edits.iter().enumerate() {
        let occurrences = original.matches(old_text.as_str()).count();
        if occurrences == 0 {
            return Err(format!(
                "第 {} 处 edits[].oldText 在文件中不存在，请先读取文件确认原文",
                index + 1
            ));
        }
        if occurrences > 1 {
            return Err(format!(
                "第 {} 处 edits[].oldText 出现 {occurrences} 次，不唯一。请扩大匹配上下文",
                index + 1
            ));
        }
        let start = original.find(old_text.as_str()).unwrap_or(0);
        ranges.push((start, start + old_text.len(), new_text.as_str()));
    }

    ranges.sort_by_key(|(start, _, _)| *start);
    for window in ranges.windows(2) {
        if window[0].1 > window[1].0 {
            return Err("edits[] 存在重叠区域，请合并为同一处修改".to_string());
        }
    }

    let mut updated = original.to_string();
    for (start, end, new_text) in ranges.iter().rev() {
        updated.replace_range(*start..*end, new_text);
    }
    Ok(updated)
}

/// 执行命令并按约定截断输出。
fn run_shell(command: &str, cwd: &Path, timeout_seconds: Option<f64>) -> ToolOutcome {
    let mut child = match Command::new("bash")
        .arg("-c")
        .arg(command)
        .current_dir(cwd)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => return ToolOutcome::error(format!("启动命令失败：{error}")),
    };

    let deadline = timeout_seconds.map(|seconds| Instant::now() + Duration::from_secs_f64(seconds));

    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(error) => return ToolOutcome::error(format!("等待命令失败：{error}")),
        }
        if let Some(deadline) = deadline
            && Instant::now() >= deadline
        {
            let _ = child.kill();
            return ToolOutcome::error(format!("命令超时（{timeout_seconds:?} 秒）"));
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    let output = match child.wait_with_output() {
        Ok(output) => output,
        Err(error) => return ToolOutcome::error(format!("读取命令输出失败：{error}")),
    };
    let mut combined = String::from_utf8_lossy(&output.stdout).to_string();
    combined.push_str(&String::from_utf8_lossy(&output.stderr));

    let (truncated, was_truncated) = truncate_tail(&combined, DEFAULT_MAX_LINES, DEFAULT_MAX_BYTES);
    let content = match was_truncated {
        true => {
            let path = save_full_output(&combined);
            format!("{truncated}\n\n[输出已截断，完整输出见 {path}]")
        }
        false => truncated,
    };

    match output.status.success() {
        true => ToolOutcome::ok(content),
        false => ToolOutcome::error(content),
    }
}

/// 尾部截断：保留最后若干行，且不超过字节上限。
pub fn truncate_tail(text: &str, max_lines: usize, max_bytes: usize) -> (String, bool) {
    let mut kept: Vec<&str> = text.lines().rev().take(max_lines).collect();
    let mut exceeded = text.lines().count() > max_lines;
    let mut total = 0usize;
    let mut boundary = 0usize;
    for (index, line) in kept.iter().enumerate() {
        total += line.len() + 1;
        if total > max_bytes {
            exceeded = true;
            break;
        }
        boundary = index + 1;
    }
    kept.truncate(boundary);
    kept.reverse();
    (kept.join("\n"), exceeded)
}

/// 头部截断：保留最前若干行，且不超过字节上限。
pub fn truncate_head(text: &str, max_lines: usize, max_bytes: usize) -> (String, bool) {
    let mut total = 0usize;
    let mut kept: Vec<&str> = Vec::new();
    let mut exceeded = false;
    for (index, line) in text.lines().enumerate() {
        if index >= max_lines || total + line.len() + 1 > max_bytes {
            exceeded = true;
            break;
        }
        total += line.len() + 1;
        kept.push(line);
    }
    (kept.join("\n"), exceeded)
}

/// 把完整输出写入临时文件，返回路径。
fn save_full_output(text: &str) -> String {
    let path = std::env::temp_dir().join(format!("oharness-{}.log", crate::event::now_millis()));
    match std::fs::write(&path, text) {
        Ok(()) => path.to_string_lossy().to_string(),
        Err(error) => format!("<保存失败：{error}>"),
    }
}

/// 解析路径：相对路径基于工作目录。
fn resolve_path(cwd: &Path, path: &str) -> PathBuf {
    let candidate = PathBuf::from(path);
    match candidate.is_absolute() {
        true => candidate,
        false => cwd.join(candidate),
    }
}

/// 工具注册表，带审批。
pub struct ToolRegistry {
    tools: Vec<Box<dyn Tool>>,
    policy: Policy,
}

/// MCP 工具：把调用转给对应的服务器。
pub struct McpTool {
    /// 服务器名。
    server: String,
    /// 请求体里的工具名（`mcp__server__tool`）。
    name: String,
    /// 服务器上的原始工具名。
    tool: String,
    /// 用户根目录。
    home: PathBuf,
    /// 工作目录，用于解析项目级 `mcp.json`。
    cwd: PathBuf,
}

impl Tool for McpTool {
    fn name(&self) -> &str {
        &self.name
    }

    fn execute(&self, input: &Value, _cwd: &Path) -> ToolOutcome {
        let config = crate::capabilities::mcp::load(&self.home, Some(&self.cwd));
        let entry = match config.servers.iter().find(|item| item.name == self.server) {
            Some(value) => value,
            None => {
                return ToolOutcome::error(format!("MCP 服务器已不存在：{}", self.server));
            }
        };
        match crate::capabilities::mcp_client::call(entry, &self.home, &self.tool, input) {
            Ok(text) => ToolOutcome::ok(text),
            Err(error) => ToolOutcome::error(format!("MCP 调用失败（{}）：{error}", self.server)),
        }
    }
}

/// skill 工具：按名字读技能正文。
pub struct SkillTool {
    /// 用户根目录，技能从这里扫描。
    home: PathBuf,
}

impl Tool for SkillTool {
    fn name(&self) -> &str {
        "skill"
    }

    fn execute(&self, input: &Value, cwd: &Path) -> ToolOutcome {
        let Some(name) = input.get("name").and_then(Value::as_str) else {
            return ToolOutcome::error("缺少 name 参数".to_string());
        };
        match crate::capabilities::skills::body(&self.home, Some(cwd), name) {
            Ok(text) => ToolOutcome::ok(text),
            Err(error) => ToolOutcome::error(error),
        }
    }
}

impl ToolRegistry {
    /// 按策略注册四个内置工具。
    pub fn new(policy: Policy) -> Self {
        Self::for_preset(policy, &[], Path::new(""), &[])
    }

    /// 按预设的工具白名单注册。
    ///
    /// 白名单为空时挂四个内置工具；顺序固定为 [`crate::tools::ORDER`]。
    /// @param policy 审批规则。
    /// @param names 预设允许的内置工具名。
    /// @param home 用户根目录，`skill` 工具从这里读技能。
    /// @param mcp 冻结的 MCP 工具快照。
    pub fn for_preset(
        policy: Policy,
        names: &[&str],
        home: &Path,
        mcp: &[crate::capabilities::mcp::ToolSchema],
    ) -> Self {
        let allowed = |name: &str| names.is_empty() || names.contains(&name);
        let mut tools: Vec<Box<dyn Tool>> = Vec::new();
        for name in crate::tools::ORDER {
            if !allowed(name) {
                continue;
            }
            match name {
                "read" => tools.push(Box::new(ReadTool)),
                "bash" => tools.push(Box::new(BashTool)),
                "edit" => tools.push(Box::new(EditTool)),
                "write" => tools.push(Box::new(WriteTool)),
                "skill" => tools.push(Box::new(SkillTool {
                    home: home.to_path_buf(),
                })),
                _ => {}
            }
        }
        for entry in mcp {
            tools.push(Box::new(McpTool {
                server: entry.server.clone(),
                name: entry.name.clone(),
                tool: entry.tool.clone(),
                home: home.to_path_buf(),
                cwd: std::env::current_dir().unwrap_or_default(),
            }));
        }
        Self { tools, policy }
    }

    /// 全部放行的注册表。仅用于成本对照实验。
    pub fn permissive() -> Self {
        Self::new(Policy::permissive())
    }

    /// 执行指定工具。审批未通过时直接返回错误结果。
    pub fn execute(&self, name: &str, input: &Value, cwd: &Path) -> ToolOutcome {
        if let Decision::Deny(reason) = self.policy.decide(name, input) {
            return ToolOutcome::error(reason);
        }
        match self.tools.iter().find(|tool| tool.name() == name) {
            Some(tool) => tool.execute(input, cwd),
            None => ToolOutcome::error(format!("未知工具：{name}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// MCP 工具：装配后能调用到「服务器」，名字用 `mcp__` 前缀。
    #[test]
    fn mcp_tool_calls_server() {
        let home = std::env::temp_dir().join(format!(
            "oharness-tool-mcp-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|value| value.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&home).expect("建目录");
        let server = r#"while IFS= read -r line; do
  case "$line" in
    *initialize*) printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"serverInfo":{"name":"fake"},"capabilities":{}}}' ;;
    *tools/call*) printf '%s\n' '{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"ok from mcp"}]}}' ;;
  esac
done"#;
        let body = json!({
            "mcpServers": {
                "fake": { "command": "sh", "args": ["-c", server] }
            }
        });
        std::fs::write(home.join("mcp.json"), body.to_string()).expect("写 mcp.json");

        let schemas = vec![crate::capabilities::mcp::ToolSchema {
            server: "fake".to_string(),
            tool: "echo".to_string(),
            name: crate::capabilities::mcp::tool_name("fake", "echo"),
            description: "回声".to_string(),
            schema: json!({ "type": "object" }),
        }];
        let registry = ToolRegistry::for_preset(Policy::permissive(), &["read"], &home, &schemas);
        let outcome = registry.execute("mcp__fake__echo", &json!({ "q": "hi" }), &home);
        assert!(!outcome.is_error, "错误：{}", outcome.content);
        assert_eq!(outcome.content, "ok from mcp");
    }

    /// 短输出不截断。
    #[test]
    fn short_output_is_kept() {
        let (text, truncated) = truncate_tail("a\nb\nc", 10, 100);
        assert!(!truncated);
        assert_eq!(text, "a\nb\nc");
    }

    /// 超行数时保留尾部。
    #[test]
    fn long_output_keeps_tail() {
        let (text, truncated) = truncate_tail("1\n2\n3\n4\n5", 2, 100);
        assert!(truncated);
        assert_eq!(text, "4\n5");
    }

    /// 头部截断保留开头。
    #[test]
    fn head_truncation_keeps_front() {
        let (text, truncated) = truncate_head("1\n2\n3\n4", 2, 100);
        assert!(truncated);
        assert_eq!(text, "1\n2");
    }

    /// bash 工具能执行命令。
    #[test]
    fn bash_runs_command() {
        let outcome = BashTool.execute(&json!({"command": "echo hello"}), Path::new("/tmp"));
        assert!(!outcome.is_error);
        assert!(outcome.content.contains("hello"));
    }

    /// 写入后可读回。
    #[test]
    fn write_then_read() {
        let directory = std::env::temp_dir().join("oharness-test-tools");
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("建目录");
        let write = WriteTool.execute(
            &json!({"path": "a.txt", "content": "第一行\n第二行"}),
            &directory,
        );
        assert!(!write.is_error);
        let read = ReadTool.execute(&json!({"path": "a.txt", "offset": 2}), &directory);
        assert_eq!(read.content, "第二行");
    }

    /// 不唯一的 oldText 必须拒绝。
    #[test]
    fn duplicate_old_text_is_rejected() {
        let result = apply_edits("aa\naa\n", &[("aa".to_string(), "bb".to_string())]);
        assert!(result.is_err());
    }

    /// 不存在的 oldText 必须拒绝。
    #[test]
    fn missing_old_text_is_rejected() {
        let result = apply_edits("abc", &[("zzz".to_string(), "y".to_string())]);
        assert!(result.is_err());
    }

    /// 多处修改按原文位置应用。
    #[test]
    fn multiple_edits_apply() {
        let result = apply_edits(
            "alpha beta gamma",
            &[
                ("gamma".to_string(), "G".to_string()),
                ("alpha".to_string(), "A".to_string()),
            ],
        )
        .expect("应用成功");
        assert_eq!(result, "A beta G");
    }

    /// 重叠修改必须拒绝。
    #[test]
    fn overlapping_edits_are_rejected() {
        let result = apply_edits(
            "abcdef",
            &[
                ("abc".to_string(), "x".to_string()),
                ("bcd".to_string(), "y".to_string()),
            ],
        );
        assert!(result.is_err());
    }

    /// 默认策略下写工具被拒绝。
    #[test]
    fn read_only_policy_blocks_write() {
        let registry = ToolRegistry::new(Policy::read_only());
        let outcome = registry.execute(
            "write",
            &json!({"path": "x.txt", "content": "1"}),
            Path::new("/tmp"),
        );
        assert!(outcome.is_error);
    }

    /// 全放行策略下同一调用成功。
    #[test]
    fn permissive_policy_allows_write() {
        let directory = std::env::temp_dir().join("oharness-test-permissive");
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("建目录");
        let registry = ToolRegistry::permissive();
        let outcome = registry.execute(
            "write",
            &json!({"path": "x.txt", "content": "1"}),
            &directory,
        );
        assert!(!outcome.is_error);
    }
}
