//! OHarness 本地桥的服务循环。
//!
//! 前端在浏览器或 webview 里跑，需要一个 HTTP 入口把一轮对话的事件推过去。本模块只用
//! 标准库：一个 `TcpListener` 加手写的请求解析，事件走 `text/event-stream`。
//! `/api/turn` 跑一轮真实对话：模型增量逐帧推送，结束时推费用汇总。

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};

use oharness_core::config::Config;
use oharness_core::config::Policy as PolicyChoice;
use oharness_core::sessions;
use oharness_core::turn_event::TurnEvent;

use crate::attachments_api;
use crate::capabilities_api;
use crate::commands_api;
use crate::config_api;
use crate::contract::OharnessEvent;
use crate::files_api;
use crate::sessions_api;
use crate::workspaces_api;

use serde_json::Value;
use serde_json::json;

/// 端口探测跨度：桌面端从配置端口起向上试这么多个。
const SPAN_LIMIT: u16 = 10;

/// 进程启动前的准备：加载配置、准备会话目录、物化内置能力。
fn prepare() -> Result<Config, String> {
    let config = Config::load().map_err(|error| format!("配置加载失败：{error}"))?;

    let cwd = std::env::current_dir().unwrap_or_default();
    let root = config.paths.sessions_dir();
    sessions::prepare(&root, &cwd).map_err(|error| format!("会话目录准备失败：{error}"))?;

    // 内置能力物化到用户目录：首次创建，之后按摘要判断能不能覆盖。
    match oharness_core::capabilities::builtin::materialize(&oharness_core::config::home()) {
        Ok(outcome) => {
            for unit in &outcome.created {
                eprintln!("已创建内置项：{unit}");
            }
            for unit in &outcome.kept {
                eprintln!("内置项有改动，保留用户版本：{unit}");
            }
        }
        Err(error) => eprintln!("内置能力物化失败：{error}"),
    }

    Ok(config)
}

/// 绑一个端口。
///
/// 监听 `0.0.0.0`：同一局域网内的其它机器（如 Windows）也要能连上这个桥，
/// 否则前端构建/开发调试只能在本机做。
fn bind(port: u16) -> Result<TcpListener, String> {
    let address = format!("0.0.0.0:{port}");
    TcpListener::bind(&address).map_err(|error| {
        format!("端口 {address} 绑定失败：{error}\n如果该端口已被占用，请修改 ~/.oharness/config.json 的 server.port")
    })
}

/// 跑 accept 循环，永不返回。
fn accept_forever(listener: TcpListener) {
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                std::thread::spawn(move || {
                    if let Err(error) = handle(stream) {
                        eprintln!("连接处理失败：{error}");
                    }
                });
            }
            Err(error) => eprintln!("接受连接失败：{error}"),
        }
    }
}

/// 命令行入口：按配置端口起服务，阻塞到进程结束。
pub fn run(port_override: Option<u16>) -> Result<(), String> {
    let config = prepare()?;
    let port = port_override.unwrap_or(config.server.port);
    let listener = bind(port)?;
    println!("oharness-serve 已启动：http://0.0.0.0:{port}（本机可访问 http://127.0.0.1:{port}）");
    accept_forever(listener);
    Ok(())
}

/// 桌面端入口：在 `[start, start + span)` 里取第一个空闲端口并绑定。
///
/// 绑定是毫秒级的，桌面壳可以在建窗前同步调用，把端口交给前端；
/// 绑定后把监听器交给 [`serve`] 在后台线程里跑。
pub fn bind_in_range(start: u16, span: u16) -> Result<(TcpListener, u16), String> {
    let span = span.clamp(1, SPAN_LIMIT);
    let mut last_error = String::from("没有可用端口");
    for offset in 0..span {
        let port = start.saturating_add(offset);
        match bind(port) {
            Ok(listener) => return Ok((listener, port)),
            Err(error) => last_error = error,
        }
    }
    Err(last_error)
}

