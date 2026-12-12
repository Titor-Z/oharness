<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import InlineEditor from "@/lib/ui/inline-editor/InlineEditor.svelte";
  import type { SessionMeta } from "@/lib/api/sessionsClient";
  import { relativeTimeLabel } from "@/lib/conversation/relativeTime.ts";

  /**
   * 左栏的会话行，结构与 deepseek-harness 的 `ui-workspace` SessionRow 对齐：
   * 静息态右端是相对时间；悬停换成动作条（更多 / 归档）；菜单里改名、复制 ID、归档。
   *
   * 行几何沿用既有实测值（min-height 32、左右 3px 透明漆边、左内边距 15、14px 前缀位、
   * 6px 间距，文字落在 x=47，见 docs/spec/ui-diff.md）。dsh 的公式为
   * `padding-inline-start = 12 - 3 + indent`、slot 16、title margin `0 12 0 6`，
   * 净落点待有 indent 确切值后再复核，故本轮不动横向尺寸。
   */
  interface Props {
    /** 会话摘要。 */
    meta: SessionMeta;
    /** 是否当前会话。 */
    active: boolean;
    /** 是否在「已归档」分组里；决定行的置灰色与菜单第二项。 */
    archived: boolean;
    /** 是否正在行内改名（由会话列表的 `renamingId` 驱动，快捷键也走这条）。 */
    renaming: boolean;
    /** 当前时刻，用于算相对时间；由侧栏统一传入，便于整列同步刷新。 */
    now: number;
    /** 打开会话。 */
    onOpen: () => void;
    /** 请求进入改名。 */
    onRenameStart: () => void;
    /** 提交改名；空串表示回落派生标题。 */
    onRename: (title: string) => void;
    /** 取消改名，不写服务端。 */
    onRenameCancel: () => void;
    /** 归档 / 取消归档。 */
    onArchive: () => void;
    /** 置顶 / 取消置顶。 */
    onPin: () => void;
    /** 复制 Session ID。 */
    onCopyId: () => void;
    /** 删除会话（日志一并删除，不可恢复）。 */
    onDelete: () => void;
    /** 是否可拖拽（手动排序模式）。 */
    draggable?: boolean;
    /** 拖拽落到本行的哪一侧；null 表示不是当前落点。 */
    dropSide?: "before" | "after" | null;
    /** 开始拖本行。 */
    onDragStart?: () => void;
    /** 拖过本行；`after` 表示落点在行下半。 */
    onDragOver?: (after: boolean) => void;
    /** 拖拽结束（含取消）。 */
    onDragEnd?: () => void;
    /** 在本行上释放。 */
    onDrop?: () => void;
  }

  let {
    meta,
    active,
    archived,
    renaming,
    now,
    onOpen,
    onRenameStart,
    onRename,
    onRenameCancel,
    onArchive,
    onPin,
    onCopyId,
    onDelete,
    draggable = false,
    dropSide = null,
    onDragStart,
    onDragOver,
    onDragEnd,
    onDrop,
  }: Props = $props();

  /** 本行是否正被拖拽（用于半透明）。 */
  let dragging = $state(false);

  /** 菜单是否展开。 */
  let menuOpen = $state(false);
  /** 改名草稿。 */
  let draft = $state("");
  /** 行容器，用于判断点击是否落在外面。 */
  let root = $state<HTMLDivElement | null>(null);

  /** 空会话（还没跑过任何一轮）不显示时间与动作条，同 dsh 的 `row.blank`。 */
  const blank = $derived(meta.messageCount === 0);

  // 进入改名时把草稿设为当前标题。
  $effect(() => {
    if (renaming) draft = meta.title;
  });

  // 菜单开着时，点外面或按 Esc 收起。
  $effect(() => {
    if (!menuOpen) return;
    const onPointerDown = (event: PointerEvent): void => {
      if (root?.contains(event.target as Node) === true) return;
      menuOpen = false;
    };
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === "Escape") menuOpen = false;
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKey);
    };
  });

  /** 行本体：Enter / 空格等同点击。 */
  function onRowKeyDown(event: KeyboardEvent): void {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    onOpen();
  }

  /** 保存改名；空白标题交给后端回落到派生标题。 */
  function commitRename(): void {
    onRename(draft.trim());
  }

  /** 菜单项：改名。 */
  function pickRename(): void {
    menuOpen = false;
    onRenameStart();
  }

  /** 菜单项：归档或取消归档。 */
  function pickArchive(event: MouseEvent): void {
    // 动作条与行同在一个可点击容器里，这里必须先吞掉冒泡，否则会顺带打开会话。
    event.stopPropagation();
    menuOpen = false;
    onArchive();
  }

  /** 菜单项：置顶或取消置顶。 */
  function pickPin(event: MouseEvent): void {
    event.stopPropagation();
    menuOpen = false;
    onPin();
  }

  /** 菜单项：复制会话 id。 */
  function pickCopyId(): void {
    menuOpen = false;
    onCopyId();
  }

  /** 菜单项：删除会话（由侧栏弹窗二次确认，不用原生 `confirm`）。 */
  function pickDelete(): void {
    menuOpen = false;
    onDelete();
  }
