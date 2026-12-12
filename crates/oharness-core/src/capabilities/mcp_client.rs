//! MCP 客户端：连接探测与工具列表。
//!
//! 只做 stdio 与 Streamable HTTP 两种传输。探测是「一次性」的：起子进程、握手、列出工具、
//! 关掉子进程，不保留长连接（长连接与工具调用在下一期）。

use std::io::BufRead;
use std::io::BufReader;
use std::io::Write;
use std::process::Command;
use std::process::Stdio;
use std::sync::mpsc;
use std::sync::mpsc::RecvTimeoutError;
use std::thread;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use serde_json::json;

use super::mcp;

/// 探测超时：本地子进程冷启动通常 1 秒内，给到 10 秒。
const TIMEOUT: Duration = Duration::from_secs(10);

/// 一个工具。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    /// 工具名。
    pub name: String,
    /// 描述。
    pub description: String,
    /// 参数 schema（服务器给的原样）。
    pub schema: Value,
}

/// 探测结果。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeResult {
    /// 是否成功。
    pub ok: bool,
    /// 服务端名（`initialize` 的 `serverInfo.name`）。
    pub server_name: String,
    /// 工具列表。
    pub tools: Vec<ToolInfo>,
    /// 失败原因的首行。
    pub error: Option<String>,
}

/// 探测一个服务器。
/// @param entry 配置条目。
/// @param home 用户根目录（读取配置里的原始值用）。
pub fn probe(entry: &mcp::Server, home: &std::path::Path) -> ProbeResult {
    let outcome = match entry.transport {
        mcp::Transport::Stdio => stdio(entry, home),
        mcp::Transport::Http => http(entry, home),
    };
    match outcome {
        Ok((server_name, tools)) => ProbeResult {
            ok: true,
            server_name,
            tools,
            error: None,
        },
        Err(error) => ProbeResult {
            ok: false,
            server_name: String::new(),
            tools: Vec::new(),
            error: Some(error),
        },
    }
}

/// 读配置里某个服务器的原始条目（含未脱敏的值）。
fn raw_entry(home: &std::path::Path, name: &str) -> Option<Value> {
    let text = std::fs::read_to_string(super::paths::mcp_file(home)).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    value.get("mcpServers")?.get(name).cloned()
}

/// 把对象里的字面量 / `$NAME` / `!command` 解析成实际值。
fn resolve_map(value: Option<&Value>) -> Vec<(String, String)> {
    let table = match value.and_then(Value::as_object) {
        Some(value) => value,
        None => return Vec::new(),
    };
    table
        .iter()
        .filter_map(|(key, item)| {
            let raw = item.as_str()?;
            let resolved = crate::config_value::resolve(raw).unwrap_or_default();
            Some((key.clone(), resolved))
        })
        .collect()
}

/// 调一次 MCP 工具（一次性会话：起进程、握手、调用、回收）。
///
/// 长连接在下一期；一次性会话的代价是每次调用多一次进程启动。
/// @param entry 配置条目。
/// @param home 用户根目录。
/// @param tool 服务器上的原始工具名。
/// @param arguments 参数。
pub fn call(
    entry: &mcp::Server,
    home: &std::path::Path,
    tool: &str,
    arguments: &Value,
) -> Result<String, String> {
    match entry.transport {
        mcp::Transport::Stdio => stdio_call(entry, home, tool, arguments),
        mcp::Transport::Http => http_call(entry, home, tool, arguments),
    }
}

/// stdio 调用。
fn stdio_call(
    entry: &mcp::Server,
    home: &std::path::Path,
    tool: &str,
    arguments: &Value,
) -> Result<String, String> {
    let command = entry
        .command
        .clone()
        .ok_or_else(|| "缺少 command".to_string())?;
    let raw = raw_entry(home, &entry.name);
    let env = resolve_map(raw.as_ref().and_then(|item| item.get("env")));
    let mut child = Command::new(&command)
        .args(&entry.args)
        .envs(env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("启动失败（{command}）：{error}"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "读不到子进程输出".to_string())?;
    let (sender, receiver) = mpsc::channel::<String>();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "写不到子进程输入".to_string())?;
    let outcome = call_over(&mut stdin, &receiver, tool, arguments);
    let _ = child.kill();
    let _ = child.wait();
    outcome
}

