<script lang="ts">
  import Button from "@/lib/ui/button/Button.svelte";
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import LevelsEditor from "./LevelsEditor.svelte";
  import { MODELS_COPY } from "./copy.ts";
  import type { ModelDraft } from "./models.ts";

  /**
   * 一家提供商的模型列表草稿，结构照 dsh 的模型行：
   * 折叠态是一行「模型 ID + 显示名 + 展开钮 + 删除钮」，点开才出现 ID / 显示名 /
   * 上下文 / 输出 四个字段。标题右侧是「获取可用模型」——向地址当前所填的 `/models`
   * 问一次，回来的是候选，由用户勾选后才进列表（见 `DiscoverDialog`）。
   */
  interface Props {
    /** 当前草稿行。 */
    drafts: ModelDraft[];
    /** 是否禁用全部控件。 */
    disabled?: boolean;
    /** 列表级问题（至少一个模型 / ID 重复 / 容量填错），来自保存被拒或即时校验。 */
    failure?: string | null;
    /** 容量填错的行；这些行的两个容量框标红。 */
    capacityInvalid?: number[];
    /** 正在询问提供商。 */
    fetching?: boolean;
    /** 是否可以发起获取（地址已填且合法）。 */
    canFetch?: boolean;
    /** 不能获取时的说明，作为按钮悬停提示。 */
    fetchHint?: string;
    /** 发起获取。 */
    onfetch: () => void;
    /** 草稿变化。 */
    onchange: (next: ModelDraft[]) => void;
  }

  let {
    drafts,
    disabled = false,
    failure = null,
    capacityInvalid = [],
    fetching = false,
    canFetch = false,
    fetchHint,
    onfetch,
    onchange,
  }: Props = $props();

  /** 展开的行下标；可以同时展开多行。 */
  let expanded = $state<number[]>([]);

  /** 展开 / 收起某一行。 */
  function toggle(index: number): void {
    expanded = expanded.includes(index)
      ? expanded.filter((item) => item !== index)
      : [...expanded, index];
  }

  /** 正在拖动的行下标；null 表示没有拖动。 */
  let dragFrom = $state<number | null>(null);
  /** 拖动落点：插在哪一行的前 / 后。 */
  let dropAt = $state<{ index: number; half: "before" | "after" } | null>(null);

  /** 落下：把被拖的行搬到落点处。 */
  function drop(): void {
    if (dragFrom === null || dropAt === null) {
      dragFrom = null;
      dropAt = null;
      return;
    }
    const target = dropAt.half === "before" ? dropAt.index : dropAt.index + 1;
    const next = [...drafts];
    const [moved] = next.splice(dragFrom, 1);
    if (moved !== undefined) {
      const at = dragFrom < target ? target - 1 : target;
      next.splice(at, 0, moved);
      onchange(next);
    }
    expanded = [];
    dragFrom = null;
    dropAt = null;
  }

  /** 落点在行的上半还是下半。 */
  function halfOf(event: DragEvent): "before" | "after" {
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    return event.clientY < rect.top + rect.height / 2 ? "before" : "after";
  }

  /** 改某一行的一个字段。 */
  function patch(index: number, field: keyof ModelDraft, value: string): void {
    onchange(drafts.map((draft, at) => (at === index ? { ...draft, [field]: value } : draft)));
  }

  /** 替换某一行。 */
  function patchDraft(index: number, next: Partial<ModelDraft>): void {
    onchange(drafts.map((draft, at) => (at === index ? { ...draft, ...next } : draft)));
  }

  /** 整份替换某行的推理档；默认档失效时挪到第一个非 `none` 档。 */
  function setLevels(index: number, levels: Record<string, string>): void {
    const draft = drafts[index];
    if (draft === undefined) return;
    const picked = Object.keys(levels);
    const defaultLevel =
      draft.defaultLevel !== "" && picked.includes(draft.defaultLevel)
        ? draft.defaultLevel
        : (picked.find((level) => level !== "none") ?? picked[0] ?? "");
    patchDraft(index, { levels, defaultLevel });
  }

  /** 删掉某一行；下标会变，展开态一并复位。 */
  function remove(index: number): void {
    expanded = [];
    onchange(drafts.filter((_draft, at) => at !== index));
  }

  /** 追加一行空模型，并直接展开它。 */
  function add(): void {
    onchange([
      ...drafts,
      { id: "", name: "", contextWindow: "", maxTokens: "", levels: {}, defaultLevel: "" },
    ]);
    expanded = [...expanded, drafts.length];
  }
</script>

