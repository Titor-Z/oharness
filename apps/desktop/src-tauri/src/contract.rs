//! 桌面端 IPC 契约。
//!
//! 这些类型是前端 TypeScript 类型的唯一来源：`cargo test export_bindings`
//! 会把它们导出到 `web/src/generated/`。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// 会话列表项。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../web/src/generated/")]
pub struct SessionSummary {
    /// 会话 ID，同时是日志文件名（去掉扩展名）。
    pub id: String,
    /// 首条用户输入，作为标题。
    pub title: String,
    /// 消息条数。
    pub message_count: usize,
    /// 修改时间，epoch 毫秒字符串。
    pub updated_at: String,
}

/// 成本条目。
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../web/src/generated/")]
pub struct CostLine {
    /// 未命中 token。
    pub input_miss: u64,
    /// 命中 token。
    pub input_hit: u64,
    /// 输出 token。
    pub output: u64,
    /// 费用（元）。
    pub cost: f64,
}

/// 成本汇总。
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../web/src/generated/")]
pub struct CostSnapshot {
    /// 本轮各步。
    pub steps: Vec<CostLine>,
    /// 本轮合计。
    pub turn_total: f64,
    /// 会话累计。
    pub session_total: f64,
    /// 缓存命中率。
    pub cache_hit_rate: f64,
}

/// 工具调用的可视化信息。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../web/src/generated/")]
pub struct ToolNotice {
    /// 工具名。
    pub name: String,
    /// 参数摘要。
    pub summary: String,
    /// 是否错误结果。
    pub is_error: bool,
}

/// 主进程推给前端的流式事件。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../web/src/generated/")]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ServerEvent {
    /// 文本增量。
    TextDelta {
        /// 增量文本。
        text: String,
    },
    /// 工具被调用。
    ToolStart {
        /// 工具信息。
        tool: ToolNotice,
    },
    /// 本轮结束。
    Done {
        /// 成本快照。
        cost: CostSnapshot,
        /// 步数。
        steps: usize,
    },
    /// 出错。
    Error {
        /// 错误信息。
        message: String,
    },
}
