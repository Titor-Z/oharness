//! 能力层的路径约定。
//!
//! 用户级在 `~/.oharness/`，项目级在工作目录的 `.oharness/`，两者同名结构；
//! 优先级 项目 > 用户 > 内置。

use std::path::Path;
use std::path::PathBuf;

/// 用户级技能目录：`~/.oharness/skills`。
pub fn skills(home: &Path) -> PathBuf {
    home.join("skills")
}

/// 用户级智能体目录：`~/.oharness/agents`。
pub fn agents(home: &Path) -> PathBuf {
    home.join("agents")
}

/// 旧智能体目录：`~/.oharness/presets`（只读兼容）。
pub fn presets(home: &Path) -> PathBuf {
    home.join("presets")
}

/// MCP 配置文件：`~/.oharness/mcp.json`。
pub fn mcp_file(home: &Path) -> PathBuf {
    home.join("mcp.json")
}

/// 技能启停状态：`~/.oharness/skills.json`。
pub fn skills_state(home: &Path) -> PathBuf {
    home.join("skills.json")
}

/// 内置项目的摘要记录：`~/.oharness/.seed.json`。
pub fn seed_record(home: &Path) -> PathBuf {
    home.join(".seed.json")
}