<div class="list">
  <div class="head">
    <span class="label">{MODELS_COPY.models}</span>
    <span title={canFetch ? undefined : (fetchHint ?? MODELS_COPY.fetchNeedsBaseUrl)}>
      <Button
        variant="outline"
        size="sm"
        disabled={disabled || fetching || !canFetch}
        onclick={onfetch}
      >
        {fetching ? MODELS_COPY.fetching : MODELS_COPY.fetchModels}
      </Button>
    </span>
  </div>

  {#if failure !== null}
    <p class="error" role="alert">{failure}</p>
  {/if}

  <div class="entries">
    {#each drafts as draft, index (index)}
      <div
        class="entry"
        role="listitem"
        data-dragging={dragFrom === index || undefined}
        data-drop-target={dragFrom === null ? undefined : (dropAt?.index === index ? dropAt.half : undefined)}
        draggable={!expanded.includes(index) && !disabled ? "true" : undefined}
        ondragstart={(event) => {
          dragFrom = index;
          event.dataTransfer?.setData("text/plain", String(index));
          if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
        }}
        ondragover={(event) => {
          if (dragFrom === null || dragFrom === index) return;
          event.preventDefault();
          dropAt = { index, half: halfOf(event) };
        }}
        ondragleave={(event) => {
          const node = event.currentTarget as HTMLElement;
          if (dropAt?.index === index && !node.contains(event.relatedTarget as Node | null)) dropAt = null;
        }}
        ondrop={(event) => {
          event.preventDefault();
          drop();
        }}
        ondragend={() => {
          dragFrom = null;
          dropAt = null;
        }}
      >
        {#if dragFrom === null && !expanded.includes(index)}
          <span class="grip" aria-hidden="true"><Icon glyph="drag-dots-fill" size={16} /></span>
        {/if}
        <div class="row">
          {#if expanded.includes(index)}
            <label class="field">
              <span class="field-label">{MODELS_COPY.modelId}</span>
              <input
                class="input"
                type="text"
                placeholder={MODELS_COPY.modelId}
                aria-label={`${MODELS_COPY.modelId} ${index + 1}`}
                value={draft.id}
                disabled={disabled}
                oninput={(event) => patch(index, "id", event.currentTarget.value)}
              />
            </label>
            <label class="field">
              <span class="field-label">{MODELS_COPY.modelName}</span>
              <input
                class="input"
                type="text"
                placeholder={MODELS_COPY.modelName}
                aria-label={`${MODELS_COPY.modelName} ${index + 1}`}
                value={draft.name}
                disabled={disabled}
                oninput={(event) => patch(index, "name", event.currentTarget.value)}
              />
            </label>
          {:else}
            <button type="button" class="summary" disabled={disabled} onclick={() => toggle(index)}>
              <span class="summary-id" data-unnamed={draft.id === "" || undefined}>
                {draft.id === "" ? MODELS_COPY.modelId : draft.id}
              </span>
              {#if draft.name !== ""}
                <span class="summary-name">{draft.name}</span>
              {/if}
            </button>
          {/if}
          <button
            type="button"
            class="icon"
            aria-label={`${MODELS_COPY.modelAdvanced} ${index + 1}`}
            aria-expanded={expanded.includes(index)}
            title={MODELS_COPY.modelAdvanced}
            disabled={disabled}
            onclick={() => toggle(index)}
          >
            <Icon
              glyph={expanded.includes(index) ? "chevron-down-outline" : "chevron-right-outline"}
              size={14}
            />
          </button>
          <button
            type="button"
            class="icon danger"
            aria-label={`${MODELS_COPY.removeModel} ${index + 1}`}
            title={MODELS_COPY.removeModel}
            disabled={disabled}
            onclick={() => remove(index)}
          >
            <Icon glyph="trash-outline" size={14} />
          </button>
          {#if expanded.includes(index)}
            <div class="advanced">
              <label class="field">
                <span class="field-label">{MODELS_COPY.contextWindow}</span>
                <input
                  class="input"
                  type="text"
                  inputmode="numeric"
                  placeholder="1M"
                  aria-label={`${MODELS_COPY.contextWindow} ${index + 1}`}
                  aria-invalid={capacityInvalid.includes(index) || undefined}
                  value={draft.contextWindow}
                  disabled={disabled}
                  oninput={(event) => patch(index, "contextWindow", event.currentTarget.value)}
                />
              </label>
              <label class="field">
                <span class="field-label">{MODELS_COPY.maxTokens}</span>
                <input
                  class="input"
                  type="text"
                  inputmode="numeric"
                  placeholder="128K"
                  aria-label={`${MODELS_COPY.maxTokens} ${index + 1}`}
                  aria-invalid={capacityInvalid.includes(index) || undefined}
                  value={draft.maxTokens}
                  disabled={disabled}
                  oninput={(event) => patch(index, "maxTokens", event.currentTarget.value)}
                />
              </label>
              <div class="levels">
                <LevelsEditor
                  levels={draft.levels}
                  {disabled}
                  onchange={(next) => setLevels(index, next)}
                />
              </div>
            </div>
          {/if}
        </div>
      </div>
    {/each}
  </div>

  <button type="button" class="add" disabled={disabled} onclick={add}>
    <Icon glyph="plus-outline" size={14} />
    {MODELS_COPY.addModel}
  </button>
</div>

<style>
  .list {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: 28px;
  }

  .label {
    font-size: 12px;
    font-weight: 500;
    line-height: 18px;
    color: var(--dsw-alias-label-secondary);
  }

  .error {
    margin: 0;
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-state-error-primary);
  }

  .entries {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  /* 行卡：容器查询让展开态的子网格与行首两列对齐（同 dsh 的 subgrid 用法）。 */
  .entry {
    container-type: inline-size;
    position: relative;
    border: 0.5px solid var(--dsw-alias-border-l4);
    border-radius: var(--dsw-radius-lg);
    padding: 6px 6px 6px 12px;
  }

  /* 六点抓手：只在指针进入可拖动的收起行时出现，本身不接收事件。 */
  .grip {
    position: absolute;
    top: 50%;
    left: 7px;
    display: inline-flex;
    color: var(--dsw-alias-label-tertiary);
    opacity: 0;
    pointer-events: none;
    transform: translateY(-50%);
  }

  .entry[draggable="true"] {
    cursor: grab;
  }

  @media (hover: hover) {
    .entry[draggable="true"]:hover .grip {
      opacity: 1;
    }
  }

  .entry[data-dragging] {
    opacity: 0.5;
  }

  /* 落点短线：贴在被插入的那一侧。 */
  .entry::before,
  .entry::after {
    position: absolute;
    right: 0;
    left: 0;
    height: 2px;
    border-radius: 1px;
    background: var(--dsw-alias-state-business-primary);
    content: "";
    opacity: 0;
  }

  .entry::before {
    top: -7px;
  }

  .entry::after {
    bottom: -7px;
  }

  .entry[data-drop-target="before"]::before,
  .entry[data-drop-target="after"]::after {
    opacity: 1;
  }

  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) 28px 28px;
    align-items: center;
    column-gap: 6px;
  }

  .summary {
    grid-column: 1 / 3;
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    min-height: 32px;
    padding: 0 0 0 10px;
    border: none;
    background: transparent;
    font: inherit;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }

  .summary-id,
  .summary-name {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .summary-id {
    font-size: 14px;
    line-height: 22px;
    color: var(--dsw-alias-label-primary);
  }

  .summary-id[data-unnamed] {
    color: var(--dsw-alias-label-tertiary);
  }

  .summary-name {
    font-size: 13px;
    line-height: 20px;
    color: var(--dsw-alias-label-secondary);
  }

  .icon {
    box-sizing: border-box;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: none;
    border-radius: var(--dsw-radius-sm);
    background: transparent;
    color: var(--dsw-alias-label-tertiary);
    cursor: pointer;
  }

  .icon:disabled {
    cursor: default;
    opacity: 0.4;
  }

  @media (hover: hover) {
    .icon:hover:not(:disabled) {
      background: var(--dsw-alias-interactive-bg-hover);
      color: var(--dsw-alias-label-primary);
    }
  }

  .icon.danger:hover:not(:disabled) {
    color: var(--dsw-alias-state-error-primary);
  }

  .field {
    display: flex;
    flex-direction: column;
    min-width: 0;
    gap: 6px;
  }

  .field-label {
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-label-tertiary);
  }

  .input {
    box-sizing: border-box;
    width: 100%;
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

  .advanced {
    display: grid;
    grid-column: 1 / 3;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    column-gap: 6px;
    row-gap: 16px;
    padding: 16px 0 6px;
  }

  .levels {
    grid-column: 1 / -1;
  }

  .add {
    box-sizing: border-box;
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    margin-top: 4px;
    padding: 0 10px;
    border: 0.5px solid var(--dsw-alias-border-l3);
    border-radius: var(--dsw-radius-md);
    background: transparent;
    font: inherit;
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-label-primary);
    cursor: pointer;
  }

  @media (hover: hover) {
    .add:hover:not(:disabled) {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  .add:disabled {
    color: var(--dsw-alias-label-caption);
    cursor: default;
  }
</style>
