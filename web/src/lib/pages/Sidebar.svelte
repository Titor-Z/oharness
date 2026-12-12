<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import FishLogo from "@/lib/ui/icons/FishLogo.svelte";
  import SessionRow from "./SessionRow.svelte";
  import ConfirmDialog from "@/lib/ui/modal/ConfirmDialog.svelte";
  import type { SessionMeta } from "@/lib/api/sessionsClient";
  import { sessions } from "@/lib/conversation/sessions.svelte.ts";
  import { saveSettings, settings } from "@/lib/settings/settings.svelte.ts";

  /**
   * 左栏。几何取自 deepseek-harness 的 ui-sidebar：
   * 根内边距 6/8、品牌行 60、新会话 38（外边距 0 4px 6px）、面板行 32（内边距 5/9、
   * 左右 3px 透明漆边、圆角 12）、面板列表 gap 2 / 下边距 8。
   *
   * 差异（见 docs/spec/ui-diff.md）：
   * - 桌面窗口的 52px 标题条在网页里不存在，故不渲染 topStrip；
   * - 插件与自动化任务入口属删除项，不渲染。
   */
  interface Props {
    /** 是否处于收起（图标轨道）形态。 */
    collapsed: boolean;
    /** 从轨道展开。 */
    onExpand: () => void;
    /** 新建会话。 */
    onNew: () => void;
    /** 收起左栏。 */
    onCollapse: () => void;
    /** 打开设置。 */
    onOpenSettings: () => void;
  }

  let { collapsed, onExpand, onNew, onCollapse, onOpenSettings }: Props = $props();

  /** 工作区搜索是否展开（展开时替换分组头部）。 */
  let searchOpen = $state(false);
  /** 工作区搜索词。 */
  let workspaceQuery = $state("");
  /** 搜索框元素，展开后聚焦。 */
  let searchInput = $state<HTMLInputElement | null>(null);

  // 展开即聚焦，与 dsh 的搜索槽一致。
  $effect(() => {
    if (searchOpen) searchInput?.focus();
  });

  /** 关闭搜索并清空。 */
  function closeSearch(): void {
    workspaceQuery = "";
    searchOpen = false;
  }

  /** 左栏要显示的行：本地待定会话在前，其后是活跃会话，都过一遍搜索词。 */
  const rows = $derived(
    [...(sessions.pending === null ? [] : [sessions.pending]), ...sessions.active].filter(
      (item) => workspaceQuery === "" || item.title.includes(workspaceQuery),
    ),
  );

  /** 已归档的行，同样过一遍搜索词。 */
  const archivedRows = $derived(
    sessions.archived.filter(
      (item) => workspaceQuery === "" || item.title.includes(workspaceQuery),
    ),
  );

  /** 工作区分组是否展开；搜索时强制展开，避免搜到却看不见。 */
  const groupOpen = $derived(settings.workspaceOpen || workspaceQuery !== "");

  /** 当前打开的会话是否落在这个分组里：只有它才把文件夹染成强调色。 */
  const containsActive = $derived(
    sessions.currentId !== null &&
      [sessions.pending, ...sessions.active].some((item) => item?.id === sessions.currentId),
  );

  /** 折叠/展开工作区分组。 */
  function toggleGroup(): void {
    settings.workspaceOpen = !settings.workspaceOpen;
    saveSettings();
  }

  /**
   * 改名；空串让后端回落到派生标题。
   * @param id 会话 id。
   * @param title 新标题。
   */
  function rename(id: string, title: string): void {
    void sessions.rename(id, title);
    sessions.endRename();
  }

  /**
   * 切归档态。
   * @param id 会话 id。
   * @param archived 目标态。
   */
  function toggleArchive(id: string, archived: boolean): void {
    void sessions.archive(id, archived);
  }

  /**
   * 复制会话 id；浏览器不允许写剪贴板时静默放弃。
   * @param id 会话 id。
   */
  function copyId(id: string): void {
    const writing = navigator.clipboard?.writeText(id);
    void writing?.catch(() => undefined);
  }

  /**
   * 删除会话（日志一并删除）。
   * @param id 会话 id。
   */
  function removeSession(id: string): void {
    void sessions.remove(id);
  }

  /** 待确认删除的会话；非空时弹窗打开。 */
  let deleteTarget = $state<SessionMeta | null>(null);

  /** 确认删除：真删文件后清掉弹窗状态。 */
  function confirmDelete(): void {
    const target = deleteTarget;
    deleteTarget = null;
    if (target !== null) removeSession(target.id);
  }

  /** 当前时刻：整列相对时间共用，60 秒一跳。 */
  let now = $state(Date.now());

  $effect(() => {
    const timer = window.setInterval(() => (now = Date.now()), 60_000);
    return () => window.clearInterval(timer);
  });

  /** 工作区行容器，用于判断点击是否落在菜单外面。 */
  let workspaceRow = $state<HTMLDivElement | null>(null);

  /** 工作区菜单是否展开。 */
  let wsMenuOpen = $state(false);

  /** 当前工作区路径：取列表里任意一条会话的 cwd；空列表时让服务端用进程当前目录。 */
  const workspacePath = $derived(
    sessions.active[0]?.workspacePath ?? sessions.pending?.workspacePath ?? undefined,
  );

  // 工作区菜单开着时，点外面或按 Esc 收起。
  $effect(() => {
    if (!wsMenuOpen) return;
    const onPointerDown = (event: PointerEvent): void => {
      if (workspaceRow?.contains(event.target as Node) === true) return;
      wsMenuOpen = false;
    };
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === "Escape") wsMenuOpen = false;
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKey);
    };
  });

  /** 在当前工作区里新建会话。 */
  function newInWorkspace(): void {
    wsMenuOpen = false;
    void sessions.create(workspacePath);
  }

  /** 归档当前工作区的所有会话（逐个调归档接口）。 */
  function archiveWorkspace(): void {
    wsMenuOpen = false;
    const ids = sessions.active.map((item) => item.id);
    void (async () => {
      for (const id of ids) await sessions.archive(id, true);
    })();
  }

  /** 面板行的公共几何：32px 高、5/9 内边距、3px 透明漆边、圆角 12。 */
  const rowClass =
    "flex min-h-8 items-center gap-1.5 rounded-md border-x-[3px] border-transparent bg-clip-padding px-[9px] py-[5px] text-[14px]/[22px]";
