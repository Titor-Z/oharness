<script lang="ts" generics="T extends string">
  import Icon from "@/lib/ui/icons/Icon.svelte";

  /**
   * 下拉选择器：胶囊触发器 + 菜单卡。
   * 触发器同 dsh 的 LanguageRow `.selector`（36 高、左右 14、圆角 md、平台底、
   * 右侧 12px 箭头）；菜单同 MenuSurface + Menu.module.css
   * （圆角 lg、内边距 4、半透明菜单材质 + 背景模糊、行高 34、行内边距 6 8、
   * 选中行尾部 14px 对勾、右对齐）。
   */
  interface Props {
    /** 当前值。 */
    value: T;
    /** 选项。 */
    options: readonly { id: T; label: string }[];
    /** 无障碍名称。 */
    label: string;
    /** 变更回调。 */
    onchange: (id: T) => void;
    /** 触发器形态：`pill` 为设置行用的胶囊，`field` 为编辑器里的输入框。 */
    variant?: "pill" | "field";
  }

  let { value, options, label, onchange, variant = "pill" }: Props = $props();

  let open = $state(false);
  let root: HTMLSpanElement | undefined = $state();

  const current = $derived(options.find((option) => option.id === value)?.label ?? "");

  /** 关闭并收掉外部监听。 */
  $effect(() => {
    if (!open) return;
    const onPointerDown = (event: PointerEvent): void => {
      if (root?.contains(event.target as Node) === true) return;
      open = false;
    };
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === "Escape") open = false;
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKey);
    };
  });

  /** 选中一项。 */
  function pick(id: T): void {
    onchange(id);
    open = false;
  }
</script>

<span class="root" bind:this={root}>
  <button
    type="button"
    class:field={variant === "field"}
    class="trigger"
    aria-label={label}
    aria-haspopup="listbox"
    aria-expanded={open}
    onclick={() => (open = !open)}
  >
    {current}
    <Icon glyph="chevron-down-outline" size={12} />
  </button>

  {#if open}
    <div class="menu" role="listbox" aria-label={label}>
      {#each options as option (option.id)}
        <button
          type="button"
          class="item"
          role="option"
          aria-selected={option.id === value}
          onclick={() => pick(option.id)}
        >
          <span class="item-label">{option.label}</span>
          {#if option.id === value}
            <span class="check"><Icon glyph="check-outline" size={14} /></span>
          {/if}
        </button>
      {/each}
    </div>
  {/if}
</span>

<style>
  .root {
    position: relative;
    display: inline-flex;
  }

  .trigger {
    display: inline-flex;
    align-items: center;
    gap: 12px;
    height: 36px;
    padding: 0 14px;
    border: none;
    border-radius: var(--dsw-radius-md);
    background: var(--dsw-alias-bg-module-platform);
    font: inherit;
    font-size: 14px;
    line-height: 22px;
    color: var(--dsw-alias-label-primary);
    cursor: pointer;
  }

  @media (hover: hover) {
    .trigger:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  /* 编辑器里的形态：与 .input 同高同描边。 */
  .trigger.field {
    height: 32px;
    padding: 0 10px;
    gap: 8px;
    border: 0.5px solid var(--dsw-alias-border-l3);
    border-radius: var(--dsw-radius-sm);
    background: var(--dsw-alias-bg-layer-1);
    font-size: 13px;
    line-height: 18px;
  }

  /* 菜单卡：半透明材质 + 背景模糊，描边用最浅的 l1 画在投影里。 */
  .menu {
    position: absolute;
    top: calc(100% + 4px);
    right: 0;
    z-index: 100;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    min-width: min(144px, calc(100vw - 24px));
    max-height: 260px;
    overflow-y: auto;
    padding: 4px;
    border-radius: var(--dsw-radius-lg);
    border: 0.5px solid var(--dsw-alias-border-l1);
    background: var(--color-glass-surface);
    backdrop-filter: var(--dsw-menu-backdrop-filter);
    -webkit-backdrop-filter: var(--dsw-menu-backdrop-filter);
    --dsw-elevation-stroke-color: transparent;
    box-shadow: var(--dsw-elevation-prominent);
  }

  .item {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    min-height: 34px;
    padding: 6px 8px;
    border: none;
    border-radius: var(--dsw-radius-md);
    background: transparent;
    font: inherit;
    font-size: 13px;
    line-height: 20px;
    color: var(--dsw-alias-label-primary);
    text-align: left;
    cursor: pointer;
  }

  @media (hover: hover) {
    .item:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  .item-label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .check {
    display: inline-flex;
    flex: none;
    color: var(--dsw-alias-label-primary);
  }
</style>
