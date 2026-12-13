<script lang="ts">
  import Button from "@/lib/ui/button/Button.svelte";
  import Modal from "@/lib/ui/modal/Modal.svelte";
  import { MODELS_COPY } from "./copy.ts";
  import type { DiscoverCandidate } from "@/lib/api/configClient";

  /**
   * 模型候选选择器：停在候选列表上做勾选，不自行落盘。
   * 打开时已配置的模型默认勾上，取消勾选即从列表里移除；结果为空或全不勾时
   * 由调用方拒绝确认（至少保留一个模型）。
   */
  interface Props {
    /** 提供商列出的候选。 */
    candidates: DiscoverCandidate[];
    /** 已勾选的候选 id。 */
    selected: ReadonlySet<string>;
    /** 确认是否可用（至少勾一个）。 */
    confirmable: boolean;
    /** 切换某个候选。 */
    ontoggle: (id: string) => void;
    /** 整体设为勾选 / 取消。 */
    onselectall: (picked: boolean) => void;
    /** 确认并写回草稿。 */
    onconfirm: () => void;
    /** 关闭。 */
    onclose: () => void;
  }

  let {
    candidates,
    selected,
    confirmable,
    ontoggle,
    onselectall,
    onconfirm,
    onclose,
  }: Props = $props();

  /** 候选筛选词。 */
  let query = $state("");

  /** 按筛选词过滤后的候选。 */
  const visible = $derived(
    candidates.filter((candidate) => {
      const needle = query.trim().toLowerCase();
      if (needle === "") return true;
      return (
        candidate.id.toLowerCase().includes(needle) ||
        (candidate.name ?? "").toLowerCase().includes(needle)
      );
    }),
  );

  /** 可见候选是否全已勾选。 */
  const allPicked = $derived(
    visible.length > 0 && visible.every((candidate) => selected.has(candidate.id)),
  );
</script>

<Modal width="min(420px, 100%)" labelledBy="discover-title" onClose={onclose}>
  {#snippet title()}
    {MODELS_COPY.fetchTitle}
  {/snippet}

  {#snippet children()}
    <p class="desc">{MODELS_COPY.fetchDescription}</p>
    <div class="toolbar">
      <input
        class="input"
        type="search"
        placeholder={MODELS_COPY.fetchSearch}
        aria-label={MODELS_COPY.fetchSearch}
        bind:value={query}
      />
      <Button
        variant="ghost"
        size="sm"
        disabled={visible.length === 0}
        onclick={() => onselectall(!allPicked)}
      >
        {allPicked ? MODELS_COPY.fetchDeselectAll : MODELS_COPY.fetchSelectAll}
      </Button>
    </div>
    {#if visible.length === 0}
      <p class="empty" role="status">{MODELS_COPY.fetchNoMatches}</p>
    {:else}
      <ul class="candidates">
        {#each visible as candidate (candidate.id)}
          <li class="candidate">
            <label class="candidate-label">
              <input
                type="checkbox"
                checked={selected.has(candidate.id)}
                onchange={() => ontoggle(candidate.id)}
              />
              <span class="candidate-id" title={candidate.name ?? candidate.id}>{candidate.id}</span>
            </label>
          </li>
        {/each}
      </ul>
    {/if}
  {/snippet}

  {#snippet footer()}
    <Button variant="outline" onclick={onclose}>{MODELS_COPY.cancel}</Button>
    <span title={confirmable ? undefined : MODELS_COPY.fetchKeepOne}>
      <Button variant="outline" disabled={!confirmable} onclick={onconfirm}>
        {MODELS_COPY.fetchAdopt}
      </Button>
    </span>
  {/snippet}
</Modal>

<style>
  .desc {
    margin: 0 0 12px;
    font-size: 13px;
    line-height: 20px;
    color: var(--dsw-alias-label-secondary);
  }

  .toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 6px;
  }

  .input {
    box-sizing: border-box;
    flex: 1 1 240px;
    min-width: 0;
    height: 32px;
    padding: 0 10px;
    border: 0.5px solid var(--dsw-alias-border-l3);
    border-radius: var(--dsw-radius-sm);
    background: var(--dsw-alias-bg-layer-1);
    font: inherit;
    font-size: 13px;
    line-height: 18px;
    color: var(--dsw-alias-label-primary);
  }

  .empty {
    margin: 24px 0;
    font-size: 13px;
    line-height: 20px;
    color: var(--dsw-alias-label-secondary);
    text-align: center;
  }

  .candidates {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: 320px;
    overflow-y: auto;
  }

  .candidate {
    border-radius: var(--dsw-radius-md);
  }

  .candidate-label {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px;
    cursor: pointer;
  }

  .candidate-id {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    font-family: var(--dsh-font-family-code);
    font-size: 13px;
    line-height: 18px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
