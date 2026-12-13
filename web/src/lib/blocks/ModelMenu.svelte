<script lang="ts">
  import CheckMark from "@/lib/ui/icons/CheckMark.svelte";
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import ComposerPanel from "@/lib/blocks/ComposerPanel.svelte";
  import { models } from "@/lib/settings/models.svelte.ts";
  import { settings } from "@/lib/settings/settings.svelte.ts";
  import { sessions } from "@/lib/conversation/sessions.svelte.ts";
  import { effortLabel } from "@/lib/conversation/presentation";
  import type { ModelSummary } from "@/lib/api/configClient";

  /**
   * 输入框右下角那颗 chip 的弹窗（独立于 `/model`、`/think` 的列表弹窗）：
   * 第一层是「模型」「推理等级」两行（当前值 + 箭头），各自下钻到自己的列表；
   * 下钻后 `Esc` 先回这一层，再按一次才收起。
   */
  interface Props {
    /** 收起整张弹窗。 */
    onDone: () => void;
  }

  let { onDone }: Props = $props();

  /** 当前层：根层，或钻进去的模型 / 推理等级列表。 */
  let pane = $state<"root" | "model" | "effort">("root");
  /** 根层高亮下标。 */
  let rootActive = $state(0);
  /** 模型列表的搜索串与高亮下标。 */
  let query = $state("");
  let modelActive = $state(0);
  /** 档位列表的高亮下标。 */
  let effortActive = $state(0);

  /** 当前会话摘要。 */
  const current = $derived(
    sessions.pending ??
      sessions.active.find((item) => item.id === sessions.currentId) ??
      sessions.archived.find((item) => item.id === sessions.currentId) ??
      null,
  );

  /** 当前模型；会话绑定的模型找不到时回落到新会话默认。 */
  const activeModel = $derived<ModelSummary | null>(
    current === null
      ? (models.defaultModel ?? null)
      : (models.models.find(
          (item) => item.provider === current.provider && item.id === current.model,
        ) ?? models.defaultModel ?? null),
  );

  /** 当前模型显示名。 */
  const modelName = $derived(
    activeModel?.name ?? (models.models.length === 0 ? "未配置模型" : "请选择模型"),
  );

  /** 当前模型支持的档位。 */
  const efforts = $derived(activeModel?.efforts ?? []);

  /** 当前档：会话自己的优先，否则用新会话默认。 */
  const level = $derived(current?.thinkingLevel ?? settings.thinking);

  /** 模型列表：按搜索串过滤。 */
  const modelRows = $derived(
    models.models.filter((item) => {
      const needle = query.trim().toLowerCase();
      if (needle === "") return true;
      return item.name.toLowerCase().includes(needle) || item.id.toLowerCase().includes(needle);
    }),
  );

  /** 根层的行；模型不支持思考时只剩「模型」一行。 */
  const rootRows = $derived<{ id: "model" | "effort"; label: string; value: string }[]>(
    efforts.length === 0
      ? [{ id: "model", label: "模型", value: modelName }]
      : [
          { id: "model", label: "模型", value: modelName },
          { id: "effort", label: "推理等级", value: effortLabel(level) },
        ],
  );

  /** 模型是否就是当前这一个。 */
  function isCurrentModel(item: ModelSummary): boolean {
    return current === null
      ? item.default
      : current.provider === item.provider && current.model === item.id;
  }

  /** 进某一层。 */
  function drill(next: "model" | "effort"): void {
    pane = next;
    if (next === "model") void models.load();
  }

  /** 确认根层高亮行。 */
  function pickRoot(): void {
    const row = rootRows[rootActive];
    if (row !== undefined) drill(row.id);
  }

  /** 确认模型列表里的高亮行。 */
  function pickModel(): void {
    const item = modelRows[modelActive];
    if (item === undefined) {
      onDone();
      return;
    }
    onDone();
    if (sessions.currentId === null) void models.setDefault(item.provider, item.id);
    else void sessions.switchModel(sessions.currentId, item.provider, item.id);
  }

  /** 确认档位列表里的高亮行。 */
  function pickEffort(): void {
    const effort = efforts[effortActive];
    if (effort === undefined) {
      onDone();
      return;
    }
    onDone();
    settings.thinking = effort.level;
    if (sessions.currentId !== null) void sessions.switchThinking(sessions.currentId, effort.level);
  }

  /** 容量缩写：`128K` / `1M`。 */
  function capacity(tokens: number): string {
    if (tokens >= 1_000_000) return `${Math.round(tokens / 100_000) / 10}M`;
    if (tokens >= 1_000) return `${Math.round(tokens / 1_000)}K`;
    return String(tokens);
  }

  /** 回到根层。 */
  function back(): void {
    pane = "root";
    query = "";
    modelActive = 0;
    effortActive = 0;
  }