/// 做启动准备后跑 accept 循环，永不返回。供桌面端在后台线程里调。
pub fn serve(listener: TcpListener) -> Result<(), String> {
    prepare()?;
    accept_forever(listener);
    Ok(())
}

/// 从请求体里取 `text` 与 `sessionId`；有附件时把句柄追加到正文末尾。
fn body_text(request: &Request) -> Result<(String, Option<String>), String> {
    let value: serde_json::Value = serde_json::from_slice(&request.body).unwrap_or_default();
    let text = value
        .get("text")
        .and_then(|text| text.as_str())
        .unwrap_or_default()
        .to_string();
    let session = value
        .get("sessionId")
        .and_then(|id| id.as_str())
        .map(|id| id.to_string());
    Ok((with_attachments(text, &value), session))
}

/// 把附件句柄拼在用户正文末尾；只接受附件目录下的路径。
fn with_attachments(text: String, value: &serde_json::Value) -> String {
    let Some(rows) = value.get("attachments").and_then(|rows| rows.as_array()) else {
        return text;
    };
    let root = oharness_core::config::home().join("attachments");
    let mut lines: Vec<String> = Vec::new();
    for row in rows {
        let Some(path) = row.get("path").and_then(|path| path.as_str()) else {
            continue;
        };
        if !std::path::Path::new(path).starts_with(&root) {
            continue;
        }
        let name = row
            .get("name")
            .and_then(|name| name.as_str())
            .unwrap_or("file");
        let bytes = row
            .get("bytes")
            .and_then(|bytes| bytes.as_u64())
            .unwrap_or(0);
        lines.push(format!("- {name}（{bytes} 字节）：{path}"));
    }
    match lines.is_empty() {
        true => text,
        false => format!(
            "{text}\n\n<attachments>\n以下文件已上传，需要时用 read 工具按路径读取：\n{}\n</attachments>",
            lines.join("\n")
        ),
    }
}

/// 一次请求的解析结果。
struct Request {
    /// 请求方法，例如 `POST`。
    method: String,
    /// 路径，不含查询串。
    path: String,
    /// 查询串，不含 `?`。
    query: String,
    /// 请求头，键统一转小写。
    headers: Vec<(String, String)>,
    /// 请求体。
    body: Vec<u8>,
}

impl Request {
    /// 读取一个请求。读到 `Content-Length` 指定的长度为止。
    fn read(stream: &TcpStream) -> Result<Self, String> {
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|error| format!("读取请求行失败：{error}"))?;
        let mut parts = line.split_whitespace();
        let method = parts.next().unwrap_or_default().to_string();
        let target = parts.next().unwrap_or_default().to_string();
        let mut target_parts = target.splitn(2, '?');
        let path = target_parts.next().unwrap_or_default().to_string();
        let query = target_parts.next().unwrap_or_default().to_string();

        let mut headers = Vec::new();
        loop {
            let mut header = String::new();
            reader
                .read_line(&mut header)
                .map_err(|error| format!("读取请求头失败：{error}"))?;
            let header = header.trim_end();
            if header.is_empty() {
                break;
            }
            if let Some((name, value)) = header.split_once(':') {
                headers.push((name.trim().to_lowercase(), value.trim().to_string()));
            }
        }

        let length = headers
            .iter()
            .find(|(name, _)| name == "content-length")
            .and_then(|(_, value)| value.parse::<usize>().ok())
            .unwrap_or(0);
        let mut body = vec![0u8; length];
        if length > 0 {
            use std::io::Read;
            reader
                .read_exact(&mut body)
                .map_err(|error| format!("读取请求体失败：{error}"))?;
        }

        Ok(Self {
            method,
            path,
            query,
            headers,
            body,
        })
    }

    /// 取某个请求头的值。
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

