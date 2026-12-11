import { ICON_SYMBOLS, type IconSymbolId } from "./artwork.ts";

/**
 * 图标精灵：在 body 里放一个隐藏的 `<svg>`，把每个字形与线重写成一个 `<symbol>`，
 * 图标组件通过 `<use>` 引用，从而继承 currentColor。
 *
 * 与 dsh 的 ui-theme/icon-sprite.ts 同构，但去掉了插件生命周期：
 * 只做「一次安装」，不做主题替换。
 */
const SVG_NS = "http://www.w3.org/2000/svg";

/** 从 symbol 上丢弃的根属性：只影响单次渲染，不属于可复用图形。 */
const DROPPED_ATTRIBUTES = new Set(["width", "height", "xmlns", "class", "aria-hidden"]);

/** 把一段 SVG 文档变成 `<symbol>`。 */
function toSymbol(id: string, markup: string): SVGSymbolElement {
  const root = new DOMParser().parseFromString(markup, "image/svg+xml").documentElement;
  const symbol = document.createElementNS(SVG_NS, "symbol");
  for (const { name, value } of root.attributes) {
    if (!DROPPED_ATTRIBUTES.has(name)) symbol.setAttribute(name, value);
  }
  symbol.id = id;
  symbol.append(...[...root.childNodes].map((node) => document.importNode(node, true)));
  return symbol;
}

/** 安装图标精灵；重复调用无副作用。 */
export function installIconSprite(): void {
  if (typeof document === "undefined") return;
  if (document.querySelector("[data-icon-sprite]") !== null) return;

  const sprite = document.createElementNS(SVG_NS, "svg");
  sprite.setAttribute("aria-hidden", "true");
  sprite.setAttribute("data-icon-sprite", "");
  sprite.style.cssText = "position: absolute; width: 0; height: 0; overflow: hidden";

  for (const [id, markup] of Object.entries(ICON_SYMBOLS) as [IconSymbolId, string][]) {
    sprite.append(toSymbol(id, markup));
  }

  document.body.prepend(sprite);
}
