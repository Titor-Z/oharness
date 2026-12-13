/**
 * 附件上传客户端：原始字节 POST 到本地桥，文件名走查询串。
 */
import { BRIDGE_BASE } from "@/lib/api/bridge";

/** 服务端存好的附件。 */
export interface StoredAttachment {
  /** 内容摘要，同字节同 id。 */
  id: string;
  /** 净化后的文件名。 */
  name: string;
  /** 字节数。 */
  bytes: number;
  /** 模型可见的只读路径。 */
  path: string;
}

/** 发送时交给后端的附件句柄。 */
export interface AttachmentRef {
  /** 文件名。 */
  name: string;
  /** 字节数。 */
  bytes: number;
  /** 只读路径。 */
  path: string;
}

/** 本地桥的附件客户端。 */
export class AttachmentsClient {
  /**
   * 上传一份文件。
   * @param file 浏览器拿到的文件。
   * @param onProgress 上传进度回调（已传字节、总字节；总长未知时第二项为 0）。
   * @param signal 取消句柄。
   */
  public upload(
    file: File,
    onProgress: (loaded: number, total: number) => void,
    signal: AbortSignal,
  ): Promise<StoredAttachment> {
    return new Promise((resolve, reject) => {
      const request = new XMLHttpRequest();
      request.open(
        "POST",
        `${BRIDGE_BASE}/api/attachments?name=${encodeURIComponent(file.name)}`,
      );
      request.setRequestHeader("content-type", "application/octet-stream");
      request.upload.onprogress = (event) => {
        onProgress(event.loaded, event.lengthComputable ? event.total : 0);
      };
      request.onload = () => {
        if (request.status < 200 || request.status >= 300) {
          reject(new Error(this.errorOf(request) ?? `上传失败（${request.status}）`));
          return;
        }
        try {
          resolve(JSON.parse(request.responseText) as StoredAttachment);
        } catch {
          reject(new Error("上传响应无法解析"));
        }
      };
      request.onerror = () => reject(new Error("上传失败，检查本地桥是否在运行"));
      request.onabort = () => reject(new Error("已取消上传"));
      signal.addEventListener("abort", () => request.abort(), { once: true });
      request.send(file);
    });
  }

  /** 从错误响应里取后端文案。 */
  private errorOf(request: XMLHttpRequest): string | null {
    try {
      const body = JSON.parse(request.responseText) as { message?: string };
      return body.message ?? null;
    } catch {
      return null;
    }
  }

  /**
   * 已存附件的预览地址。
   * @param id 内容摘要。
   * @param name 文件名。
   */
  public url(id: string, name: string): string {
    return `${BRIDGE_BASE}/api/attachments?id=${encodeURIComponent(id)}&name=${encodeURIComponent(name)}`;
  }

  /**
   * 读一份附件为文本，供预览。
   * @param id 内容摘要。
   * @param name 文件名。
   */
  public async text(id: string, name: string): Promise<string> {
    const response = await fetch(this.url(id, name));
    if (!response.ok) throw new Error(`读取附件失败（${response.status}）`);
    return response.text();
  }

  /**
   * 删除一份已上传的附件：连服务端那份字节一起删，不让附件目录白长。
   * @param id 内容摘要。
   * @param name 文件名。
   */
  public async remove(id: string, name: string): Promise<void> {
    const response = await fetch(this.url(id, name), { method: "DELETE" });
    if (!response.ok) throw new Error(`删除附件失败（${response.status}）`);
  }
}
