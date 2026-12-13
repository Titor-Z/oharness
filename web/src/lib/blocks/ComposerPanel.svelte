<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import SearchField from "@/lib/ui/search-field/SearchField.svelte";
  import { onMount } from "svelte";
  import type { Snippet } from "svelte";

  /**
   * 卡片内的选择面板骨架（模型 / 思考档 / 权限共用）。
   *
   * 交互照 pi `showSelector()` 的思路：面板顶掉输入框、留在卡片里；
   * `↑`/`↓` 移动高亮、`Enter`/`Tab` 确认、`Esc`/`Shift+Tab` 取消。
   * 键盘只在骨架里实现一次，各面板只管自己的行数与选中结果。
   */
  interface Props {
    /** 面板标题。 */
    title: string;
    /** 是否显示搜索框。 */
    searchable?: boolean;
    /** 搜索框的当前值。 */
    query?: string;
    /** 搜索值变化。 */
    onQuery?: (value: string) => void;
    /** 搜索框占位文案。 */
    placeholder?: string;
    /** 行数，用于方向键边界。 */
    count: number;
    /** 当前高亮下标。 */
    active: number;
    /** 高亮移动。 */
    onMove: (index: number) => void;
    /** 确认当前高亮行。 */
    onPick: () => void;
    /** 取消并回到输入框。 */
    onCancel: () => void;
    /** 返回上一层（两级菜单用）；给了就多一个返回钮，Esc 也先回上一层。 */
    onback?: () => void;
    /** 不渲染标题行（根层只摆几行，不需要标题与按键提示）。 */
    headless?: boolean;

    /** 列表内容；分组标题由各面板自己渲染。 */
    children: Snippet;
    /** 空态文案。 */
    empty?: string | null;
  }

  let {
    title,
    searchable = false,
    query = "",
    onQuery,
    placeholder = "搜索",
    count,
    active,
    onMove,
    onPick,
    onCancel,
    onback,
    headless = false,
    children,
    empty = null,
  }: Props = $props();

  /** 面板根元素；打开时把焦点拿进来，否则方向键会落到文档上。 */
  let root: HTMLDivElement | undefined = $state();

  onMount(() => {
    // 有搜索框就聚焦搜索框，没有就聚焦面板本身（tabindex="-1"）。
    const input = root?.querySelector("input");
    if (input instanceof HTMLInputElement) input.focus();
    else root?.focus();
  });

  /**
   * 方向键循环移动高亮。
   * @param delta 位移。
   */
  function move(delta: number): void {
    if (count === 0) return;
    onMove((active + delta + count) % count);
  }

  /** 面板内的键盘约定；搜索框里的输入照常由搜索框自己吃。 */
  function onKeyDown(event: KeyboardEvent): void {
    if (event.isComposing) return;
    switch (event.key) {
      case "ArrowDown":
        event.preventDefault();
        move(1);
        break;
      case "ArrowUp":
        event.preventDefault();
        move(-1);
        break;
      case "Enter":
        event.preventDefault();
        onPick();
        break;
      case "Tab":
        event.preventDefault();
        if (event.shiftKey) onCancel();
        else onPick();
        break;
      case "Escape":
        event.preventDefault();
        if (onback !== undefined) onback();
        else onCancel();
        break;
      default:
        break;
    }
  }
</script>

<div
  class="panel"
  role="listbox"
  aria-label={title}
  tabindex="-1"
  bind:this={root}
  onkeydown={onKeyDown}
>
  {#if !headless}
    <div class="panel-head">
      {#if onback !== undefined}
        <button type="button" class="back" aria-label="返回" onclick={onback}>
          <Icon glyph="chevron-left-outline" size={14} />
        </button>
      {/if}
      <span class="panel-title">{title}</span>
      <span class="panel-hint">↑↓ 选择 · Enter 确认 · Esc 取消</span>
    </div>
  {/if}
  {#if searchable}
    <SearchField
      value={query}
      onChange={(value) => onQuery?.(value)}
      {placeholder}
      clearLabel="清除搜索"
      onClear={() => onQuery?.("")}
      aria-label={`搜索${title}`}
    />
  {/if}
  <div class="panel-body">
    {#if empty !== null && count === 0}
      <p class="panel-empty">{empty}</p>
    {:else}
      {@render children()}
    {/if}
  </div>
</div>

<style>
  /* 返回钮：只在 drilled pane 出现，回到「模型 / 推理等级」这一层。 */
  .back {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    margin-left: -4px;
    padding: 0;
    border: none;
    border-radius: var(--dsw-radius-xs);
    background: transparent;
    color: var(--dsw-alias-label-tertiary);
    cursor: pointer;
  }

  @media (hover: hover) {
    .back:hover {
      background: var(--dsw-alias-interactive-bg-hover);
      color: var(--dsw-alias-label-primary);
    }
  }

  .panel {
    display: flex;
    outline: none;
    flex-direction: column;
    min-height: 0;
    padding: 2px 2px 0;
  }

  .panel-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
    padding: 4px 10px 6px;
  }

  .panel-title {
    font-size: 12px;
    line-height: 18px;
    font-weight: 600;
    color: var(--dsw-alias-label-primary);
  }

  .panel-hint {
    font-size: 11px;
    line-height: 16px;
    color: var(--dsw-alias-label-caption);
  }

  .panel-body {
    display: flex;
    flex-direction: column;
    min-height: 0;
    max-height: 320px;
    overflow-y: auto;
  }

  .panel-empty {
    padding: 8px 10px;
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-label-tertiary);
  }
</style>
