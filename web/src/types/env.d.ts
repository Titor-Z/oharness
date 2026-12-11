/**
 * 环境与资源声明。
 *
 * 不使用 `vite/client`：它会顺带引入 @types/node，把 setTimeout 的返回类型换成
 * NodeJS.Timeout，与浏览器语义的 `window.setTimeout` 冲突。
 */

/** 普通样式表：仅副作用导入。 */
declare module "*.css";

/** Vite 注入的环境变量。 */
interface ImportMeta {
  readonly env: Record<string, string | undefined>;
}
