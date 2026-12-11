<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import { models } from "@/lib/settings/models.svelte.ts";
  import { settings } from "@/lib/settings/settings.svelte.ts";
  import { sessions } from "@/lib/conversation/sessions.svelte.ts";
  import { effortLabel } from "@/lib/conversation/presentation";
  import type { ModelSummary } from "@/lib/api/configClient";

  /**
   * Composer 右侧的模型菜单。
   *
   * 交互对齐 dsh `ui-model-selection/src/client/ModelSelect.tsx`：根面板是两行「模型」「推理等级」，
   * 点进去各是二级列表。模型行显示当前模型名，推理等级行显示当前档的中文名；
   * 模型不支持思考时不渲染推理等级那一行。
   *
   * 选择结果分两种落点：已有会话改会话本身（切模型 / 切思考档），没有会话时改新会话默认。
   */
  interface Props {
    /** 关闭菜单。 */
    onClose: () => void;
  }

  let { onClose }: Props = $props();

  /** 当前面板：根 / 模型列表 / 思考档列表。 */
  let pane = $state<"root" | "model" | "effort">("root");

  /** 当前会话的摘要；没有会话时为 null。 */
  const current = $derived(
    sessions.pending ??
      sessions.active.find((item) => item.id === sessions.currentId) ??
      sessions.archived.find((item) => item.id === sessions.currentId) ??
      null,
  );

  /** 当前会话用的模型；没有会话时用新会话默认。 */
  const activeModel = $derived<ModelSummary | null>(
    current === null
      ? (models.defaultModel ?? null)
      : (models.models.find(
          (item) => item.provider === current.provider && item.id === current.model,
        ) ?? null),
  );

  /** 当前思考档：会话自己的档优先，否则用新会话默认。 */
  const activeEffort = $derived(current?.thinkingLevel ?? settings.thinking);

  /** 当前档的显示名（`none` 显示为「关闭思考」）。 */
  const currentEffortLabel = $derived(effortLabel(activeEffort));

  /**
   * 上下文窗口缩成 `128K` / `1M`。
   * @param tokens token 数。
   */
  function capacity(tokens: number): string {
    if (tokens >= 1_000_000) return `${Math.round(tokens / 100_000) / 10}M`;
    if (tokens >= 1_000) return `${Math.round(tokens / 1_000)}K`;
    return String(tokens);
  }

  /** 选模型：有会话就切会话，没有就改新会话默认。 */
  async function chooseModel(provider: string, model: string): Promise<void> {
    onClose();
    if (sessions.currentId === null) {
      await models.setDefault(provider, model);
      return;
    }
    await sessions.switchModel(sessions.currentId, provider, model);
  }

  /** 选思考档：有会话就切会话，同时记成新会话默认。 */
  async function chooseEffort(level: string): Promise<void> {
    onClose();
    settings.thinking = level;
    if (sessions.currentId !== null) await sessions.switchThinking(sessions.currentId, level);
  }
</script>

<div class="menu" role="menu">
  {#if pane === "root"}
    <button type="button" class="cell" role="menuitem" onclick={() => (pane = "model")}>
      <span class="cell-label">模型</span>
      <span class="cell-value">{activeModel?.name ?? "请选择模型"}</span>
      <Icon glyph="chevron-right-outline" size={12} />
    </button>
    {#if activeModel !== null && activeModel.efforts.length > 0}
      <button type="button" class="cell" role="menuitem" onclick={() => (pane = "effort")}>
        <span class="cell-label">推理等级</span>
        <span class="cell-value">{currentEffortLabel}</span>
        <Icon glyph="chevron-right-outline" size={12} />
      </button>
    {/if}
  {:else if pane === "model"}
    <button type="button" class="back" onclick={() => (pane = "root")}>
      <Icon glyph="chevron-left-outline" size={12} />模型
    </button>
    {#each models.models as item (item.provider + "/" + item.id)}
      <button
        type="button"
        class="row"
        role="menuitemradio"
        aria-checked={item.provider === activeModel?.provider && item.id === activeModel.id}
        onclick={() => chooseModel(item.provider, item.id)}
      >
        <span class="row-name">{item.name}</span>
        <span class="row-meta">{item.provider} · {capacity(item.contextWindow)}</span>
      </button>
    {/each}
  {:else}
    <button type="button" class="back" onclick={() => (pane = "root")}>
      <Icon glyph="chevron-left-outline" size={12} />推理等级
    </button>
    {#each activeModel?.efforts ?? [] as effort (effort.level)}
      <button
        type="button"
        class="row"
        role="menuitemradio"
        aria-checked={effort.level === activeEffort}
        onclick={() => chooseEffort(effort.level)}
      >
        <span class="row-name">{effortLabel(effort.level)}</span>
        <span class="row-meta">{effort.wire == null ? "不产生思考 token" : effort.wire}</span>
      </button>
    {/each}
  {/if}
</div>

<style>
  .menu {
    position: absolute;
    bottom: calc(100% + 6px);
    right: 0;
    z-index: 30;
    display: flex;
    flex-direction: column;
    min-width: 240px;
    max-height: 320px;
    padding: 4px;
    overflow: auto;
    border-radius: var(--dsw-radius-lg);
    border: 0.5px solid var(--dsw-alias-border-l2);
    background: var(--color-glass-surface);
    backdrop-filter: var(--dsw-menu-backdrop-filter);
    -webkit-backdrop-filter: var(--dsw-menu-backdrop-filter);
    box-shadow: var(--dsw-elevation-prominent);
  }

  /* 根面板一格：左标题、右当前值、右箭头（同 dsh 的 menu cell）。 */
  .cell {
    display: flex;
    align-items: center;
    gap: 8px;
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

  .cell-label {
    flex: none;
  }

  .cell-value {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--dsw-alias-label-tertiary);
    text-align: right;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* 二级面板的返回行。 */
  .back {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 6px 8px;
    border: 0;
    background: transparent;
    font: inherit;
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-label-tertiary);
    cursor: pointer;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 8px;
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

  .row[aria-checked="true"] {
    background: var(--dsw-alias-interactive-bg-hover);
  }

  .row-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .row-meta {
    flex: none;
    font-size: 11px;
    color: var(--dsw-alias-label-caption);
  }

  @media (hover: hover) {
    .cell:hover,
    .row:hover,
    .back:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }
</style>
