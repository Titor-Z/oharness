/**
 * 代码高亮。与 dsh `ui-primitives/markdown/highlight.ts` 同一套做法：
 * shiki 的 fine-grained 同步核心 + JavaScript 正则引擎（不带 oniguruma WASM），
 * 主题用 `css-variables`，颜色全部来自样式表里的 `--shiki-*`。
 *
 * 启动只加载三种语法（TypeScript / shell / JSON），其余语言退化为等宽纯文本；
 * dsh 的懒加载（拿到语法后再重渲染）留到需要时再加。
 */
import { createJavaScriptRegexEngine } from "shiki/engine/javascript";
import { createCssVariablesTheme, createHighlighterCoreSync } from "shiki/core";
import langBash from "@shikijs/langs/shellscript";
import langJson from "@shikijs/langs/json";
import langTs from "@shikijs/langs/typescript";

/** 主题：颜色来自 `--shiki-*` 变量（见 styles/dsh/shiki.css）。 */
const theme = createCssVariablesTheme({ name: "css-variables" });

/** 启动即加载的语法。 */
const highlighter = createHighlighterCoreSync({
  themes: [theme],
  langs: [langTs, langBash, langJson],
  engine: createJavaScriptRegexEngine(),
});

/** 语言别名 → shiki 语法 id。 */
const ALIASES: Record<string, string> = {
  ts: "typescript",
  typescript: "typescript",
  js: "typescript",
  javascript: "typescript",
  sh: "shellscript",
  bash: "shellscript",
  shell: "shellscript",
  zsh: "shellscript",
  json: "json",
};

/**
 * 高亮一段代码。
 * @param code 代码原文。
 * @param lang markdown 围栏上的语言标记。
 * @returns `<pre class="shiki …">` 的 HTML；语言不受支持时返回 null。
 */
export function highlight(code: string, lang: string | undefined): string | null {
  const grammar = lang === undefined ? undefined : ALIASES[lang.trim().toLowerCase()];
  if (grammar === undefined) return null;

  return highlighter.codeToHtml(code, {
    lang: grammar,
    theme: "css-variables",
    // 与 dsh 的 pre 属性一致：背景/前景走变量，终行换行由容器决定。
    transformers: [],
  });
}
