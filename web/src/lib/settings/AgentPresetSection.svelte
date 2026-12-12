<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import Tag from "@/lib/ui/tag/Tag.svelte";
  import { PRESETS_COPY } from "./copy.ts";
  import { presets, type PresetEntry } from "./presets.svelte.ts";
  import PresetConfigDialog from "./PresetConfigDialog.svelte";
  import { settings } from "./settings.svelte.ts";
  import { onMount } from "svelte";

  /**
   * Agent 预设页。结构对齐 dsh 的 AgentPresetSection：
   * section gap 24 / max-width 720；分组标题 12/500 tertiary、组内卡片网格
   * auto-fill minmax(268px,1fr) gap 12；卡片 0.5px 描边 + radius-xl，
   * 选中卡换成 module 底 + border-selected；卡脚上边 0.5px l2。
   */
  let viewing = $state<PresetEntry | null>(null);

  onMount(() => {
    void presets.load();
  });

  /** 卡片上的状态标签文案。 */
  function tagLabel(preset: PresetEntry): string {
    if (settings.defaultPreset === preset.id) return PRESETS_COPY.inUse;
    return preset.builtIn ? PRESETS_COPY.builtInGroup : PRESETS_COPY.customGroup;
  }
</script>

<div class="section">
  <div class="header">
    <h2 class="title">{PRESETS_COPY.nav}</h2>
    <p class="intro">{PRESETS_COPY.intro}</p>
  </div>

  <section class="group">
    <h3 class="group-head">{PRESETS_COPY.builtInGroup}</h3>
    <ul class="cards">
      {#each presets.entries as preset (preset.id)}
        <li class="card" class:active={settings.defaultPreset === preset.id}>
          <button
            type="button"
            class="card-main"
            aria-pressed={settings.defaultPreset === preset.id}
            disabled={settings.defaultPreset === preset.id}
            title={
              settings.defaultPreset === preset.id ? PRESETS_COPY.inUse : PRESETS_COPY.setDefault
            }
            onclick={() => (settings.defaultPreset = preset.id)}
          >
            <span class="card-head">
              <span class="card-identity">
                <span class="card-name">{preset.name}</span>
                <Tag tone={settings.defaultPreset === preset.id ? "solid" : "outline"}>
                  {tagLabel(preset)}
                </Tag>
              </span>
              <code class="card-id">{preset.id}</code>
            </span>
            <span class="card-desc">{preset.description}</span>
          </button>
          <div class="card-foot">
            <div class="card-help">
              <button type="button" class="help">{PRESETS_COPY.modeExplanation}</button>
              <button type="button" class="help">{PRESETS_COPY.howToUse}</button>
            </div>
            <button
              type="button"
              class="icon-btn"
              data-tip={PRESETS_COPY.view}
              aria-label="{PRESETS_COPY.view}: {preset.name}"
              onclick={() => (viewing = preset)}
            >
              <Icon glyph="browse-outline" size={16} />
            </button>
          </div>
        </li>
      {/each}
    </ul>
  </section>

  <section class="group">
    <h3 class="group-head">{PRESETS_COPY.customGroup}</h3>
    <button type="button" class="creator">
      <Icon glyph="plus-outline" size={14} />
      {PRESETS_COPY.creatorDraft}
    </button>
  </section>
</div>

{#if viewing !== null}
  <PresetConfigDialog preset={viewing} onClose={() => (viewing = null)} />
{/if}

<style>
  .section {
    display: flex;
    flex-direction: column;
    gap: 24px;
    max-width: 720px;
    padding-top: 8px;
    color: var(--dsw-alias-label-primary);
  }

  .title {
    margin: 0;
    font-size: 16px;
    font-weight: 500;
    line-height: 24px;
  }

  .intro {
    margin: 0;
    font-size: 14px;
    line-height: 22px;
    color: var(--dsw-alias-label-tertiary);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .group + .group {
    margin-top: 8px;
  }

  .group-head {
    margin: 0;
    font-size: 12px;
    font-weight: 500;
    color: var(--dsw-alias-label-tertiary);
  }

  .cards {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(268px, 1fr));
    gap: 12px;
  }

  .card {
    display: flex;
    flex-direction: column;
    border: 0.5px solid var(--dsw-alias-settings-card-stroke);
    border-radius: var(--dsw-radius-xl);
    background: var(--dsw-alias-settings-card-fill);
    transition:
      border-color 0.16s,
      background 0.16s;
  }

  @media (hover: hover) {
    .card:hover:not(.active) {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  .card.active {
    border-color: var(--dsw-alias-border-selected);
    background: var(--dsw-alias-bg-module-platform);
  }

  .card-main {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 12px;
    padding: 14px 16px 12px;
    border: 0;
    border-radius: var(--dsw-radius-xl) var(--dsw-radius-xl) 0 0;
    background: none;
    font: inherit;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }

  .card-main:disabled {
    cursor: default;
  }

  .card-head {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .card-identity {
    display: flex;
    flex: 1;
    min-width: 0;
    align-items: center;
    gap: 6px;
  }

  .card-name {
    min-width: 0;
    overflow: hidden;
    font-size: 15px;
    font-weight: 600;
    line-height: 1.4;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .card-id {
    flex-shrink: 0;
    max-width: 35%;
    overflow: hidden;
    color: var(--dsw-alias-label-tertiary);
    font-family: var(--dsh-font-family-code);
    font-size: 11px;
    line-height: 21px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .card-desc {
    display: -webkit-box;
    overflow: hidden;
    color: var(--dsw-alias-label-secondary);
    font-size: 13px;
    line-height: 1.55;
    line-clamp: 4;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 4;
  }

  .card-foot {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 2px;
    padding: 6px 10px;
    border-top: 0.5px solid var(--dsw-alias-border-l2);
  }

  .card-help {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-right: auto;
  }

  .help {
    min-height: 28px;
    padding: 5px 6px;
    border: none;
    border-radius: var(--dsw-radius-sm);
    background: none;
    font: inherit;
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-label-tertiary);
    cursor: pointer;
  }

  @media (hover: hover) {
    .help:hover {
      color: var(--dsw-alias-label-primary);
    }
  }

  .icon-btn {
    position: relative;
    display: inline-flex;
    align-items: center;
    padding: 6px;
    border: none;
    border-radius: var(--dsw-radius-sm);
    background: none;
    color: var(--dsw-alias-label-tertiary);
    cursor: pointer;
  }

  @media (hover: hover) {
    .icon-btn:hover {
      background: var(--dsw-alias-bg-layer-1);
      color: var(--dsw-alias-label-primary);
    }
  }

  .icon-btn::after {
    content: attr(data-tip);
    position: absolute;
    bottom: calc(100% + 6px);
    left: 50%;
    padding: 3px 8px;
    border-radius: var(--dsw-radius-sm);
    background: var(--dsw-alias-label-primary);
    color: var(--dsw-alias-bg-layer-3);
    font-size: 11px;
    line-height: 17px;
    white-space: nowrap;
    opacity: 0;
    pointer-events: none;
    transition: opacity 0.12s;
    transform: translateX(-50%);
  }

  @media (hover: hover) {
    .icon-btn:hover::after {
      opacity: 1;
    }
  }

  .creator {
    display: inline-flex;
    align-self: flex-start;
    align-items: center;
    gap: 6px;
    padding: 8px 10px;
    border: none;
    border-radius: var(--dsw-radius-sm);
    background: none;
    font: inherit;
    font-size: 13px;
    line-height: 20px;
    color: var(--dsw-alias-label-secondary);
    cursor: pointer;
  }

  @media (hover: hover) {
    .creator:hover {
      background: var(--dsw-alias-interactive-bg-hover);
      color: var(--dsw-alias-label-primary);
    }
  }
</style>
