<script lang="ts">
  import Icon from "../icons/Icon.svelte";
  import "./search-field.css";

  /**
   * 搜索框。规格见 ./search-field.spec.md（来源 ui-primitives/SearchField）。
   * 与 Input 的区别：无边框方框，只有底部 0.5px 分隔线，且带清除按钮位。
   */
  interface Props {
    /** 当前值，受控。 */
    value: string;
    /** 值变化。 */
    onChange: (value: string) => void;
    /** 占位文案。 */
    placeholder: string;
    /** 清除按钮的无障碍名称；缺省则不渲染清除按钮。 */
    clearLabel?: string;
    /** 清除。 */
    onClear: () => void;
    /** 无障碍名称。 */
    "aria-label"?: string;
    /** 附加类名。 */
    class?: string;
  }

  let {
    value,
    onChange,
    placeholder,
    clearLabel,
    onClear,
    "aria-label": ariaLabel,
    class: className,
  }: Props = $props();
</script>

<div
  data-search-field=""
  class={[
    "flex flex-none items-center gap-1.5 w-full box-border overflow-hidden cursor-text",
    "h-[calc(var(--dsh-search-field-height,32px)+3.5px)] mt-0 mb-[3px] px-2 pb-[3px]",
    "border-b-[0.5px] border-border-l2 bg-transparent text-label-tertiary",
    className,
  ]
    .filter(Boolean)
    .join(" ")}
>
  <span class="flex-none inline-flex w-3.5 items-center justify-center text-menu-icon" aria-hidden="true">
    <Icon glyph="search-outline" size={14} />
  </span>
  <input
    class="input flex-1 w-0 min-w-0 border-0 outline-none bg-transparent m-0 p-0 text-[13px]/[20px] text-label-primary placeholder:text-label-tertiary"
    type="text"
    {placeholder}
    {value}
    aria-label={ariaLabel}
    oninput={(event) => onChange(event.currentTarget.value)}
  />
  {#if clearLabel !== undefined}
    <button
      type="button"
      class="clear flex-none inline-flex items-center justify-center w-6 h-6 p-0 border-0 rounded-sm bg-transparent cursor-pointer text-label-secondary"
      aria-label={clearLabel}
      onclick={(event) => {
        event.stopPropagation();
        onClear();
      }}
    >
      <Icon glyph="close-fill" />
    </button>
  {/if}
</div>
