import { TurnClient } from "@/lib/api/turnClient";
import type { TurnDone, ContextUsage } from "@/lib/api/events";
import type { HistoryMessage } from "@/lib/api/sessionsClient";
import { StreamBuffer } from "@/lib/conversation/streamBuffer";
import type { AttachmentRef } from "@/lib/api/attachmentsClient";
import { emptyStats, foldSessionStats, type SessionStats } from "@/lib/conversation/sessionStats";

/** 助手一步里的一个内容块，顺序与模型产出一致。 */
export type StepBlock =
  | { kind: "thinking"; text: string }
  | { kind: "text"; text: string }
  | { kind: "toolCall"; call: TurnToolCall };

/** 一条消息：用户输入、模型的一步输出，或一次压缩留痕。 */
export interface TurnMessage {
  /** 角色。`compaction` 是本地操作留痕，不进模型请求。 */
  role: "user" | "assistant" | "compaction";
  /** 正文；流式期间逐步增长。 */
  text: string;
  /** 思考文本；该步没有思考时为空串。 */
  thinking: string;
  /** 该步的工具调用，顺序与模型产出顺序一致。 */
  toolCalls: TurnToolCall[];
  /** 该步的内容块，按产出顺序交错；渲染以它为准。 */
  blocks: StepBlock[];
  /** 生成该消息的本地时间（epoch ms），用于消息 footer 的时钟。 */
  time: number;
  /** 本轮耗时（ms），只写在末步；流式期间与用户消息为 null。 */
  durationMs: number | null;
  /** 本轮 token 用量，只写在末步；流式期间与用户消息为 null。 */
  usage: TurnUsage | null;
  /** 本轮是否被用户中断；只有末步会是 true。 */
  cancelled: boolean;
  /** `compaction` 行的压缩前 token。 */
  tokensBefore?: number;
  /** `compaction` 行的压缩后 token。 */
  tokensAfter?: number;
  /** `compaction` 行的缓存温度。 */
  cache?: string;
}

/** 过程行里的一条工具调用。 */
export interface TurnToolCall {
  /** 调用 id。 */
  id: string;
  /** 工具名。 */
  name: string;
  /** 调用参数（原始 JSON 文本）。 */
  arguments: string;
  /** 结果正文；还在跑时为空串。 */
  output: string;
  /** 是否为错误结果。 */
  isError: boolean;
  /** 是否还在执行。 */
  running: boolean;
}

/** 一轮的 token 用量，字段与 `done` 事件一致。 */
export interface TurnUsage {
  /** 输入 token 总数（未命中 + 命中）。 */
  input: number;
  /** 命中缓存的输入 token。 */
  cached: number;
  /** 输出 token。 */
  output: number;
}

/**
 * 会话状态。
 *
 * 本轮只保存内存里的消息与流式标志，不做持久化、不做会话列表；
 * 服务端自己的 JSONL 才是真账本。
 */
export class ConversationStore {
  /** 消息列表。 */
  public messages = $state<TurnMessage[]>([]);
  /** 是否有一轮正在流式返回。 */
  public streaming = $state(false);
  /** 是否正在手动压缩上下文；用于显示进行态并拦住重复压缩。 */
  public compacting = $state(false);
  /** 最近一次错误；成功开始时清空。 */
  public lastError = $state<string | null>(null);
  /** 最近一轮的汇总。 */
  public lastDone = $state<TurnDone | null>(null);
  /** 最近一轮的耗时（ms）；进行中为 null。 */
  public lastDurationMs = $state<number | null>(null);
  /** 会话累计：同一批字段的折叠值（旧会话回放时从日志重算）。 */
  public session = $state<SessionStats>(emptyStats());
  /** 最后一步的上下文构成（总量 + 三段）；没有用量时为 null。 */
  public context = $state<ContextUsage | null>(null);
  /** 当前会话 id；由外层在打开或新建会话时写入。 */
  public sessionId = $state<string | null>(null);
  /** 一轮跑完后的回调；由 Shell 注入，避免与 sessions store 互相 import。 */
  public onTurnDone: ((sessionId: string | null) => void) | null = null;

  /** 桥客户端。 */
  private readonly client = new TurnClient();

  /** 本轮开始时刻，用于算耗时。 */
  private startedAt = 0;

  /** 本轮 token 用量，`finish` 时写进消息并累计到会话。 */
  private pending: TurnUsage | null = null;

  /** 本轮的耗时读数，`finish` 时累计到会话。 */
  private pendingTiming = { llmMs: 0, toolMs: 0, ttftMs: 0, ttftSteps: 0, decodeMs: 0, decodeTokens: 0 };

  /** 本轮步数，`finish` 时累计到会话。 */
  private pendingSteps = 0;

  /** 上一步已有工具结果：再来正文就说明模型进入了下一步。 */
  private stepClosed = false;