/// 解析 `/api/sessions/{id}[/{action}]`。
fn session_route(path: &str) -> Option<(String, String)> {
    let rest = path.strip_prefix("/api/sessions/")?;
    if rest.is_empty() || rest.contains("//") {
        return None;
    }
    let mut parts = rest.splitn(2, '/');
    let id = parts.next().unwrap_or_default().to_string();
    let action = parts.next().unwrap_or_default().to_string();
    match id.is_empty() {
        true => None,
        false => Some((id, action)),
    }
}

/// 把 `%XX` 还原成字节；路径与中文查询串都由 `encodeURIComponent` 编码而来。
fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = match bytes[index] == b'%' && index + 2 < bytes.len() {
            true => std::str::from_utf8(&bytes[index + 1..index + 3]).ok(),
            false => None,
        };
        match hex.and_then(|text| u8::from_str_radix(text, 16).ok()) {
            Some(byte) => {
                out.push(byte);
                index += 3;
            }
            None => {
                out.push(bytes[index]);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

/// 解析查询串里的键值。
fn query_value(query: &str, name: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        match key == name {
            true => Some(percent_decode(value)),
            false => None,
        }
    })
}

/// 会话列表。
fn list_sessions(query: &str) -> Result<Value, String> {
    let workspace = query_value(query, "workspace");
    let include_archived = query_value(query, "includeArchived")
        .map(|value| value == "1" || value == "true")
        .unwrap_or(false);
    sessions_api::global()?.list(workspace.as_deref(), include_archived)
}

/// 新建会话。
fn create_session(body: &[u8]) -> Result<Value, String> {
    let value: Value = serde_json::from_slice(body).unwrap_or_default();
    let provider = value.get("provider").and_then(Value::as_str);
    let model = value.get("model").and_then(Value::as_str);
    let cwd = value.get("cwd").and_then(Value::as_str);
    let level = value.get("thinkingLevel").and_then(Value::as_str);
    let preset = value.get("preset").and_then(Value::as_str);
    sessions_api::global()?.create(provider, model, cwd, level, preset)
}

/// 写全局目录权限，并推到所有已打开的会话。
fn set_policy(body: &[u8]) -> Result<Value, String> {
    let value = config_api::set_policy(body)?;
    let name = value
        .get("policy")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if let Some(choice) = PolicyChoice::by_name(name) {
        sessions_api::global()?.apply_policy(choice)?;
    }
    Ok(value)
}

/// 改名。
fn rename_session(id: &str, body: &[u8]) -> Result<Value, String> {
    let value: Value = serde_json::from_slice(body).unwrap_or_default();
    let title = value
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or_default();
    sessions_api::global()?.rename(id, title)
}

/// 手动排序：按传入的 id 顺序重写序号。
fn reorder_sessions(body: &[u8]) -> Result<Value, String> {
    let value: Value = serde_json::from_slice(body).unwrap_or_default();
    let ids: Vec<String> = value
        .get("ids")
        .and_then(Value::as_array)
        .ok_or_else(|| "缺少字段 ids".to_string())?
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    sessions_api::global()?.reorder(&ids)
}

/// 会话动作：切模型、切思考档、归档。
fn session_action(id: &str, action: &str, body: &[u8]) -> Result<Value, String> {
    let value: Value = serde_json::from_slice(body).unwrap_or_default();
    let sessions = sessions_api::global()?;
    match action {
        "model" => {
            let provider = value
                .get("provider")
                .and_then(Value::as_str)
                .ok_or_else(|| "缺少字段 provider".to_string())?;
            let model = value
                .get("model")
                .and_then(Value::as_str)
                .ok_or_else(|| "缺少字段 model".to_string())?;
            sessions.switch_model(id, provider, model)
        }
        "thinking" => {
            let level = value
                .get("level")
                .and_then(Value::as_str)
                .ok_or_else(|| "缺少字段 level".to_string())?;
            sessions.switch_thinking(id, level)
        }
        "policy" => {
            Err("目录权限是全局设置，请在左下角权限菜单或 POST /api/policy 里修改".to_string())
        }
        "preset" => {
            let preset = value
                .get("preset")
                .and_then(Value::as_str)
                .ok_or_else(|| "缺少字段 preset".to_string())?;
            sessions.switch_preset(id, preset)
        }
        "compact" => {
            let focus = value.get("focus").and_then(Value::as_str);
            sessions.compact(id, focus)
        }
        "pin" => {
            let pinned = value.get("pinned").and_then(Value::as_bool).unwrap_or(true);
            sessions.set_pin(id, pinned)
        }
        "archive" => sessions.archive(id, true),
        "unarchive" => sessions.archive(id, false),
        other => Err(format!("未知会话动作：{other}")),
    }
}

