import { SessionsClient } from "@/lib/api/sessionsClient";
import { settings } from "@/lib/settings/settings.svelte.ts";
import { presets } from "@/lib/settings/presets.svelte.ts";
import type { HistoryMessage, SessionMeta } from "@/lib/api/sessionsClient";

/**
 * 会话列表与「当前会话」。
 *
 * 只持有左栏需要的两份列表（活跃 / 已归档）；历史回放交给注入的 `onOpen`，
 * 这样本模块不必 import conversation store，两个 store 互不依赖。
 */
export class SessionsStore {
  /** 活跃会话，按 `updatedAt` 倒序。 */
  public active = $state<SessionMeta[]>([]);
  /** 已归档会话。 */
  public archived = $state<SessionMeta[]>([]);
  /** 当前会话 id。 */
  public currentId = $state<string | null>(null);
  /** 新建但还没跑过一轮的会话：后端列表只收有消息的会话，这一行只能本地持有。 */
  public pending = $state<SessionMeta | null>(null);
  /** 是否正在拉列表。 */
  public loading = $state(false);
  /** 最近一次失败的中文文案。 */
  public error = $state<string | null>(null);
  /** 「已归档」分组是否展开。 */
  public archivedOpen = $state(false);
  /** 正在行内改名的会话 id；空值表示没有。快捷键 ⌥⌘G 也走这里。 */
  public renamingId = $state<string | null>(null);

  /** 打开会话后把历史交给主界面；由 Shell 注入。 */
  public onOpen: ((messages: HistoryMessage[]) => void) | null = null;

  /** 会话接口客户端。 */
  private readonly client = new SessionsClient();

  /** 拉全部会话（含已归档），按归档态分桶。 */
  public async refresh(): Promise<void> {
    this.loading = true;
    try {
      const items = await this.client.list(true);
      this.active = items.filter((item) => item.archived === false);
      this.archived = items.filter((item) => item.archived);
      // 空会话不进列表，已出现的 pending 会话由服务端接手后即可丢掉本地那一行。
      const created = this.pending;
      this.pending =
        created !== null && items.every((item) => item.id !== created.id) ? created : null;
      this.error = null;
    } catch (error) {
      this.error = describe(error);
    } finally {
      this.loading = false;
    }
  }

  /** 内置预设 id；偏好里存着已不存在的预设时回落到它。 */
  private presetOrDefault(): string {
    const wanted = settings.defaultPreset;
    return presets.find(wanted)?.id ?? "standard";
  }

  /** 新建会话并切过去；主界面随即清空。
   * @param cwd 工作目录；省略用服务端进程的当前目录。
   */  public async create(cwd?: string): Promise<void> {
    try {
      await this.discardPending();
      const meta = await this.client.create({
        ...(cwd === undefined ? {} : { cwd }),
        thinkingLevel: settings.thinking,
        // 偏好里可能存着已被删掉的预设 id（如旧的 plan）；未命中时用内置默认。
        preset: this.presetOrDefault(),
      });
      this.pending = meta;
      this.currentId = meta.id;
      this.error = null;
      this.onOpen?.([]);
    } catch (error) {
      this.error = describe(error);
    }
  }

  /** 打开一个会话并回放历史。 */
  public async open(id: string): Promise<void> {
    try {
      // 切走前把没发过消息的空会话清掉，不留幽灵行。
      if (this.pending !== null && this.pending.id !== id) await this.discardPending();
      const detail = await this.client.get(id);
      this.currentId = id;
      this.error = null;
      this.onOpen?.(detail.messages);
    } catch (error) {
      this.error = describe(error);
    }
  }

  /**
   * 改名；空串表示回落派生标题。
   * @param id 会话 id。
   * @param title 新标题。
   */
  public async rename(id: string, title: string): Promise<void> {
    try {
      this.patch(await this.client.rename(id, title));
      this.error = null;
    } catch (error) {
      this.error = describe(error);
    }
  }

  /**
   * 归档或取消归档。
   * @param id 会话 id。
   * @param archived 是否归档。
   */
  public async archive(id: string, archived: boolean): Promise<void> {
    try {
      this.patch(await this.client.archive(id, archived));
      this.error = null;
    } catch (error) {
      this.error = describe(error);
    }
  }

