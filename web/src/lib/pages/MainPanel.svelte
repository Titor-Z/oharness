<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import { saveSettings, settings } from "@/lib/settings/settings.svelte.ts";
  import { presets } from "@/lib/settings/presets.svelte.ts";
  import { sessions } from "@/lib/conversation/sessions.svelte.ts";
  import { workspaces } from "@/lib/conversation/workspaces.svelte.ts";
  import { onMount } from "svelte";
  import FishLogo from "@/lib/ui/icons/FishLogo.svelte";
  import ComposerCard from "@/lib/blocks/ComposerCard.svelte";
  import Hud from "@/lib/blocks/Hud.svelte";
  import Transcript from "@/lib/blocks/Transcript.svelte";
  import WorkspaceMenu from "@/lib/blocks/WorkspaceMenu.svelte";
  import AgentMenu from "@/lib/blocks/AgentMenu.svelte";
  import DirectoryDialog from "@/lib/ui/modal/DirectoryDialog.svelte";
  import { conversation } from "@/lib/conversation/conversation.svelte.ts";
  import type { AttachmentRef } from "@/lib/api/attachmentsClient";

  /**
   * 中栏。空会话形态对齐 ui-conversation 的 hero：
   * 标题行（品牌图形 + 标题 + 预览徽标）、芯片行（工作区 / 模式）、composer 卡片。
   */

  /** 会话标题：dsh 取首条消息的展示标题，这里同样用首条用户输入截断。 */
  const title = $derived(
    conversation.messages.find((message) => message.role === "user")?.text.slice(0, 24) ?? "新会话",
  );

  onMount(() => {
    void presets.load();
    void workspaces.load();
  });

  /** 工区下拉与目录浏览器是否展开。 */
  let workspaceOpen = $state(false);
  /** 智能体下拉是否展开。 */
  let agentOpen = $state(false);
  let pickerOpen = $state(false);

  /** 当前会话摘要；新建但未发消息的会话在 `pending` 里。 */
  const currentRow = $derived(
    sessions.pending ??
      sessions.active.find((item) => item.id === sessions.currentId) ??
      sessions.archived.find((item) => item.id === sessions.currentId) ??
      null,
  );

  /** 芯片显示的工作区：会话自己的优先（空会话也代表实际落点），否则新会话默认落点。 */
  const workspacePath = $derived(currentRow?.workspacePath ?? workspaces.current);

  /** 路径末段；工区未登记或少见路径时当显示名（Windows 的反斜杠同样切）。 */
  function leafName(path: string): string {
    return path.split(/[\\/]+/).filter((part) => part !== "").at(-1) ?? path;
  }

  /** 一个工作区都还没登记：芯片变成「新建工作区」的入口。 */
  const noWorkspace = $derived(workspaces.items.length === 0);

  /** 芯片文案：没登记工区时是入口文案，否则是登记名或路径末段。 */
  const workspaceLabel = $derived(
    noWorkspace
      ? "新建工作区"
      : (workspaces.items.find((item) => item.path === workspacePath)?.name ??
        leafName(workspacePath)),
  );

  /** 点芯片：没登记工区就直接开目录选择器，否则展开工区下拉。 */
  function onWorkspaceChip(): void {
    if (noWorkspace) {
      pickerOpen = true;
      return;
    }
    workspaceOpen = !workspaceOpen;
  }

  /**
   * 发送前确认落点：没有工作区就先让用户建一个，不拿服务端进程目录当 cwd。
   * @param text 待发送的草稿。
   * @param attachments 已上传的附件句柄。
   */
  function sendWithWorkspace(text: string, attachments: AttachmentRef[]): boolean {
    if (workspacePath === "") {
      pickerOpen = true;
      return false;
    }
    conversation.send(text, attachments);
    return true;
  }

  /**
   * 选一个工作区：切默认落点；空会话另建一个到该工区（`create` 会丢掉旧 pending）。
   * @param path 工作区路径；空串交给服务端默认目录。
   */
  async function chooseWorkspace(path: string): Promise<void> {
    workspaceOpen = false;
    workspaces.switchTo(path);
    // 有历史的会话不迁移（服务端不支持改 cwd）；空会话才重建到目标工区。
    if (conversation.messages.length > 0) return;
    if (sessions.pending === null && sessions.currentId !== null) return;
    await sessions.create(path === "" ? undefined : path);
  }

  /**
   * 登记新目录为工作区，并换过去。
   * @param path 绝对路径。
   * @param name 缺省显示名。
   */
  async function addWorkspace(path: string, name: string): Promise<void> {
    pickerOpen = false;
    await workspaces.add(path, name);
    await chooseWorkspace(path);
  }

  /** 当前会话的智能体 id；没有会话时用「新任务默认」。 */
  const presetId = $derived.by(() => {
    const row =
      sessions.pending ??
      sessions.active.find((item) => item.id === sessions.currentId) ??
      sessions.archived.find((item) => item.id === sessions.currentId);
    const id = row?.preset ?? "";
    return id === "" ? settings.defaultPreset : id;
  });

  /**
   * 选智能体：有会话改会话，没会话改「新任务默认」。
   * @param id 智能体 id。
   */
  async function chooseAgent(id: string): Promise<void> {
    agentOpen = false;
    const row =
      sessions.pending ??
      sessions.active.find((item) => item.id === sessions.currentId) ??
      sessions.archived.find((item) => item.id === sessions.currentId);
    if (row === undefined) {
      settings.defaultPreset = id;
      saveSettings();
      return;
    }
    await sessions.switchPreset(row.id, id);
  }

  /** 输入框上方链接行里的智能体名：跟随会话绑定的智能体。 */
  const presetName = $derived(presets.find(presetId)?.name ?? "标准模式");

  /** 悬浮输入区根元素；用于量它的高度，给转录区留出等高的底部空白。 */
  let dock = $state<HTMLDivElement | null>(null);

  /** 悬浮输入区高度（px）；转录区底部按它留白，内容才不会被压在输入框下面。 */
  let dockHeight = $state(0);

  /** 顶栏根元素；用于量它的高度，给正文顶部留出等高空白（正文从玻璃背后滚过）。 */
  let header = $state<HTMLElement | null>(null);

  /** 顶栏高度（px）；空会话 40、有会话 76，窄宽下 tab 换行会更高。 */
  let headerHeight = $state(0);

  $effect(() => {
    if (dock === null || header === null) return;
    const observer = new ResizeObserver(() => {
      dockHeight = dock?.offsetHeight ?? 0;
      headerHeight = header?.offsetHeight ?? 0;
    });
    observer.observe(dock);
    observer.observe(header);
    return () => observer.disconnect();
  });