/// 技能正文路由：`/api/skills/{name}`。
fn skill_route(path: &str) -> Option<String> {
    let rest = path.strip_prefix("/api/skills/")?;
    match rest.is_empty() || rest.contains('/') {
        true => None,
        false => Some(rest.to_string()),
    }
}

/// 处理一条连接。
fn handle(mut stream: TcpStream) -> Result<(), String> {
    let request = Request::read(&stream)?;
    let cors = cors_headers(request.header("origin"));

    match (request.method.as_str(), request.path.as_str()) {
        ("OPTIONS", _) => respond(&mut stream, 204, "text/plain", &cors, &[]),
        ("GET", "/api/health") => {
            respond(&mut stream, 200, "text/plain; charset=utf-8", &cors, b"ok")
        }
        ("POST", "/api/turn") => stream_turn(&mut stream, &cors, &request),
        ("POST", "/api/attachments") => {
            let name = query_value(&request.query, "name").unwrap_or_else(|| "file".to_string());
            reply(
                &mut stream,
                &cors,
                attachments_api::save(&name, &request.body),
            )
        }
        ("GET", "/api/attachments") => {
            let id = query_value(&request.query, "id").unwrap_or_default();
            let name = query_value(&request.query, "name").unwrap_or_else(|| "file".to_string());
            match attachments_api::load(&id, &name) {
                Ok((bytes, mime)) => respond(&mut stream, 200, &mime, &cors, &bytes),
                Err(message) => {
                    respond_json(&mut stream, &cors, 404, &json!({ "message": message }))
                }
            }
        }
        ("DELETE", "/api/attachments") => {
            let id = query_value(&request.query, "id").unwrap_or_default();
            let name = query_value(&request.query, "name").unwrap_or_else(|| "file".to_string());
            reply(&mut stream, &cors, attachments_api::delete(&id, &name))
        }
        ("POST", "/api/turn/cancel") => {
            sessions_api::cancel_turn();
            reply(&mut stream, &cors, Ok(json!({"cancelled": true})))
        }
        ("GET", "/api/workspaces") => reply(&mut stream, &cors, workspaces_api::list()),
        ("POST", "/api/workspaces") => {
            reply(&mut stream, &cors, workspaces_api::add(&request.body))
        }
        ("POST", "/api/workspaces/rename") => {
            reply(&mut stream, &cors, workspaces_api::rename(&request.body))
        }
        ("POST", "/api/workspaces/order") => {
            reply(&mut stream, &cors, workspaces_api::reorder(&request.body))
        }
        ("DELETE", "/api/workspaces") => reply(
            &mut stream,
            &cors,
            match query_value(&request.query, "path") {
                Some(path) => workspaces_api::remove(&path),
                None => Err("缺少工作区路径".to_string()),
            },
        ),
        ("GET", "/api/files") => {
            let cwd = query_value(&request.query, "cwd");
            let query = query_value(&request.query, "q").unwrap_or_default();
            let limit =
                query_value(&request.query, "limit").and_then(|value| value.parse::<usize>().ok());
            let result = match cwd {
                Some(path) => files_api::list(&path, &query, limit),
                None => Err("缺少字段 cwd".to_string()),
            };
            reply(&mut stream, &cors, result)
        }
        ("GET", "/api/fs/list") => {
            let path = query_value(&request.query, "path");
            let hidden = query_value(&request.query, "hidden").as_deref() == Some("1");
            reply(
                &mut stream,
                &cors,
                workspaces_api::browse(path.as_deref(), hidden),
            )
        }
        ("POST", "/api/fs/mkdir") => {
            reply(&mut stream, &cors, workspaces_api::mkdir(&request.body))
        }
        ("POST", "/api/fs/reveal") => {
            reply(&mut stream, &cors, workspaces_api::reveal(&request.body))
        }
        ("GET", "/api/sessions") => reply(&mut stream, &cors, list_sessions(&request.query)),
        ("POST", "/api/sessions") => reply(&mut stream, &cors, create_session(&request.body)),
        ("POST", "/api/sessions/order") => {
            reply(&mut stream, &cors, reorder_sessions(&request.body))
        }
        ("GET", path) if session_route(path).is_some() => {
            let (id, _) = session_route(path).unwrap_or_default();
            reply(
                &mut stream,
                &cors,
                sessions_api::global().and_then(|s| s.get(&id)),
            )
        }
        ("PATCH", path) if session_route(path).is_some() => {
            let (id, _) = session_route(path).unwrap_or_default();
            reply(&mut stream, &cors, rename_session(&id, &request.body))
        }
        ("DELETE", path) if session_route(path).is_some() => {
            let (id, action) = session_route(path).unwrap_or_default();
            let outcome = match action.is_empty() {
                true => sessions_api::global().and_then(|sessions| sessions.delete(&id)),
                false => Err(format!("未知会话动作：{action}")),
            };
            reply(&mut stream, &cors, outcome)
        }
        ("POST", path) if session_route(path).is_some() => {
            let (id, action) = session_route(path).unwrap_or_default();
            reply(
                &mut stream,
                &cors,
                session_action(&id, &action, &request.body),
            )
        }
        ("GET", "/api/config") => reply(&mut stream, &cors, config_api::masked_config()),
        ("PUT", "/api/config") => {
            let saved =
                config_api::save_config(&request.body).and_then(|_| config_api::masked_config());
            reply(&mut stream, &cors, saved)
        }
        ("GET", "/api/policy") => reply(&mut stream, &cors, config_api::policy()),
        ("POST", "/api/policy") => reply(&mut stream, &cors, set_policy(&request.body)),
        ("GET", "/api/providers") => reply(&mut stream, &cors, config_api::providers()),
        ("POST", "/api/providers") => reply(
            &mut stream,
            &cors,
            config_api::create_provider(&request.body),
        ),
        ("POST", "/api/providers/discover") => reply(
            &mut stream,
            &cors,
            config_api::discover_models(&request.body),
        ),
        ("GET", "/api/models") => reply(&mut stream, &cors, config_api::models()),
        ("GET", "/api/capabilities") => reply(&mut stream, &cors, capabilities_api::list()),
        ("GET", "/api/commands") => reply(&mut stream, &cors, commands_api::list()),
        ("POST", "/api/skills/disabled") => reply(
            &mut stream,
            &cors,
            capabilities_api::set_disabled(&request.body),
        ),
        ("POST", "/api/mcp/probe") => {
            reply(&mut stream, &cors, capabilities_api::probe(&request.body))
        }
        ("POST", "/api/capabilities/reset") => {
            reply(&mut stream, &cors, capabilities_api::reset(&request.body))
        }
        ("GET", path) if skill_route(path).is_some() => {
            let name = skill_route(path).unwrap_or_default();
            reply(&mut stream, &cors, capabilities_api::skill_body(&name))
        }
        ("PUT", path) if provider_key_id(path).is_some() => {
            let id = provider_key_id(path).unwrap_or_default();
            reply(&mut stream, &cors, config_api::set_key(&id, &request.body))
        }
        ("PATCH", path) if provider_model_route(path).is_some() => {
            let (provider, model) = provider_model_route(path).unwrap_or_default();
            reply(
                &mut stream,
                &cors,
                config_api::patch_model(&provider, &model, &request.body),
            )
        }
        ("DELETE", path) if provider_key_id(path).is_some() => {
            let id = provider_key_id(path).unwrap_or_default();
            reply(&mut stream, &cors, config_api::clear_key(&id))
        }
        ("PUT", path) if provider_route(path).is_some() => {
            let id = provider_route(path).unwrap_or_default();
            reply(
                &mut stream,
                &cors,
                config_api::update_provider(&id, &request.body),
            )
        }
        ("DELETE", path) if provider_route(path).is_some() => {
            let id = provider_route(path).unwrap_or_default();
            reply(&mut stream, &cors, config_api::delete_provider(&id))
        }
        _ => respond(
            &mut stream,
            404,
            "text/plain; charset=utf-8",
            &cors,
            b"not found",
        ),
    }
}

