<script lang="ts">
  import CheckMark from "@/lib/ui/icons/CheckMark.svelte";
  import ComposerPanel from "@/lib/blocks/ComposerPanel.svelte";
  import { models } from "@/lib/settings/models.svelte.ts";
  import { sessions } from "@/lib/conversation/sessions.svelte.ts";
  import type { ModelSummary } from "@/lib/api/configClient";

  /**
   * 卡片内的模型选择面板。
   *
   * 只做模型一件事：思考档有独立命令 `/thinking`，这里不再嵌套。
   * 选择结果分两种落点：已有会话改会话本身，空态改新会话默认。
   */
  interface Props {
    /** 选完或取消后回到输入框。 */
    onDone: () => void;
  }

  let { onDone }: Props = $props();

  /** 搜索串。 */
  let query = $state("");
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

  /** 匹配档位：0 前缀、1 子序列、2 不中。 */
  function rank(text: string, needle: string): number {
    if (needle === "") return 0;
    const lowered = text.toLowerCase();
    const want = needle.toLowerCase();
    if (lowered.startsWith(want)) return 0;
    let index = 0;
    for (const item of lowered) {
      if (item === want[index]) index += 1;
      if (index === want.length) return 1;
    }
    return 2;
  }

  /** 按供应商分组的候选行。 */
  const groups = $derived.by(() => {
    const matched = models.models
      .map((model) => ({
        model,
        rank: Math.min(rank(model.name, query), rank(model.id, query)),
      }))
      .filter((item) => item.rank < 2)
      .sort((left, right) => left.rank - right.rank);
    const byProvider = new Map<string, ModelSummary[]>();
    for (const item of matched) {
      const list = byProvider.get(item.model.provider) ?? [];
      list.push(item.model);
      byProvider.set(item.model.provider, list);
    }
    return [...byProvider.entries()].map(([provider, list]) => ({ provider, list }));
  });

  /** 拉平后的候选，下标与高亮一一对应。 */
  const flat = $derived(groups.flatMap((group) => group.list));

  /** 行下标。 */
  function indexOf(model: ModelSummary): number {
    return flat.findIndex((item) => item.provider === model.provider && item.id === model.id);
  }

  /** 容量缩写。 */
  function capacity(tokens: number): string {
    if (tokens >= 1_000_000) return `${Math.round(tokens / 100_000) / 10}M`;
    if (tokens >= 1_000) return `${Math.round(tokens / 1_000)}K`;
    return String(tokens);
  }

  /** 确认当前高亮行。 */
  function pick(): void {
    const model = flat[active];
    if (model === undefined) {
      onDone();
      return;
    }
    void apply(model);
  }

  /**
   * 落点：有会话改会话，空态改默认。
   * @param model 选中的模型。
   */
  async function apply(model: ModelSummary): Promise<void> {
    onDone();
    if (sessions.currentId === null) {
      await models.setDefault(model.provider, model.id);
      return;
    }
    await sessions.switchModel(sessions.currentId, model.provider, model.id);
  }
</script>

<ComposerPanel
  title="选择模型"
  searchable
  {query}
  onQuery={(value) => {
    query = value;
    active = 0;
  }}
  placeholder="搜索模型"
  count={flat.length}
  {active}
  onMove={(index) => (active = index)}
  onPick={pick}
  onCancel={onDone}
  empty="没有匹配的模型"
>
  {#each groups as group (group.provider)}
    <p class="group">{group.provider}</p>
    {#each group.list as model (model.provider + "/" + model.id)}
      {@const index = indexOf(model)}
      {@const selected = model.provider === activeModel?.provider && model.id === activeModel.id}
      <button
        type="button"
        class="row"
        class:active={index === active}
        class:selected
        role="option"
        aria-selected={index === active}
        onmouseenter={() => (active = index)}
        onclick={() => void apply(model)}
      >
        <span class="name">{model.name}</span>
        <span class="meta">{capacity(model.contextWindow)}</span>
        {#if selected}
          <span class="mark" aria-hidden="true">
            <CheckMark />
          </span>
        {/if}
      </button>
    {/each}
  {/each}
</ComposerPanel>

<style>
  .group {
    padding: 5px 10px 2px;
    font-size: 11px;
    line-height: 16px;
    font-weight: 500;
    color: var(--dsw-alias-label-tertiary);
  }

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
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
    line-height: 20px;
  }

  .meta {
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
