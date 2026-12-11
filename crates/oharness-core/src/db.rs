//! 嵌入式数据库：一个 `.nodb` 文件装下全部状态。
//!
//! `~/.oharness/oharness.nodb` 是唯一数据文件（配置与会话索引同库），打开后由进程独占，
//! 因此统一走「惰性开关」：每次操作开库、用完关库，服务端与命令行可以交替访问。
//! 打开失败按指数退避重试，仍失败时把路径与原因一并抛出，由调用方决定是否降级。

use std::path::Path;
use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;

use nodblite::Database;

use crate::config;

/// 数据库文件名。
pub const FILE: &str = "oharness.nodb";

/// 重试次数：另一次操作通常只占用几毫秒。
const ATTEMPTS: usize = 5;

/// 单次退避起点。
const BACKOFF_MS: u64 = 40;

/// 数据库文件路径。
pub fn path() -> PathBuf {
    config::home().join(FILE)
}

/// 打开库、执行业务、关库。
///
/// 库不存在时先创建；`f` 的返回值与错误原样传出。
/// @param f 需要数据库的操作。
pub fn with<T>(f: impl FnOnce(&Database) -> Result<T, String>) -> Result<T, String> {
    let path = path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("数据目录创建失败（{}）：{error}", parent.display()))?;
    }
    let db = open(&path)?;
    f(&db)
}

/// 按退避重试地打开一个库。
///
/// 单文件由进程独占，另一个进程正在写时会短暂打开失败，这里重试而不是立刻放弃。
/// @param path 库文件路径。
fn open(path: &Path) -> Result<Database, String> {
    let mut last = String::new();
    for attempt in 0..ATTEMPTS {
        let opened = match path.exists() {
            true => Database::open(path),
            false => Database::create(path),
        };
        match opened {
            Ok(db) => return Ok(db),
            Err(error) => last = format!("{error}"),
        }
        sleep(Duration::from_millis(BACKOFF_MS << attempt));
    }
    Err(format!(
        "数据库打开失败（{}，已重试 {ATTEMPTS} 次）：{last}",
        path.display()
    ))
}
