<script lang="ts">
  import type { Snippet } from "svelte";
  import "./pill.css";

  /**
   * 胶囊 chip。规格见 ./pill.spec.md（来源 ui-primitives/Pill）。
   * 传入 onclick 渲染 button，否则渲染静态 span。
   */
  interface Props {
    /** 选中态。 */
    active?: boolean;
    /** 是否禁用（仅按钮形态）。 */
    disabled?: boolean;
    /** 附加类名。 */
    class?: string;
    /** 内容。 */
    children?: Snippet;
    /** 点击；缺省即只读。 */
    onclick?: (event: MouseEvent) => void;
  }

  let { active = false, disabled = false, class: className, children, onclick }: Props = $props();

  /** 形状与排版：两种形态共用。 */
  const shape =
    "inline-flex items-center gap-1 h-6 px-2 border-0 rounded-full corner-round text-[12px]/[18px] text-label-secondary bg-bg-layer-2";

  /** 选中态：字色提升，底色换成 ghost-active，加 1px 内描边。 */
  const activeClass = $derived(
    active
      ? "text-label-primary bg-button-ghost-active-fill shadow-[inset_0_0_0_1px_var(--dsw-alias-button-ghost-active-border)] pill-active"
      : "",
  );
</script>

{#if onclick}
  <button
    type="button"
    class={[shape, "pill-interactive cursor-pointer", activeClass, className].filter(Boolean).join(" ")}
    {disabled}
    {onclick}
  >
    {#if children}{@render children()}{/if}
  </button>
{:else}
  <span class={[shape, activeClass, className].filter(Boolean).join(" ")}>
    {#if children}{@render children()}{/if}
  </span>
{/if}