</script>

{#if collapsed}
<div class="flex h-full flex-col items-center gap-3 bg-surface-sidebar px-2.5 pt-9 pb-1.5">
  <button
    type="button"
    class="flex size-9 items-center justify-center rounded-md text-ink hover:bg-hover"
    aria-label="展开左栏"
    onclick={onExpand}
  >
    <FishLogo size={24} />
  </button>
  <button
    type="button"
    class="flex size-9 items-center justify-center rounded-md text-ink hover:bg-hover"
    aria-label="新建会话"
    onclick={onNew}
  >
    <Icon glyph="new-chat-outline" size={18} />
  </button>
  <button
    type="button"
    class="flex size-9 items-center justify-center rounded-md text-ink hover:bg-hover"
    aria-label="工作区"
    onclick={onExpand}
  >
    <Icon glyph="folder-open-outline" size={18} />
  </button>
  <button
    type="button"
    class="flex size-9 items-center justify-center rounded-md text-ink hover:bg-hover"
    aria-label="搜索会话名称"
    onclick={() => {
      onExpand();
      searchOpen = true;
    }}
  >
    <Icon glyph="search-outline" size={18} />
  </button>
  <span class="flex-1"></span>
  <button
    type="button"
    class="flex size-9 items-center justify-center rounded-md text-ink hover:bg-hover"
    aria-label="更多"
    onclick={onOpenSettings}
  >
    <Icon glyph="ellipsis-outline" size={18} />
  </button>
</div>
{:else}
<div class="flex h-full flex-col bg-surface-sidebar px-2 py-1.5">
  <div class="flex h-[60px] shrink-0 items-center justify-end gap-2 pb-2 pl-2 pt-2" data-window-drag>
    <span class="flex min-w-0 flex-1 items-center gap-[5px]">
      <FishLogo size={24} class="text-ink" />
      <span class="text-[18px]/[24px] font-semibold tracking-[0.04em]">OHarness</span>
    </span>
    <button
      type="button"
      class="flex size-7 items-center justify-center rounded-sm text-ink-secondary hover:bg-hover"
      aria-label="收起左栏"
      onclick={onCollapse}
    >
      <Icon glyph="panel-left-outline" size={16} />
    </button>
  </div>

  <div class="mx-1 mb-1.5 shrink-0">
    <button
      type="button"
      class="flex h-[38px] w-full items-center justify-center gap-1.5 rounded-md border-[0.5px] border-line bg-hover text-[14px]/[22px] font-medium text-ink hover:bg-pressed"
      onclick={onNew}
    >
      <Icon glyph="new-chat-outline" weight="medium" size={14} />
      新会话
    </button>
  </div>

  <div class="flex min-h-0 flex-1 flex-col">
    <div class="search-header mb-1 mt-3 flex h-8 items-center" class:expanded={searchOpen}>
      <span class="search-header-label text-[14px]/[20px] text-ink-tertiary">工作区</span>
      <div class="search-slot">
        <div class="search">
          <button
            type="button"
            class="flex size-7 flex-none items-center justify-center rounded-sm text-ink-tertiary hover:bg-hover"
            aria-label="搜索工作区"
            aria-expanded={searchOpen}
            onclick={() => (searchOpen = true)}
          >
            <Icon glyph="search-outline" size={14} />
          </button>
          <input
            bind:this={searchInput}
            class="search-input"
            placeholder="搜索会话名称"
            aria-label="搜索会话名称"
            value={workspaceQuery}
            oninput={(event) => (workspaceQuery = event.currentTarget.value)}
            onkeydown={(event) => {
              if (event.key === "Escape") closeSearch();
            }}
          />
          <button
            type="button"
            class="flex size-6 flex-none items-center justify-center rounded-sm text-ink-secondary hover:bg-hover"
            aria-label="清除"
            onclick={() => {
              if (workspaceQuery === "") closeSearch();
              else workspaceQuery = "";
            }}
          >
            <Icon glyph="close-fill" size={12} />
          </button>
        </div>
      </div>
      <span class="search-header-actions">
        <button type="button" class="flex size-7 items-center justify-center rounded-sm text-ink-secondary hover:bg-hover" aria-label="排序">
          <Icon glyph="chevrons-up-down-outline" size={14} />
        </button>
        <button type="button" class="flex size-7 items-center justify-center rounded-sm text-ink-secondary hover:bg-hover" aria-label="新建工作区">
          <Icon glyph="project-add-outline" size={14} />
        </button>
      </span>
    </div>

    <div class="sidebar-scroll">
    <!-- 工作区行：整行可折叠；悬停出「更多」与「在此工作区新建会话」，同 dsh 的 projectRow。 -->
    <div
      class="ws-row"
      role="treeitem"
      tabindex="0"
      aria-selected={containsActive}
      aria-expanded={groupOpen}
      bind:this={workspaceRow}
      onclick={toggleGroup}
      onkeydown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          toggleGroup();
        }
      }}
    >
      <div class={`${rowClass} text-ink`}>
        <!-- 前置槽：展开时是文件夹，折叠时是常显的三角；悬停时文件夹换三角（dsh 的 projectRow:hover）。 -->
        <span class={`slot slot-folder${containsActive ? " slot-folder-active" : ""}`}>
          <Icon glyph={groupOpen ? "folder-open" : "folder-close"} size={16} />
        </span>
        <span class="slot slot-chevron">
          <span class="arrow" class:open={groupOpen}>
            <Icon glyph="triangle-right-fill" size={12} />
          </span>
        </span>
        <span class="min-w-0 flex-1 truncate text-left">默认工作区</span>
        {#if !groupOpen}
          <span class="ws-count">{rows.length}</span>
        {/if}
      </div>
      <span class="ws-actions">
        <button
          type="button"
          class="ws-action"
          class:open={wsMenuOpen}
          aria-label="工作区操作"
          aria-haspopup="menu"
          aria-expanded={wsMenuOpen}
          onclick={(event) => {
            event.stopPropagation();
            wsMenuOpen = !wsMenuOpen;
          }}
        >
          <Icon glyph="ellipsis-outline" size={14} />
        </button>
        <button
          type="button"
          class="ws-action"
          aria-label={`在默认工作区中新建会话`}
          onclick={(event) => {
            event.stopPropagation();
            newInWorkspace();
          }}
        >
          <Icon glyph="new-chat-outline" size={14} />
        </button>
      </span>
      {#if wsMenuOpen}
        <div class="ws-menu glass-surface" role="menu">
          <button
            type="button"
            class="ws-item"
            role="menuitem"
            disabled={sessions.active.length === 0}
            onclick={(event) => {
              event.stopPropagation();
              archiveWorkspace();
            }}
          >
            <Icon glyph="archive-outline" size={14} />
            <span>归档所有会话</span>
          </button>
        </div>
      {/if}
    </div>

    {#if groupOpen}
    {#each rows as item (item.id)}
      <SessionRow
        meta={item}
        active={item.id === sessions.currentId}
        archived={false}
        renaming={sessions.renamingId === item.id}
        {now}
        onOpen={() => void sessions.open(item.id)}
        onRenameStart={() => sessions.beginRename(item.id)}
        onRename={(title) => rename(item.id, title)}
        onRenameCancel={() => sessions.endRename()}
        onArchive={() => toggleArchive(item.id, true)}
        onCopyId={() => copyId(item.id)}
        onDelete={() => (deleteTarget = item)}
      />
    {/each}

    {#if rows.length === 0 && archivedRows.length === 0}
      <span class="py-[5px] pl-[15px] text-[13px]/[20px] text-ink-tertiary">暂无会话</span>
    {/if}
    {/if}

    {#if groupOpen && archivedRows.length > 0}
      <button
        type="button"
        class="mt-1 flex min-h-8 items-center gap-1.5 rounded-md border-x-[3px] border-transparent px-[15px] py-[5px] text-[13px]/[20px] text-ink-tertiary hover:bg-hover"
        aria-expanded={sessions.archivedOpen}
        onclick={() => (sessions.archivedOpen = !sessions.archivedOpen)}
      >
        <Icon glyph={sessions.archivedOpen ? "chevron-down-outline" : "chevron-right-outline"} size={12} />
        <span class="min-w-0 flex-1 truncate text-left">已归档（{archivedRows.length}）</span>
      </button>
      {#if sessions.archivedOpen}
        {#each archivedRows as item (item.id)}
          <SessionRow
            meta={item}
            active={item.id === sessions.currentId}
            archived
            renaming={sessions.renamingId === item.id}
            {now}
            onOpen={() => void sessions.open(item.id)}
            onRenameStart={() => sessions.beginRename(item.id)}
            onRename={(title) => rename(item.id, title)}
            onRenameCancel={() => sessions.endRename()}
            onArchive={() => toggleArchive(item.id, false)}
            onCopyId={() => copyId(item.id)}
            onDelete={() => (deleteTarget = item)}
          />
        {/each}
      {/if}
    {/if}

    </div>
  </div>

  {#if sessions.error !== null}
    <div class="mt-1 flex shrink-0 items-start gap-1 rounded-md bg-hover px-2 py-1.5 text-[12px]/[18px] text-danger">
      <span class="min-w-0 flex-1 break-words">{sessions.error}</span>
      <button
        type="button"
        class="flex size-5 flex-none items-center justify-center rounded-sm hover:bg-pressed"
        aria-label="关闭错误提示"
        onclick={() => (sessions.error = null)}
      >
        <Icon glyph="close-fill" size={10} />
      </button>
    </div>
  {/if}

  <div class="shrink-0 pt-1">
    <button
      type="button"
      class={`${rowClass} w-full text-ink hover:bg-hover`}
      aria-label="更多"
      onclick={onOpenSettings}
    >
      <Icon glyph="ellipsis-outline" size={16} />
      <span class="min-w-0 flex-1 truncate text-left">更多</span>
    </button>
  </div>

  {#if deleteTarget !== null}
    <ConfirmDialog
      title="删除会话"
      description={`将删除会话「${deleteTarget.title}」及其日志，无法恢复。`}
      confirmLabel="删除"
      onConfirm={confirmDelete}
      onCancel={() => (deleteTarget = null)}
    />
  {/if}
</div>
{/if}

<style>
  /* 工作区行：悬停才出动作（dsh 的 `.projectRow:hover .rowActions`），
     动作条 gap 12、按钮 20×20，与 SessionRow 一致。 */
  .ws-row {
    position: relative;
  }

  /* 列表滚动区：只有行滚动，搜索头与底部「更多」不跟着动。
     外层侧栏给它 px-2，这里用 -8px 冲掉右边距，让滚动容器的右边框落到侧栏边缘
     （滚动条紧贴边），同时用 8px 右内边距保持行的内容位置不变。 */
  .sidebar-scroll {
    min-height: 0;
    flex: 1;
    margin-right: -8px;
    padding-right: 8px;
    overflow-y: auto;
    overscroll-behavior: contain;
  }

  /* 前置图标槽：16×20，颜色跟随 dsh 的 label-tertiary；含当前会话时用强调色。 */
  .slot {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 16px;
    height: 20px;
  }

  .slot-folder {
    color: var(--dsw-alias-label-tertiary);
  }

  .slot-folder-active {
    color: var(--dsw-alias-state-business-primary);
  }

  .slot-chevron {
    display: none;
    color: var(--dsw-alias-label-tertiary);
  }

  .arrow {
    display: inline-flex;
    transition: transform 150ms var(--ds-ease-in-out);
  }

  .arrow.open {
    transform: rotate(90deg);
  }

  /* 折叠后常显三角：不留悬停才看得见。 */
  .ws-row[aria-expanded="false"] .slot-chevron {
    display: inline-flex;
  }

  .ws-row[aria-expanded="false"] .slot-folder {
    display: none;
  }

  /* 折叠时的会话计数：收起后仍能看出有多少条。 */
  .ws-count {
    flex: none;
    margin-left: auto;
    font-size: 12px;
    line-height: 20px;
    color: var(--dsw-alias-label-tertiary);
  }

  @media (hover: hover) {
    /* 悬停把文件夹换成三角（dsh 的 .projectRow:hover .chevron）。 */
    .ws-row:hover .slot-chevron {
      display: inline-flex;
    }

    .ws-row:hover .slot-folder {
      display: none;
    }

    /* 悬停让位给行内动作条。 */
    .ws-row:hover .ws-count {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .arrow {
      transition: none;
    }
  }

  @media (hover: hover) {
    .ws-row:hover > div:first-child {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  .ws-actions {
    position: absolute;
    top: 50%;
    right: 6px;
    display: none;
    align-items: center;
    gap: 12px;
    transform: translateY(-50%);
  }

  .ws-row:hover .ws-actions,
  .ws-actions:focus-within {
    display: inline-flex;
  }

  @media (hover: none) {
    .ws-actions {
      display: inline-flex;
    }
  }

  .ws-action {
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

  .ws-action.open {
    color: var(--dsw-alias-label-primary);
  }

  @media (hover: hover) {
    .ws-action:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  .ws-menu {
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

  .ws-item {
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

  .ws-item:disabled {
    color: var(--dsw-alias-label-tertiary);
    cursor: default;
  }

  @media (hover: hover) {
    .ws-item:not(:disabled):hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  /* 工作区分组头部的搜索展开动效：几何与时长同 dsh 的 WorkspaceBrowser.module.css
     （.sectionHeader / .sectionLabel / .searchSlot / .search / .searchInput）。 */
  .search-header {
    gap: 4px;
    padding-left: 12px;
    padding-right: 1px;
    overflow: hidden;
    transition:
      padding-right 180ms var(--ds-ease-in-out),
      gap 180ms var(--ds-ease-in-out);
  }

  .search-header.expanded {
    gap: 0;
    padding-right: 4px;
  }

  .search-header-label {
    flex: none;
    max-width: 45%;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    opacity: 1;
    visibility: visible;
    transition:
      max-width 180ms var(--ds-ease-in-out),
      margin-right 180ms var(--ds-ease-in-out),
      opacity 120ms var(--ds-ease-in-out),
      transform 180ms var(--ds-ease-in-out),
      visibility 0s linear;
  }

  .expanded .search-header-label {
    max-width: 0;
    margin-right: -4px;
    opacity: 0;
    transform: translateX(-4px);
    visibility: hidden;
    transition-delay: 0s, 0s, 0s, 0s, 180ms;
  }

  .search-slot {
    flex: 1;
    max-width: 28px;
    min-width: 0;
    display: flex;
    align-items: center;
    margin-left: auto;
    transition: max-width 180ms var(--ds-ease-in-out);
  }

  .expanded .search-slot {
    max-width: 100%;
  }

  .search {
    flex: none;
    display: flex;
    align-items: center;
    width: 100%;
    height: 28px;
    box-sizing: border-box;
    padding: 0;
    border: 0.5px solid transparent;
    border-radius: 8px;
    background: transparent;
    overflow: hidden;
    transition:
      height 180ms var(--ds-ease-in-out),
      padding 180ms var(--ds-ease-in-out),
      border-color 180ms var(--ds-ease-in-out),
      border-radius 180ms var(--ds-ease-in-out),
      background-color 180ms var(--ds-ease-in-out);
  }

  .expanded .search {
    height: 32px;
    padding: 0 4px 0 0;
    border-color: var(--dsw-alias-border-l4);
    border-radius: 12px;
  }

  .search-input {
    flex: 1;
    width: 0;
    min-width: 0;
    border: 0;
    background: transparent;
    outline: none;
    opacity: 0;
    pointer-events: none;
    font-size: 13px;
    line-height: 18px;
    color: var(--dsw-alias-label-primary);
    transition: opacity 120ms var(--ds-ease-in-out);
  }

  .search-input::placeholder {
    color: var(--dsw-alias-label-tertiary);
  }

  .expanded .search-input {
    margin-left: -2px;
    opacity: 1;
    pointer-events: auto;
  }

  .search-header-actions {
    flex: none;
    display: flex;
    align-items: center;
    max-width: 56px;
    overflow: hidden;
    opacity: 1;
    visibility: visible;
    transition:
      max-width 180ms var(--ds-ease-in-out),
      opacity 120ms var(--ds-ease-in-out),
      visibility 0s linear;
  }

  .expanded .search-header-actions {
    max-width: 0;
    opacity: 0;
    pointer-events: none;
    visibility: hidden;
    transition-delay: 0s, 0s, 180ms;
  }

  @media (prefers-reduced-motion: reduce) {
    .search-header,
    .search-header-label,
    .search-slot,
    .search,
    .search-input,
    .search-header-actions {
      transition: none;
    }
  }
</style>
