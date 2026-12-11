/**
 * 从 src/styles/dsh 里复制的 dsh 令牌表生成两样东西：
 *   1. src/styles/theme.css            —— Tailwind v4 的 @theme 映射
 *   2. src/styles/tokens.generated.ts  —— 令牌名单，供 /kitchen 陈列页渲染
 *
 * 令牌的值一律指向 dsh 的 CSS 变量，不在本仓库复制具体色值，避免两处漂移。
 * 手写这个文件属于违规：改样式请改 src/styles/dsh 里的原件。
 */
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");

/** 读取一个 dsh 样式表。 */
function sheet(name) {
  return readFileSync(resolve(root, "src/styles/dsh", name), "utf8");
}

/** 按出现顺序收集去重后的 CSS 变量名。 */
function variables(text, prefix) {
  const found = [];
  const pattern = new RegExp(`(${prefix}[a-z0-9-]+)`, "g");
  for (const match of text.matchAll(pattern)) {
    if (!found.includes(match[1])) found.push(match[1]);
  }
  return found;
}

const platform = sheet("design-platform.css");
const base = sheet("base.css");

const aliases = variables(platform, "--dsw-alias-");
const radii = variables(`${platform}${base}`, "--dsw-radius-");
const shadows = variables(`${platform}${base}${sheet("gradient-shadow-text.css")}`, "--dsw-shadow-");

/** 逐行缩进输出映射块。 */
function mapBlock(entries) {
  return entries.map(([to, from]) => `  ${to}: var(${from});`).join("\n");
}

const colorBlock = mapBlock(aliases.map((name) => [`--color-${name.slice("--dsw-alias-".length)}`, name]));
const radiusBlock = mapBlock(radii.map((name) => [`--radius-${name.slice("--dsw-radius-".length)}`, name]));
const shadowBlock = mapBlock(
  shadows.map((name) => [`--shadow-${name.slice("--dsw-shadow-".length).replace(/-/g, "-")}`, name]),
);

const css = `/* 由 scripts/gen-theme.mjs 生成，勿手改。令牌源头见 src/styles/dsh/*.css。 */
@theme inline {
  /* inline：utility 直接引用 --dsw-alias-*，在元素上求值。
     非 inline 时变量定义在 :root，而 dsh 的别名定义在 body 上，会解析失败。 */
  /* 关闭 Tailwind 默认调色板：界面颜色只能来自 dsh 令牌。 */
  --color-*: initial;

${colorBlock}

${radiusBlock}

${shadowBlock}

  /* 字体与动效曲线同样取自 dsh 的令牌。 */
  --font-sans: var(--dsw-font-family);
  --font-brand: var(--dsw-font-family-brand);
  --font-mono: var(--ds-font-family-code);
  --ease-ds: var(--ds-ease-in-out);
  --ease-ds-fast: var(--ds-ease-in-out);
}
`;

writeFileSync(resolve(root, "src/styles/theme.css"), css);

const ts = `/* 由 scripts/gen-theme.mjs 生成，勿手改。 */
/** dsh 的颜色令牌名（不含 --dsw-alias- 前缀）。 */
export const COLOR_TOKENS = ${JSON.stringify(aliases.map((name) => name.slice("--dsw-alias-".length)), null, 2)} as const;

/** dsh 的圆角令牌名（不含 --dsw-radius- 前缀）。 */
export const RADIUS_TOKENS = ${JSON.stringify(radii.map((name) => name.slice("--dsw-radius-".length)), null, 2)} as const;

/** dsh 的阴影令牌名。 */
export const SHADOW_TOKENS = ${JSON.stringify(shadows, null, 2)} as const;
`;

mkdirSync(resolve(root, "src/styles"), { recursive: true });
writeFileSync(resolve(root, "src/styles/tokens.generated.ts"), ts);

console.log(
  `theme.css: 颜色 ${aliases.length} / 圆角 ${radii.length} / 阴影 ${shadows.length}`,
);
