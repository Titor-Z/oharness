/**
 * 会话统计的折叠。逐字段对齐 dsh `session-stats` 的 `sessionStats` 投影
 * （`packages/session/session-stats/src/projection.ts`）与它的窗口回退
 * `deriveStats`（`ui-chat/StatsPills.tsx`）：
 *
 * - `llmMs`：步的 `completed - start`；
 * - `ttftMs` / `ttftSteps`：首个非空增量 `firstToken - start`，及其承载步数；
 * - `decodeMs` / `decodeTokens`：`completed - firstToken` 与同一批步的提供方输出 token，
 *   只在有首 token 的步上累计；
 * - `toolMs`：按调用 id 配对 `callTime` → `resultTime`；
 * - `turns` / `steps`：有已闭合步的轮，与已闭合的步。
 *
 * 数字来自日志（每条助手消息带 `timing`，每个工具结果带分派时刻），
 * 因此重开会话后读到的是同一批数，不受分页或渲染裁剪影响。
 */

import type { HistoryMessage } from "@/lib/api/sessionsClient";

/** 会话统计的全量读数。 */
export interface SessionStats {
  /** 含至少一个已闭合步的轮数。 */
  turns: number;
  /** 已闭合的步数。 */
  steps: number;
  /** 输入 token（未命中 + 命中）。 */
  input: number;
  /** 命中缓存的输入 token。 */
  cached: number;
  /** 输出 token。 */
  output: number;
  /** 模型请求墙钟时间之和（ms）。 */
  llmMs: number;
  /** 工具时间之和（ms）。 */
  toolMs: number;
  /** 首 token 延迟之和（ms）。 */
  ttftMs: number;
  /** 记录了首 token 的步数。 */
  ttftSteps: number;
  /** 解码时间之和（ms）。 */
  decodeMs: number;
  /** 同一批步的输出 token。 */
  decodeTokens: number;
}

/** 全零读数。 */
export function emptyStats(): SessionStats {
  return {
    turns: 0,
    steps: 0,
    input: 0,
    cached: 0,
    output: 0,
    llmMs: 0,
    toolMs: 0,
    ttftMs: 0,
    ttftSteps: 0,
    decodeMs: 0,
    decodeTokens: 0,
  };
}

/**
 * 把日志回放出来的消息折成会话统计。
 * @param messages 服务端回放的消息。
 */
export function foldSessionStats(messages: HistoryMessage[]): SessionStats {
  const stats = emptyStats();
  let openTurn = false;
  for (const message of messages) {
    if (message.role === "user") {
      openTurn = true;
      continue;
    }
    if (openTurn) {
      stats.turns += 1;
      openTurn = false;
    }
    stats.steps += 1;
    stats.input += message.usage?.input ?? 0;
    stats.cached += message.usage?.cached ?? 0;
    stats.output += message.usage?.output ?? 0;
    foldTiming(stats, message);
    foldTools(stats, message);
  }
  return stats;
}

/**
 * 折叠一步的耗时。
 * @param stats 累加中的读数。
 * @param message 一条助手消息。
 */
function foldTiming(stats: SessionStats, message: HistoryMessage): void {
  const timing = message.timing;
  if (timing === undefined || timing === null) return;
  stats.llmMs += Math.max(0, timing.completed - timing.start);
  const first = timing.firstToken;
  if (first === null) return;
  stats.ttftMs += Math.max(0, first - timing.start);
  stats.ttftSteps += 1;
  if (message.usage === undefined) return;
  stats.decodeMs += Math.max(0, timing.completed - first);
  stats.decodeTokens += message.usage.output;
}

/**
 * 折叠一步内各工具调用的耗时。
 * @param stats 累加中的读数。
 * @param message 一条助手消息。
 */
function foldTools(stats: SessionStats, message: HistoryMessage): void {
  for (const call of message.toolCalls ?? []) {
    const start = call.callTime;
    const end = call.resultTime;
    if (start === null || start === undefined || end === null || end === undefined) continue;
    stats.toolMs += Math.max(0, end - start);
  }
}