</script>

<div
  class="relative flex h-full flex-col bg-surface"
  style="--composer-reserve: {dockHeight}px; --header-reserve: {headerHeight}px"
>
  <!--
    会话头：两行。几何取自 dsh `ConversationRoot.module.css` 的 `.header`：
    最小高 76、内边距 10 28 0 20、底边 0.5px `border-l3`；行一 30 高（标题 +
    预设名 + 右侧工具），行二 `margin-top 10` 的视图 tab 条（tab 13/16 500、
    激活态业务蓝 + 2px 下划线）。空会话时 dsh 收起标题与 tab（`headerBlank`），
    只剩 40 高的一行。
  -->
  <header
    class="header"
    class:blank={conversation.messages.length === 0}
    class:glass-bar={conversation.messages.length > 0}
    bind:this={header}
    data-window-drag
  >
    <div class="title-row">
      {#if conversation.messages.length > 0}
        <span class="crumb-current">{title}</span>
        <span class="preset-label" title="当前智能体">
          <Icon glyph={presetId === "plan" ? "plan-outline" : "agent-preset-outline"} size={14} />
          智能体 · {presetName}
        </span>
      {/if}
      <span class="flex-1"></span>
      <button type="button" class="icon-button" aria-label="更多">
        <Icon glyph="ellipsis-outline" size={16} />
      </button>
    </div>

    {#if conversation.messages.length > 0}
      <div class="tabs" role="tablist">
        <button type="button" class="tab active" role="tab" aria-selected="true">对话</button>
        <button type="button" class="tab" role="tab" aria-selected="false">轨迹</button>
        <button type="button" class="views-more" aria-label="更多视图">
          <Icon glyph="ellipsis-outline" size={16} />
        </button>
      </div>
    {/if}
  </header>

  {#if conversation.messages.length === 0}
    <div
      class="flex min-h-0 flex-1 items-center justify-center px-4 pb-1"
      style="padding-top: var(--header-reserve, 0px)"
    >
      <div
        class="flex w-full flex-col items-stretch gap-3"
        style="max-width: clamp(712px, calc(64% + 32px), 912px)"
      >
        <div class="flex flex-wrap items-center justify-center gap-x-[7px] gap-y-3">
          <span class="flex items-center gap-2.5">
            <span class="fish-hitbox flex items-center">
              <FishLogo size={26} class="text-ink" />
            </span>
            <span class="text-[26px]/[32px] font-medium">OHarness</span>
          </span>
          <span
            class="mt-0.5 self-start rounded-full corner-round border-[0.5px] border-hover bg-business-tertiary px-[7px] pt-px text-[12px]/[18px] font-medium text-primary-bluish"
            style="font-family: var(--ds-font-family-code)"
          >
            预览版
          </span>
        </div>

        <div class="flex min-w-0 items-center gap-1 pl-2">
          <span class="relative flex min-w-0" data-workspace-anchor>
            <button
              type="button"
              class="flex h-7 items-center gap-1 rounded-sm px-2 text-[13px]/[20px] font-medium text-ink hover:bg-hover"
              aria-haspopup="listbox"
              aria-expanded={noWorkspace ? pickerOpen : workspaceOpen}
              onclick={onWorkspaceChip}
            >
              <Icon glyph="folder-open-outline" size={16} />
              <span class="max-w-[220px] truncate">{workspaceLabel}</span>
              <Icon glyph="chevron-down-outline" size={12} />
            </button>
            {#if workspaceOpen}
              <WorkspaceMenu
                current={workspacePath}
                onPick={chooseWorkspace}
                onCreate={() => {
                  workspaceOpen = false;
                  pickerOpen = true;
                }}
                onClose={() => (workspaceOpen = false)}
              />
            {/if}
          </span>
          <span class="relative">
            <button
              type="button"
              class="flex h-7 items-center gap-1 rounded-sm px-2 text-[13px]/[20px] font-medium text-ink hover:bg-hover"
              data-agent-anchor
              aria-haspopup="listbox"
              aria-expanded={agentOpen}
              onclick={() => (agentOpen = !agentOpen)}
            >
              <Icon glyph="sliders-two-outline" size={16} />
              {presetName}
              <Icon glyph="chevron-down-outline" size={12} />
            </button>
            {#if agentOpen}
              <AgentMenu current={presetId} onPick={chooseAgent} onClose={() => (agentOpen = false)} />
            {/if}
          </span>
        </div>

        <ComposerCard
          onSend={sendWithWorkspace}
          onStop={() => conversation.stop()}
          busy={conversation.streaming}
        />
      </div>
    </div>
  {:else}
    <div class="relative flex min-h-0 flex-1 flex-col">
      <Transcript />
      <!-- 输入区悬浮在转录区之上：卡片与 HUD 叠在内容上层，底部不留任何外边距。 -->
      <div class="composer-dock" bind:this={dock}>
        <div class="composer-dock-inner">
          <div class="mx-auto w-full" style="max-width: clamp(712px, calc(64% + 32px), 912px)">
            <ComposerCard
              onSend={sendWithWorkspace}
              onStop={() => conversation.stop()}
              busy={conversation.streaming}
            />
          </div>
        </div>
        <Hud />
      </div>
    </div>
  {/if}
</div>

{#if pickerOpen}
  <DirectoryDialog onCancel={() => (pickerOpen = false)} onPick={addWorkspace} />
{/if}

<style>
  /* 悬浮输入区：绝对定位贴住内容区底部。本身不涂底色，正文从卡片背后穿过。 */
  .composer-dock {
    position: absolute;
    right: 0;
    bottom: 0;
    left: 0;
    z-index: 20;
    /* 空过点只交给卡片与 HUD，滚动条与正文仍能接住点击。 */
    pointer-events: none;
  }

  .composer-dock-inner {
    padding: 0 16px;
  }

  .composer-dock > :global(*) {
    pointer-events: auto;
  }

  /* HUD 单独一栏：通栏实底，把从它背后滚过去的正文遮住。 */
  .composer-dock > :global(.dock) {
    background: var(--dsw-alias-bg-base);
  }

  /* 顶栏：绝对定位贴住中栏顶部，正文从它背后向上滚过去，玻璃才能看到下面的字。
     空过点与拖动区仍然保留（data-window-drag），只把点击让给下面的正文。
     dsh 的 ExpandButton 已移出中栏（钉在框架右边缘，见 Shell.svelte），
     右内边距从 28 扩到 44：让「更多」键避开浮在窗口右上角的那枚开关。 */
  .header {
    position: absolute;
    top: 0;
    right: 0;
    left: 0;
    /* 高于书签樁（7），低于框架右上角的右栏开关（12），否则会把那枚按钮盖住。 */
    z-index: 9;
    display: flex;
    flex: none;
    flex-direction: column;
    box-sizing: border-box;
    min-height: 76px;
    padding: 10px 44px 0 20px;
    pointer-events: none;
  }

  /* 只有具控件收回点击，空白处让滚轮穿透到正文。 */
  .header :global(button) {
    pointer-events: auto;
  }

  /* 空会话：dsh `headerBlank`，只有 40 高的一行、没有分隔线。 */
  .header.blank {
    min-height: 0;
    padding-bottom: 0;
  }

  .title-row {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 30px;
  }

  .crumb-current {
    max-width: 220px;
    overflow: hidden;
    padding: 4px 8px;
    color: var(--dsw-alias-label-primary);
    font-size: 14px;
    font-weight: 500;
    line-height: 20px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* 预设名：`AgentPresetLabel.module.css`，静态 chrome，不是控件。 */
  .preset-label {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    max-width: 180px;
    height: 22px;
    overflow: hidden;
    padding: 0 2px 0 0;
    border-radius: var(--dsw-radius-xs);
    background: var(--dsw-alias-fill-tsp-secondary);
    color: var(--dsw-alias-label-tertiary);
    font-size: 12px;
    line-height: 22px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .icon-button {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border-radius: var(--dsw-radius-sm);
  }

  @media (hover: hover) {
    .icon-button:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 32px;
    min-width: 0;
    min-height: 25px;
    margin-top: 10px;
    padding-left: 8px;
  }

  /* dsh `.tab`：文字 13/16、上下内边距把点击区撑到 35，激活态下划线 */
  .tab {
    position: relative;
    box-sizing: border-box;
    min-height: 35px;
    margin: -10px -10px 0;
    padding: 10px 10px 9px;
    border: none;
    background: transparent;
    color: var(--dsw-alias-label-tertiary);
    font-size: 13px;
    font-weight: 500;
    line-height: 16px;
  }

  .tab::after {
    content: "";
    position: absolute;
    right: 10px;
    bottom: -1px;
    left: 10px;
    height: 2px;
    border-radius: 2px;
    background: transparent;
  }

  .tab.active {
    color: var(--dsw-alias-state-business-primary);
  }

  .tab.active::after {
    background: var(--dsw-alias-state-business-primary);
  }

  .views-more {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    margin-top: -3px;
    padding: 0;
    border-radius: var(--dsw-radius-sm);
    color: var(--dsw-alias-label-secondary);
  }

  @media (hover: hover) {
    .views-more:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  /* Hero 鲸鱼 hover 游动：规格同 dsh HeroShell.module.css .fish / @keyframes hero-fish-swim。 */
  .fish-hitbox {
    display: flex;
    overflow: visible;
    transform-origin: 50% 60%;
  }

  @keyframes hero-fish-swim {
    0%,
    100% {
      transform: none;
    }

    35% {
      transform: rotate(-4deg) translate(-0.4px, -0.9px);
    }

    70% {
      transform: rotate(1.6deg) translate(0.3px, 0.2px);
    }
  }

  @media (hover: hover) and (prefers-reduced-motion: no-preference) {
    .fish-hitbox:hover {
      animation: hero-fish-swim 1.6s ease-in-out infinite;
    }
  }
</style>