  /**
   * 发一条输入并开始流式接收。
   * @param text 用户输入原文。
   * @param attachments 已上传的附件句柄。
   */
  public async send(text: string, attachments: AttachmentRef[] = []): Promise<void> {
    if (this.streaming) return;

    const time = Date.now();
    this.messages.push({
      role: "user",
      text,
      time,
      thinking: "",
      toolCalls: [],
      blocks: [],
      durationMs: null,
      usage: null,
      cancelled: false,
    });
    // 助手消息按「步」生成：第一步等到真有内容再出现，避免空气泡。
    this.streaming = true;
    this.stepClosed = false;
    this.lastError = null;
    this.lastDurationMs = null;
    this.pending = null;
    this.pendingSteps = 0;
    this.startedAt = Date.now();

    // 增量按帧合并后再写状态，否则每个 token 都会让整段 Markdown 重解析。
    const text_ = new StreamBuffer((delta) => this.append(delta));
    const reasoning = new StreamBuffer((delta) => this.appendThinking(delta));
    // 两个缓冲各自排队，跨类型时必须先写出前一类，否则块序会颠倒：
    // 工具事件是同步处理的，思考与正文还在帧队列里等下一帧。
    const flushThinking = (): void => reasoning.flush();
    const flushAll = (): void => {
      flushThinking();
      text_.flush();
    };

    await this.client.send(text, this.sessionId, {
      onDelta: (delta) => {
        flushThinking();
        text_.push(delta);
      },
      onReasoning: (delta) => {
        text_.flush();
        reasoning.push(delta);
      },
      onToolStart: (call) => {
        flushAll();
        this.startTool(call);
      },
      onToolEnd: (call) => {
        flushAll();
        this.endTool(call);
      },
      onDone: (result) => {
        flushAll();
        this.lastDone = result;
        this.pending = {
          input: result.inputTokens,
          cached: result.cachedTokens,
          output: result.outputTokens,
        };
        this.pendingSteps = result.steps;
        this.pendingTiming = {
          llmMs: result.llmMs,
          toolMs: result.toolMs,
          ttftMs: result.ttftMs,
          ttftSteps: result.ttftSteps,
          decodeMs: result.decodeMs,
          decodeTokens: result.decodeTokens,
        };
        this.context = result.context;
        this.finish();
        this.onTurnDone?.(this.sessionId);
      },
      onError: (message) => {
        text_.stop();
        reasoning.stop();
        this.lastError = message;
        this.finish();
      },
    }, attachments);
  }
  /**
   * 中断当前轮：本地立即结束流式态，并让服务端在下一步边界停下。
   * 已流出的部分正文留在界面上；服务端只记录已完成的步，重开会话会丢掉这段残料。
   */
  public stop(): void {
    if (!this.streaming) return;
    this.client.abort();
    void this.client.cancel();
    // 一步都没开始时先补一个空气泡，过程壳才有地方显示「已中断」。
    if (this.messages.at(-1)?.role === "user") this.step();
    this.finish(true);
  }

  /**
   * 换成一段历史（打开旧会话时用）。
   * @param messages 服务端回放出来的消息。
   */
  public replace(messages: HistoryMessage[]): void {
    this.streaming = false;
    this.lastError = null;
    this.lastDone = null;
    this.lastDurationMs = null;
    this.pending = null;
    this.pendingSteps = 0;
    this.pendingTiming = { llmMs: 0, toolMs: 0, ttftMs: 0, ttftSteps: 0, decodeMs: 0, decodeTokens: 0 };
    this.context = null;
    this.startedAt = 0;
    // 指令留痕不进对话；压缩留痕保留，供转录区渲染成可展开的压缩卡。
    this.messages = messages
      .filter((message) => message.role !== "command")
      .map((message) => ({
      role: message.role as TurnMessage["role"],
      text: message.text,
      thinking: message.thinking ?? "",
      toolCalls: (message.toolCalls ?? []).map((call) => ({
        id: call.id,
        name: call.name,
        arguments: call.arguments,
        output: call.output,
        isError: call.isError,
        running: false,
      })),
      blocks: blocksOf(message),
      time: message.time,
      durationMs: null,
      usage: message.usage ?? null,
      cancelled: false,
      tokensBefore: message.tokensBefore,
      tokensAfter: message.tokensAfter,
      cache: message.cache,
    }));
    // 读数从日志折叠，重开会话后与在本进程里跑完时一致。
    this.session = foldSessionStats(messages);
    // 上下文占用取最后一条带用量的助手消息（服务端已分摊好构成）；
    // 旧日志没有构成，按提示词总数记整条，环与百分比照常显示。
    const lastAssistant = messages.findLast(
      (message) => message.role === "assistant" && message.usage !== undefined,
    );
    this.context =
      lastAssistant?.context ??
      (lastAssistant?.usage === undefined
        ? null
        : { used: lastAssistant.usage.input, system: 0, tools: 0, messages: 0 });
  }

  /** 把正文增量拼到当前步上；块序列里连续的同类型合并。 */
  private append(delta: string): void {
    const step = this.step()!;
    step.text += delta;
    const tail = step.blocks.at(-1);
    if (tail !== undefined && tail.kind === "text") tail.text += delta;
    else step.blocks.push({ kind: "text", text: delta });
  }

