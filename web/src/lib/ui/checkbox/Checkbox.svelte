<script lang="ts">
  import Icon from "../icons/Icon.svelte";
  import "./checkbox.css";

  /**
   * 带标签的复选框。规格见 ./checkbox.spec.md（来源 ui-primitives/Checkbox）。
   * 原生 input 承担键盘与表单语义，视觉由样式层接管。
   */
  interface Props {
    /** 是否选中。 */
    checked: boolean;
    /** 请求切换到下一状态。 */
    onChange: (next: boolean) => void;
    /** 可见且无障碍的名称。 */
    label: string;
    /** 是否禁用。 */
    disabled?: boolean;
    /** 悬停说明。 */
    title?: string;
    /** 附加类名。 */
    class?: string;
    /** 组内部分选中态。 */
    indeterminate?: boolean;
  }

  let {
    checked,
    onChange,
    label,
    disabled = false,
    title,
    class: className,
    indeterminate = false,
  }: Props = $props();

  let input = $state<HTMLInputElement | null>(null);

  // 原生 indeterminate 只能由 DOM 设置。
  $effect(() => {
    if (input !== null) input.indeterminate = indeterminate;
  });
</script>

<label class={["checkbox inline-flex items-center gap-2 text-[14px]/[20px] text-label-primary cursor-pointer", className].filter(Boolean).join(" ")} {title}>
  <span class="relative inline-flex flex-none">
    <input
      bind:this={input}
      type="checkbox"
      {checked}
      {disabled}
      onchange={(event) => onChange(event.currentTarget.checked)}
    />
    <span class="mark" aria-hidden="true"><Icon glyph="check-outline" size={12} /></span>
    <span class="dash" aria-hidden="true"></span>
  </span>
  <span>{label}</span>
</label>
