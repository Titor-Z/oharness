//! MCP 服务器配置：`~/.oharness/mcp.json`（项目级 `.oharness/mcp.json` 覆盖同名条目）。
//!
//! 形状取自 pi 的 `mcpServers`：stdio（`command` / `args` / `env`）与 Streamable HTTP（`url` / `headers`），
//! 不支持旧的 SSE 传输。值支持 `$NAME` / `${NAME}` 引用环境变量，接口只回名字不回值。

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use super::paths;

/// 传输方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Transport {
    /// 本地子进程，按行 JSON-RPC。
    Stdio,
    /// Streamable HTTP 端点。
    Http,
}

impl Transport {
    /// 展示名。
    pub fn label(&self) -> &'static str {
        match self {
            Transport::Stdio => "stdio",
            Transport::Http => "http",
        }
    }
}

/// 一个 MCP 服务器条目（脱敏后）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    /// 服务器名（`mcpServers` 的键）。
    pub name: String,
    /// 传输方式。
    pub transport: Transport,
    /// 是否启用。
    pub enabled: bool,
    /// 启动命令（stdio）。
    pub command: Option<String>,
    /// 参数（stdio）。
    pub args: Vec<String>,
    /// 端点（http）。
    pub url: Option<String>,
    /// 自定义头的名字（值不回显）。
    pub header_names: Vec<String>,
    /// 环境变量的名字（值不回显）。
    pub env_names: Vec<String>,
    /// 配置来源文件。
    pub source: String,
}

/// 读出的一条配置：解析后的服务器与诊断。
pub struct Config {
    /// 服务器列表，按名字排序。
    pub servers: Vec<Server>,
    /// 坏条目与坏文件的原因。
    pub diagnostics: Vec<String>,
}

/// 读用户级与项目级配置，同名条目项目级优先。
/// @param home 用户根目录。
/// @param cwd 工作目录；`None` 表示只读用户级。
pub fn load(home: &Path, cwd: Option<&Path>) -> Config {
    let mut merged: BTreeMap<String, Server> = BTreeMap::new();
    let mut diagnostics: Vec<String> = Vec::new();
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    if let Some(directory) = cwd {
        files.push(paths::project_mcp_file(directory));
    }
    files.push(paths::mcp_file(home));
    for file in files {
        let (servers, errors) = read_file(&file);
        diagnostics.extend(errors);
        for server in servers {
            merged.insert(server.name.clone(), server);
        }
    }
    Config {
        servers: merged.into_values().collect(),
        diagnostics,
    }
}

/// 读一个配置文件。
fn read_file(path: &Path) -> (Vec<Server>, Vec<String>) {
    let text = match std::fs::read_to_string(path) {
        Ok(value) => value,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return (Vec::new(), Vec::new());
        }
        Err(error) => {
            return (
                Vec::new(),
                vec![format!("读失败（{}）：{error}", path.display())],
            );
        }
    };
    let value: Value = match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(error) => {
            return (
                Vec::new(),
                vec![format!("JSON 解析失败（{}）：{error}", path.display())],
            );
        }
    };
    let table = match value.get("mcpServers").and_then(Value::as_object) {
        Some(value) => value,
        None => {
            return (
                Vec::new(),
                vec![format!("缺少 mcpServers 对象：{}", path.display())],
            );
        }
    };
    let mut servers = Vec::new();
    let mut errors = Vec::new();
    for (name, item) in table {
        match parse_server(name, item, &path.to_string_lossy()) {
            Ok(server) => servers.push(server),
            Err(reason) => errors.push(format!("{name}：{reason}")),
        }
    }
    (servers, errors)
}

/// 解析一个服务器条目。
fn parse_server(name: &str, item: &Value, source: &str) -> Result<Server, String> {
    if !item.is_object() {
        return Err("条目必须是对象".to_string());
    }
    let command = item
        .get("command")
        .and_then(Value::as_str)
        .map(|value| value.to_string());
    let url = item
        .get("url")
        .and_then(Value::as_str)
        .map(|value| value.to_string());
    let declared = item.get("transport").and_then(Value::as_str);
    let transport = match (declared, &command, &url) {
        (Some("stdio"), _, _) => Transport::Stdio,
        (Some("http"), _, _) => Transport::Http,
        (None, Some(_), _) => Transport::Stdio,
        (None, None, Some(_)) => Transport::Http,
        (Some(other), _, _) => return Err(format!("不支持的传输方式：{other}")),
        (None, None, None) => return Err("缺少 command 或 url".to_string()),
    };
    if transport == Transport::Http && url.is_none() {
        return Err("http 传输缺少 url".to_string());
    }
    if transport == Transport::Stdio && command.is_none() {
        return Err("stdio 传输缺少 command".to_string());
    }
    let args = item
        .get("args")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .map(|value| value.to_string())
                .collect()
        })
        .unwrap_or_default();
    Ok(Server {
        name: name.to_string(),
        transport,
        enabled: item.get("enabled").and_then(Value::as_bool).unwrap_or(true),
        command,
        args,
        url,
        header_names: keys(item.get("headers")),
        env_names: keys(item.get("env")),
        source: source.to_string(),
    })
}

/// 取对象的键名，作为脱敏后的展示。
fn keys(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_object)
        .map(|table| table.keys().cloned().collect())
        .unwrap_or_default()
}

/// 会话里冻结的一条 MCP 工具定义。
///
/// 建会话时探测一次并写进事件：之后服务器升级或下线都不改变请求体里的 `tools` 数组，
/// 否则整段前缀缓存作废。名字统一加前缀，避免与内置工具撞名。
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolSchema {
    /// 所属服务器。
    pub server: String,
    /// 服务器上的原始工具名。
    pub tool: String,
    /// 请求体里用的名字：`mcp__<server>__<tool>`。
    pub name: String,
    /// 描述。
    pub description: String,
    /// 参数 schema（服务器给的原样）。
    pub schema: Value,
}

/// 拼出请求体里的工具名。
/// @param server 服务器名。
/// @param tool 原始工具名。
pub fn tool_name(server: &str, tool: &str) -> String {
    format!("mcp__{}__{}", sanitize(server), sanitize(tool))
}

/// 只保留字母数字与下划线，其余换成下划线：工具名必须满足 provider 的命名约束。
fn sanitize(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for item in raw.chars() {
        match item.is_ascii_alphanumeric() {
            true => out.push(item),
            false => out.push('_'),
        }
    }
    out
}
