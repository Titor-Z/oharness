<script lang="ts">
  import CheckMark from "@/lib/ui/icons/CheckMark.svelte";
  import ComposerPanel from "@/lib/blocks/ComposerPanel.svelte";
  import { models } from "@/lib/settings/models.svelte.ts";
  import { settings } from "@/lib/settings/settings.svelte.ts";
  import { sessions } from "@/lib/conversation/sessions.svelte.ts";
  import { effortLabel } from "@/lib/conversation/presentation";
  import type { ModelSummary } from "@/lib/api/configClient";

  /**
   * 卡片内的思考档面板。
   *
   * 只列当前模型支持的档：换了不支持的档模型侧会静默失效，不如不显示。
   */
  interface Props {
    /** 选完或取消后回到输入框。 */
    onDone: () => void;
  }

  let { onDone }: Props = $props();

  /** 高亮下标。 */
  let active = $state(0);

  /** 当前会话摘要。 */
  const current = $derived(
    sessions.pending ??
      sessions.active.find((item) => item.id === sessions.currentId) ??
      sessions.archived.find((item) => item.id === sessions.currentId) ??
      null,
  );

  /** 当前模型。 */
  const activeModel = $derived<ModelSummary | null>(
    current === null
      ? (models.defaultModel ?? null)
      : (models.models.find(
          (item) => item.provider === current.provider && item.id === current.model,
        ) ?? null),
  );

  /** 可选档位；模型不支持思考时为空。 */
  const efforts = $derived(activeModel?.efforts ?? []);

  /** 当前档：会话自己的优先，否则用新会话默认。 */
  const activeLevel = $derived(current?.thinkingLevel ?? settings.thinking);

  /** 确认当前高亮档。 */
  function pick(): void {
    const effort = efforts[active];
    if (effort === undefined) {
      onDone();
      return;
    }
    void apply(effort.level);
  }

  /**
   * 切档：先记成新会话默认，有会话再改会话本身。
   * @param level 档位值。
   */
  async function apply(level: string): Promise<void> {
    onDone();
    settings.thinking = level;
    if (sessions.currentId !== null) await sessions.switchThinking(sessions.currentId, level);
  }
</script>

<ComposerPanel
  title="选择思考档"
  count={efforts.length}
  {active}
  onMove={(index) => (active = index)}
  onPick={pick}
  onCancel={onDone}
  empty={activeModel === null ? "还没有可用模型" : "当前模型不支持思考"}
>
  {#each efforts as effort, index (effort.level)}
    {@const selected = effort.level === activeLevel}
    <button
      type="button"
      class="row"
      class:active={index === active}
      class:selected
      role="option"
      aria-selected={index === active}
      onmouseenter={() => (active = index)}
      onclick={() => void apply(effort.level)}
    >
      <span class="name">{effortLabel(effort.level)}</span>
      <span class="wire">{effort.wire ?? effort.level}</span>
      {#if selected}
        <span class="mark" aria-hidden="true">
          <CheckMark />
        </span>
      {/if}
    </button>
  {/each}
</ComposerPanel>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-height: 34px;
    padding: 6px 10px;
    border: 0;
    border-radius: var(--dsw-radius-md);
    background: transparent;
    color: var(--dsw-alias-label-primary);
    cursor: pointer;
    text-align: left;
  }

  .row.active {
    background: var(--dsw-alias-interactive-bg-hover);
  }
  /* 当前选中行：整条文案与行尾对勾同用品牌色，与左栏视图菜单一致。 */
  .row.selected .name {
    color: var(--dsw-alias-state-business-primary);
    font-weight: 500;
  }

  .name {
    flex: 1;
    min-width: 0;
    font-size: 13px;
    line-height: 20px;
  }

  .wire {
    flex: none;
    font-size: 11px;
    line-height: 16px;
    color: var(--dsw-alias-label-tertiary);
  }
  /* 当前选中项的对勾用品牌色，浅暗主题都指向同一个语义变量。 */
  .mark {
    display: inline-flex;
    flex: none;
    color: var(--dsw-alias-state-business-primary);
  }
</style>