/// 走一次完整调用：`initialize` → `notifications/initialized` → `tools/call`。
fn call_over(
    stdin: &mut impl Write,
    receiver: &mpsc::Receiver<String>,
    tool: &str,
    arguments: &Value,
) -> Result<String, String> {
    send(
        stdin,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "oharness", "version": "0.1.0" }
            }
        }),
    )?;
    wait(stdin, receiver, 1, "initialize")?;
    send(
        stdin,
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
    )?;
    send(
        stdin,
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": { "name": tool, "arguments": arguments }
        }),
    )?;
    let result = wait(stdin, receiver, 2, "tools/call")?;
    Ok(render_content(&result))
}

/// 把 MCP 的 `content` 数组渲染成文本。
fn render_content(result: &Value) -> String {
    let list = match result.get("content").and_then(Value::as_array) {
        Some(value) => value,
        None => return result.to_string(),
    };
    let mut parts: Vec<String> = Vec::new();
    for item in list {
        match item.get("type").and_then(Value::as_str) {
            Some("text") => parts.push(
                item.get("text")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            ),
            Some(other) => parts.push(format!("[{other} 内容已省略]")),
            None => {}
        }
    }
    parts.join("\n")
}

/// HTTP 调用。
fn http_call(
    entry: &mcp::Server,
    home: &std::path::Path,
    tool: &str,
    arguments: &Value,
) -> Result<String, String> {
    let url = entry.url.clone().ok_or_else(|| "缺少 url".to_string())?;
    let raw = raw_entry(home, &entry.name);
    let headers = resolve_map(raw.as_ref().and_then(|item| item.get("headers")));
    let client = reqwest::blocking::Client::builder()
        .timeout(TIMEOUT)
        .build()
        .map_err(|error| format!("HTTP 客户端创建失败：{error}"))?;
    post(
        &client,
        &url,
        &headers,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "oharness", "version": "0.1.0" }
            }
        }),
        1,
    )?;
    let result = post(
        &client,
        &url,
        &headers,
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": { "name": tool, "arguments": arguments }
        }),
        2,
    )?;
    Ok(render_content(&result))
}

/// stdio 探测：起进程、握手、列工具、回收。
fn stdio(entry: &mcp::Server, home: &std::path::Path) -> Result<(String, Vec<ToolInfo>), String> {
    let command = entry
        .command
        .clone()
        .ok_or_else(|| "缺少 command".to_string())?;
    let raw = raw_entry(home, &entry.name);
    let env = resolve_map(raw.as_ref().and_then(|item| item.get("env")));
    let mut child = Command::new(&command)
        .args(&entry.args)
        .envs(env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("启动失败（{command}）：{error}"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "读不到子进程输出".to_string())?;
    let (sender, receiver) = mpsc::channel::<String>();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "写不到子进程输入".to_string())?;
    let outcome = handshake(&mut stdin, &receiver);
    let _ = child.kill();
    let _ = child.wait();
    outcome
}

/// 走一次 MCP 握手：`initialize` → `tools/list`。
fn handshake(
    stdin: &mut impl Write,
    receiver: &mpsc::Receiver<String>,
) -> Result<(String, Vec<ToolInfo>), String> {
    send(
        stdin,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "oharness", "version": "0.1.0" }
            }
        }),
    )?;
    let init = wait(stdin, receiver, 1, "initialize")?;
    let server_name = init
        .get("serverInfo")
        .and_then(|item| item.get("name"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    send(
        stdin,
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
    )?;
    send(
        stdin,
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} }),
    )?;
    let listed = wait(stdin, receiver, 2, "tools/list")?;
    let tools = parse_tools(&listed);
    Ok((server_name, tools))
}

