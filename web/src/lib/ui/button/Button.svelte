<script lang="ts">
  import type { Snippet } from "svelte";
  import "./button.css";

  /**
   * 按钮。规格见 ./button.spec.md（来源 ui-primitives/Button）。
   * 变体决定底色与 hover，尺寸决定高度、字号与圆角。
   */
  interface Props {
    /** 视觉变体，默认 ghost。 */
    variant?: "primary" | "ghost" | "outline" | "toolbar";
    /** 尺寸，默认 md（36px）/ sm（28px）。 */
    size?: "md" | "sm";
    /** 前置 16px 图标。 */
    icon?: Snippet;
    /** 是否禁用。 */
    disabled?: boolean;
    /** 附加类名。 */
    class?: string;
    /** 附加内联样式（例如覆盖 danger 类的描边色变量）。 */
    style?: string;
    /** 点击。 */
    onclick?: (event: MouseEvent) => void;
    /** 无障碍名称。 */
    "aria-label"?: string;
    /** 按钮内容。 */
    children?: Snippet;
  }

  let {
    variant = "ghost",
    size = "md",
    icon,
    disabled = false,
    class: className,
    style,
    onclick,
    "aria-label": ariaLabel,
    children,
  }: Props = $props();

  /** 尺寸类：md 36px / sm 28px，字号与左右内边距随之切换。 */
  const sizeClass = $derived(
    size === "md" ? "h-9 px-3.5 text-[14px]/[22px] rounded-md" : "h-7 px-2.5 text-[12px]/[18px] rounded-sm",
  );

  /** 变体类：只表达底色、字色与 hover / active。 */
  const variantClass = $derived(
    {
      primary: "bg-button-primary-fill text-label-primary-foreground hover:bg-button-primary-hover",
      ghost: "bg-transparent hover:bg-interactive-bg-hover active:bg-interactive-bg-active",
      outline: "btn-outline",
      toolbar: "bg-button-tool-bar-fill hover:bg-button-tool-bar-hover",
    }[variant],
  );
</script>

<button
  type="button"
  class={[
    "inline-flex cursor-pointer items-center justify-center gap-1 border-0 font-sans text-label-primary",
    sizeClass,
    variantClass,
    "disabled:cursor-not-allowed disabled:opacity-40",
    className,
  ]
    .filter(Boolean)
    .join(" ")}
  {disabled}
  {onclick}
  style={style}
  aria-label={ariaLabel}
>
  {#if icon}
    <span class="inline-flex size-4 items-center justify-center">{@render icon()}</span>
  {/if}
  {#if children}{@render children()}{/if}
</button>
