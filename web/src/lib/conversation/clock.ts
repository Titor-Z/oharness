/**
 * 消息 footer 用的时钟文案。规则照 dsh `ui-chat/message-chrome.ts`：
 * 同一天只给 `HH:mm`；本年其他日期前面加 `clock.md` 模板（`{m}月{d}日`）；
 * 跨年加 `clock.ymd` 模板（`{y}年{m}月{d}日`）。模板取自
 * `ui-chat/src/client/locale.ts` 的 zh 字典。
 */

/**
 * 补零到两位。
 * @param value 数字。
 */
function pad2(value: number): string {
  return String(value).padStart(2, "0");
}

/**
 * 把时间点格式化成消息时钟。
 * @param time epoch ms。
 * @param now 参照时刻，默认取当前时间。
 */
export function formatMessageClock(time: number, now: number = Date.now()): string {
  const date = new Date(time);
  const reference = new Date(now);
  const clock = `${pad2(date.getHours())}:${pad2(date.getMinutes())}`;

  const sameDay =
    date.getFullYear() === reference.getFullYear() &&
    date.getMonth() === reference.getMonth() &&
    date.getDate() === reference.getDate();
  if (sameDay) return clock;

  const y = date.getFullYear();
  const m = date.getMonth() + 1;
  const d = date.getDate();
  const prefix = y === reference.getFullYear() ? `${m}月${d}日` : `${y}年${m}月${d}日`;
  return `${prefix} ${clock}`;
}