</script>

{#if pane === "model"}
  <ComposerPanel
    title="选择模型"
    searchable
    {query}
    onQuery={(value) => {
      query = value;
      modelActive = 0;
    }}
    placeholder="搜索模型"
    count={modelRows.length}
    active={modelActive}
    onMove={(index) => (modelActive = index)}
    onPick={pickModel}
    onCancel={onDone}
    onback={back}
    empty="没有匹配的模型"
  >
    {#each modelRows as item, index (item.provider + "/" + item.id)}
      {@const selected = isCurrentModel(item)}
      <button
        type="button"
        class="row"
        class:active={index === modelActive}
        class:selected
        role="option"
        aria-selected={index === modelActive}
        onmouseenter={() => (modelActive = index)}
        onclick={() => {
          modelActive = index;
          pickModel();
        }}
      >
        <span class="name">{item.name}</span>
        <span class="meta">{capacity(item.contextWindow)}</span>
        {#if selected}
          <span class="mark" aria-hidden="true"><CheckMark /></span>
        {/if}
      </button>
    {/each}
  </ComposerPanel>
{:else if pane === "effort"}
  <ComposerPanel
    title="选择思考档"
    count={efforts.length}
    active={effortActive}
    onMove={(index) => (effortActive = index)}
    onPick={pickEffort}
    onCancel={onDone}
    onback={back}
    empty={activeModel === null ? "还没有可用模型" : "当前模型不支持思考"}
  >
    {#each efforts as effort, index (effort.level)}
      {@const selected = effort.level === level}
      <button
        type="button"
        class="row"
        class:active={index === effortActive}
        class:selected
        role="option"
        aria-selected={index === effortActive}
        onmouseenter={() => (effortActive = index)}
        onclick={() => {
          effortActive = index;
          pickEffort();
        }}
      >
        <span class="name">{effortLabel(effort.level)}</span>
        {#if effort.wire !== null && effort.wire !== undefined && effort.wire !== effort.level}
          <span class="wire">{effort.wire}</span>
        {/if}
        {#if selected}
          <span class="mark" aria-hidden="true"><CheckMark /></span>
        {/if}
      </button>
    {/each}
  </ComposerPanel>
{:else}
  <ComposerPanel
    title="模型与推理等级"
    headless
    count={rootRows.length}
    active={rootActive}
    onMove={(index) => (rootActive = index)}
    onPick={pickRoot}
    onCancel={onDone}
  >
    {#each rootRows as row, index (row.id)}
      <button
        type="button"
        class="row"
        class:active={index === rootActive}
        role="option"
        aria-selected={index === rootActive}
        onmouseenter={() => (rootActive = index)}
        onclick={() => drill(row.id)}
      >
        <span class="name">{row.label}</span>
        <span class="meta">{row.value}</span>
        <Icon glyph="chevron-right-outline" size={12} />
      </button>
    {/each}
  </ComposerPanel>
{/if}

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

  .row.selected .name {
    color: var(--dsw-alias-state-business-primary);
    font-weight: 500;
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    font-size: 13px;
    line-height: 20px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta,
  .wire {
    flex: none;
    font-size: 11px;
    line-height: 16px;
    color: var(--dsw-alias-label-tertiary);
  }

  .mark {
    display: inline-flex;
    flex: none;
    color: var(--dsw-alias-state-business-primary);
  }

  .row :global(svg) {
    flex: none;
    color: var(--dsw-alias-label-tertiary);
  }
</style>
