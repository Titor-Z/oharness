import { request } from "@/lib/api/bridge";
import type { ContextUsage } from "@/lib/api/events";

/**
 * 会话接口客户端。
 *
 * 契约以仓库内 Rust 侧为准：`crates/oharness-core/src/session_meta.rs`（摘要，camelCase）
 * 与 `crates/oharness-serve/src/sessions_api.rs`（列表与读取）。
 */

/** 累计用量。字段名与 `event.rs` 的 `Usage` 一致（`cacheRead` / `cacheWrite` 有显式 rename）。 */
export interface SessionUsage {
  /** 未命中缓存的输入 token。 */
  input: number;
  /** 输出 token。 */
  output: number;
  /** 命中缓存的输入 token。 */
  cacheRead: number;
  /** 写入缓存的输入 token。 */
  cacheWrite: number;
}

/** 单个模型的累计用量。 */
export interface SessionModelUsage {
  /** 供应商 id。 */
  provider: string;
  /** 模型 id。 */
  model: string;
  /** 步数。 */
  steps: number;
  /** 该模型的累计用量。 */
  usage: SessionUsage;
}

/** 会话摘要，也是左栏一行的数据来源。 */
export interface SessionMeta {
  /** 会话 id。 */
  id: string;
  /** 工作区键（目录名）。 */
  workspaceKey: string;
  /** 工作区绝对路径。 */
  workspacePath: string;
  /** 显示标题。 */
  title: string;
  /** 标题来源：`derived`（首条用户消息）或 `user`（手工改名）。 */
  titleSource: string;
  /** 创建时间，epoch 毫秒。 */
  createdAt: number;
  /** 最后活动时间，epoch 毫秒。 */
  updatedAt: number;
  /** 消息条数。 */
  messageCount: number;
  /** 轮数（用户输入次数）。 */
  turns: number;
  /** 当前供应商。 */
  provider: string;
  /** 当前模型。 */
  model: string;
  /** 当前思考档。 */
  thinkingLevel: string;
  /** 会话绑定的预设 id；空串表示老会话（按四个内置工具跑）。 */
  preset: string;
  /** 会话累计用量。 */
  usage: SessionUsage;
  /** 按模型分组的累计用量。 */
  models: SessionModelUsage[];
  /** 是否已归档。 */
  archived: boolean;
  /** 是否置顶；置顶会话排在本组最前。 */
  pinned: boolean;
  /** 手动排序序号，从 1 起；`0` 表示未排序。 */
  order: number;
  /** 索引文档版本。 */
  schemaVersion: number;
}

/** 回放出来的一个工具调用及其结果。 */
export interface HistoryToolCall {
  /** 调用 id。 */
  id: string;
  /** 工具名。 */
  name: string;
  /** 调用参数（原始 JSON 文本）。 */
  arguments: string;
  /** 结果正文；未执行完时为空串。 */
  output: string;
  /** 是否为错误结果。 */
  isError: boolean;
  /** 分派时刻（epoch 毫秒）；旧日志没有。 */
  callTime?: number | null;
  /** 结果时刻（epoch 毫秒）。 */
  resultTime?: number | null;
}

/** 助手一步里的内容块，按模型产出的原始顺序排列。 */
export type HistoryBlock =
  | { type: "thinking"; text: string }
  | { type: "text"; text: string }
  | ({ type: "toolCall" } & HistoryToolCall);

/** 从日志回放出来的一条消息（形状取自 `sessions_api.rs` 的 `history`）。 */
export interface HistoryMessage {
  /** 角色。`command` / `compaction` 是本地操作留痕，不进模型请求。 */
  role: "user" | "assistant" | "command" | "compaction";
  /** 正文。 */
  text: string;
  /** 消息时间，epoch 毫秒。 */
  time: number;
  /** 该步的思考文本；没有思考时为空串。 */
  thinking?: string;
  /** 该步的工具调用，顺序与模型产出顺序一致。 */
  toolCalls?: HistoryToolCall[];
  /** 该步的内容块（思考 / 正文 / 工具调用交错），顺序与模型产出一致；旧接口没有。 */
  blocks?: HistoryBlock[];
  /** assistant 消息的用量；user 消息没有。 */
  usage?: {
    /** 输入 token（未命中 + 命中）。 */
    input: number;
    /** 命中缓存的输入 token。 */
    cached: number;
    /** 输出 token。 */
    output: number;
  };
  /** 该步的时间事实（折在会话统计里用）；旧日志没有。 */
  timing?: {
    /** 发起请求时刻。 */
    start: number;
    /** 消息组装完成时刻。 */
    completed: number;
    /** 首个非空增量到达时刻。 */
    firstToken: number | null;
  } | null;
  /** 该步的上下文构成；旧日志没有。 */
  context?: ContextUsage | null;
  /** `command` 行的指令名。 */
  name?: string;
  /** `command` 行的执行结果：`ok` / `error`。 */
  status?: string;
  /** `compaction` 行的压缩前 token。 */
  tokensBefore?: number;
  /** `compaction` 行的压缩后 token。 */
  tokensAfter?: number;
  /** `compaction` 行的缓存温度。 */
  cache?: string;
}

