<script lang="ts">
  import { layout } from "@/lib/layout/layout.svelte.ts";
  import {
    CENTER_MIN,
    RIGHTBAR_MAX_RATIO,
    RIGHTBAR_MIN,
    SIDEBAR_AUTO_COLLAPSE,
    SIDEBAR_COLLAPSED,
    SIDEBAR_DRAWER_BREAKPOINT,
    clampWidth,
    computeColumns,
  } from "@/lib/layout/columns.ts";
  import DragHandle from "@/lib/layout/DragHandle.svelte";
  import Sidebar from "./Sidebar.svelte";
  import { workspaces } from "@/lib/conversation/workspaces.svelte.ts";
  import MainPanel from "./MainPanel.svelte";
  import RightPanel from "./RightPanel.svelte";
  import SettingsModal from "@/lib/settings/SettingsModal.svelte";
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import { conversation } from "@/lib/conversation/conversation.svelte.ts";
  import { sessions } from "@/lib/conversation/sessions.svelte.ts";

  /**
   * 主界面外壳：三栏网格 + 列宽解算 + 拖拽手柄。
   * 结构、列宽规则与拖拽行为对齐 deepseek-harness 的 ui-layout/AppFrame。
   */
  let frameWidth = $state(0);
  let animating = $state(false);
  let animTimer: number | undefined;
  let sidebarBase = 0;
  let rightbarBase = 0;
  let settingsOpen = $state(false);

  const drawer = $derived(layout.viewport > 0 && layout.viewport < SIDEBAR_DRAWER_BREAKPOINT);
  const collapsedWidth = $derived(drawer ? 0 : SIDEBAR_COLLAPSED);
  const sidebarPreference = $derived(layout.collapsed ? 0 : layout.sidebar);

  // 视口过窄时自动收起左栏，与 dsh 的 LG 断点一致。
  $effect(() => {
    if (layout.viewport > 0 && layout.viewport < SIDEBAR_AUTO_COLLAPSE) layout.collapsed = true;
  });

  // 实测宽度写回布局状态。
  $effect(() => {
    if (frameWidth > 0) layout.viewport = frameWidth;
  });

  const cols = $derived(
    computeColumns(layout.viewport, drawer ? 0 : sidebarPreference, layout.rightbarShown ? layout.rightbar : 0, collapsedWidth),
  );

  const rightbarMax = $derived(
    cols.rightbar === 0 ? 0 : clampWidth(layout.rightbar, RIGHTBAR_MIN, layout.viewport * RIGHTBAR_MAX_RATIO),
  );

  // 只在离散的开合上做过渡；拖拽与视口变化都必须瞬时。
  const trackKey = $derived(`${layout.collapsed}:${layout.rightbarShown}:${drawer}`);
  let previousKey = "";
  $effect(() => {
    const key = trackKey;
    if (key === previousKey) return;
    previousKey = key;
    animating = true;
    clearTimeout(animTimer);
    animTimer = window.setTimeout(() => (animating = false), 300);
  });

  /** 左栏手柄开始拖拽。 */
  function startSidebarDrag(): void {
    sidebarBase = cols.sidebar;
    layout.dragging = true;
  }

  /** 右栏手柄开始拖拽。 */
  function startRightbarDrag(): void {
    rightbarBase = cols.rightbar;
    layout.dragging = true;
  }

  /** 拖拽收尾。 */
  function endDrag(): void {
    layout.dragging = false;
  }

  // ⌘, 打开设置，与 dsh 的快捷键一致。
  $effect(() => {
    const onKey = (event: KeyboardEvent): void => {
      if (event.metaKey && event.key === ",") {
        event.preventDefault();
        settingsOpen = true;
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  // 接线：会话列表打开会话 → 主界面换历史；一轮跑完 → 重读列表拿派生标题。
  $effect(() => {
    sessions.onOpen = (messages) => {
      conversation.replace(messages);
      conversation.sessionId = sessions.currentId;
    };
    conversation.onTurnDone = () => void sessions.afterTurn();
    void sessions.refresh();
    return () => {
      sessions.onOpen = null;
      conversation.onTurnDone = null;
    };
  });

  // 左栏快捷键：⌘N 新建会话、⌥⌘G 改名当前会话、⌥⌘A 归档当前会话。
  // 输入框聚焦时不拦截，避免抢走打字。
  $effect(() => {
    const onKey = (event: KeyboardEvent): void => {
      const target = event.target as HTMLElement | null;
      if (target !== null && target.closest("input, textarea, [contenteditable]") !== null) return;
      const id = sessions.currentId;
      if (event.metaKey && !event.altKey && event.key.toLowerCase() === "n") {
        event.preventDefault();
        void sessions.create();
        return;
      }
      if (id === null) return;
      if (event.metaKey && event.altKey && event.key.toLowerCase() === "g") {
        event.preventDefault();
        sessions.beginRename(id);
        return;
      }
      if (event.metaKey && event.altKey && event.key.toLowerCase() === "a") {
        event.preventDefault();
        const archived = sessions.archived.some((item) => item.id === id);
        void sessions.archive(id, !archived);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  /** 新建会话：建完即切过去，主界面由 `sessions.onOpen` 清空。 */
  async function newSession(): Promise<void> {
    await sessions.create(workspaces.current === "" ? undefined : workspaces.current);
  }
</script>

<main
  bind:clientWidth={frameWidth}
  class={[
    "relative grid h-full grid-rows-[minmax(0,1fr)_auto] overflow-hidden bg-surface",
    animating && !layout.dragging
      ? "transition-[grid-template-columns] duration-300 ease-ds motion-reduce:transition-none"
      : "",
  ]
    .filter(Boolean)
    .join(" ")}
  style={`grid-template-columns:${cols.sidebar}px minmax(${cols.rightbar === 0 ? 0 : CENTER_MIN}px, 1fr) minmax(0px, ${rightbarMax}px)`}
  data-dragging={layout.dragging || undefined}
>
  <div class="min-w-0 overflow-hidden bg-surface-sidebar">
    <Sidebar
      collapsed={layout.collapsed}
      onExpand={() => (layout.collapsed = false)}
      onNew={newSession}
      onCollapse={() => (layout.collapsed = true)}
      onOpenSettings={() => (settingsOpen = true)}
    />
  </div>

  <div
    class={[
      "flex min-w-0 flex-col overflow-hidden bg-surface",
      "border-l-[0.5px] border-line",
    ]
      .filter(Boolean)
      .join(" ")}
  >
    <MainPanel />
  </div>

  <div class="min-w-0 overflow-hidden">
    {#if layout.rightbarShown && cols.rightbar > 0}
      <RightPanel onCollapse={() => layout.toggleRightbar()} />
    {/if}
  </div>

  {#if !layout.collapsed && !drawer && cols.sidebar > 0}
    <DragHandle
      left={cols.sidebar}
      onStart={startSidebarDrag}
      onDrag={(dx) => layout.setSidebar(sidebarBase + dx)}
      onEnd={endDrag}
    />
  {/if}
  {#if layout.rightbarShown && cols.rightbar > 0}
    <DragHandle
      left={layout.viewport - cols.rightbar}
      onStart={startRightbarDrag}
      onDrag={(dx) => layout.setRightbar(rightbarBase - dx)}
      onEnd={endDrag}
    />
  {/if}

  {#if !layout.rightbarShown}
    <!--
      右栏开关：只在收起时存在（同 dsh 的 ExpandButton）。钉在框架右边缘 12px
      （dsh 的 header 28px 右内边距 + `.headerCorner` 的 -16px），与右栏
      header 里那枚收起键同一坐标，所以开合两态按钮位置不动。
    -->
    <button
      type="button"
      class="rightbar-opener"
      aria-label="展开右栏"
      onclick={() => layout.toggleRightbar()}
    >
      <span class="rightbar-opener-glyph">
        <Icon glyph="panel-left-outline" size={15} />
      </span>
    </button>
  {/if}

  {#if settingsOpen}
    <SettingsModal onClose={() => (settingsOpen = false)} />
  {/if}
</main>

<style>
  /*
    右栏开关的几何取自 dsh：header 右内边距 28px 里让出 16px，控件盒 28×28，
    于是它的右边缘离框架右边 12px。纵向对齐右栏 header：那行 44 高、控件居中，
    所以 28×28 的盒子顶边在 8px，两态切换时按钮不跳。
  */
  .rightbar-opener {
    position: absolute;
    top: 8px;
    right: 12px;
    z-index: 12;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border-radius: var(--dsw-radius-sm);
    color: var(--dsw-alias-label-secondary);
  }

  @media (hover: hover) {
    .rightbar-opener:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  /* 左栏收起图标的镜像：分隔线移到右侧。 */
  .rightbar-opener-glyph {
    display: flex;
    transform: scaleX(-1);
  }
</style>
