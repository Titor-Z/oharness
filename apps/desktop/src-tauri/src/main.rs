//! OHarness 桌面宿主。
//!
//! 只做三件事：列会话、跑一轮对话并把增量通过 Channel 推给前端、汇总成本。
//! agent 本体在 oharness-core，本文件不含业务逻辑。

mod contract;
mod sessions;

use std::path::PathBuf;

use tauri::ipc::Channel;

use contract::{CostSnapshot, ServerEvent, SessionSummary};
use sessions::{
    SessionOptions, collect_cost, list_sessions, resolve_session_path, run_turn, start_session,
};

/// 会话目录：默认项目下 `.oharness/sessions`。
fn session_dir() -> PathBuf {
    std::env::var_os("OHARNESS_SESSION_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".oharness/sessions"))
}

/// 列出会话。
#[tauri::command]
fn sessions() -> Result<Vec<SessionSummary>, String> {
    list_sessions(&session_dir())
}

/// 新建会话，返回会话 ID。
#[tauri::command]
fn new_session(cwd: String) -> Result<String, String> {
    let options = SessionOptions {
        cwd: PathBuf::from(cwd),
        session_dir: session_dir(),
        docs_root: docs_root(),
    };
    start_session(&options)
}

/// 读取已有会话的累计成本。
#[tauri::command]
fn cost_of(session_id: String) -> Result<CostSnapshot, String> {
    let path = resolve_session_path(&session_dir(), &session_id)?;
    collect_cost(&path)
}

/// 跑一轮对话。增量通过 `channel` 推给前端。
#[tauri::command]
async fn send_message(
    session_id: String,
    text: String,
    cwd: String,
    channel: Channel<ServerEvent>,
) -> Result<(), String> {
    let options = SessionOptions {
        cwd: PathBuf::from(cwd),
        session_dir: session_dir(),
        docs_root: docs_root(),
    };
    // agent 使用阻塞式 HTTP，放到阻塞线程里跑，避免占用运行时。
    tauri::async_runtime::spawn_blocking(move || {
        let path = match resolve_session_path(&options.session_dir, &session_id) {
            Ok(path) => path,
            Err(error) => {
                let _ = channel.send(ServerEvent::Error { message: error });
                return;
            }
        };
        if let Err(error) = run_turn(&options, &path, &text, &channel) {
            let _ = channel.send(ServerEvent::Error { message: error });
        }
    })
    .await
    .map_err(|error| format!("任务失败：{error}"))?;
    Ok(())
}

/// Pi 文档根：用于保持系统提示词与 Pi 一致。
fn docs_root() -> PathBuf {
    if let Some(value) = std::env::var_os("OHARNESS_DOCS_ROOT") {
        return PathBuf::from(value);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home.join(".bun/install/global/node_modules/@earendil-works/pi-coding-agent")
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            sessions,
            new_session,
            cost_of,
            send_message
        ])
        .run(tauri::generate_context!())
        .expect("启动 Tauri 失败");
}
