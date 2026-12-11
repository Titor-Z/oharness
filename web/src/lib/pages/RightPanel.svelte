<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import CompassGlyph from "@/lib/ui/icons/CompassGlyph.svelte";
  import GuideArtworkFiles from "@/lib/ui/icons/GuideArtworkFiles.svelte";
  import PluginArtworkTerminal from "@/lib/ui/icons/PluginArtworkTerminal.svelte";
  import GuideMoreIcon from "@/lib/ui/icons/GuideMoreIcon.svelte";
  import type { Component } from "svelte";

  /**
   * 右栏。首屏是 dsh 的引导页（ui-sidebar-right 的 guide tab）：
   * 头部「开始」罗盘标签 + 三个图标钮，主体是居中的罗盘水印与入口胶囊。
   * 几何取自 GuideBody.module.css：胶囊 380×min56、padding 14/20、gap 14、
   * 圆角 xl(20)、底 bg-layer-1、描边 0.5px border-l3。
   */
  interface Props {
    /** 收起右栏。 */
    onCollapse: () => void;
  }

  let { onCollapse }: Props = $props();

  /** 引导页入口胶囊。图形一律用 dsh 自己的 artwork，不自造。 */
  const entries: {
    icon: Component<{ size?: number }>;
    title: string;
    description: string;
    shortcut: string;
    /** 标题后的下拉触发器（dsh 终端卡自己的 shell 菜单）。 */
    titleMenu: boolean;
  }[] = [
    {
      icon: GuideArtworkFiles,
      title: "工作区文件",
      description: "浏览会话工作区的文件",
      shortcut: "⌥⌘P",
      titleMenu: false,
    },
    {
      icon: PluginArtworkTerminal,
      title: "新建终端",
      description: "在会话工作区运行命令",
      shortcut: "⌃`",
      titleMenu: true,
    },
    {
      icon: GuideMoreIcon,
      title: "更多工具",
      description: "",
      shortcut: "",
      titleMenu: false,
    },
  ];
</script>

<div class="panel">
  <div class="header" data-window-drag>
    <span class="tab">
      <span class="tab-icon">
        <CompassGlyph size={16} />
      </span>
      开始
    </span>
    <span class="flex-1"></span>
    <button type="button" class="icon-button" aria-label="全屏">
      <svg width="16" height="16" viewBox="0 0 16 16" fill="none" aria-hidden="true">
        <path
          d="M2.33203 10.4054V13.1681C2.33229 13.444 2.55605 13.6681 2.83203 13.6681H5.49512V14.6681H2.83203C2.00376 14.6681 1.33229 13.9963 1.33203 13.1681V10.4054H2.33203ZM14.6689 13.1681C14.6687 13.996 13.9968 14.6676 13.1689 14.6681H10.4951V13.6681H13.1689C13.4445 13.6676 13.6687 13.4437 13.6689 13.1681V10.4054H14.6689V13.1681ZM13.1689 1.33118C13.9969 1.33163 14.6688 2.00315 14.6689 2.83118V5.4054H13.6689V2.83118C13.6688 2.55544 13.4446 2.33162 13.1689 2.33118H10.4951V1.33118H13.1689ZM5.49512 2.33118H2.83203C2.55598 2.33118 2.33218 2.55516 2.33203 2.83118V5.4054H1.33203V2.83118C1.33218 2.00288 2.00369 1.33118 2.83203 1.33118H5.49512V2.33118Z"
          fill="currentColor"
        />
      </svg>
    </button>
    <button type="button" class="icon-button" aria-label="收起右栏" onclick={onCollapse}>
      <span class="collapse-glyph">
        <Icon glyph="panel-left-outline" size={16} />
      </span>
    </button>
  </div>

  <div class="body">
    <div class="guide">
      <span class="hero">
        <CompassGlyph size={56} />
      </span>
      {#each entries as entry (entry.title)}
        <button type="button" class="entry">
          <span class="entry-icon">
            {#if entry.description !== ""}
              <entry.icon size={26} />
            {:else}
              <entry.icon size={22} />
            {/if}
          </span>
          <span class="entry-text">
            <span class="entry-title-row">
              <span class="entry-title">{entry.title}</span>
              {#if entry.titleMenu}
                <span class="entry-title-menu">
                  <Icon glyph="chevron-down-outline" size={12} />
                </span>
              {/if}
            </span>
            {#if entry.description !== ""}
              <span class="entry-description">{entry.description}</span>
            {/if}
          </span>
          {#if entry.shortcut !== ""}
            <span class="entry-shortcut">{entry.shortcut}</span>
          {/if}
        </button>
      {/each}
    </div>
  </div>
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--dsw-alias-bg-base);
    border-left: 0.5px solid var(--dsw-alias-border-l3);
  }

  .header {
    display: flex;
    flex: none;
    align-items: center;
    gap: 2px;
    height: 44px;
    padding: 0 12px;
  }

  .tab {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    line-height: 20px;
    font-weight: 500;
    color: var(--dsw-alias-label-primary);
  }

  .tab-icon {
    flex: none;
    color: var(--dsw-alias-label-tertiary);
  }

  .icon-button {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--dsw-alias-label-secondary);
    cursor: pointer;
  }

  .collapse-glyph {
    display: flex;
    transform: scaleX(-1);
  }

  .icon-button:hover {
    background: var(--dsw-alias-interactive-bg-hover);
  }

  .body {
    display: flex;
    flex: 1 1 auto;
    min-height: 0;
    flex-direction: column;
  }

  .guide {
    display: flex;
    flex: 1 1 auto;
    flex-direction: column;
    gap: 14px;
    align-items: center;
    justify-content: safe center;
    padding: 14px 24px;
    overflow-y: auto;
  }

  /* 整列相对面板中心上提 10%，与 dsh 的 .guide::after 一致。 */
  .guide::after {
    content: "";
    flex: 0 1 10%;
  }

  .hero {
    display: flex;
    margin-bottom: 16px;
    color: var(--dsw-specific-guide-hero);
  }

  .entry {
    display: flex;
    gap: 14px;
    align-items: center;
    box-sizing: border-box;
    width: 380px;
    max-width: 100%;
    min-height: 56px;
    padding: 14px 20px;
    font: inherit;
    text-align: left;
    color: var(--dsw-alias-label-primary);
    background: var(--dsw-alias-bg-layer-1);
    border: 0.5px solid var(--dsw-alias-border-l3);
    border-radius: 20px;
    cursor: pointer;
  }

  @media (hover: hover) {
    .entry:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  .entry-icon {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    color: var(--dsw-alias-label-secondary);
  }

  .entry-text {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }

  .entry-title-row {
    display: flex;
    align-items: center;
    gap: 2px;
    min-width: 0;
  }

  .entry-title {
    overflow: hidden;
    font-size: 14px;
    line-height: 1.4;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .entry-title-menu {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: center;
    color: var(--dsw-alias-label-tertiary);
  }

  .entry-description {
    overflow: hidden;
    font-size: 11px;
    line-height: 1.4;
    color: var(--dsw-alias-label-tertiary);
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .entry-shortcut {
    flex: none;
    font-size: 11px;
    line-height: 1.4;
    color: var(--dsw-alias-label-tertiary);
  }
</style>
