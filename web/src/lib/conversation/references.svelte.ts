import { FilesClient } from "@/lib/api/filesClient";
import type { FileCandidate } from "@/lib/api/filesClient";
import { rank, rankPath } from "@/lib/conversation/fuzzy.ts";
import { relativeTimeLabel } from "@/lib/conversation/relativeTime.ts";
import { sessions } from "@/lib/conversation/sessions.svelte.ts";
import { CHIP_GLYPHS } from "@/lib/composer/chipMeta";
import type { MenuItem } from "@/lib/blocks/menuItem.ts";

/** 清单缓存有效期：目录内容变化不频繁，5 秒足够吃掉一次连续输入。 */
const CACHE_MS = 5_000;
/** 输入去抖：敲字期间不发请求。 */
const DEBOUNCE_MS = 250;
/** 菜单里最多给多少行。 */
const MAX_ROWS = 50;
/** 会话候选最多给多少行：会话标题区分度低，太多反而压掉文件候选。 */
const MAX_SESSION_ROWS = 20;

/**
 * 取路径的最后一段，用作工作区显示名。
 * @param path 工作区绝对路径。
 */
function workspaceName(path: string): string {
  const trimmed = path.replace(/\/+$/, "");
  return trimmed.slice(trimmed.lastIndexOf("/") + 1) || trimmed;
}

/**
 * `@` 引用候选：把 `GET /api/files` 的结果排好序交给菜单。
 *
 * 排序在前端做（服务端只做过滤与上限），因此档位与 `/` 菜单同一套 `fuzzy.ts`。
 * 失败静默为空组：候选取不到不能打断输入。
 */
export class ReferencesStore {
  /** 当前候选行。 */
  public rows = $state<FileCandidate[]>([]);
  /** 是否正在等接口。 */
  public loading = $state(false);
  /** 最近一次失败文案；只用于调试提示，不弹给用户。 */
  public error = $state<string | null>(null);
  /** 当前查询串；会话候选在本地过滤，需要跟着它重算。 */
  public query = $state("");

  /** 接口客户端。 */
  private readonly client = new FilesClient();
  /** `cwd|query` → 结果与时间戳。 */
  private readonly cache = new Map<string, { at: number; files: FileCandidate[] }>();
  /** 本页由菜单选过的路径（`cwd|path`），用于气泡里的 chip 确认。 */
  private readonly confirmed = new Set<string>();
  /** 去抖定时器。 */
  private timer: ReturnType<typeof setTimeout> | null = null;
  /** 在途请求的取消器。 */
  private controller: AbortController | null = null;
  /** 请求代号：只有最新一次能写状态。 */
  private generation = 0;

  /**
   * 记下一个被选中的路径。
   * @param cwd 会话工作目录。
   * @param path 相对路径。
   */
  public confirm(cwd: string, path: string): void {
    this.confirmed.add(`${cwd}|${path}`);
  }

  /**
   * 该路径是否已被本次页面确认过。
   * @param cwd 会话工作目录。
   * @param path 相对路径。
   */
  public isConfirmed(cwd: string, path: string): boolean {
    return this.confirmed.has(`${cwd}|${path}`);
  }

  /**
   * 按查询串刷新候选；自带去抖与取消。
   * @param cwd 会话工作目录；为空时立刻清空候选。
   * @param query 查询串。
   */
  public search(cwd: string | null, query: string): void {
    this.query = query;
    if (this.timer !== null) clearTimeout(this.timer);
    if (cwd === null) {
      this.rows = [];
      this.loading = false;
      return;
    }
    const hit = this.cache.get(`${cwd}|${query}`);
    if (hit !== undefined && Date.now() - hit.at < CACHE_MS) {
      this.rows = this.ranked(hit.files, query);
      this.loading = false;
      return;
    }
    this.loading = true;
    this.timer = setTimeout(() => void this.run(cwd, query), DEBOUNCE_MS);
  }

  /**
   * 真正发请求并写回状态。
   * @param cwd 会话工作目录。
   * @param query 查询串。
   */
  private async run(cwd: string, query: string): Promise<void> {
    this.controller?.abort();
    const controller = new AbortController();
    this.controller = controller;
    const generation = ++this.generation;
    try {
      const listing = await this.client.list(cwd, query, controller.signal);
      if (generation !== this.generation) return;
      this.cache.set(`${cwd}|${query}`, { at: Date.now(), files: listing.files });
      this.rows = this.ranked(listing.files, query);
      this.error = null;
    } catch (error) {
      if (controller.signal.aborted) return;
      if (generation !== this.generation) return;
      this.rows = [];
      this.error = error instanceof Error ? error.message : String(error);
    } finally {
      if (generation === this.generation) this.loading = false;
    }
  }

  /**
   * 会话候选：已建会话（含归档）里按标题模糊匹配，排除当前会话。
   *
   * 不额外请求后端——左栏本来就有一份列表，引用自己看得到的会话不该再开一条路由。
   */
  public sessionRows(): MenuItem[] {
    const now = Date.now();
    return [...sessions.active, ...sessions.archived]
      .filter((meta) => meta.id !== sessions.currentId)
      .map((meta) => ({ meta, level: rank(meta.title, this.query) }))
      .filter((item) => item.level < 2)
      .sort((left, right) => left.level - right.level || right.meta.updatedAt - left.meta.updatedAt)
      .slice(0, MAX_SESSION_ROWS)
      .map(({ meta }) => ({
        kind: "session",
        key: `session/${meta.id}`,
        group: "会话",
        icon: CHIP_GLYPHS.session,
        name: meta.id,
        title: meta.title.trim() === "" ? "未命名会话" : meta.title,
        detail: `${workspaceName(meta.workspacePath)} · ${relativeTimeLabel(meta.updatedAt, now)}`,
        nameLabel: null,
        aliasLabel: null,
      }));
  }

  /**
   * 当前候选的菜单形态：会话在最前，其后文件在前、目录在后，缺省行尾不带名字。
   */
  public items(): MenuItem[] {
    return [...this.sessionRows(), ...this.fileRows()];
  }

  /**
   * 文件与目录候选的菜单形态。
   */
  private fileRows(): MenuItem[] {
    return this.rows.map((item) => {
      const directory = item.kind === "dir";
      const name = directory ? `${item.path}/` : item.path;
      const slash = item.path.lastIndexOf("/");
      return {
        kind: item.kind,
        key: `${item.kind}/${item.path}`,
        group: directory ? "目录" : "文件",
        icon: CHIP_GLYPHS[directory ? "dir" : "file"],
        name,
        title: slash < 0 ? name : name.slice(slash + 1),
        detail: slash < 0 ? "" : item.path.slice(0, slash),
        nameLabel: null,
        aliasLabel: null,
        drill: directory,
      };
    });
  }

  /**
   * 按匹配档位排序并截断（文件在前、目录在后）。
   * @param files 服务端给的候选。
   * @param query 查询串。
   */
  private ranked(files: FileCandidate[], query: string): FileCandidate[] {
    return files
      .map((file) => ({ file, level: rankPath(file.path, query) }))
      .filter((item) => item.level < 3)
      .sort(
        (left, right) =>
          Number(left.file.kind === "dir") - Number(right.file.kind === "dir") ||
          left.level - right.level ||
          left.file.path.length - right.file.path.length,
      )
      .slice(0, MAX_ROWS)
      .map((item) => item.file);
  }
}

/** 全局引用候选。 */
export const references = new ReferencesStore();
