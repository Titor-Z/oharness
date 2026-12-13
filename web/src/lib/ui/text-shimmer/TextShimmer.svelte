<script lang="ts">
  import type { Snippet } from "svelte";
  import "./text-shimmer.css";

  /**
   * 运行中的文字渐变。
   *
   * 照 dsh `ui-primitives/src/client/TextShimmer.tsx` 的两层结构：真实文本保持可选中与可访问，
   * 上面盖一层 aria-hidden 的装饰副本，用 105° 遮罩扫过高亮色。只在 `active` 时渲染装饰层，
   * 依赖 `prefers-reduced-motion` 时直接隐藏。
   *
   * 与 dsh 的唯一差异：装饰副本的文字不走 DOM 节点，而是从 `text` 属性用 CSS 伪元素生成。
   * 若把副本渲染成真实节点，`innerText`、无障碍快照与任何非选区方式的取文都会得到两份，
   * 看起来就像界面把同一行写了两遍。
   */
  interface Props {
    /** 是否播放渐变。 */
    active?: boolean;
    /** 装饰副本用的原文；不传时只显示静态文本。 */
    text?: string;
    /** 真实文本。 */
    children?: Snippet;
  }

  let { active = false, text, children }: Props = $props();
</script>

<span class="root" data-shimmer={active || undefined}>
  <span class="content">{@render children?.()}</span>
  {#if active && text !== undefined}
    <span class="decoration" aria-hidden="true">
      <span class="sweep" data-shimmer-text={text}>
        <span class="highlight" data-shimmer-text={text}></span>
      </span>
    </span>
  {/if}
</span>