/** 单个会话：摘要 + 历史。 */
export interface SessionDetail {
  /** 摘要。 */
  meta: SessionMeta;
  /** 历史消息。 */
  messages: HistoryMessage[];
}

/** 新建会话的可选参数。 */
export interface CreateSessionOptions {
  /** 供应商 id；省略用配置默认。 */
  provider?: string;
  /** 模型 id；省略用该供应商的首个模型。 */
  model?: string;
  /** 工作目录；省略用服务端进程的当前目录。 */
  cwd?: string;
  /** 思考档；省略用服务端默认。 */
  thinkingLevel?: string;
  /** Agent 预设 id；省略用 `standard`。 */
  preset?: string;
}

/** 会话接口客户端。 */
export class SessionsClient {
  /**
   * 列出会话摘要，按 `updatedAt` 倒序。
   * @param includeArchived 是否带出已归档的会话。
   */
  public async list(includeArchived = false): Promise<SessionMeta[]> {
    const query = includeArchived ? "?includeArchived=1" : "";
    return request<SessionMeta[]>("GET", `/api/sessions${query}`);
  }

  /**
   * 新建会话；创建后立即出现在服务端，但列表只收「有消息」的会话。
   * @param options 供应商 / 模型 / 工作目录。
   */
  public async create(options: CreateSessionOptions = {}): Promise<SessionMeta> {
    return request<SessionMeta>("POST", "/api/sessions", options);
  }

  /**
   * 读取单个会话的摘要与历史。
   * @param id 会话 id。
   */
  public async get(id: string): Promise<SessionDetail> {
    return request<SessionDetail>("GET", `/api/sessions/${encodeURIComponent(id)}`);
  }

  /**
   * 改名；空串表示回落派生标题。
   * @param id 会话 id。
   * @param title 新标题。
   */
  public async rename(id: string, title: string): Promise<SessionMeta> {
    return request<SessionMeta>("PATCH", `/api/sessions/${encodeURIComponent(id)}`, { title });
  }

  /**
   * 归档或取消归档。
   * @param id 会话 id。
   * @param archived 是否归档。
   */
  public async archive(id: string, archived: boolean): Promise<SessionMeta> {
    const action = archived ? "archive" : "unarchive";
    return request<SessionMeta>("POST", `/api/sessions/${encodeURIComponent(id)}/${action}`);
  }

  /**
   * 置顶或取消置顶。
   * @param id 会话 id。
   * @param pinned 是否置顶。
   */
  public async setPin(id: string, pinned: boolean): Promise<SessionMeta> {
    return request<SessionMeta>("POST", `/api/sessions/${encodeURIComponent(id)}/pin`, { pinned });
  }

  /**
   * 手动排序：按传入的 id 顺序重写序号。
   * @param ids 该组会话 id，按期望的先后顺序。
   */
  public async reorder(ids: string[]): Promise<SessionMeta[]> {
    return request<SessionMeta[]>("POST", "/api/sessions/order", { ids });
  }

  /**
   * 删除会话（日志、标题与归档标记一并移除）。
   * @param id 会话 id。
   */
  public async delete(id: string): Promise<void> {
    await request<{ deleted: string }>("DELETE", `/api/sessions/${encodeURIComponent(id)}`);
  }

  /**
   * 切换模型；从下一次请求生效。
   * @param id 会话 id。
   * @param provider 供应商 id。
   * @param model 模型 id。
   */
  public async switchModel(id: string, provider: string, model: string): Promise<SessionMeta> {
    return request<SessionMeta>("POST", `/api/sessions/${encodeURIComponent(id)}/model`, {
      provider,
      model,
    });
  }

  /**
   * 切换思考档；从下一次请求生效。
   * @param id 会话 id。
   * @param level 思考档。
   */
  public async switchThinking(id: string, level: string): Promise<SessionMeta> {
    return request<SessionMeta>("POST", `/api/sessions/${encodeURIComponent(id)}/thinking`, {
      level,
    });
  }

  /**
   * 切换智能体（预设）；从下一轮生效。
   * @param id 会话 id。
   * @param preset 目标智能体 id。
   */
  public async switchPreset(id: string, preset: string): Promise<SessionMeta> {
    return request<SessionMeta>("POST", `/api/sessions/${encodeURIComponent(id)}/preset`, {
      preset,
    });
  }
}
