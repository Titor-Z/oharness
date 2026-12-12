import { WorkspacesClient, type WorkspaceEntry } from "@/lib/api/workspacesClient";
import { sessions } from "@/lib/conversation/sessions.svelte.ts";
import { saveSettings, settings } from "@/lib/settings/settings.svelte.ts";
import type { SessionMeta } from "@/lib/api/sessionsClient";

/** 左栏的一组：一个登记的工作区，或「未分组」。 */
export interface WorkspaceGroup {
  /** 分组键；「未分组」用空串。 */
  key: string;
  /** 显示名。 */
  name: string;
  /** 绝对路径；「未分组」为空串。 */
  path: string;
  /** 目录是否还在；「未分组」恒为 true。 */
  exists: boolean;
  /** 该组下的活跃会话，本地待定会话排在最前。 */
  rows: SessionMeta[];
  /** 该组下的已归档会话。 */
  archived: SessionMeta[];
  /** 树模式下的缩进层级；非树模式恒为 0。 */
  depth: number;
  /** 是否「未分组」桶；单列表模式下不存在。 */
  ungrouped: boolean;
}

/**
 * 工作区状态。
 *
 * 只做三件事：登记表、当前工作区、把会话按 `workspacePath` 分到各组。
 * 「移除登记」不动磁盘目录与会话日志，因此移除后那些会话会出现在「未分组」。
 */
class WorkspacesStore {
  /** 登记表。 */
  public items = $state<WorkspaceEntry[]>([]);
  /** 当前工作区路径；新建会话落在它里面。 */
  public current = $state<string>(settings.currentWorkspace);
  /** 是否正在读登记表。 */
  public loading = $state(false);
  /** 最近一次失败原因。 */
  public error = $state<string | null>(null);

  private readonly client = new WorkspacesClient();

  /** 读登记表；成功时顺带校正当前工作区（这是启动路径，要应用设置里的默认工作区）。 */
  public async load(): Promise<void> {
    this.loading = true;
    try {
      this.items = await this.client.list();
      this.error = null;
      this.settle(true);
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    } finally {
      this.loading = false;
    }
  }

  /**
   * 切到某个工作区。
   * @param path 工作区绝对路径。
   */
  public switchTo(path: string): void {
    this.current = path;
    settings.currentWorkspace = path;
    // 立刻落盘：否则刷新页面时读到的还是上一次的值。
    saveSettings();
  }

  /**
   * 登记一个新工作区并切过去。
   * @param path 绝对路径。
   * @param name 显示名；省略时用目录名。
   */
  public async add(path: string, name?: string): Promise<void> {
    await this.apply(() => this.client.add(path, name));
    this.switchTo(path);
  }

  /**
   * 改显示名。
   * @param path 工作区路径。
   * @param name 新名字；空串回到目录名。
   */
  public async rename(path: string, name: string): Promise<void> {
    await this.apply(() => this.client.rename(path, name));
  }

  /**
   * 手动排序工作区：登记顺序即左栏顺序。
   * @param paths 工作区路径，按期望的先后顺序。
   */
  public async reorder(paths: string[]): Promise<void> {
    await this.apply(() => this.client.reorder(paths));
  }

  /**
   * 移除登记；会话与目录都保留。
   * @param path 工作区路径。
   */
  public async remove(path: string): Promise<void> {
    await this.apply(() => this.client.remove(path));
    if (this.current === path) this.settle();
  }

