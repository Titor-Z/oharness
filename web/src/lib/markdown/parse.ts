/**
 * Markdown 解析：与 dsh `ui-primitives/markdown/parse.ts` 的流式语法一致。
 *
 * GFM 全开，`singleTilde: false`（`~~` 才是删除线，`10~20` 保持字面量）；
 * 加 CJK 友好强调扩展，处理「中文**加粗**中文」这类无空格边界。
 * 公式语法（TeX）暂不引入，等单独一步再加。
 */
import type { Root } from "mdast";
import { fromMarkdown } from "mdast-util-from-markdown";
import { gfmFromMarkdown } from "mdast-util-gfm";
import { gfm } from "micromark-extension-gfm";

import { cjkFriendlyStrong } from "./cjkFriendlyStrong";

/** GFM 选项：单个 `~` 不构成删除线。 */
const gfmOptions = { singleTilde: false };

/**
 * 把一段 markdown 解析成 mdast。
 * @param text markdown 原文。
 * @returns mdast 根节点。
 */
export function parseGfm(text: string): Root {
  return fromMarkdown(text, {
    extensions: [gfm(gfmOptions), cjkFriendlyStrong()],
    mdastExtensions: [gfmFromMarkdown()],
  }) as Root;
}
