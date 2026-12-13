//! 能力层：技能、MCP 服务器与预设。
//!
//! 三者全部以文件为真相（见 `docs/spec/capabilities.md`），数据库只装配置与会话索引。
//! 本模块负责路径约定、扫描、内置物化与配置解析，不含装配进请求的部分。

pub mod builtin;
pub mod frontmatter;
pub mod mcp;
pub mod mcp_client;
pub mod paths;
pub mod presets;
pub mod skills;

use std::path::Path;
use std::path::PathBuf;

use sha2::Digest;
use sha2::Sha256;

/// 计算一个文件或目录的内容摘要。
///
/// 目录按相对路径排序后逐个摘要，`\.seed\.json` 与 `.builtin.json` 这类标记文件不参与，
/// 避免「记录摘要」本身改变摘要。
/// @param path 文件或目录。
/// @returns 十六进制摘要；读失败时返回错误。
pub fn digest_of(path: &Path) -> Result<String, String> {
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    if path.is_dir() {
        collect(path, path, &mut files)?;
    } else if path.is_file() {
        let body = std::fs::read(path)
            .map_err(|error| format!("读失败（{}）：{error}", path.display()))?;
        files.push((String::new(), body));
    } else {
        return Err(format!("路径不存在：{}", path.display()));
    }
    files.sort_by(|left, right| left.0.cmp(&right.0));
    let mut hasher = Sha256::new();
    for (name, body) in files {
        hasher.update(name.as_bytes());
        hasher.update([0u8]);
        hasher.update(&body);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// 递归收集目录下的文件内容，跳过标记文件与隐藏目录。
fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|error| format!("读目录失败（{}）：{error}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("读目录项失败（{}）：{error}", dir.display()))?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if SKIPPED.contains(&name.as_str()) {
            continue;
        }
        if path.is_dir() {
            collect(root, &path, out)?;
            continue;
        }
        let relative = path
            .strip_prefix(root)
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or(name);
        let body = std::fs::read(&path)
            .map_err(|error| format!("读失败（{}）：{error}", path.display()))?;
        out.push((relative, body));
    }
    Ok(())
}

/// 不参与摘要的文件与目录名。
const SKIPPED: [&str; 4] = [".builtin.json", ".seed.json", ".DS_Store", "node_modules"];

/// 用户级根目录（`~/.oharness`）。
pub fn home() -> PathBuf {
    crate::config::home()
}

#[cfg(test)]
mod tests {
    use super::builtin;
    use super::mcp;
    use super::paths;
    use super::presets;
    use super::skills;
    use std::path::PathBuf;

