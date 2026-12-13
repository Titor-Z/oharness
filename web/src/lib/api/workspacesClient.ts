import { request } from "./bridge";

/** 一个已登记的工作区。 */
export interface WorkspaceEntry {
  /** 绝对路径。 */
  path: string;
  /** 显示名（缺省是目录名）。 */
  name: string;
  /** 目录当前是否还在。 */
  exists: boolean;
}

/** 目录浏览的一层结果。 */
export interface BrowseResult {
  /** 当前目录绝对路径。 */
  path: string;
  /** 上一级路径；已在根上时为 null。 */
  parent: string | null;
  /** 主目录绝对路径，供「回到主目录」用。 */
  home: string;
  /** 左栏快捷位（主目录 / 桌面 / 文稿 / 下载）；不存在的目录后端不返回。 */
  places: { name: string; path: string }[];
  /** 本机盘符根；非 Windows 为空数组。`name` 是后端给的文案（如「系统 (C:)」），`kind` 是盘符类型。 */
  drives: { name: string; path: string; kind: string }[];
  /** 子目录。 */
  dirs: { name: string; path: string }[];
  /** 文件；只作展示，选择语义仍只认目录。 */
  files: { name: string; path: string; size: number | null }[];
  /** 条目超过单层上限时后端会截断。 */
  truncated: boolean;
}

/** 工作区接口客户端。 */
export class WorkspacesClient {
  /** 读登记表。 */
  public async list(): Promise<WorkspaceEntry[]> {
    return request<WorkspaceEntry[]>("GET", "/api/workspaces");
  }

  /**
   * 登记一个工作区；已登记时只更新名字。
   * @param path 绝对路径。
   * @param name 显示名；省略时用目录名。
   */
  public async add(path: string, name?: string): Promise<WorkspaceEntry[]> {
    return request<WorkspaceEntry[]>("POST", "/api/workspaces", { path, name });
  }

  /**
   * 只改显示名。
   * @param path 工作区路径。
   * @param name 新名字；空串表示回到目录名。
   */
  public async rename(path: string, name: string): Promise<WorkspaceEntry[]> {
    return request<WorkspaceEntry[]>("POST", "/api/workspaces/rename", { path, name });
  }

  /**
   * 手动排序：按传入路径重排工作区登记。
   * @param paths 工作区路径，按期望的先后顺序。
   */
  public async reorder(paths: string[]): Promise<WorkspaceEntry[]> {
    return request<WorkspaceEntry[]>("POST", "/api/workspaces/order", { paths });
  }

  /**
   * 移除登记；磁盘目录与会话日志都保留。
   * @param path 工作区路径。
   */
  public async remove(path: string): Promise<WorkspaceEntry[]> {
    return request<WorkspaceEntry[]>(
      "DELETE",
      `/api/workspaces?path=${encodeURIComponent(path)}`,
    );
  }

  /**
   * 列一层目录。
   * @param path 目录路径；省略时从主目录开始。
   * @param options 附加开关。
   */
  public async browse(
    path?: string,
    options: { hidden?: boolean } = {},
  ): Promise<BrowseResult> {
    const query = [
      ...(path === undefined ? [] : [`path=${encodeURIComponent(path)}`]),
      ...(options.hidden === true ? ["hidden=1"] : []),
    ].join("&");
    return request<BrowseResult>("GET", `/api/fs/list${query === "" ? "" : `?${query}`}`);
  }

  /**
   * 在系统资源管理器里打开一个目录。
   * @param path 目录路径。
   */
  public async reveal(path: string): Promise<{ opened: string }> {
    return request<{ opened: string }>("POST", "/api/fs/reveal", { path });
  }

  /**
   * 在父目录下新建一个子目录。
   * @param path 父目录。
   * @param name 新目录名。
   */
  public async mkdir(path: string, name: string): Promise<{ path: string }> {
    return request<{ path: string }>("POST", "/api/fs/mkdir", { path, name });
  }
}
