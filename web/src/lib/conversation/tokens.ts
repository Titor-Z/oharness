/**
 * token 数的紧凑显示。规则照 dsh `ui-chat/chat/token-format.ts`：
 * 小于 1000 原样，小于一百万用 `{n}K`，再往上用 `{n}M`；换算后
 * ≥100 取整、否则保留一位小数。单位模板取自 `locale/src/locales/zh.ts`
 * 的 `number.thousand` / `number.million`。
 */

/**
 * 换算后的数字：≥100 取整，否则保留一位小数。
 * @param value 换算后的值。
 */
function scaled(value: number): string {
  return value >= 100 ? String(Math.round(value)) : String(Math.round(value * 10) / 10);
}

/**
 * 格式化 token 数。
 * @param value 非负整数。
 */
export function formatTokens(value: number): string {
  if (value < 1_000) return String(value);
  if (value < 1_000_000) return `${scaled(value / 1_000)}K`;
  return `${scaled(value / 1_000_000)}M`;
}

/**
 * 精确 token 数：三位分组（dsh `formatExactTokens`，zh 分隔符为半角逗号）。
 * @param value 非负整数。
 */
export function formatExactTokens(value: number): string {
  return String(value).replace(/\B(?=(\d{3})+(?!\d))/g, ",");
}

/**
 * 缓存命中率文案。规则照 dsh `formatCacheHitPercent`（默认整数位）：
 * 没有输入返回 null；全命中 100；部分命中四舍五入后不许显示成 100。
 * @param cached 命中缓存的输入 token。
 * @param input 输入 token 总数。
 */
export function formatCacheHitPercent(cached: number, input: number): string | null {
  if (input === 0) return null;
  if (cached >= input) return "100";
  const percent = Math.round((cached / input) * 100);
  return String(percent >= 100 ? 99 : percent);
}