    /// 建一个独立的临时根目录。
    fn temp_home(tag: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!("oharness-cap-{tag}-{stamp}"));
        std::fs::create_dir_all(&path).expect("建临时目录");
        path
    }

    #[test]
    fn materialize_writes_then_keeps_user_edits() {
        let home = temp_home("seed");
        let first = builtin::materialize(&home).expect("首次物化");
        assert!(first.created.contains(&"agents/standard.md".to_string()));
        assert!(home.join("agents/standard.md").is_file());
        assert!(home.join("skills/oharness-help/SKILL.md").is_file());

        let second = builtin::materialize(&home).expect("再次物化");
        assert!(second.updated.contains(&"agents/standard.md".to_string()));

        std::fs::write(
            home.join("agents/standard.md"),
            "id = \"standard\"\nname = \"改过的\"\n",
        )
        .expect("改文件");
        let third = builtin::materialize(&home).expect("改后再物化");
        assert!(third.kept.contains(&"agents/standard.md".to_string()));
        let text = std::fs::read_to_string(home.join("agents/standard.md")).expect("读文件");
        assert!(text.contains("改过的"));
        assert!(builtin::user_edited(&home, "agents/standard.md"));
    }

    #[test]
    fn skills_scan_marks_builtin_and_respects_disabled() {
        let home = temp_home("skills");
        builtin::materialize(&home).expect("物化");
        let scan = skills::scan(&home);
        let help = scan
            .skills
            .iter()
            .find(|item| item.name == "oharness-help")
            .expect("找到内置技能");
        assert_eq!(help.source, skills::Source::Builtin);
        assert!(help.model_invocable);

        // 内置 todo 技能：清单协议，不收窄工具。
        let todo = scan
            .skills
            .iter()
            .find(|item| item.name == "todo")
            .expect("内置 todo 技能");
        assert!(todo.model_invocable);
        assert!(todo.tools.is_empty());
        // 计划模式是智能体，不是技能。
        assert!(scan.skills.iter().all(|item| item.name != "plan"));

        skills::set_disabled(&home, &["oharness-help".to_string()]).expect("写停用");
        let scan = skills::scan(&home);
        let help = scan
            .skills
            .iter()
            .find(|item| item.name == "oharness-help")
            .expect("停用后仍可见");
        assert!(help.disabled);
    }

    #[test]
    fn invalid_skill_name_is_reported() {
        let home = temp_home("badname");
        let dir = paths::skills(&home).join("Bad_Name");
        std::fs::create_dir_all(&dir).expect("建目录");
        std::fs::write(
            dir.join("SKILL.md"),
            "---\nname: Bad_Name\ndescription: x\n---\n正文\n",
        )
        .expect("写技能");
        let scan = skills::scan(&home);
        assert!(scan.skills.is_empty());
        assert!(
            scan.diagnostics
                .iter()
                .any(|line| line.contains("小写字母"))
        );
    }

    #[test]
    fn presets_load_and_validate() {
        let home = temp_home("presets");
        builtin::materialize(&home).expect("物化");
        let table = presets::load(&home);
        let standard = table.get("standard").expect("标准预设");
        assert!(standard.usable());
        assert_eq!(standard.tools.len(), 5);
        assert_eq!(standard.source, skills::Source::Builtin);
        // 两个内置智能体：标准与计划；计划不再是一个技能。
        let plan = table.get("plan").expect("计划智能体");
        assert!(plan.usable());
        assert_eq!(plan.tools, vec!["read".to_string(), "skill".to_string()]);
        assert!(!plan.prompt_section.is_empty());

        std::fs::write(
            home.join("agents/broken.md"),
            "---\ndescription: 坏\nmode: subagent\n---\n",
        )
        .expect("写坏智能体");
        let table = presets::load(&home);
        let broken = table.get("broken").expect("坏智能体仍列出");
        assert!(!broken.usable());
        assert!(
            broken
                .error
                .clone()
                .unwrap_or_default()
                .contains("暂不支持")
        );
    }

    #[test]
    fn mcp_parses_both_transports_and_masks_values() {
        let home = temp_home("mcp");
        let body = r#"{
          "mcpServers": {
            "local": { "command": "npx", "args": ["-y", "server"], "env": { "TOKEN": "$T" } },
            "remote": { "transport": "http", "url": "https://example.com/mcp", "headers": { "Authorization": "Bearer x" }, "enabled": false },
            "bad": { "transport": "sse", "url": "https://example.com/sse" }
          }
        }"#;
        std::fs::write(paths::mcp_file(&home), body).expect("写 mcp.json");
        let config = mcp::load(&home);
        let local = config
            .servers
            .iter()
            .find(|item| item.name == "local")
            .expect("stdio 条目");
        assert_eq!(local.transport, mcp::Transport::Stdio);
        assert!(local.enabled);
        assert_eq!(local.env_names, vec!["TOKEN".to_string()]);
        let remote = config
            .servers
            .iter()
            .find(|item| item.name == "remote")
            .expect("http 条目");
        assert_eq!(remote.transport, mcp::Transport::Http);
        assert!(!remote.enabled);
        assert_eq!(remote.header_names, vec!["Authorization".to_string()]);
        assert!(
            config
                .diagnostics
                .iter()
                .any(|line| line.contains("不支持的传输方式"))
        );
        // 值不得出现在序列化结果里。
        let text = serde_json::to_string(&config.servers).expect("序列化");
        assert!(!text.contains("Bearer x"));
    }
}
