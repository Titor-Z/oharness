<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import FishLogo from "@/lib/ui/icons/FishLogo.svelte";
  import SessionRow from "./SessionRow.svelte";
  import ViewOptionsMenu from "./ViewOptionsMenu.svelte";
  import ConfirmDialog from "@/lib/ui/modal/ConfirmDialog.svelte";
  import DirectoryDialog from "@/lib/ui/modal/DirectoryDialog.svelte";
  import InlineEditor from "@/lib/ui/inline-editor/InlineEditor.svelte";
  import type { SessionMeta } from "@/lib/api/sessionsClient";
  import { sessions } from "@/lib/conversation/sessions.svelte.ts";
  import { workspaces, type WorkspaceGroup } from "@/lib/conversation/workspaces.svelte.ts";
  import { applySettings, settings } from "@/lib/settings/settings.svelte.ts";
  import { onMount } from "svelte";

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

  /** 分组：按「视图选项」里的分组方式出，搜索词逐组过滤会话标题。 */
  const groups = $derived(workspaces.groups(workspaceQuery, settings.groupBy));

  /** 每组每次加载的会话条数，也是默认显示的条数。 */
  function batchSize(): number {
    return Math.max(1, Math.floor(settings.sessionRows));
  }

  /** 各组当前水位线；不在表里时用设置的默认条数。 */
  let watermarks = $state<Record<string, number>>({});

  /**
   * 该组当前要显示几条活跃会话。
   * @param group 分组。
   */
  function limitOf(group: WorkspaceGroup): number {
    return watermarks[group.key] ?? batchSize();
  }

  /**
   * 该组要渲染的活跃会话：先按归档筛选，再按水位线截断。
   * @param group 分组。
   */
  function visibleRows(group: WorkspaceGroup): SessionMeta[] {
    if (settings.archivedFilter === "only") return [];
    return group.rows.slice(0, limitOf(group));
  }

  /**
   * 该组被水位线挡住的条数。
   * @param group 分组。
   */
  function hiddenCount(group: WorkspaceGroup): number {
    if (settings.archivedFilter === "only") return 0;
    return Math.max(0, group.rows.length - limitOf(group));
  }

  /** 当前被拖拽的会话 id。 */
  let dragId = $state<string | null>(null);
  /** 拖拽落点：目标会话与插入在它前/后。 */
  let dropTarget = $state<{ id: string; after: boolean } | null>(null);

  /** 开始拖一行：非手动排序时顺手切过去，拖完即按拖出来的顺序排。 */
  function startDrag(id: string): void {
    dragId = id;
    if (settings.orderBy === "manual") return;
    settings.orderBy = "manual";
    applySettings();
  }

  /** 拖过某行：只更新落点，不重排。 */
  function overRow(id: string, after: boolean): void {
    if (dragId === null || dragId === id) return;
    dropTarget = { id, after };
  }

  /** 拖拽结束或取消。 */
  function endDrag(): void {
    dragId = null;
    dropTarget = null;
  }

  /**
   * 在目标行上释放：把拖动的会话插到目标前/后，写回整组顺序。
   * 未渲染的行（被「展开其余」挡住的）按原相对顺序附在最后。
   * @param group 所在分组。
   * @param targetId 目标会话 id。
   * @param after 是否插到目标之后。
   */
  function dropOn(group: WorkspaceGroup, targetId: string, after: boolean): void {
    const dragged = dragId;
    endDrag();
    if (dragged === null || dragged === targetId) return;
    const ids = visibleRows(group)
      .map((item) => item.id)
      .filter((id) => id !== dragged);
    const at = ids.indexOf(targetId);
    if (at < 0) return;
    ids.splice(after ? at + 1 : at, 0, dragged);
    const shown = new Set(ids);
    const hidden = group.rows.map((item) => item.id).filter((id) => !shown.has(id));
    void sessions.reorder([...ids, ...hidden]);
  }

  /** 当前被拖拽的工作区路径。 */
  let wsDragPath = $state<string | null>(null);
  /** 工作区落点：目标路径与插入在它前/后。 */
  let wsDrop = $state<{ path: string; after: boolean } | null>(null);

  /** 工作区行可拖：仅「按工作区」模式且无搜索词时（树模式顺序由目录层级决定）。 */
  const wsDraggable = $derived(settings.groupBy === "workspace" && workspaceQuery === "");

  /** 开始拖一个工作区。 */
  function startWsDrag(path: string): void {
    if (!wsDraggable || path === "") return;
    wsDragPath = path;
  }

  /** 拖过某个工作区行：只更新落点。 */
  function overWs(path: string, after: boolean): void {
    if (wsDragPath === null || wsDragPath === path) return;
    wsDrop = { path, after };
  }

  /** 结束或取消工作区拖拽。 */
  function endWsDrag(): void {
    wsDragPath = null;
    wsDrop = null;
  }

  /**
   * 在目标工作区行上释放：把拖动项插到目标前/后，登记顺序即左栏顺序。
   * @param targetPath 目标工作区路径。
   * @param after 是否插到目标之后。
   */
  function dropWs(targetPath: string, after: boolean): void {
    const dragged = wsDragPath;
    endWsDrag();
    if (dragged === null || dragged === targetPath) return;
    const paths = workspaces.items.map((item) => item.path).filter((path) => path !== dragged);
    const at = paths.indexOf(targetPath);
    if (at < 0) return;
    paths.splice(after ? at + 1 : at, 0, dragged);
    void workspaces.reorder(paths);
  }

  /**
   * 该组的已归档会话是否直接列出：仅显示已归档、或选「全部对话」时恒打开。
   */
  function archivedListed(): boolean {
    if (settings.archivedFilter === "only") return true;
    if (settings.archivedFilter === "all") return true;
    return sessions.archivedOpen;
  }

  /**
   * 该组是否要渲染「已归档」分段。
   * @param group 分组。
   */
  function showsArchived(group: WorkspaceGroup): boolean {
    return settings.archivedFilter !== "hide" && group.archived.length > 0;
  }

  /** 折叠的分组键；默认全开。 */
  let collapsedKeys = $state<string[]>([]);

  /**
   * 某个分组是否展开；搜索时强制展开，避免搜到却看不见。
   * @param key 分组键（工作区路径，「未分组」为空串）。
   */
  function isOpen(key: string): boolean {
    return workspaceQuery !== "" || !collapsedKeys.includes(key);
  }

  /**
   * 折叠/展开一个分组。
   * @param key 分组键。
   */
  function toggleGroup(key: string): void {
    collapsedKeys = collapsedKeys.includes(key)
      ? collapsedKeys.filter((item) => item !== key)
      : [...collapsedKeys, key];
  }

  /**
   * 该组里是否有当前打开的会话：有则把文件夹染成强调色。
   * @param group 分组。
   */
  function containsActive(group: WorkspaceGroup): boolean {
    return (
      sessions.currentId !== null &&
      [...group.rows, ...group.archived].some((item) => item.id === sessions.currentId)
    );
  }

  onMount(() => {
    void workspaces.load();
  });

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

  /** 工作区菜单开在哪一组；非空时展开对应菜单。 */
  let wsMenuFor = $state<string | null>(null);
  /** 当前展开的菜单根元素；用于区分「点菜单里」与「点外面」。 */
  let wsMenuRoot = $state<HTMLDivElement | null>(null);
  /** 正在改名的工作区路径。 */
  let renamingPath = $state<string | null>(null);
  /** 改名草稿。 */
  let renameDraft = $state("");
  /** 待确认移除登记的工作区。 */
  let removeTarget = $state<WorkspaceGroup | null>(null);
  /** 目录浏览器是否打开。 */
  let pickerOpen = $state(false);

  // 菜单开着时，点外面或按 Esc 收起。
  $effect(() => {
    if (wsMenuFor === null) return;
    const onPointerDown = (event: PointerEvent): void => {
      // 点在菜单里不算外点：否则按下菜单项那一刻菜单就卸载，click 会落到下方会话行。
      if (wsMenuRoot?.contains(event.target as Node) === true) return;
      wsMenuFor = null;
    };
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === "Escape") wsMenuFor = null;
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKey);
    };
  });

  /**
   * 在某个工作区里新建会话，并把它设为当前工作区。
   * @param path 工作区路径；「未分组」为空串，交给服务端默认目录。
   */
  function newInWorkspace(path: string): void {
    wsMenuFor = null;
    // 折叠组里新建后要能看见新会话：展开该组，并清掉会把新行过滤掉的搜索词。
    collapsedKeys = collapsedKeys.filter((key) => key !== path);
    if (workspaceQuery !== "") closeSearch();
    if (path !== "") workspaces.switchTo(path);
    void sessions.create(path === "" ? undefined : path);
  }

  /**
   * 归档该组的全部会话。
   * @param group 分组。
   */
  function archiveWorkspace(group: WorkspaceGroup): void {
    wsMenuFor = null;
    void (async () => {
      for (const item of group.rows) await sessions.archive(item.id, true);
    })();
  }

  /**
   * 开始改工作区名。
   * @param group 分组。
   */
  function beginWorkspaceRename(group: WorkspaceGroup): void {
    wsMenuFor = null;
    renamingPath = group.path;
    renameDraft = group.name;
  }

  /** 提交改名；空串让后端回落到目录名。 */
  function commitWorkspaceRename(): void {
    const path = renamingPath;
    if (path !== null) void workspaces.rename(path, renameDraft);
    renamingPath = null;
  }

  /** 确认移除登记：只从列表移除，会话与目录都保留。 */
  function confirmRemoveWorkspace(): void {
    const target = removeTarget;
    removeTarget = null;
    if (target !== null && target.path !== "") void workspaces.remove(target.path);
  }

  /**
   * 选好目录后登记为工作区。
   * @param path 绝对路径。
   * @param name 缺省显示名。
   */
  function addWorkspace(path: string, name: string): void {
    pickerOpen = false;
    void workspaces.add(path, name);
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
        <ViewOptionsMenu />
        <button
          type="button"
          class="flex size-7 items-center justify-center rounded-sm text-ink-secondary hover:bg-hover"
          aria-label="新建工作区"
          onclick={() => (pickerOpen = true)}
        >
          <Icon glyph="project-add-outline" size={14} />
        </button>
      </span>
    </div>

    <div class="sidebar-scroll">
    {#each groups as group (group.key)}
      {#if settings.groupBy === "flat"}
        <!-- 单列表模式：没有工作区分组，标题按 dsh 的 section.sessions 换成「会话」。 -->
        <div class="ws-row flat-head">
          <div class={`${rowClass} text-ink`}>
            <span class="min-w-0 flex-1 truncate text-left">会话</span>
            <span class="ws-count">{group.rows.length}</span>
          </div>
        </div>
      {:else}
      <!-- 分组头：整行可折叠、吸顶；悬停出「更多」与「在此工作区新建会话」，同 dsh 的 projectRow。 -->
      <div
        class="ws-row"
        class:menu-open={wsMenuFor === group.key}
        class:nested={group.depth > 0}
        class:ws-dragging={wsDragPath === group.path}
        class:drop-before={wsDrop?.path === group.path && wsDrop.after === false}
        class:drop-after={wsDrop?.path === group.path && wsDrop.after === true}
        draggable={wsDraggable && group.path !== ""}
        ondragstart={(event) => {
          event.dataTransfer?.setData("text/plain", group.path);
          if (event.dataTransfer !== null) event.dataTransfer.effectAllowed = "move";
          startWsDrag(group.path);
        }}
        ondragover={(event) => {
          if (wsDragPath === null) return;
          event.preventDefault();
          if (event.dataTransfer !== null) event.dataTransfer.dropEffect = "move";
          const box = event.currentTarget.getBoundingClientRect();
          overWs(group.path, event.clientY > box.top + box.height / 2);
        }}
        ondrop={(event) => {
          if (wsDragPath === null) return;
          event.preventDefault();
          dropWs(group.path, wsDrop?.after ?? false);
        }}
        ondragend={endWsDrag}
        style={`padding-left:${group.depth * 12}px`}
        role="treeitem"
        tabindex="0"
        aria-selected={containsActive(group)}
        aria-expanded={isOpen(group.key)}
        onclick={() => toggleGroup(group.key)}
        onkeydown={(event) => {
          // 只认组头自己聚焦的情况；改名输入框里的回车不能顺带折叠一次。
          if (event.target !== event.currentTarget) return;
          if (event.key === "Enter" || event.key === " ") {
            event.preventDefault();
            toggleGroup(group.key);
          }
        }}
      >
        <div class={`${rowClass} text-ink`}>
          <span class={`slot slot-folder${containsActive(group) ? " slot-folder-active" : ""}`}>
            <Icon glyph={isOpen(group.key) ? "folder-open" : "folder-close"} size={16} />
          </span>
          <span class="slot slot-chevron">
            <span class="arrow" class:open={isOpen(group.key)}>
              <Icon glyph="triangle-right-fill" size={12} />
            </span>
          </span>
          {#if renamingPath === group.path}
            <InlineEditor
              value={renameDraft}
              label="工作区名称"
              onChange={(value) => (renameDraft = value)}
              onSave={commitWorkspaceRename}
              onCancel={() => (renamingPath = null)}
              class="min-h-6"
            />
          {:else}
            <span class="min-w-0 flex-1 truncate text-left">{group.name}</span>
          {/if}
          {#if !isOpen(group.key)}
            <span class="ws-count">{group.rows.length}</span>
          {/if}
        </div>
        <!-- 未分组没有目录也没有登记项：不给「新建对话 / 重命名 / 移除」，
             否则会话会落到服务端进程目录，多出一批孤儿会话。 -->
        {#if group.path !== "" && renamingPath !== group.path}
          <span class="ws-actions">
            <button
              type="button"
              class="ws-action"
              class:open={wsMenuFor === group.key}
              aria-label={`${group.name} 的操作`}
              aria-haspopup="menu"
              aria-expanded={wsMenuFor === group.key}
              onclick={(event) => {
                event.stopPropagation();
                wsMenuFor = wsMenuFor === group.key ? null : group.key;
              }}
            >
              <Icon glyph="ellipsis-outline" size={14} />
            </button>
            <button
              type="button"
              class="ws-action"
              aria-label={`在 ${group.name} 中新建会话`}
              onclick={(event) => {
                event.stopPropagation();
                newInWorkspace(group.path);
              }}
            >
              <Icon glyph="new-chat-outline" size={14} />
            </button>
          </span>
        {/if}
        {#if wsMenuFor === group.key}
          <div class="ws-menu glass-surface" role="menu" bind:this={wsMenuRoot}>
            <button
              type="button"
              class="ws-item"
              role="menuitem"
              onclick={(event) => {
                event.stopPropagation();
                beginWorkspaceRename(group);
              }}
            >
              <Icon glyph="edit-outline" size={14} />
              <span>重命名</span>
            </button>
            <button
              type="button"
              class="ws-item"
              role="menuitem"
              disabled={group.rows.length === 0}
              onclick={(event) => {
                event.stopPropagation();
                archiveWorkspace(group);
              }}
            >
              <Icon glyph="archive-outline" size={14} />
              <span>归档所有会话</span>
            </button>
            <button
              type="button"
              class="ws-item"
              role="menuitem"
              onclick={(event) => {
                event.stopPropagation();
                wsMenuFor = null;
                removeTarget = group;
              }}
            >
              <Icon glyph="trash-outline" size={14} />
              <span>从列表移除</span>
            </button>
          </div>
        {/if}
      </div>
      {/if}

      {#if settings.groupBy === "flat" || isOpen(group.key)}
        {#each visibleRows(group) as item (item.id)}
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
            onPin={() => void sessions.setPin(item.id, !item.pinned)}
            onCopyId={() => copyId(item.id)}
            onDelete={() => (deleteTarget = item)}
            draggable
            dropSide={dropTarget?.id === item.id ? (dropTarget.after ? "after" : "before") : null}
            onDragStart={() => startDrag(item.id)}
            onDragOver={(after) => overRow(item.id, after)}
            onDragEnd={endDrag}
            onDrop={() => dropOn(group, item.id, dropTarget?.after ?? false)}
          />
        {/each}

        {#if hiddenCount(group) > 0}
          <button
            type="button"
            class="more-row"
            onclick={() =>
              (watermarks = { ...watermarks, [group.key]: limitOf(group) + batchSize() })}
          >
            展开其余 {hiddenCount(group)} 个会话
          </button>
        {/if}

        {#if group.rows.length === 0 && !showsArchived(group) && settings.archivedFilter !== "only"}
          <span class="py-[5px] pl-[15px] text-[13px]/[20px] text-ink-tertiary">暂无会话</span>
        {/if}

        {#if showsArchived(group)}
          <button
            type="button"
            class="mt-1 flex min-h-8 items-center gap-1.5 rounded-md border-x-[3px] border-transparent px-[15px] py-[5px] text-[13px]/[20px] text-ink-tertiary hover:bg-hover"
            aria-expanded={archivedListed()}
            onclick={() => (sessions.archivedOpen = !sessions.archivedOpen)}
          >
            <Icon glyph={archivedListed() ? "chevron-down-outline" : "chevron-right-outline"} size={12} />
            <span class="min-w-0 flex-1 truncate text-left">已归档（{group.archived.length}）</span>
          </button>
          {#if archivedListed()}
            {#each group.archived as item (item.id)}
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
                onPin={() => void sessions.setPin(item.id, !item.pinned)}
                onCopyId={() => copyId(item.id)}
                onDelete={() => (deleteTarget = item)}
              />
            {/each}
          {/if}
        {/if}

        {#if settings.archivedFilter === "only" && group.archived.length === 0}
          <span class="py-[5px] pl-[15px] text-[13px]/[20px] text-ink-tertiary">没有已归档的会话</span>
        {/if}
      {/if}
    {/each}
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

  {#if removeTarget !== null}
    <ConfirmDialog
      title="移除工作区"
      description={`将把「${removeTarget.name}」从工作区列表中移除。文件夹与会话记录会保留，其会话将显示在「未分组」下。`}
      confirmLabel="移除"
      onConfirm={confirmRemoveWorkspace}
      onCancel={() => (removeTarget = null)}
    />
  {/if}

  {#if pickerOpen}
    <DirectoryDialog onCancel={() => (pickerOpen = false)} onPick={addWorkspace} />
  {/if}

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
  /* 分组头吸顶：滚动时粘在滚动容器顶部，背景不透明以免会话行透上来。 */
  .ws-row {
    position: sticky;
    top: 0;
    z-index: 2;
    /* 拖拽时不要变成文本选框。 */
    user-select: none;
    /* 用原生变量：`--color-surface-sidebar` 在 @theme 层，组件样式里取不到值。 */
    background: var(--dsw-specific-sidebar-fill);
  }

  /* 树模式的子级不吸顶：只让顶层工作区粘在容器顶部。 */
  .ws-row.nested {
    position: static;
  }

  /* 工作区拖拽：被拖行半透明，落点用品牌色短线标出。 */
  .ws-row.ws-dragging {
    opacity: 0.4;
  }

  .ws-row.drop-before::before,
  .ws-row.drop-after::after {
    position: absolute;
    left: 4px;
    right: 4px;
    height: 2px;
    border-radius: 1px;
    background: var(--dsw-alias-border-selected);
    content: "";
  }

  .ws-row.drop-before::before {
    top: 0;
  }

  .ws-row.drop-after::after {
    bottom: 0;
  }

  /* 单列表模式的固定表头：不折叠、无动作条，只标出这是会话列表。 */
  .flat-head {
    cursor: default;
  }

  /* 水位线以下的会话收在这一行里，几何对齐会话行的左内边距。 */
  .more-row {
    display: flex;
    align-items: center;
    min-height: 32px;
    padding: 5px 8px 5px 38px;
    border: 0;
    border-radius: var(--dsw-radius-md);
    background: transparent;
    color: var(--dsw-alias-label-tertiary);
    font: inherit;
    font-size: 13px;
    line-height: 20px;
    text-align: left;
    cursor: pointer;
  }

  @media (hover: hover) {
    .more-row:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  /* 菜单打开时抬到同级吸顶组头之上，否则下拉下半截会被压住。 */
  .ws-row.menu-open {
    z-index: 30;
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
    /* 列表区域整体禁选：任何一行拖拽时都不会变成文本选框，
       否则「未分组」下半区与「展开其余」等非行元素照样能被框选。 */
    user-select: none;
  }

  /* 改名输入框仍要能选字。 */
  .sidebar-scroll :global(input),
  .sidebar-scroll :global(textarea) {
    user-select: text;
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