/// 从 `/api/providers/{id}` 里取供应商 id（不带子路径）。
fn provider_route(path: &str) -> Option<String> {
    let id = path.strip_prefix("/api/providers/")?;
    match id.is_empty() || id.contains('/') {
        true => None,
        false => Some(id.to_string()),
    }
}

/// 从 `/api/providers/{id}/key` 里取供应商 id。
fn provider_key_id(path: &str) -> Option<String> {
    let rest = path.strip_prefix("/api/providers/")?;
    let id = rest.strip_suffix("/key")?;
    match id.is_empty() || id.contains('/') {
        true => None,
        false => Some(id.to_string()),
    }
}

/// 从 `/api/providers/{provider}/models/{model}` 里取一对 id。
fn provider_model_route(path: &str) -> Option<(String, String)> {
    let rest = path.strip_prefix("/api/providers/")?;
    let (provider, model) = rest.split_once("/models/")?;
    match provider.is_empty() || model.is_empty() || model.contains('/') {
        true => None,
        false => Some((provider.to_string(), model.to_string())),
    }
}

/// 把结果写成 JSON 响应；`Err` 统一按 400 返回带 `message` 的对象。
fn reply(stream: &mut TcpStream, cors: &str, result: Result<Value, String>) -> Result<(), String> {
    match result {
        Ok(value) => respond_json(stream, cors, 200, &value),
        Err(message) => respond_json(stream, cors, 400, &json!({ "message": message })),
    }
}

