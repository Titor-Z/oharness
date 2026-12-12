/**
 * 本地桥的公共请求层。
 *
 * 契约以仓库内 Rust 侧为准：`crates/oharness-serve/src/main.rs`。
 * 端口与 `~/.oharness/config.json` 的 `server.port` 一致（8787 已被本地网关占用）。
 */

/** 默认本地桥地址（浏览器里开发时使用）。 */
const DEFAULT_BRIDGE_BASE = "http://127.0.0.1:8788";

/**
 * 本地桥地址。
 *
 * 桌面壳端口可能与默认值不同，启动时会通过 `window.__OHARNESS_BRIDGE__` 注入实际地址。
 */
export const BRIDGE_BASE =
  (globalThis as { __OHARNESS_BRIDGE__?: string }).__OHARNESS_BRIDGE__ ?? DEFAULT_BRIDGE_BASE;

/** 接口返回的错误体。 */
interface ErrorBody {
  /** 中文错误信息。 */
  message: string;
}

/**
 * 发请求并解 JSON；非 2xx 抛带后端文案的错误。
 * @param method HTTP 方法。
 * @param path 以 `/` 开头的路径。
 * @param body 请求体；`undefined` 表示不带体。
 */
export async function request<T>(method: string, path: string, body?: unknown): Promise<T> {
  const response = await fetch(`${BRIDGE_BASE}${path}`, {
    method,
    headers: body === undefined ? undefined : { "content-type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  if (!response.ok) {
    const fallback = `接口返回 ${response.status}`;
    const text = await response.text();
    try {
      const parsed = JSON.parse(text) as ErrorBody;
      throw new Error(parsed.message ?? fallback);
    } catch (error) {
      throw error instanceof Error && error.message !== "" ? error : new Error(fallback);
    }
  }
  return (await response.json()) as T;
}
