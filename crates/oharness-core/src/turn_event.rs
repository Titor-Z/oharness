//! 一轮对话过程中的增量事件。
//!
//! 供调用方决定「推给谁」：服务端把它转成 SSE 帧，命令行把它打到标准输出。
//! 借用字符串只在回调期间有效，调用方需要留存时必须自己拷贝。

/// 一轮里发生的一件事。
#[derive(Debug)]
pub enum TurnEvent<'a> {
    /// 助手正文增量。
    Text(&'a str),
    /// 推理（思考）增量。
    Reasoning(&'a str),
    /// 开始执行一个工具调用。
    ToolStart {
        /// 调用 id，与工具结果配对。
        id: &'a str,
        /// 工具名。
        name: &'a str,
        /// 调用参数（原始 JSON 文本）。
        arguments: &'a str,
    },
    /// 一个工具调用结束。
    ToolEnd {
        /// 调用 id。
        id: &'a str,
        /// 工具名。
        name: &'a str,
        /// 是否为错误结果。
        is_error: bool,
        /// 结果正文；已按工具自身的截断规则处理。
        output: &'a str,
    },
}