  /**
   * 分组。三种模式都由这里出，渲染层只照单渲染：
   * `workspace` 一个登记工作区一组；`tree` 按路径层级嵌套；`flat` 不分组直出一条。
   * @param query 搜索词；非空时只按标题过滤，渲染层会强制展开。
   * @param mode 分组方式。
   */
  public groups(
    query = "",
    mode: "workspace" | "tree" | "flat" = "workspace",
  ): WorkspaceGroup[] {
    const matches = (item: SessionMeta): boolean => query === "" || item.title.includes(query);
    const pending = this.pendingRows();
    const bucket = (path: string): { rows: SessionMeta[]; archived: SessionMeta[] } => ({
      rows: sortRows(
        [...pending.filter((item) => item.workspacePath === path), ...sessions.active]
          .filter((item) => item.workspacePath === path && matches(item) && !item.archived),
      ),
      archived: sortRows(
        [...pending.filter((item) => item.workspacePath === path), ...sessions.archived]
          .filter((item) => item.workspacePath === path && matches(item) && item.archived),
      ),
    });
    const ungroupedOf = (known: Set<string>): { rows: SessionMeta[]; archived: SessionMeta[] } => {
      const loose = [...pending, ...sessions.active, ...sessions.archived].filter(
        (item) => !known.has(item.workspacePath) && matches(item),
      );
      return {
        rows: sortRows(loose.filter((item) => !item.archived)),
        archived: sortRows(loose.filter((item) => item.archived)),
      };
    };
    const known = new Set(this.items.map((entry) => entry.path));

    if (mode === "flat") {
      const all = [...pending, ...sessions.active, ...sessions.archived].filter(matches);
      return [
        {
          key: "",
          name: "会话",
          path: "",
          exists: true,
          rows: sortRows(all.filter((item) => !item.archived)),
          archived: sortRows(all.filter((item) => item.archived)),
          depth: 0,
          ungrouped: false,
        },
      ];
    }

    if (mode === "tree") {
      // 只保留「父工作区也登记了」的嵌套关系；否则拍平到顶层，避免出现找不到父级的孤儿缩进。
      const children = new Map<string, WorkspaceEntry[]>();
      const roots: WorkspaceEntry[] = [];
      for (const entry of this.items) {
        const parent = this.parentOf(entry.path, known);
        if (parent === null) {
          roots.push(entry);
          continue;
        }
        children.set(parent, [...(children.get(parent) ?? []), entry]);
      }
      const flatten = (entry: WorkspaceEntry, depth: number, out: WorkspaceGroup[]): void => {
        const { rows, archived } = bucket(entry.path);
        out.push({
          key: entry.path,
          name: entry.name,
          path: entry.path,
          exists: entry.exists,
          rows,
          archived,
          depth,
          ungrouped: false,
        });
        for (const child of children.get(entry.path) ?? []) flatten(child, depth + 1, out);
      };
      const groups: WorkspaceGroup[] = [];
      for (const entry of roots) flatten(entry, 0, groups);
      return finish(groups, ungroupedOf(known));
    }

    const groups: WorkspaceGroup[] = this.items.map((entry) => ({
      key: entry.path,
      name: entry.name,
      path: entry.path,
      exists: entry.exists,
      ...bucket(entry.path),
      depth: 0,
      ungrouped: false,
    }));
    return finish(groups, ungroupedOf(known));
  }

  /**
   * 树模式下的直接父工作区：路径上最近的、已登记的上级目录。
   * @param path 子工作区路径。
   * @param known 已登记路径集合。
   */
  private parentOf(path: string, known: Set<string>): string | null {
    let current = path;
    while (true) {
      const cut = current.replace(/\/+$/, "").lastIndexOf("/");
      if (cut <= 0) return null;
      current = current.slice(0, cut);
      if (known.has(current)) return current;
    }
  }

  /** 本地待定会话也参与分组，否则新建的空会话会从对应组里消失。 */
  private pendingRows(): SessionMeta[] {
    return sessions.pending === null ? [] : [sessions.pending];
  }

  /**
   * 让当前工作区落在登记表里。
   * 启动时优先用设置里的默认工作区；其余时机沿用上次的，再退到第一条，表空时清空。
   * @param useDefault 是否应用设置里的默认工作区；只有首次读取登记表时为真。
   */
  private settle(useDefault = false): void {
    const paths = this.items.map((entry) => entry.path);
    const saved = settings.defaultWorkspace;
    if (useDefault && saved !== "" && paths.includes(saved)) {
      this.switchTo(saved);
      return;
    }
    if (this.current !== "" && paths.includes(this.current)) return;
    this.switchTo(paths[0] ?? "");
  }

  /** 跑一次写操作并刷新登记表。 */
  private async apply(task: () => Promise<WorkspaceEntry[]>): Promise<void> {
    try {
      this.items = await task();
      this.error = null;
      this.settle();
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    }
  }
}

/** 全局单例。 */
export const workspaces = new WorkspacesStore();

/**
 * 组内排序：手动模式下置顶块在前，块内按写入的序号排（置顶行也能拖）；
 * 其余模式置顶在前、同层按最近更新倒序。
 * @param rows 会话行。
 */
function sortRows(rows: SessionMeta[]): SessionMeta[] {
  if (settings.orderBy === "manual") {
    return [...rows].sort((left, right) => {
      if (left.pinned !== right.pinned) return left.pinned ? -1 : 1;
      // 未排序的新会话（序号 0）留在顶部，按最近更新排。
      if (left.order === 0 || right.order === 0) {
        if (left.order !== right.order) return left.order === 0 ? -1 : 1;
        return right.updatedAt - left.updatedAt;
      }
      return left.order - right.order;
    });
  }
  return [...rows].sort((left, right) => {
    if (left.pinned !== right.pinned) return left.pinned ? -1 : 1;
    return right.updatedAt - left.updatedAt;
  });
}

/**
 * 收尾：丢掉空组，并在最后补一条「未分组」。
 * @param groups 已排好的组。
 * @param loose 未分组桶。
 */
function finish(
  groups: WorkspaceGroup[],
  loose: { rows: SessionMeta[]; archived: SessionMeta[] },
): WorkspaceGroup[] {
  const kept = groups.filter(
    (group) => group.rows.length > 0 || group.archived.length > 0,
  );
  if (loose.rows.length === 0 && loose.archived.length === 0) return kept;
  return [
    ...kept,
    {
      key: "",
      name: "未分组",
      path: "",
      exists: true,
      rows: loose.rows,
      archived: loose.archived,
      depth: 0,
      ungrouped: true,
    },
  ];
}
