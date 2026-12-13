import { BRIDGE_BASE } from "@/lib/api/bridge";
import type { AttachmentRef } from "@/lib/api/attachmentsClient";
import type { OharnessEvent, TurnDone } from "@/lib/api/events";

/** 一轮对话的回调。流结束时 `onDone` 或 `onError` 恰好触发一次。 */
export interface TurnHandlers {
  /** 收到一段助手正文增量。 */
  onDelta: (text: string) => void;
  /** 收到一段思考（推理）增量。 */
  onReasoning: (text: string) => void;
  /** 一个工具调用开始。 */
  onToolStart: (call: { id: string; name: string; arguments: string }) => void;
  /** 一个工具调用结束。 */
  onToolEnd: (call: { id: string; isError: boolean; output: string }) => void;
  /** 一轮正常结束。 */
  onDone: (result: TurnDone) => void;
  /** 出错：连不上、响应非 200、或后端推了 error 帧。 */
  onError: (message: string) => void;
}

/**
 * 本地桥的客户端。
 *
 * 用 `fetch` + 流式读取解 `text/event-stream`：每帧是一条 `data: <json>`，
 * 帧之间用空行分隔。只支持 POST 一轮，不做重连。
 */
export class TurnClient {
  /** 桥地址。 */
  public readonly baseUrl: string;

  /** 在途请求的取消句柄；没有轮次进行时为 null。 */
  private inFlight: AbortController | null = null;

  constructor(baseUrl = BRIDGE_BASE) {
    this.baseUrl = baseUrl;
  }

  /** 掐断本地的流读取；服务端要靠 `cancel()` 另行告知。 */
  public abort(): void {
    this.inFlight?.abort();
  }

  /** 通知服务端在下一个步边界停下当前轮；失败不抛出（本地已先停）。 */
  public async cancel(): Promise<void> {
    try {
      await fetch(`${this.baseUrl}/api/turn/cancel`, { method: "POST" });
    } catch {
      // 桥不可达时本地已经停了，这里不需要再报错。
    }
  }

  /**
   * 发一条用户输入，增量通过回调送出。
   * @param text 用户输入原文。
   * @param sessionId 会话 id；空值让后端新建一个会话。
   * @param handlers 回调集合。
   */
  public async send(
    text: string,
    sessionId: string | null,
    handlers: TurnHandlers,
    attachments: AttachmentRef[] = [],
  ): Promise<void> {
    let response: Response;
    const controller = new AbortController();
    this.inFlight = controller;
    try {
      response = await fetch(`${this.baseUrl}/api/turn`, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({
          sessionId,
          text,
          ...(attachments.length === 0 ? {} : { attachments }),
        }),
        signal: controller.signal,
      });
    } catch (error) {
      this.inFlight = null;
      // 用户主动中断与真的连不上要区分开：前者由 `stop()` 收尾，不写错误。
      if (controller.signal.aborted) return;
      handlers.onError(`连接本地桥失败：${String(error)}`);
      return;
    }

    if (response.ok === false || response.body === null) {
      this.inFlight = null;
      handlers.onError(`本地桥返回 ${response.status}`);
      return;
    }

    const reader = response.body.getReader();
    const decoder = new TextDecoder();
    let buffer = "";

    try {
      for (;;) {
        const { done, value } = await reader.read();
        if (done) break;
        buffer += decoder.decode(value, { stream: true });

        let boundary = buffer.indexOf("\n\n");
        while (boundary >= 0) {
          const frame = buffer.slice(0, boundary);
          buffer = buffer.slice(boundary + 2);
          if (this.dispatch(frame, handlers) === false) {
            this.inFlight = null;
            return;
          }
          boundary = buffer.indexOf("\n\n");
        }
      }
    } catch (error) {
      if (!controller.signal.aborted) handlers.onError(`读取流失败：${String(error)}`);
    } finally {
      if (this.inFlight === controller) this.inFlight = null;
    }
  }

  /**
   * 解一帧。
   * @returns 是否需要继续读流；收到终止帧时返回 false。
   */
  private dispatch(frame: string, handlers: TurnHandlers): boolean {
    for (const line of frame.split("\n")) {
      if (line.startsWith("data:") === false) continue;
      const event = this.parse(line.slice(5).trim());
      if (event === null) continue;

      switch (event.kind) {
        case "textDelta":
          handlers.onDelta(event.text);
          break;
        case "reasoningDelta":
          handlers.onReasoning(event.text);
          break;
        case "toolStart":
          handlers.onToolStart({ id: event.id, name: event.name, arguments: event.arguments });
          break;
        case "toolEnd":
          handlers.onToolEnd({ id: event.id, isError: event.isError, output: event.output });
          break;
        case "done":
          handlers.onDone(event);
          return false;
        case "error":
          handlers.onError(event.message);
          return false;
      }
    }
    return true;
  }

  /** 解析一帧的 JSON；坏帧直接丢弃。 */
  private parse(payload: string): OharnessEvent | null {
    try {
      return JSON.parse(payload) as OharnessEvent;
    } catch {
      return null;
    }
  }
}
