<script lang="ts">
  import CheckMark from "@/lib/ui/icons/CheckMark.svelte";
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import { workspaces } from "@/lib/conversation/workspaces.svelte.ts";

  /**
   * 空会话上方工区芯片的下拉：选已登记的工作区，或在末尾新建一个。
   *
   * 几何与选中态沿用左栏视图菜单（`ViewOptionsMenu`）：4px 内边距、行高 34、
   * 字号 13、行尾 16px 勾槽；材质是共用的 `.glass-surface`。
   */
  interface Props {
    /** 当前工作区路径；空串表示交给服务端默认目录。 */
    current: string;
    /** 选中一个已有工作区；空串表示「不指定」。 */
    onPick: (path: string) => void;
    /** 选中「新建工作区…」。 */
    onCreate: () => void;
    /** 收起菜单。 */
    onClose: () => void;
  }

  let { current, onPick, onCreate, onClose }: Props = $props();

  /** 菜单根元素；用于区分「点菜单里」与「点外面」。 */
  let root = $state<HTMLDivElement | null>(null);

  // 点外面或按 Esc 收起；点芯片本身不算外点，交给芯片自己的开合处理。
  $effect(() => {
    const onPointerDown = (event: PointerEvent): void => {
      const target = event.target as Element | null;
      if (root?.contains(event.target as Node) === true) return;
      if (target?.closest("[data-workspace-anchor]") !== null) return;
      onClose();
    };
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === "Escape") onClose();
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKey);
    };
  });
</script>

<div class="menu glass-surface" role="listbox" aria-label="工作区" bind:this={root}>
  <button
    type="button"
    class="item"
    role="option"
    aria-selected={current === ""}
    onclick={() => onPick("")}
  >
    <Icon glyph="folder-open-outline" size={14} />
    <span class="label" class:selected={current === ""}>不指定（沿用上次）</span>
    <span class="mark" aria-hidden="true">
      {#if current === ""}<CheckMark />{/if}
    </span>
  </button>

  {#each workspaces.items as item (item.path)}
    <button
      type="button"
      class="item"
      role="option"
      aria-selected={current === item.path}
      title={item.path}
      onclick={() => onPick(item.path)}
    >
      <Icon glyph="folder-close" size={14} />
      <span class="label" class:selected={current === item.path}>{item.name}</span>
      <span class="mark" aria-hidden="true">
        {#if current === item.path}<CheckMark />{/if}
      </span>
    </button>
  {/each}

  <span class="separator" aria-hidden="true"></span>
  <button type="button" class="item" role="option" aria-selected="false" onclick={onCreate}>
    <Icon glyph="plus-outline" size={14} />
    <span class="label">新建工作区…</span>
    <span class="mark" aria-hidden="true"></span>
  </button>
</div>

<style>
  .menu {
    position: absolute;
    top: calc(100% + 4px);
    left: 0;
    z-index: 120;
    display: flex;
    flex-direction: column;
    min-width: 220px;
    max-width: 360px;
    padding: 4px;
    border-radius: var(--dsw-radius-lg);
  }

  .item {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    min-height: 34px;
    padding: 6px 8px;
    border: 0;
    border-radius: var(--dsw-radius-md);
    background: transparent;
    color: var(--dsw-alias-label-primary);
    font: inherit;
    font-size: 13px;
    line-height: 18px;
    text-align: left;
    cursor: pointer;
  }

  @media (hover: hover) {
    .item:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  /* 选中行整行染色：对勾之外再给一层明确信号。 */
  .label.selected {
    color: var(--dsw-alias-state-business-primary);
    font-weight: 500;
  }

  .label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .separator {
    height: 0.5px;
    margin: 4px;
    background: var(--dsw-alias-border-l2);
  }

  /* 行尾勾槽：未选中时留白，保证各行文字右端对齐。 */
  .mark {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 16px;
    height: 16px;
    color: var(--dsw-alias-state-business-primary);
  }
</style>