/// 写一个 JSON 响应。
fn respond_json(
    stream: &mut TcpStream,
    cors: &str,
    status: u16,
    value: &Value,
) -> Result<(), String> {
    let body = serde_json::to_vec(value).map_err(|error| format!("响应序列化失败：{error}"))?;
    respond(
        stream,
        status,
        "application/json; charset=utf-8",
        cors,
        &body,
    )
}

/// CORS 头。开发期只服务浏览器里的前端，故回显来源。
fn cors_headers(origin: Option<&str>) -> String {
    let origin = origin.unwrap_or("http://127.0.0.1:5199");
    format!(
        "Access-Control-Allow-Origin: {origin}\r\n\
         Access-Control-Allow-Methods: GET, POST, PUT, DELETE, OPTIONS\r\n\
         Access-Control-Allow-Headers: content-type\r\n\
         Vary: Origin\r\n"
    )
}

/// 写一个普通响应。
fn respond(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    extra: &str,
    body: &[u8],
) -> Result<(), String> {
    let head = format!(
        "HTTP/1.1 {status} {}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         {extra}\
         Connection: close\r\n\r\n",
        status_text(status),
        body.len()
    );
    stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(body))
        .and_then(|()| stream.flush())
        .map_err(|error| format!("写响应失败：{error}"))
}

/// 状态码对应的原因短语。
fn status_text(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Unknown",
    }
}

