//! 成本账本。
//!
//! 每轮一条记录，追加写入 JSONL。记录含 token 构成与缓存状态，
//! 用于回答「差在常数还是差在工具输出」这类归因问题。

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// token 构成。按各部分字符数占比分摊实际提示词总量。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Composition {
    /// 系统提示词。
    pub system: u64,
    /// 工具 schema。
    pub tools: u64,
    /// 历史消息。
    pub history: u64,
    /// 工具输出。
    pub tool_outputs: u64,
    /// 用户输入。
    pub user: u64,
}

/// 本轮产生的原因。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TurnCause {
    /// 首轮。
    First,
    /// 工具返回后的续步。
    ToolResult,
    /// 重试。
    Retry,
    /// 压缩之后。
    Compaction,
    /// 更换模型之后。
    ModelSwitch,
}

/// 一条账本记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerRecord {
    /// 轮次。
    pub turn_no: u64,
    /// 时间，RFC3339。
    pub ts: String,
    /// provider。
    pub provider: String,
    /// 模型。
    pub model: String,
    /// 命中的价格规则名。
    pub price_rule: Option<String>,
    /// 未命中缓存的输入 token。
    pub input_miss: u64,
    /// 命中缓存的输入 token。
    pub input_hit: u64,
    /// 输出 token。
    pub output: u64,
    /// 本轮费用（元）。
    pub cost: f64,
    /// token 构成。
    pub composition: Composition,
    /// 缓存命中率。
    pub cache_hit_rate: f64,
    /// 与上一轮间隔，毫秒。
    pub idle_ms: u64,
    /// 产生原因。
    pub turn_cause: TurnCause,
}

/// 追加式账本。
pub struct Ledger {
    path: PathBuf,
}

impl Ledger {
    /// 在指定目录创建账本文件。
    pub fn create(directory: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(directory).map_err(|error| format!("创建账本目录失败：{error}"))?;
        let path = directory.join(format!(
            "ledger-{}.jsonl",
            oharness_core::event::now_millis()
        ));
        Ok(Self { path })
    }

    /// 账本路径。
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 追加一条记录。
    pub fn append(&self, record: &LedgerRecord) -> Result<(), String> {
        let line =
            serde_json::to_string(record).map_err(|error| format!("序列化账本失败：{error}"))?;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|error| format!("打开账本失败：{error}"))?;
        writeln!(file, "{line}").map_err(|error| format!("写入账本失败：{error}"))
    }

    /// 读取账本。
    pub fn read(path: &Path) -> Result<Vec<LedgerRecord>, String> {
        let text =
            std::fs::read_to_string(path).map_err(|error| format!("读取账本失败：{error}"))?;
        Ok(text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .filter_map(|line| serde_json::from_str::<LedgerRecord>(line).ok())
            .collect())
    }
}

/// 按字符数占比把实际提示词总量分摊到各部分。
///
/// 分摊而非独立估算的理由：provider 给出的总量是准确的，按占比分摊
/// 既保留总量精度，又能回答「哪一部分占比最大」。
pub fn attribute(
    total_prompt_tokens: u64,
    system_chars: usize,
    tools_chars: usize,
    history_chars: usize,
    tool_output_chars: usize,
    user_chars: usize,
) -> Composition {
    let weights = [
        system_chars,
        tools_chars,
        history_chars,
        tool_output_chars,
        user_chars,
    ];
    let sum: usize = weights.iter().sum();
    if sum == 0 {
        return Composition::default();
    }
    let share = |weight: usize| -> u64 {
        (total_prompt_tokens as f64 * weight as f64 / sum as f64).round() as u64
    };
    Composition {
        system: share(weights[0]),
        tools: share(weights[1]),
        history: share(weights[2]),
        tool_outputs: share(weights[3]),
        user: share(weights[4]),
    }
}

/// Pi 会话中的一条模型调用用量。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PiUsageRow {
    /// assistant 消息内容中记录的模型。
    pub model: String,
    /// 未命中 token。
    pub input_miss: u64,
    /// 命中 token。
    pub input_hit: u64,
    /// 输出 token。
    pub output: u64,
    /// Pi 自己算出的费用。
    pub cost: f64,
}

/// 从 Pi 会话日志提取用量。字段沿用 Pi 的存档结构，不做重算。
pub fn from_pi_session(path: &Path) -> Result<Vec<PiUsageRow>, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("读取会话失败：{error}"))?;
    let mut rows = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let Ok(entry) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if entry.get("type").and_then(Value::as_str) != Some("message") {
            continue;
        }
        let Some(message) = entry.get("message") else {
            continue;
        };
        if message.get("role").and_then(Value::as_str) != Some("assistant") {
            continue;
        }
        let Some(usage) = message.get("usage") else {
            continue;
        };
        rows.push(PiUsageRow {
            model: message
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string(),
            input_miss: usage.get("input").and_then(Value::as_u64).unwrap_or(0),
            input_hit: usage.get("cacheRead").and_then(Value::as_u64).unwrap_or(0),
            output: usage.get("output").and_then(Value::as_u64).unwrap_or(0),
            cost: usage
                .get("cost")
                .and_then(|cost| cost.get("total"))
                .and_then(Value::as_f64)
                .unwrap_or(0.0),
        });
    }
    Ok(rows)
}

/// 汇总一组 Pi 用量。
pub fn sum_pi(rows: &[PiUsageRow]) -> (u64, u64, u64, f64) {
    rows.iter().fold((0, 0, 0, 0.0), |acc, row| {
        (
            acc.0 + row.input_miss,
            acc.1 + row.input_hit,
            acc.2 + row.output,
            acc.3 + row.cost,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 分摊后各项之和应接近总量。
    #[test]
    fn attribution_sums_to_total() {
        let composition = attribute(1000, 100, 200, 400, 200, 100);
        let sum = composition.system
            + composition.tools
            + composition.history
            + composition.tool_outputs
            + composition.user;
        assert!(sum.abs_diff(1000) <= 2);
        assert_eq!(composition.history, 400);
    }

    /// 全零权重时返回全零构成。
    #[test]
    fn zero_weights_yield_zero() {
        assert_eq!(attribute(100, 0, 0, 0, 0, 0), Composition::default());
    }

    /// 账本写入后可读回。
    #[test]
    fn ledger_round_trip() {
        let directory = std::env::temp_dir().join("oharness-test-ledger");
        let _ = std::fs::remove_dir_all(&directory);
        let ledger = Ledger::create(&directory).expect("创建账本");
        let record = LedgerRecord {
            turn_no: 1,
            ts: "2026-12-11T00:00:00Z".to_string(),
            provider: "deepseek".to_string(),
            model: "deepseek-flash".to_string(),
            price_rule: Some("谷价".to_string()),
            input_miss: 10,
            input_hit: 90,
            output: 5,
            cost: 0.001,
            composition: Composition::default(),
            cache_hit_rate: 0.9,
            idle_ms: 0,
            turn_cause: TurnCause::First,
        };
        ledger.append(&record).expect("追加");
        let rows = Ledger::read(ledger.path()).expect("读取");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].input_hit, 90);
    }
}
