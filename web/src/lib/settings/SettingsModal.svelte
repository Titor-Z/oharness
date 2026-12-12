<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import type { IconGlyph } from "@/lib/ui/icons/artwork.ts";
  import Button from "@/lib/ui/button/Button.svelte";
  import GeneralSection from "./GeneralSection.svelte";
  import ModelsSection from "./ModelsSection.svelte";
  import AgentPresetSection from "./AgentPresetSection.svelte";
  import CapabilitiesSection from "./CapabilitiesSection.svelte";
  import { settings } from "./settings.svelte.ts";

  /**
   * 设置模态。几何取自 dsh 的 SettingsRoot.module.css（面板、网格、标题行、导航格），
   * 宽度与导航列宽按 dsh 实机截图取 800 / 190。
   */
  interface Props {
    /** 关闭设置。 */
    onClose: () => void;
  }

  let { onClose }: Props = $props();

  /** 分区：目前只有「通用设置」有内容，其余先留在导航里。 */
  const SECTIONS: readonly { id: string; label: string; glyph: IconGlyph }[] = [
    { id: "general", label: "通用设置", glyph: "settings-outline" },
    { id: "models", label: "模型", glyph: "data-outline" },
    { id: "plugins", label: "内置插件", glyph: "personalization-outline" },
    { id: "agent-presets", label: "Agent 预设", glyph: "agent-preset-outline" },
  ];

  let active = $state("general");
  let panel: HTMLDivElement | undefined = $state();

  /** 「打开配置文件」：把当前设置以 JSON 打开（Web 端没有本地文件可打开）。 */
  function openConfig(): void {
    const json = JSON.stringify(settings, null, 2);
    window.open(`data:application/json;charset=utf-8,${encodeURIComponent(json)}`, "_blank");
  }

  $effect(() => {
    panel?.focus();
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });
</script>

<div class="fixed inset-0 z-[1000] flex items-center justify-center">
  <button type="button" class="mask absolute inset-0" aria-label="关闭设置" onclick={onClose}
  ></button>

  <div
    bind:this={panel}
    class="panel"
    role="dialog"
    aria-modal="true"
    aria-labelledby="settings-title"
    tabindex="-1"
  >
    <h2 id="settings-title" class="title">设置</h2>

    <div class="header">
      <Button variant="outline" size="sm" onclick={openConfig}>打开配置文件</Button>
      <button type="button" class="close" aria-label="关闭" onclick={onClose}>
        <Icon glyph="close-outline" size={16} />
      </button>
    </div>

    <nav class="nav" aria-label="设置分区">
      <div class="nav-list">
        {#each SECTIONS as section (section.id)}
          <button
            type="button"
            class="nav-cell"
            class:active={active === section.id}
            aria-current={active === section.id ? "page" : undefined}
            onclick={() => (active = section.id)}
          >
            <span class="nav-icon"><Icon glyph={section.glyph} size={16} /></span>
            <span class="nav-label">{section.label}</span>
          </button>
        {/each}
      </div>
    </nav>

    <div class="options">
      {#if active === "general"}
        <GeneralSection />
      {:else if active === "models"}
        <ModelsSection />
      {:else if active === "plugins"}
        <CapabilitiesSection />
      {:else if active === "agent-presets"}
        <AgentPresetSection />
      {:else}
        <p class="pending">这个分区还没有做。</p>
      {/if}
    </div>
  </div>
</div>

<style>
  .mask {
    background: var(--dsw-alias-bg-mask-1);
    backdrop-filter: var(--dsw-mask-blur);
    cursor: default;
  }

  .panel {
    position: relative;
    display: grid;
    grid-template-columns: 190px minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr);
    grid-template-areas:
      "title header"
      "nav options";
    width: 800px;
    height: min(800px, calc(100vh - 48px));
    max-width: calc(100vw - 48px);
    overflow: hidden;
    border-radius: var(--dsw-radius-panel);
    /* 对话框保持不透明，理由同 Modal：下面压的是黑色遮罩，半透明会发灰。 */
    border: 0.5px solid var(--dsw-alias-border-l1);
    background: var(--dsw-alias-bg-layer-2);
    box-shadow: var(--dsw-elevation-prominent);
  }

  .panel:focus {
    outline: none;
  }

  .title {
    grid-area: title;
    padding: 22px 12px 8px 24px;
    font-size: 16px;
    font-weight: 500;
    line-height: 24px;
    color: var(--dsw-alias-label-primary);
  }

  .header {
    grid-area: header;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    height: 54px;
    padding: 20px 14px 8px 10px;
    box-sizing: border-box;
  }

  .close {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: none;
    border-radius: var(--dsw-radius-sm);
    background: transparent;
    color: var(--dsw-alias-label-primary);
    cursor: pointer;
  }

  @media (hover: hover) {
    .close:hover {
      background-color: var(--dsw-alias-interactive-bg-hover);
    }
  }

  .nav {
    grid-area: nav;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding: 10px 12px 0;
    box-sizing: border-box;
  }

  .nav-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-height: 0;
    overflow-y: auto;
  }

  .nav-cell {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 40px;
    padding: 9px 12px;
    box-sizing: border-box;
    border: none;
    border-radius: var(--dsw-radius-md);
    background: transparent;
    font-size: 14px;
    line-height: 22px;
    color: var(--dsw-alias-label-primary);
    text-align: left;
    cursor: pointer;
  }

  @media (hover: hover) {
    .nav-cell:hover {
      background-color: var(--dsw-alias-interactive-bg-hover);
    }
  }

  .nav-cell.active {
    background: var(--dsw-specific-sidebar-nav-item-active);
  }

  .nav-icon {
    display: flex;
    flex: none;
  }

  .nav-label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .options {
    grid-area: options;
    min-width: 0;
    min-height: 0;
    padding: 0 24px 24px;
    overflow-y: auto;
  }

  .pending {
    margin: 0;
    padding: 16px 0;
    font-size: 14px;
    line-height: 22px;
    color: var(--dsw-alias-label-tertiary);
  }
</style>
