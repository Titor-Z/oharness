<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import CheckMark from "@/lib/ui/icons/CheckMark.svelte";
  import type { IconGlyph } from "@/lib/ui/icons/artwork.ts";
  import { settings } from "@/lib/settings/settings.svelte.ts";

  /**
   * 左栏「视图选项」：分组方式 / 排序方式 / 归档筛选。
   *
   * 文案与分组照 dsh 的 `WorkspaceBrowser.tsx` 与 `locales.ts`：
   * 分组三项、排序两项、筛选三项，单选打勾。「手动排序」需要拖拽基建，
   * 这一版置灰，不摆假入口。
   */
  interface Option {
    /** 内部值。 */
    id: string;
    /** 界面文案。 */
    label: string;
    /** 图标。 */
    icon: IconGlyph;
    /** 是否置灰。 */
    disabled?: boolean;
    /** 置灰原因，作为 title 提示。 */
    note?: string;
  }

  /** 分组方式。 */
  const GROUPS: readonly Option[] = [
    { id: "workspace", label: "按工作区", icon: "folder-close" },
    { id: "tree", label: "按工作区树", icon: "workspace-tree-outline" },
    { id: "flat", label: "单列表", icon: "flat-list-outline" },
  ];

  /** 排序方式。 */
  const ORDERS: readonly Option[] = [
    { id: "updated", label: "最近更新", icon: "clock-outline" },
    { id: "manual", label: "手动排序", icon: "chevrons-up-down-outline" },
  ];

  /** 归档筛选。 */
  const FILTERS: readonly Option[] = [
    { id: "hide", label: "隐藏已归档", icon: "archive-off-outline" },
    { id: "all", label: "全部对话（显示已归档）", icon: "queue-outline" },
    { id: "only", label: "仅显示已归档", icon: "archive-check-outline" },
  ];

  /** 菜单是否展开。 */
  let open = $state(false);
  /** 菜单根元素，用于判定外点。 */
  let root = $state<HTMLDivElement | null>(null);
  /** 触发器元素；菜单用固定定位，避免被搜索头的 overflow: hidden 裁掉。 */
  let trigger = $state<HTMLButtonElement | null>(null);
  /** 菜单的固定定位坐标。 */
  let position = $state({ top: 0, right: 0 });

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

  /**
   * 开合菜单；打开前按触发器位置算一次固定坐标。
   *
   * 搜索头为了展开动画带 `overflow: hidden`，绝对定位的下拉会被裁掉，
   * 所以这里用 `position: fixed` 并手动贴到触发器右下角。
   */
  function toggle(): void {
    if (open) {
      open = false;
      return;
    }
    const rect = trigger?.getBoundingClientRect();
    if (rect !== undefined) {
      position = {
        top: rect.bottom + 4,
        right: Math.max(8, window.innerWidth - rect.right),
      };
    }
    open = true;
  }

  /**
   * 当前选中值。
   * @param group 哪一组。
   */
  function currentOf(group: "group" | "order" | "filter"): string {
    switch (group) {
      case "group":
        return settings.groupBy;
      case "order":
        return settings.orderBy;
      default:
        return settings.archivedFilter;
    }
  }

  /**
   * 选中一项。
   * @param group 哪一组。
   * @param id 选中值。
   */
  function pick(group: "group" | "order" | "filter", id: string): void {
    if (group === "group") settings.groupBy = id as typeof settings.groupBy;
    else if (group === "order") settings.orderBy = id as typeof settings.orderBy;
    else settings.archivedFilter = id as typeof settings.archivedFilter;
    open = false;
  }
</script>

<div class="root" bind:this={root}>
  <button
    type="button"
    class="trigger"
    class:open
    bind:this={trigger}
    aria-label="视图选项"
    aria-haspopup="menu"
    aria-expanded={open}
    title="视图选项"
    onclick={toggle}
  >
    <Icon glyph="sliders-two-outline" size={14} />
  </button>

  {#if open}
    <div
      class="menu glass-surface"
      role="menu"
      style={`top:${position.top}px; right:${position.right}px`}
    >
      <!-- 三组之间用分隔线隔开，组标题是不可选的小字，同 dsh 的 Menu label/separator。 -->
      {#each [{ label: "分组方式", key: "group", options: GROUPS }, { label: "排序方式", key: "order", options: ORDERS }, { label: "筛选会话", key: "filter", options: FILTERS }] as section, index (section.key)}
        {#if index > 0}
          <span class="separator" aria-hidden="true"></span>
        {/if}
        <p class="label">{section.label}</p>
        {#each section.options as option (option.id)}
          <button
            type="button"
            class="item"
            role="menuitemradio"
            class:selected={currentOf(section.key as "group" | "order" | "filter") === option.id}
            aria-checked={currentOf(section.key as "group" | "order" | "filter") === option.id}
            disabled={option.disabled === true}
            title={option.note ?? option.label}
            onclick={() => pick(section.key as "group" | "order" | "filter", option.id)}
          >
            <Icon glyph={option.icon} size={14} />
            <span class="item-label">{option.label}</span>
            <!-- 勾固定在行尾的 16px 槽里，与模型/思考档/权限面板一致；未选中也占位。 -->
            <span class="mark" aria-hidden="true">
              {#if currentOf(section.key as "group" | "order" | "filter") === option.id}
                <CheckMark />
              {/if}
            </span>
          </button>
        {/each}
      {/each}
    </div>
  {/if}
</div>

<style>
  .root {
    position: relative;
  }

  .trigger {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border: 0;
    border-radius: var(--dsw-radius-sm);
    background: transparent;
    color: var(--dsw-alias-label-secondary);
    cursor: pointer;
  }

  .trigger.open {
    color: var(--dsw-alias-label-primary);
  }

  @media (hover: hover) {
    .trigger:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  .menu {
    position: fixed;
    z-index: 120;
    display: flex;
    flex-direction: column;
    min-width: 220px;
    padding: 4px;
    border-radius: var(--dsw-radius-lg);
  }

  .label {
    padding: 5px 8px 2px;
    font-size: 11px;
    line-height: 16px;
    color: var(--dsw-alias-label-tertiary);
  }

  .separator {
    height: 0.5px;
    margin: 4px 4px;
    background: var(--dsw-alias-border-l2);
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

  .item:disabled {
    color: var(--dsw-alias-label-tertiary);
    cursor: default;
  }

  @media (hover: hover) {
    .item:not(:disabled):hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  /* 选中行整行染色：对勾之外再给一层明确信号。 */
  .item.selected .item-label {
    color: var(--dsw-alias-state-business-primary);
    font-weight: 500;
  }

  .item-label {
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