/// 把核心层的过程事件转成一帧契约事件。
fn frame_of(event: &TurnEvent<'_>) -> Option<OharnessEvent> {
    match event {
        TurnEvent::Text(text) => Some(OharnessEvent::TextDelta {
            text: (*text).to_string(),
        }),
        TurnEvent::Reasoning(text) => Some(OharnessEvent::ReasoningDelta {
            text: (*text).to_string(),
        }),
        TurnEvent::ToolStart {
            id,
            name,
            arguments,
        } => Some(OharnessEvent::ToolStart {
            id: (*id).to_string(),
            name: (*name).to_string(),
            arguments: (*arguments).to_string(),
        }),
        TurnEvent::ToolEnd {
            id,
            name,
            is_error,
            output,
        } => Some(OharnessEvent::ToolEnd {
            id: (*id).to_string(),
            name: (*name).to_string(),
            is_error: *is_error,
            output: (*output).to_string(),
        }),
    }
}

/// 推一帧 SSE 事件。
fn event(stream: &mut TcpStream, event: &OharnessEvent) -> Result<(), String> {
    let payload =
        serde_json::to_string(event).map_err(|error| format!("事件序列化失败：{error}"))?;
    stream
        .write_all(format!("data: {payload}\n\n").as_bytes())
        .and_then(|()| stream.flush())
        .map_err(|error| format!("写事件失败：{error}"))
}

/// `/api/turn`：跑一轮真实对话，增量逐帧推送。
fn stream_turn(stream: &mut TcpStream, cors: &str, request: &Request) -> Result<(), String> {
    let head = format!(
        "HTTP/1.1 200 OK\r\n\
         Content-Type: text/event-stream\r\n\
         Cache-Control: no-cache\r\n\
         {cors}\
         Connection: close\r\n\r\n"
    );
    stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.flush())
        .map_err(|error| format!("写响应头失败：{error}"))?;

    let (text, session_id) = body_text(request)?;
    let writer = &mut *stream;
    let outcome = sessions_api::global().and_then(|sessions| {
        sessions.run(session_id.as_deref(), &text, &mut |turn_event| {
            if let Some(frame) = frame_of(&turn_event) {
                let _ = event(writer, &frame);
            }
        })
    });

    match outcome {
        Ok(result) => event(
            stream,
            &OharnessEvent::Done {
                steps: result.steps,
                turn_total: result.turn_total,
                session_total: result.session_total,
                cache_hit_rate: result.cache_hit_rate,
                input_tokens: result.input_tokens,
                cached_tokens: result.cached_tokens,
                output_tokens: result.output_tokens,
                llm_ms: result.llm_millis,
                tool_ms: result.tool_millis,
                ttft_ms: result.ttft_millis,
                ttft_steps: result.ttft_steps,
                decode_ms: result.decode_millis,
                decode_tokens: result.decode_tokens,
                context: result.context,
            },
        ),
        Err(message) => event(stream, &OharnessEvent::Error { message }),
    }
}

#[cfg(test)]
mod tests {
    use super::query_value;
    use super::session_route;
    use serde_json::json;

    /// 会话路由要能区分集合、单条与动作。
    #[test]
    fn session_route_shapes() {
        assert_eq!(session_route("/api/sessions"), None);
        assert_eq!(
            session_route("/api/sessions/oh-1"),
            Some(("oh-1".to_string(), String::new()))
        );
        assert_eq!(
            session_route("/api/sessions/oh-1/model"),
            Some(("oh-1".to_string(), "model".to_string()))
        );
        assert_eq!(session_route("/api/sessions/"), None);
    }

    /// 附件句柄只认附件目录下的路径；越界路径不拼进正文。
    #[test]
    fn attachments_outside_home_are_ignored() {
        let value = json!({
            "attachments": [{ "name": "x", "bytes": 1, "path": "/etc/passwd" }]
        });
        assert_eq!(super::with_attachments("hi".to_string(), &value), "hi");
    }

    /// 查询串取值只认完整键名。
    #[test]
    fn query_value_reads_named_key() {
        assert_eq!(
            query_value("workspace=ab12&includeArchived=1", "workspace"),
            Some("ab12".to_string())
        );
        assert_eq!(
            query_value("workspace=ab12&includeArchived=1", "includeArchived"),
            Some("1".to_string())
        );
        assert_eq!(query_value("x=1", "workspace"), None);
    }
}