  /**
   * 置顶或取消置顶。
   * @param id 会话 id。
   * @param pinned 是否置顶。
   */
  public async setPin(id: string, pinned: boolean): Promise<void> {
    try {
      this.patch(await this.client.setPin(id, pinned));
      this.error = null;
    } catch (error) {
      this.error = describe(error);
    }
  }

  /**
   * 删除一个会话；当前会话被删则回落到空态。
   * @param id 会话 id。
   */
  public async remove(id: string): Promise<void> {
    try {
      await this.client.delete(id);
      this.active = this.active.filter((item) => item.id !== id);
      this.archived = this.archived.filter((item) => item.id !== id);
      if (this.pending?.id === id) this.pending = null;
      if (this.currentId === id) {
        this.currentId = null;
        this.onOpen?.([]);
      }
      this.error = null;
    } catch (error) {
      this.error = describe(error);
    }
  }

  /**
   * 手动排序：把一组会话按给定顺序写回服务端。
   * @param ids 该组会话 id，按期望的先后顺序。
   */
  public async reorder(ids: string[]): Promise<void> {
    try {
      for (const meta of await this.client.reorder(ids)) this.patch(meta);
      this.error = null;
    } catch (error) {
      this.error = describe(error);
    }
  }

  /** 切走时丢掉没发过消息的空会话；本地行与服务端日志一起清掉。 */
  public async discardPending(): Promise<void> {
    const abandoned = this.pending;
    if (abandoned === null) return;
    this.pending = null;
    try {
      await this.client.delete(abandoned.id);
    } catch {
      // 空会话删失败不影响界面；下次刷新列表时服务端也不会返回它。
    }
  }

  /** 一轮跑完后刷新：标题由日志派生，只有重读列表才看得到。 */
  public async afterTurn(): Promise<void> {
    await this.refresh();
  }

  /**
   * 切换会话的模型；从下一次请求生效。
   * @param id 会话 id。
   * @param provider 供应商 id。
   * @param model 模型 id。
   */
  public async switchModel(id: string, provider: string, model: string): Promise<void> {
    try {
      this.patch(await this.client.switchModel(id, provider, model));
      this.error = null;
    } catch (error) {
      this.error = describe(error);
    }
  }

  /**
   * 切换会话的智能体（预设）；从下一轮生效。
   * @param id 会话 id。
   * @param preset 目标智能体 id。
   */
  public async switchPreset(id: string, preset: string): Promise<void> {
    try {
      this.patch(await this.client.switchPreset(id, preset));
      this.error = null;
    } catch (error) {
      this.error = describe(error);
    }
  }

  /**
   * 切换会话的思考档；从下一次请求生效。
   * @param id 会话 id。
   * @param level 思考档。
   */
  public async switchThinking(id: string, level: string): Promise<void> {
    try {
      this.patch(await this.client.switchThinking(id, level));
      this.error = null;
    } catch (error) {
      this.error = describe(error);
    }
  }

  /**
   * 进入行内改名。
   * @param id 会话 id。
   */
  public beginRename(id: string): void {
    this.renamingId = id;
  }

  /** 退出行内改名。 */
  public endRename(): void {
    this.renamingId = null;
  }

  /** 用服务端返回的摘要原地更新本地那一行；原来不在列表里就插到最前。 */
  private patch(meta: SessionMeta): void {
    // 空会话不在服务端列表里，只能原地更新本地那一行；置空会让它从列表里消失。
    if (this.pending?.id === meta.id) {
      this.pending = meta;
      return;
    }
    const target = meta.archived ? this.archived : this.active;
    const index = target.findIndex((item) => item.id === meta.id);
    const next =
      index < 0
        ? [meta, ...target]
        : target.map((item, position) => (position === index ? meta : item));
    if (meta.archived) {
      this.archived = next;
      this.active = this.active.filter((item) => item.id !== meta.id);
    } else {
      this.active = next;
      this.archived = this.archived.filter((item) => item.id !== meta.id);
    }
  }
}

/** 取错误文案。 */
function describe(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** 全局单例：一个窗口一份列表。 */
export const sessions = new SessionsStore();
