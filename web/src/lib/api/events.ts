/**
 * 桥接层推送的事件类型。
 *
 * 形状由 `crates/oharness-serve/tests/contract.rs` 的字面 JSON 断言钉死，
 * 改动必须两边同步。
 */
export type OharnessEvent =
  | { kind: "textDelta"; text: string }
  | { kind: "reasoningDelta"; text: string }
  | { kind: "toolStart"; id: string; name: string; arguments: string }
  | { kind: "toolEnd"; id: string; name: string; isError: boolean; output: string }
  | {
      kind: "done";
      steps: number;
      turnTotal: number;
      sessionTotal: number;
      cacheHitRate: number;
      inputTokens: number;
      cachedTokens: number;
      outputTokens: number;
      /** 本轮模型请求墙钟时间（ms）：发起请求 → 消息组装完成。 */
      llmMs: number;
      /** 本轮工具时间（ms）：按调用 id 配对分派与结果。 */
      toolMs: number;
      /** 本轮首 token 延迟之和（ms）。 */
      ttftMs: number;
      /** 记录了首 token 的步数。 */
      ttftSteps: number;
      /** 本轮解码时间之和（ms）：首个非空增量 → 消息组装。 */
      decodeMs: number;
      /** 同一批步的输出 token。 */
      decodeTokens: number;
      /** 最后一步的上下文构成；没有用量时为 null。 */
      context: ContextUsage | null;
    }
  | { kind: "error"; message: string };

/** 一轮结束时的汇总。 */
export type TurnDone = Extract<OharnessEvent, { kind: "done" }>;

/** 上下文构成：总量 + 三段分摊。 */
export interface ContextUsage {
  /** 已用上下文（提示词 token）。 */
  used: number;
  /** 系统提示词。 */
  system: number;
  /** 工具定义。 */
  tools: number;
  /** 对话消息（历史 + 工具结果 + 用户输入）。 */
  messages: number;
}
