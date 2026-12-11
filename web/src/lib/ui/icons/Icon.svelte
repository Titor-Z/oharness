<script lang="ts">
  import { ICON_ARTWORK, iconSymbolId, type IconGlyph, type IconWeight } from "./artwork.ts";

  /**
   * 产品图标。几何与尺寸取自 dsh 的 artwork（原样复制的设计资产），
   * 通过文档内精灵的 symbol 引用，继承 currentColor。
   */
  interface Props {
    /** 字形名。 */
    glyph: IconGlyph;
    /** 线重，默认 regular。 */
    weight?: IconWeight;
    /** 渲染高度，默认取该字形的默认可视尺寸。 */
    size?: number;
    /** 附加类名。 */
    class?: string;
  }

  let { glyph, weight = "regular", size, class: className }: Props = $props();

  /** 该字形的默认尺寸与非方形时的宽高比。 */
  const artwork = $derived(
    ICON_ARTWORK[glyph] as { size: number; aspect?: readonly [number, number] },
  );

  const height = $derived(size ?? artwork.size);
  const width = $derived(artwork.aspect === undefined ? height : (height * artwork.aspect[0]) / artwork.aspect[1]);
  const symbol = $derived(iconSymbolId(glyph, weight));
</script>

<svg width={width} height={height} class={className} data-icon={symbol} aria-hidden="true">
  <use href={`#${symbol}`} />
</svg>
