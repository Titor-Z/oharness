<script lang="ts">
  import { FISH_LOGO_PATH, FISH_LOGO_VIEWBOX } from "./fish-logo.ts";

  /** 品牌图形（鲸鱼）。高度给定，宽度按原生比例推导。 */
  interface Props {
    /** 渲染高度，默认 20。 */
    size?: number;
    /** 附加类名。 */
    class?: string;
  }

  let { size = 20, class: className }: Props = $props();

  const width = $derived((size * FISH_LOGO_VIEWBOX.width) / FISH_LOGO_VIEWBOX.height);
</script>

<svg
  class={className}
  width={width}
  height={size}
  viewBox={`0 0 ${FISH_LOGO_VIEWBOX.width} ${FISH_LOGO_VIEWBOX.height}`}
  fill="currentColor"
  aria-hidden="true"
>
  <path d={FISH_LOGO_PATH} />
</svg>