  /** 把思考增量拼到当前步上；块序列里连续的同类型合并。 */
  private appendThinking(delta: string): void {
    const step = this.step()!;
    step.thinking += delta;
    const tail = step.blocks.at(-1);
    if (tail !== undefined && tail.kind === "thinking") tail.text += delta;
    else step.blocks.push({ kind: "thinking", text: delta });
  }

  /** 记下一个工具调用的开始。 */
  private startTool(call: { id: string; name: string; arguments: string }): void {
    const step = this.step()!;
    const item: TurnToolCall = {
      id: call.id,
      name: call.name,
      arguments: call.arguments,
      output: "",
      isError: false,
      running: true,
    };
    step.toolCalls.push(item);
    step.blocks.push({ kind: "toolCall", call: item });
  }

  /** 补上一个工具调用的结果。 */
  private endTool(call: { id: string; isError: boolean; output: string }): void {
    const step = this.messages.at(-1);
    if (step === undefined || step.role !== "assistant") return;
    const target = step.toolCalls.find((item) => item.id === call.id);
    if (target !== undefined) {
      target.output = call.output;
      target.isError = call.isError;
      target.running = false;
    }
    // 有结果之后再来的正文属于下一步。
    this.stepClosed = true;
  }

  /** 取当前步；需要时新开一条助手消息。 */
  private step(): TurnMessage {
    const last = this.messages.at(-1);
    if (last !== undefined && last.role === "assistant" && !this.stepClosed) return last;
    const message: TurnMessage = {
      role: "assistant",
      text: "",
      thinking: "",
      toolCalls: [],
      blocks: [],
      time: Date.now(),
      durationMs: null,
      usage: null,
      cancelled: false,
    };
    this.messages.push(message);
    this.stepClosed = false;
    return message;
  }

  /**
   * 结束流式态；空回复补一句占位，避免留一个空气泡。
   * @param cancelled 是否为用户主动中断。
   */
  private finish(cancelled = false): void {
    this.streaming = false;
    // dsh 把耗时钳到至少 1 秒（TurnProcessNodeView 的 Math.max(1000, …)）。
    this.lastDurationMs = this.startedAt === 0 ? null : Math.max(1000, Date.now() - this.startedAt);
    // 空步骤只可能来自「工具结束后没有任何正文」的尾巴，留着会被当成一轮的最终回答；
    // 用户主动中断时 `stop()` 特意补的那条要留下，过程壳才有地方显示「已中断」。
    if (!cancelled) this.dropEmptyTail();
    const last = this.messages.at(-1);
    if (last !== undefined && last.role === "assistant") {
      last.durationMs = this.lastDurationMs;
      last.usage = this.pending;
      this.session.turns += 1;
      this.session.steps += this.pendingSteps;
      this.session.llmMs += this.pendingTiming.llmMs;
      this.session.toolMs += this.pendingTiming.toolMs;
      this.session.ttftMs += this.pendingTiming.ttftMs;
      this.session.ttftSteps += this.pendingTiming.ttftSteps;
      this.session.decodeMs += this.pendingTiming.decodeMs;
      this.session.decodeTokens += this.pendingTiming.decodeTokens;
      if (this.pending !== null) {
        this.session.input += this.pending.input;
        this.session.cached += this.pending.cached;
        this.session.output += this.pending.output;
      }
      last.cancelled = cancelled;
    }
  }

  /** 丢掉末尾那条没有任何内容块的助手消息。 */
  private dropEmptyTail(): void {
    const last = this.messages.at(-1);
    if (last === undefined || last.role !== "assistant") return;
    if (last.blocks.length > 0 || last.text !== "" || last.toolCalls.length > 0) return;
    this.messages.pop();
  }
}

/**
 * 回放消息的块序列：优先用服务端给的有序 `blocks`，旧接口缺少时按字段合成。
 * @param message 服务端回放的一条消息。
 */
function blocksOf(message: HistoryMessage): StepBlock[] {
  if (message.blocks !== undefined && message.blocks.length > 0) {
    return message.blocks.map((block) => {
      switch (block.type) {
        case "thinking":
          return { kind: "thinking", text: block.text };
        case "text":
          return { kind: "text", text: block.text };
        case "toolCall":
          return {
            kind: "toolCall",
            call: {
              id: block.id,
              name: block.name,
              arguments: block.arguments,
              output: block.output,
              isError: block.isError,
              running: false,
            },
          };
      }
    });
  }
  const out: StepBlock[] = [];
  const thinking = message.thinking ?? "";
  if (thinking !== "") out.push({ kind: "thinking", text: thinking });
  if (message.text !== "") out.push({ kind: "text", text: message.text });
  for (const call of message.toolCalls ?? []) {
    out.push({
      kind: "toolCall",
      call: {
        id: call.id,
        name: call.name,
        arguments: call.arguments,
        output: call.output,
        isError: call.isError,
        running: false,
      },
    });
  }
  return out;
}

/** 全局单例：一个窗口一个会话。 */
export const conversation = new ConversationStore();
