//! 桥接层的事件契约。
//!
//! 前端 TypeScript 侧的 `web/src/lib/api/events.ts` 与这里的形状一一对应：
//! 每帧是一条 `data: <json>`，`kind` 决定分支。改动这里必须同步改前端，并用
//! `tests/contract.rs` 里的字面 JSON 断言把形状钉死。

use serde::Serialize;

use crate::sessions_api::ContextUsage;

/// 推给前端的一帧事件。
#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum OharnessEvent {
    /// 助手文本增量。
    TextDelta {
        /// 增量文本。
        text: String,
    },
    /// 思考（推理）增量。
    ReasoningDelta {
        /// 增量文本。
        text: String,
    },
    /// 开始执行一个工具调用。
    ToolStart {
        /// 调用 id，与结果帧配对。
        id: String,
        /// 工具名。
        name: String,
        /// 调用参数（原始 JSON 文本）。
        arguments: String,
    },
    /// 一个工具调用结束。
    ToolEnd {
        /// 调用 id。
        id: String,
        /// 工具名。
        name: String,
        /// 是否为错误结果。
        is_error: bool,
        /// 结果正文。
        output: String,
    },
    /// 一轮结束。
    Done {
        /// 本轮步数（一次模型请求为一步）。
        steps: usize,
        /// 本轮费用（元）。
        turn_total: f64,
        /// 会话累计费用（元）。
        session_total: f64,
        /// 本轮缓存命中率，0~1。
        cache_hit_rate: f64,
        /// 本轮输入 token 总数（未命中 + 命中）。
        input_tokens: u64,
        /// 本轮命中缓存的输入 token。
        cached_tokens: u64,
        /// 本轮输出 token。
        output_tokens: u64,
        /// 本轮模型请求墙钟时间（ms）。
        llm_ms: u64,
        /// 本轮工具执行时间（ms）。
        tool_ms: u64,
        /// 本轮首 token 延迟之和（ms）。
        ttft_ms: u64,
        /// 记录了首 token 延迟的步数。
        ttft_steps: usize,
        /// 本轮解码耗时之和（ms）。
        decode_ms: u64,
        /// 同一批步的提供方输出 token。
        decode_tokens: u64,
        /// 最后一步的上下文构成；没有用量时为 None。
        context: Option<ContextUsage>,
    },
    /// 出错。前端应结束流式态并展示该文案。
    Error {
        /// 错误信息。
        message: String,
    },
}
