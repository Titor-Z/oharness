/**
 * 相对时间文案。
 *
 * 分段阈值逐字照搬 dsh 的 `ui-primitives/src/client/relative-time.ts:25-36`；
 * 文案取自 `ui-workspace/src/client/locales.ts` 的 `time.*` 词条。行内标签不带「前」后缀，
 * 与 dsh 截图里的「18小时」一致。
 */

/** 一分钟。 */
const MINUTE = 60_000;

/** 一小时。 */
const HOUR = 60 * MINUTE;

/** 一天。 */
const DAY = 24 * HOUR;

/**
 * 距给定时刻的相对时间文案。
 * @param at 目标时刻，epoch 毫秒。
 * @param now 当前时刻，epoch 毫秒。
 */
export function relativeTimeLabel(at: number, now: number): string {
  const diff = Math.max(0, now - at);
  if (diff < MINUTE) return "刚刚";
  if (diff < HOUR) return `${Math.floor(diff / MINUTE)}分钟`;
  if (diff < DAY) return `${Math.floor(diff / HOUR)}小时`;
  if (diff < 30 * DAY) return `${Math.floor(diff / DAY)}天`;
  if (diff < 365 * DAY) return `${Math.floor(diff / (30 * DAY))}个月`;
  return `${Math.floor(diff / (365 * DAY))}年`;
}
