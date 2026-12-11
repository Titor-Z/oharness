<script lang="ts">
  import type { Snippet } from "svelte";
  import "./input.css";

  /**
   * 单行输入框。规格见 ./input.spec.md（来源 ui-primitives/Input）。
   * 外层 span 负责边框、底色与图标槽，原生 input 只承担输入。
   */
  interface Props {
    /** 前置 16px 图标。 */
    icon?: Snippet;
    /** 当前值。 */
    value?: string;
    /** 占位文案。 */
    placeholder?: string;
    /** 无障碍名称。 */
    "aria-label"?: string;
    /** 是否禁用。 */
    disabled?: boolean;
    /** 输入回调。 */
    oninput?: (event: Event) => void;
    /** 附加类名（作用在外层）。 */
    class?: string;
  }

  let {
    icon,
    value = $bindable(""),
    placeholder,
    "aria-label": ariaLabel,
    disabled = false,
    oninput,
    class: className,
  }: Props = $props();
</script>

<span
  class={[
    "inline-flex items-center gap-1.5 h-8 px-2 border-[0.5px] border-border-l4 rounded-md bg-bg-layer-1",
    "focus-within:border-state-business-primary",
    className,
  ]
    .filter(Boolean)
    .join(" ")}
>
  {#if icon}
    <span class="inline-flex size-4 items-center justify-center text-label-tertiary">{@render icon()}</span>
  {/if}
  <input
    class="input flex-1 min-w-0 border-0 outline-none bg-transparent text-[14px]/[22px] text-label-primary placeholder:text-label-tertiary"
    {value}
    {placeholder}
    {disabled}
    aria-label={ariaLabel}
    {oninput}
  />
</span>
