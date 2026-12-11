/**
 * mdast → HTML 字符串。
 *
 * 只产出 dsh 样式表 `markdown.css`（拷自 `MarkdownText.module.css`）认识的
 * 结构与类名：表格包一层 `.md-table-scroll`（≥4 列再加 `md-table-wide`），
 * 代码块是 `cb-block`（横幅 + shiki 高亮）。原文里的 HTML 节点不渲染（等同丢弃），
 * 避免把模型输出当标签执行。
 */
import type { Element } from "hast";
import { toHtml } from "hast-util-to-html";
import type { Table } from "mdast";
import { type Handlers, toHast } from "mdast-util-to-hast";

import { highlight } from "./highlight";
import { parseGfm } from "./parse";

/** 列数达到该值的表格按宽表处理（dsh 的 `md-table-wide` 钩子）。 */
const WIDE_TABLE_COLUMNS = 4;

/** to-hast 的自定义处理器。 */
const handlers: Handlers = {
  /** 丢弃原文里的 HTML 节点，避免执行模型输出里的标签。 */
  html: () => undefined,
  /** 代码块：横幅（语言 + 复制）+ shiki 高亮，语法不支持时退化为纯文本。 */
  code: (_state, node) => {
    const body = highlight(node.value, node.lang ?? undefined)
      ?? `<pre class="cb-plain">${escapeHtml(node.value)}</pre>`;
    return { type: "raw", value: block(node.lang ?? undefined, node.value, body) };
  },
  /** 表格：包一层横向滚动容器；宽表追加 `md-table-wide`。 */
  table: (state, node: Table): Element => {
    const columns = node.children.at(0)?.children.length ?? 0;
    const wide = columns >= WIDE_TABLE_COLUMNS ? ["md-table-wide"] : [];
    return {
      type: "element",
      tagName: "div",
      properties: { className: ["md-table-scroll", ...wide] },
      children: [
        { type: "element", tagName: "table", properties: {}, children: state.all(node) },
      ],
    };
  },
};

/** 复制按钮的文案：dsh 的 `copy` / `copied`。 */
const COPY_LABEL = "复制";
const COPIED_LABEL = "复制成功";

/**
 * 拼一个代码块的 HTML：外层卡片 + 横幅 + 高亮后的正文。
 * @param lang 围栏上的语言标记。
 * @param code 代码原文（用于复制）。
 * @param body 已渲染好的 `<pre>`。
 */
function block(lang: string | undefined, code: string, body: string): string {
  const encoded = encodeURIComponent(code.endsWith("\n") ? code.slice(0, -1) : code);
  return [
    '<div class="cb-block">',
    '<div class="cb-banner-wrap"><div class="cb-banner">',
    `<div class="cb-infostring">${escapeHtml(lang ?? "")}</div>`,
    '<div class="cb-action">',
    `<button type="button" class="cb-copy" data-code="${encoded}" data-idle="${COPY_LABEL}" data-done="${COPIED_LABEL}">${COPY_LABEL}</button>`,
    "</div></div></div>",
    body,
    "</div>",
  ].join("");
}

/**
 * 渲染一段 markdown。
 * @param text markdown 原文。
 * @returns HTML 字符串，可直接交给 `{@html}`。
 */
/** HTML 转义。 */
function escapeHtml(text: string): string {
  return text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

export function renderMarkdown(text: string): string {
  // 代码块由本组件事先渲染成 `<pre>` 字符串，故允许 raw 节点通过；
  // 原文里的 HTML 仍被 `html` 处理器丢弃，不会被当成标签执行。
  return toHtml(toHast(parseGfm(text), { handlers }), { allowDangerousHtml: true });
}
