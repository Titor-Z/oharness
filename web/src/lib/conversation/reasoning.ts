/**
 * 思考文本的显示处理。
 *
 * 两条规则照 dsh：`reasoning-text.ts` 裁掉 `<signature>` 段，
 * `ReasoningRow.tsx:23-45` 决定折叠摘要取哪一行。
 */

/**
 * 去掉思考文本开头的 `<signature>…</signature>`。
 * @param text 原始思考文本。
 * @returns 可显示文本；整段都是签名时返回空串。
 */
export function reasoningText(text: string): string {
  if (text[0] !== "<") return text;
  const opening = "<signature>";
  if (opening.startsWith(text)) return "";
  if (!text.startsWith(opening)) return text;
  const closing = "</signature>";
  const end = text.indexOf(closing, opening.length);
  if (end === -1) return "";
  let start = end + closing.length;
  while (start < text.length) {
    if (text[start] === "\n") start++;
    else if (text[start] === "\r" && text[start + 1] === "\n") start += 2;
    else break;
  }
  return text.slice(start);
}

/**
 * 折叠摘要：流式期间取「最近一个已完成段落的首行」，结束后取全文首行。
 * @param text 已裁剪的思考文本。
 * @param running 该思考是否还在流式增长。
 */
export function reasoningSummary(text: string, running: boolean): string {
  const line = running ? latestCompletedParagraphFirstLine(text) : firstLine(text);
  return line.replaceAll("**", "");
}

/** 全文首行。 */
function firstLine(text: string): string {
  const newline = text.indexOf("\n");
  return newline === -1 ? text : text.slice(0, newline);
}

/** 最近一个已完成段落的首行；段落以空行为界。 */
function latestCompletedParagraphFirstLine(text: string): string {
  let summary = "";
  let paragraphStart = 0;
  const separator = /\r?\n(?:[\t ]*\r?\n)+/g;
  for (;;) {
    const next = separator.exec(text);
    const paragraphEnd =
      next === null ? text.length : next.index + next[0].indexOf("\n");
    const newline = text.indexOf("\n", paragraphStart);
    if (newline !== -1 && newline <= paragraphEnd) {
      const candidate = text.slice(paragraphStart, newline).trim();
      if (candidate !== "") summary = candidate;
    }
    if (next === null) return summary;
    paragraphStart = next.index + next[0].length;
  }
}