/// 写一条 JSON-RPC 消息。
fn send(stdin: &mut impl Write, message: Value) -> Result<(), String> {
    let mut text =
        serde_json::to_string(&message).map_err(|error| format!("序列化失败：{error}"))?;
    text.push('\n');
    stdin
        .write_all(text.as_bytes())
        .and_then(|_| stdin.flush())
        .map_err(|error| format!("写入失败：{error}"))
}

/// 等到指定 id 的响应。
fn wait(
    stdin: &mut impl Write,
    receiver: &mpsc::Receiver<String>,
    id: i64,
    method: &str,
) -> Result<Value, String> {
    let deadline = std::time::Instant::now() + TIMEOUT;
    loop {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero() {
            return Err(format!("{method} 超时"));
        }
        let line = match receiver.recv_timeout(remaining) {
            Ok(value) => value,
            Err(RecvTimeoutError::Timeout) => return Err(format!("{method} 超时")),
            Err(RecvTimeoutError::Disconnected) => return Err(format!("{method} 连接断开")),
        };
        if line.trim().is_empty() {
            continue;
        }
        let message: Value = match serde_json::from_str(&line) {
            Ok(value) => value,
            Err(_) => continue,
        };
        // 服务端的通知与进度消息带 `method` 而无 `id`，跳过；顺带回应服务端发起的 ping。
        if message.get("id").and_then(Value::as_i64) != Some(id) {
            if message.get("method").and_then(Value::as_str) == Some("ping") {
                let reply = json!({ "jsonrpc": "2.0", "id": message.get("id").cloned().unwrap_or(Value::Null), "result": {} });
                let _ = send(stdin, reply);
            }
            continue;
        }
        if let Some(error) = message.get("error") {
            let text = error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("未知错误");
            return Err(format!("{method} 失败：{text}"));
        }
        return Ok(message.get("result").cloned().unwrap_or(Value::Null));
    }
}

/// 从 `tools/list` 的结果里取工具。
fn parse_tools(value: &Value) -> Vec<ToolInfo> {
    let list = match value.get("tools").and_then(Value::as_array) {
        Some(value) => value,
        None => return Vec::new(),
    };
    let mut out: Vec<ToolInfo> = list
        .iter()
        .filter_map(|item| {
            let name = item.get("name").and_then(Value::as_str)?.to_string();
            let description = item
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let schema = item
                .get("inputSchema")
                .cloned()
                .unwrap_or_else(|| json!({ "type": "object" }));
            Some(ToolInfo {
                name,
                description,
                schema,
            })
        })
        .collect();
    out.sort_by(|left, right| left.name.cmp(&right.name));
    out
}

/// Streamable HTTP 探测：连发两个请求，逐条读 SSE 或 JSON。
fn http(entry: &mcp::Server, home: &std::path::Path) -> Result<(String, Vec<ToolInfo>), String> {
    let url = entry.url.clone().ok_or_else(|| "缺少 url".to_string())?;
    let raw = raw_entry(home, &entry.name);
    let headers = resolve_map(raw.as_ref().and_then(|item| item.get("headers")));
    let client = reqwest::blocking::Client::builder()
        .timeout(TIMEOUT)
        .build()
        .map_err(|error| format!("HTTP 客户端创建失败：{error}"))?;
    let init = post(
        &client,
        &url,
        &headers,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "oharness", "version": "0.1.0" }
            }
        }),
        1,
    )?;
    let server_name = init
        .get("serverInfo")
        .and_then(|item| item.get("name"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let listed = post(
        &client,
        &url,
        &headers,
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} }),
        2,
    )?;
    Ok((server_name, parse_tools(&listed)))
}