</script>

<div class="row-wrap" bind:this={root}>
  {#if renaming}
    <div class="row">
      <span class="slot"></span>
      <InlineEditor
        value={draft}
        label="会话名称"
        onChange={(value) => (draft = value)}
        onSave={commitRename}
        onCancel={onRenameCancel}
        class="min-h-6"
      />
    </div>
  {:else}
    <!-- 行本体是 div 而不是 button：右侧动作条要在行内嵌按钮，button 不能嵌套。 -->
    <div
      class="row"
      class:active
      class:archived
      class:dragging
      class:drop-before={dropSide === "before"}
      class:drop-after={dropSide === "after"}
      {draggable}
      role="button"
      tabindex="0"
      aria-current={active ? "true" : undefined}
      onclick={onOpen}
      onkeydown={onRowKeyDown}
      ondragstart={(event) => {
        event.dataTransfer?.setData("text/plain", meta.id);
        event.dataTransfer?.setData("application/x-oharness-session", meta.id);
        if (event.dataTransfer !== null) event.dataTransfer.effectAllowed = "move";
        dragging = true;
        onDragStart?.();
      }}
      ondragover={(event) => {
        if (!draggable) return;
        event.preventDefault();
        if (event.dataTransfer !== null) event.dataTransfer.dropEffect = "move";
        const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
        onDragOver?.(event.clientY > box.top + box.height / 2);
      }}
      ondrop={(event) => {
        if (!draggable) return;
        event.preventDefault();
        dragging = false;
        onDrop?.();
      }}
      ondragend={() => {
        dragging = false;
        onDragEnd?.();
      }}
    >
      <span class="slot">
        {#if meta.pinned}
          <Icon glyph="pin-outline" size={12} />
        {/if}
      </span>
      <span class="title">{meta.title}</span>
      {#if !blank}
        <span class="resting">
          <span class="time">{relativeTimeLabel(meta.updatedAt, now)}</span>
        </span>
        <span class="actions">
          <button
            type="button"
            class="action"
            class:open={menuOpen}
            aria-label="会话操作"
            aria-haspopup="menu"
            aria-expanded={menuOpen}
            onclick={(event) => {
              event.stopPropagation();
              menuOpen = !menuOpen;
            }}
          >
            <Icon glyph="ellipsis-outline" size={14} />
          </button>
          <button
            type="button"
            class="action"
            aria-label={archived ? "取消归档" : "归档会话"}
            onclick={pickArchive}
          >
            <Icon glyph={archived ? "unarchive-outline" : "archive-outline"} size={14} />
          </button>
          <button
            type="button"
            class="action"
            class:pinned={meta.pinned}
            aria-label={meta.pinned ? "取消置顶" : "置顶会话"}
            onclick={pickPin}
          >
            <Icon glyph={meta.pinned ? "pin-fill" : "pin-outline"} size={14} />
          </button>
        </span>
      {/if}
    </div>
    {#if menuOpen}
      <div class="menu glass-surface" role="menu">
        <button type="button" class="item" role="menuitem" onclick={pickRename}>
          <Icon glyph="edit-outline" size={14} />
          <span class="item-label">重命名</span>
          <span class="kbd">⌥⌘G</span>
        </button>
        <button type="button" class="item" role="menuitem" onclick={pickPin}>
          <Icon glyph="pin-outline" size={14} />
          <span class="item-label">{meta.pinned ? "取消置顶" : "置顶会话"}</span>
        </button>
        <button type="button" class="item" role="menuitem" onclick={pickCopyId}>
          <Icon glyph="copy-outline" size={14} />
          <span class="item-label">复制 Session ID</span>
        </button>
        <button type="button" class="item" role="menuitem" onclick={pickArchive}>
          <Icon glyph={archived ? "unarchive-outline" : "archive-outline"} size={14} />
          <span class="item-label">{archived ? "取消归档" : "归档会话"}</span>
          <span class="kbd">⌥⌘A</span>
        </button>
        <button type="button" class="item danger" role="menuitem" onclick={pickDelete}>
          <Icon glyph="trash-outline" size={14} />
          <span class="item-label">删除会话</span>
        </button>
      </div>
    {/if}
  {/if}
</div>

<style>
  .row-wrap {
    position: relative;
  }

  .row {
    position: relative;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    min-height: 32px;
    padding: 5px 8px 5px 15px;
    border: 0 solid transparent;
    border-left-width: 3px;
    border-right-width: 3px;
    border-radius: 6px;
    background: transparent;
    font: inherit;
    font-size: 13px;
    line-height: 20px;
    color: var(--dsw-alias-label-primary);
    text-align: left;
    cursor: pointer;
    /* 行可拖：禁掉文本选择，否则拽行会变成拉选框。 */
    user-select: none;
  }

  @media (hover: hover) {
    .row:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  /* 选中态：dsh 的 `.sessionRow.selected` 用 hover 洗色，不加粗。 */
  .row.active {
    background: var(--dsw-alias-interactive-bg-hover);
  }

  /* 已归档的行降到 caption 一档，读起来是「不活跃」而不是「坏掉」。 */
  .row.archived .title {
    color: var(--dsw-alias-label-caption);
  }

  .row:focus-visible {
    outline: 2px solid var(--dsw-alias-border-selected);
    outline-offset: -2px;
  }

  /* 正在拖的行半透明；落点用一条品牌色短线标出插入位。 */
  .row.dragging {
    opacity: 0.4;
  }

  .row.drop-before::before,
  .row.drop-after::after {
    position: absolute;
    left: 4px;
    right: 4px;
    height: 2px;
    border-radius: 1px;
    background: var(--dsw-alias-border-selected);
    content: "";
  }

  .row.drop-before::before {
    top: -1px;
  }

  .row.drop-after::after {
    bottom: -1px;
  }

  .slot {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 14px;
    height: 14px;
  }

  .title {
    flex: 1;
    min-width: 0;
    margin-inline-end: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* 静息态：右端只有时间。 */
  .resting {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 6px;
    color: var(--dsw-alias-label-tertiary);
  }

  .time {
    flex: none;
    margin-inline-end: -1px;
    font-size: 10px;
    line-height: 16px;
    color: var(--dsw-alias-label-tertiary);
  }

  /* 悬停态：时间让位给动作条（dsh 同为二选一，不是叠加）。 */
  .actions {
    display: none;
    flex: none;
    align-items: center;
    gap: 12px;
    margin-left: 1px;
  }

  .row-wrap:hover .resting {
    display: none;
  }

  .row-wrap:hover .actions,
  .actions:focus-within {
    display: inline-flex;
  }

  .action {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--dsw-alias-label-secondary);
    cursor: pointer;
  }

  .action.open {
    color: var(--dsw-alias-label-primary);
  }

  /* 已置顶：图标用品牌色，已置顶状态在行上也能看出来。 */
  .action.pinned {
    color: var(--dsw-alias-state-business-primary);
  }

  @media (hover: hover) {
    .action:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  /* 触屏没有悬停态：动作条常驻，时间让位。 */
  @media (hover: none) {
    .actions {
      display: inline-flex;
    }

    .resting {
      display: none;
    }
  }

  /* 菜单卡：与 Select.svelte 的菜单同材质（半透明玻璃底 + 模糊 + 发丝描边）。 */
  .menu {
    position: absolute;
    top: calc(100% - 2px);
    right: 6px;
    z-index: 100;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    min-width: 168px;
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
    font: inherit;
    font-size: 13px;
    line-height: 18px;
    color: var(--dsw-alias-label-primary);
    text-align: left;
    cursor: pointer;
  }

  .item-label {
    flex: 1;
    min-width: 0;
  }

  /* 删除是危险项：与上面几项隔一条线，文字用危险色（同 dsh 菜单的危险项处理）。 */
  .item.danger {
    margin-top: 4px;
    border-top: 0.5px solid var(--dsw-alias-border-l2);
    border-radius: 0 0 var(--dsw-radius-md) var(--dsw-radius-md);
    color: var(--dsw-alias-state-error-primary);
  }

  .kbd {
    flex: none;
    margin-left: 12px;
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-label-tertiary);
  }

  @media (hover: hover) {
    .item:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }
</style>
