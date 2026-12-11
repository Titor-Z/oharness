<script lang="ts">
  import type { Snippet } from "svelte";
  import "./text-shimmer.css";

  /**
   * 运行中的文字渐变。
   *
   * 照 dsh `ui-primitives/src/client/TextShimmer.tsx` 的两层结构：真实文本保持可选中与可访问，
   * 上面盖一层 aria-hidden 的装饰副本，用 105° 遮罩扫过高亮色。只在 `active` 时渲染装饰层，
   * 依赖 `prefers-reduced-motion` 时直接隐藏。
   */
  interface Props {
    /** 是否播放渐变。 */
    active?: boolean;
    /** 文字或片段。 */
    children?: Snippet;
  }

  let { active = false, children }: Props = $props();
</script>

<span class="root" data-shimmer={active || undefined}>
  <span class="content">{@render children?.()}</span>
  {#if active}
    <span class="decoration" aria-hidden="true">
      <span class="sweep">
        <span class="content highlight">{@render children?.()}</span>
      </span>
    </span>
  {/if}
</span>
