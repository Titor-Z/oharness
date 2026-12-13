<script lang="ts">
  import CheckMark from "@/lib/ui/icons/CheckMark.svelte";
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import { presets } from "@/lib/settings/presets.svelte.ts";

  /**
   * 空会话上方的智能体下拉：列出全部智能体，选中后成为本会话（或新会话默认）的智能体。
   *
   * 几何与选中态沿用 `WorkspaceMenu`：4px 内边距、行高 34、字号 13、行尾 16px 勾槽。
   */
  interface Props {
    /** 当前智能体 id。 */
    current: string;
    /** 选中一个智能体。 */
    onPick: (id: string) => void;
    /** 收起菜单。 */
    onClose: () => void;
  }

  let { current, onPick, onClose }: Props = $props();

  /** 菜单根元素；用于区分「点菜单里」与「点外面」。 */
  let root = $state<HTMLDivElement | null>(null);

  // 点外面或按 Esc 收起；点芯片本身不算外点，交给芯片自己的开合处理。
  $effect(() => {
    const onPointerDown = (event: PointerEvent): void => {
      const target = event.target as Element | null;
      if (root?.contains(event.target as Node) === true) return;
      if (target?.closest("[data-agent-anchor]") !== null) return;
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

<div class="menu glass-surface" role="listbox" aria-label="智能体" bind:this={root}>
  {#each presets.entries as entry (entry.id)}
    <button
      type="button"
      class="item"
      role="option"
      aria-selected={current === entry.id}
      title={entry.description}
      disabled={entry.error !== null}
      onclick={() => onPick(entry.id)}
    >
      <Icon glyph="agent-preset-outline" size={14} />
      <span class="label" class:selected={current === entry.id}>{entry.name}</span>
      <span class="mark" aria-hidden="true">
        {#if current === entry.id}<CheckMark />{/if}
      </span>
    </button>
  {/each}
</div>

<style>
  .menu {
    position: absolute;
    top: calc(100% + 4px);
    right: 0;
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