/// 发一条请求并取出指定 id 的结果；响应可能是 JSON 也可能是 SSE。
fn post(
    client: &reqwest::blocking::Client,
    url: &str,
    headers: &[(String, String)],
    body: Value,
    id: i64,
) -> Result<Value, String> {
    let mut request = client.post(url).json(&body);
    for (name, value) in headers {
        request = request.header(name.as_str(), value.as_str());
    }
    let response = request
        .send()
        .map_err(|error| format!("请求失败：{error}"))?;
    let text = response
        .text()
        .map_err(|error| format!("读响应失败：{error}"))?;
    for candidate in texts(&text) {
        let message: Value = match serde_json::from_str(&candidate) {
            Ok(value) => value,
            Err(_) => continue,
        };
        if message.get("id").and_then(Value::as_i64) != Some(id) {
            continue;
        }
        if let Some(error) = message.get("error") {
            let reason = error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("未知错误");
            return Err(format!("服务端返回错误：{reason}"));
        }
        return Ok(message.get("result").cloned().unwrap_or(Value::Null));
    }
    Err("响应里没有匹配的 JSON-RPC 结果".to_string())
}

/// 从纯 JSON 或 SSE 文本里拆出候选 JSON 文本。
fn texts(body: &str) -> Vec<String> {
    let trimmed = body.trim_start();
    if trimmed.starts_with('{') {
        return vec![trimmed.to_string()];
    }
    trimmed
        .lines()
        .filter_map(|line| line.strip_prefix("data:"))
        .map(|line| line.trim().to_string())
        .filter(|line| line.starts_with('{'))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::mcp;
    use super::probe;
    use super::texts;

    /// 假服务器：读两行请求，按行回 JSON-RPC 响应。
    const FAKE: &str = r#"while IFS= read -r line; do
  case "$line" in
    *initialize*) printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"serverInfo":{"name":"fake"},"capabilities":{}}}' ;;
    *tools/list*) printf '%s\n' '{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"b_tool","description":"乙"},{"name":"a_tool","description":"甲"}]}}' ;;
  esac
done"#;

    /// stdio 探测能拿到排好序的工具名。
    #[test]
    fn stdio_probe_lists_sorted_tools() {
        let home = std::env::temp_dir().join(format!(
            "oharness-mcp-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|value| value.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&home).expect("建目录");
        let entry = mcp::Server {
            name: "fake".to_string(),
            transport: mcp::Transport::Stdio,
            enabled: true,
            command: Some("sh".to_string()),
            args: vec!["-c".to_string(), FAKE.to_string()],
            url: None,
            header_names: Vec::new(),
            env_names: Vec::new(),
            source: String::new(),
        };
        let result = probe(&entry, &home);
        assert!(result.ok, "探测失败：{:?}", result.error);
        assert_eq!(result.server_name, "fake");
        let names: Vec<&str> = result.tools.iter().map(|item| item.name.as_str()).collect();
        assert_eq!(names, vec!["a_tool", "b_tool"]);
    }

    /// 假服务器：能回答 initialize 与 tools/call。
    const CALLER: &str = r#"while IFS= read -r line; do
  case "$line" in
    *initialize*) printf '%s
' '{"jsonrpc":"2.0","id":1,"result":{"serverInfo":{"name":"fake"},"capabilities":{}}}' ;;
    *tools/call*) printf '%s
' '{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"hello from fake"}]}}' ;;
  esac
done"#;

    /// 一次性调用能把 MCP 的 content 数组渲染成文本。
    #[test]
    fn stdio_call_renders_text_content() {
        let home = std::env::temp_dir().join(format!(
            "oharness-mcp-call-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|value| value.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&home).expect("建目录");
        let entry = mcp::Server {
            name: "fake".to_string(),
            transport: mcp::Transport::Stdio,
            enabled: true,
            command: Some("sh".to_string()),
            args: vec!["-c".to_string(), CALLER.to_string()],
            url: None,
            header_names: Vec::new(),
            env_names: Vec::new(),
            source: String::new(),
        };
        let text =
            super::call(&entry, &home, "echo", &serde_json::json!({ "q": 1 })).expect("调用");
        assert_eq!(text, "hello from fake");
    }

    /// SSE 与纯 JSON 都能拆出候选。
    #[test]
    fn texts_handles_json_and_sse() {
        assert_eq!(texts("{\"a\":1}").len(), 1);
        let sse = "event: message\ndata: {\"id\":2,\"result\":{}}\n\n";
        assert_eq!(texts(sse), vec!["{\"id\":2,\"result\":{}}".to_string()]);
    }
}
