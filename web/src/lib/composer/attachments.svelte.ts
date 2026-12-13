/**
 * 草稿附件：拖入即上传，失败可重试，发送前按 ready 过滤。
 */
import { AttachmentsClient } from "@/lib/api/attachmentsClient";
import type { AttachmentRef } from "@/lib/api/attachmentsClient";

/** 一条草稿附件。 */
export interface DraftAttachment {
  /** 本地行键；同字节同名的文件在草稿里仍各占一行。 */
  key: string;
  /** 原始文件名。 */
  name: string;
  /** 文件字节数。 */
  bytes: number;
  /** 上传状态。 */
  status: "uploading" | "ready" | "error";
  /** 已上传字节。 */
  loaded: number;
  /** 总字节；未知为 0。 */
  total: number;
  /** 失败原因。 */
  error: string | null;
  /** 图片的本地预览地址；非图片为 null。 */
  previewUrl: string | null;
  /** 服务端返回的只读路径；未就绪时为空串。 */
  path: string;
  /** 服务端返回的内容摘要；未就绪时为空串。 */
  id: string;
}

/** 草稿附件集合。 */
export class AttachmentsStore {
  /** 当前草稿里的附件，按加入顺序。 */
  public items = $state<DraftAttachment[]>([]);

  /** 接口客户端。 */
  private readonly client = new AttachmentsClient();

  /** 每个本地行键对应的取消句柄与原始文件。 */
  private readonly jobs = new Map<string, { controller: AbortController; file: File }>();

  /** 自增序号，保证行键唯一。 */
  private sequence = 0;

  /** 是否还有附件在上传。 */
  public get uploading(): boolean {
    return this.items.some((item) => item.status === "uploading");
  }

  /** 已就绪的附件句柄。 */
  public get ready(): AttachmentRef[] {
    return this.items
      .filter((item) => item.status === "ready")
      .map((item) => ({ name: item.name, bytes: item.bytes, path: item.path }));
  }

  /**
   * 加入一批文件并立即上传；同名同大小的已在草稿里则跳过。
   * @param files 浏览器给的文件列表。
   */
  public add(files: readonly File[]): void {
    for (const file of files) {
      if (file.size === 0) continue;
      const exists = this.items.some(
        (item) => item.name === file.name && item.bytes === file.size && item.status !== "error",
      );
      if (exists) continue;
      this.items.push({
        key: `${Date.now()}-${this.sequence++}`,
        name: file.name === "" ? "file" : file.name,
        bytes: file.size,
        status: "uploading",
        loaded: 0,
        total: file.size,
        error: null,
        previewUrl: file.type.startsWith("image/") ? URL.createObjectURL(file) : null,
        path: "",
        id: "",
      });
      this.start(this.items.at(-1)!, file);
    }
  }

  /**
   * 移除一条；上传中会先中止。
   * @param key 本地行键。
   */
  public remove(key: string): void {
    const job = this.jobs.get(key);
    job?.controller.abort();
    this.jobs.delete(key);
    const item = this.items.find((row) => row.key === key);
    if (item?.previewUrl != null) URL.revokeObjectURL(item.previewUrl);
    this.items = this.items.filter((row) => row.key !== key);
    // 已上传成功的连服务端那份字节一起删，不让附件目录只增不减。
    // 只删自己那个文件名；同一份字节还挂在别名下时，服务端会留着对象。
    if (item === undefined || item.id === "") return;
    void this.client.remove(item.id, item.name).catch(() => undefined);
  }

  /**
   * 重试一条失败的附件。
   * @param key 本地行键。
   */
  public retry(key: string): void {
    const item = this.items.find((row) => row.key === key);
    if (item === undefined || item.status !== "error") return;
    item.status = "uploading";
    item.error = null;
    item.loaded = 0;
    item.total = item.bytes;
    this.start(item, null);
  }

  /** 清空草稿附件；发送成功后调用。 */
  public reset(): void {
    for (const job of this.jobs.values()) job.controller.abort();
    this.jobs.clear();
    for (const item of this.items) {
      if (item.previewUrl != null) URL.revokeObjectURL(item.previewUrl);
    }
    this.items = [];
  }

  /**
   * 上传一条；失败时切成错误态。
   * @param item 草稿行。
   * @param file 原始文件；重试时为 null，用 jobs 里留的副本。
   */
  private start(item: DraftAttachment, file: File | null): void {
    const source = file ?? this.jobs.get(item.key)?.file;
    if (source === undefined) {
      item.status = "error";
      item.error = "原文件已丢失";
      return;
    }
    const controller = new AbortController();
    this.jobs.set(item.key, { controller, file: source });
    void this.client
      .upload(
        source,
        (loaded, total) => {
          item.loaded = loaded;
          item.total = total === 0 ? item.bytes : total;
        },
        controller.signal,
      )
      .then((stored) => {
        item.status = "ready";
        item.path = stored.path;
        item.id = stored.id;
        item.name = stored.name;
        item.loaded = item.bytes;
        item.total = item.bytes;
        // 上传期间被点 × 移除的：字节已经落了盘，拾紧删掉，不留孤儿。
        if (!this.items.some((row) => row.key === item.key)) {
          void this.client.remove(stored.id, stored.name).catch(() => undefined);
        }
      })
      .catch((error: unknown) => {
        if (controller.signal.aborted) return;
        item.status = "error";
        item.error = error instanceof Error ? error.message : String(error);
      })
      .finally(() => {
        // 失败时保留原始文件，重试不用重新选一遍。
        if (item.status === "ready" && this.jobs.get(item.key)?.controller === controller) {
          this.jobs.delete(item.key);
        }
      });
  }
}

/** 全局草稿附件。 */
export const attachments = new AttachmentsStore();
