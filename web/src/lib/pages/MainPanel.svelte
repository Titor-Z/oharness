<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import { settings } from "@/lib/settings/settings.svelte.ts";
  import { presets } from "@/lib/settings/presets.svelte.ts";
  import { sessions } from "@/lib/conversation/sessions.svelte.ts";
  import { onMount } from "svelte";
  import FishLogo from "@/lib/ui/icons/FishLogo.svelte";
  import ComposerCard from "@/lib/blocks/ComposerCard.svelte";
  import StatsPills from "@/lib/blocks/StatsPills.svelte";
  import Transcript from "@/lib/blocks/Transcript.svelte";
  import { conversation } from "@/lib/conversation/conversation.svelte.ts";

  /**
   * 中栏。空会话形态对齐 ui-conversation 的 hero：
   * 标题行（品牌图形 + 标题 + 预览徽标）、芯片行（工作区 / 模式）、composer 卡片。
   */
  interface Props {
    /** 右栏是否已打开。 */
    rightbarShown: boolean;
    /** 开合右栏。 */
    onToggleRightbar: () => void;
  }

  let { rightbarShown, onToggleRightbar }: Props = $props();

  /** 会话标题：dsh 取首条消息的展示标题，这里同样用首条用户输入截断。 */
  const title = $derived(
    conversation.messages.find((message) => message.role === "user")?.text.slice(0, 24) ?? "新会话",
  );

  onMount(() => {
    void presets.load();
  });

  /** 当前会话的预设 id；没有会话时用「新任务默认」。 */
  const presetId = $derived.by(() => {
    const row =
      sessions.pending ??
      sessions.active.find((item) => item.id === sessions.currentId) ??
      sessions.archived.find((item) => item.id === sessions.currentId);
    const id = row?.preset ?? "";
    return id === "" ? settings.defaultPreset : id;
  });

  /** 输入框上方模式 chip 的文案跟随会话绑定的预设。 */
  const presetName = $derived(presets.find(presetId)?.name ?? "标准模式");
</script>

<div class="flex h-full flex-col bg-surface">
  <!--
    会话头：两行。几何取自 dsh `ConversationRoot.module.css` 的 `.header`：
    最小高 76、内边距 10 28 0 20、底边 0.5px `border-l3`；行一 30 高（标题 +
    预设名 + 右侧工具），行二 `margin-top 10` 的视图 tab 条（tab 13/16 500、
    激活态业务蓝 + 2px 下划线）。空会话时 dsh 收起标题与 tab（`headerBlank`），
    只剩 40 高的一行。
  -->
  <header class="header" class:blank={conversation.messages.length === 0} data-window-drag>
    <div class="title-row">
      {#if conversation.messages.length > 0}
        <span class="crumb-current">{title}</span>
        <span class="preset-label">
          <Icon glyph="agent-preset-outline" size={14} />
          {presetName}
        </span>
      {/if}
      <span class="flex-1"></span>
      <button type="button" class="icon-button" aria-label="更多">
        <Icon glyph="ellipsis-outline" size={16} />
      </button>
      <button
        type="button"
        class={[
          "icon-button",
          rightbarShown ? "text-ink" : "text-ink-secondary",
        ].join(" ")}
        aria-label="开合右栏"
        aria-pressed={rightbarShown}
        onclick={onToggleRightbar}
      >
        <span class="panel-glyph">
          <Icon glyph="panel-left-outline" size={15} />
        </span>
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
    <div class="flex min-h-0 flex-1 items-center justify-center px-4 pb-1">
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
          <button
            type="button"
            class="flex h-7 items-center gap-1 rounded-sm px-2 text-[13px]/[20px] font-medium text-ink hover:bg-hover"
          >
            <Icon glyph="folder-open-outline" size={16} />
            默认工作区
            <Icon glyph="chevron-down-outline" size={12} />
          </button>
          <button
            type="button"
            class="flex h-7 items-center gap-1 rounded-sm px-2 text-[13px]/[20px] font-medium text-ink hover:bg-hover"
          >
            <Icon glyph="sliders-two-outline" size={16} />
            {presetName}
            <Icon glyph="chevron-down-outline" size={12} />
          </button>
        </div>

        <ComposerCard
          onSend={(text) => conversation.send(text)}
          onStop={() => conversation.stop()}
          busy={conversation.streaming}
        />
      </div>
    </div>
  {:else}
    <div class="flex min-h-0 flex-1 flex-col px-4">
      <Transcript />
      <div class="shrink-0 pb-4">
        <div class="mx-auto" style="max-width: clamp(712px, calc(64% + 32px), 912px)">
          <ComposerCard
          onSend={(text) => conversation.send(text)}
          onStop={() => conversation.stop()}
          busy={conversation.streaming}
        />
        </div>
        <StatsPills />
      </div>
    </div>
  {/if}
</div>

<style>
  /* dsh 的 ExpandButton：左栏收起图标的镜像，分隔线移到右侧。 */
  .header {
    display: flex;
    flex: none;
    flex-direction: column;
    box-sizing: border-box;
    min-height: 76px;
    padding: 10px 28px 0 20px;
    border-bottom: 0.5px solid var(--dsw-alias-border-l3);
  }

  /* 空会话：dsh `headerBlank`，只有 40 高的一行、没有分隔线。 */
  .header.blank {
    min-height: 0;
    padding-bottom: 0;
    border-bottom: none;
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

  .panel-glyph {
    display: flex;
    transform: scaleX(-1);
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
