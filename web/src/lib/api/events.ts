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
    }
  | { kind: "error"; message: string };

/** 一轮结束时的汇总。 */
export type TurnDone = Extract<OharnessEvent, { kind: "done" }>;
