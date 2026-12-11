<script lang="ts">
  import type { Snippet } from "svelte";
  import "./tag.css";

  /** 标签色调。 */
  type Tone = "outline" | "solid" | "neutral" | "quiet" | "success" | "info" | "warning" | "danger";

  /**
   * 只读胶囊标签。规格见 ./tag.spec.md（来源 ui-primitives/Tag）。
   * 胶囊几何固定，只有调色板随 tone 变化。
   */
  interface Props {
    /** 调色板，默认 outline。 */
    tone?: Tone;
    /** 附加类名。 */
    class?: string;
    /** 内容。 */
    children?: Snippet;
  }

  let { tone = "outline", class: className, children }: Props = $props();

  /** 每档色调的类名：形状与排版共用，只换颜色。 */
  const toneClass: Record<Tone, string> = {
    outline: "border-[0.5px] border-border-l4 text-label-tertiary",
    solid: "bg-label-primary text-bg-layer-3",
    neutral: "bg-bg-module-platform text-label-secondary",
    quiet: "text-label-tertiary",
    success: "tag-success",
    info: "tag-info",
    warning: "tag-warning",
    danger: "tag-danger",
  };
</script>

<span
  data-tone={tone}
  class={[
    "inline-flex items-center rounded-full corner-round px-2 py-px text-[11px]/[17px] font-medium whitespace-nowrap",
    toneClass[tone],
    className,
  ]
    .filter(Boolean)
    .join(" ")}
>
  {#if children}{@render children()}{/if}
</span>
