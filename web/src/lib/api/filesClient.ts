import { BRIDGE_BASE } from "./bridge";

/** 一个引用候选。 */
export interface FileCandidate {
  /** 相对 cwd 的路径，`/` 分隔。 */
  path: string;
  /** 是文件还是目录。 */
  kind: "file" | "dir";
}

/** 一次候选查询的结果。 */
export interface FileListing {
  /** 候选行，已按路径排序。 */
  files: FileCandidate[];
  /** 服务端是否因上限截断。 */
  truncated: boolean;
}

/** 引用候选接口客户端。 */
export class FilesClient {
  /**
   * 列工作区内的文件与目录。
   * @param cwd 会话工作目录（必须是已登记工作区内的绝对路径）。
   * @param query 过滤串；空串表示全列。
   * @param signal 取消信号。
   */
  public async list(cwd: string, query: string, signal?: AbortSignal): Promise<FileListing> {
    // 手拼查询串而不用 URLSearchParams：后者把空格写成 `+`，服务端按百分号解码后
    // 会当成字面加号，含空白的路径就永远匹配不到。
    const params = `cwd=${encodeURIComponent(cwd)}&q=${encodeURIComponent(query)}`;
    const response = await fetch(`${BRIDGE_BASE}/api/files?${params}`, { signal });
    if (!response.ok) {
      const text = await response.text();
      let message = `接口返回 ${response.status}`;
      try {
        const parsed = JSON.parse(text) as { message?: string };
        if (typeof parsed.message === "string") message = parsed.message;
      } catch {
        // 非 JSON 错误体沿用状态码文案。
      }
      throw new Error(message);
    }
    return (await response.json()) as FileListing;
  }
}
