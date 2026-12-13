<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import Switch from "@/lib/ui/switch/Switch.svelte";
  import { EFFORTS, effortLabel } from "@/lib/conversation/presentation";
  import { MODELS_COPY } from "./copy.ts";

  /**
   * 一个模型的推理等级声明：标题行右侧一个开关，打开后列出「档位 + API 参数值」
   * 的成对输入，可增可删。结构照 dsh 的 `ModelReasoningEfforts`：
   * 打开时默认给出 low / medium / high 三档；关闭表示该模型不声明推理档。
   */
  interface Props {
    /** 已声明的档位；键是档位 id，值是写进请求体的取值（`none` 恒为空串）。 */
    levels: Record<string, string>;
    /** 是否禁用。 */
    disabled?: boolean;
    /** 整份替换声明。 */
    onchange: (next: Record<string, string>) => void;
  }

  let { levels, disabled = false, onchange }: Props = $props();

  /** 开关打开时给出的初始三档，与 dsh 一致。 */
  const INITIAL_LEVELS = ["low", "medium", "high"];

  /** 当前声明是否打开。 */
  const enabled = $derived(Object.keys(levels).length > 0);

  /** 行：按声明顺序列出。 */
  const rows = $derived(Object.entries(levels));

  /** 还能新增的档位：阶梯里还没用到的。 */
  const available = $derived(EFFORTS.filter((level) => !(level in levels)));

  /** 开关：打开给初始三档，关闭清空声明。 */
  function toggle(next: boolean): void {
    const fresh: Record<string, string> = {};
    for (const level of next ? INITIAL_LEVELS : []) fresh[level] = level;
    onchange(fresh);
  }

  /** 新增一档：取阶梯里第一个未用的。 */
  function add(): void {
    const level = available[0];
    if (level === undefined) return;
    onchange({ ...levels, [level]: level === "none" ? "" : level });
  }

  /** 删掉某一档。 */
  function remove(level: string): void {
    const next = { ...levels };
    delete next[level];
    onchange(next);
  }

  /**
   * 改某一档的档位名：按当前位置替换，保持行序。
   * 目标档位已被别的行占用时对调两行，避免出现重复档位。
   */
  function changeLevel(from: string, to: string): void {
    const takenBy = rows.find(([level]) => level === to)?.[0];
    const next: Record<string, string> = {};
    for (const [level, wire] of rows) {
      if (level === from) next[to] = to === "none" ? "" : (wire === "" || takenBy !== undefined ? to : wire);
      else if (level === to) next[from] = from === "none" ? "" : from;
      else next[level] = wire;
    }
    onchange(next);
  }

  /** 改某一档的 API 参数值。 */
  function changeWire(level: string, wire: string): void {
    onchange({ ...levels, [level]: wire });
  }

  /** 某一档可选的名字：整条阶梯都给出去，选到别人占用的档位就与那一行对调。 */
  function choicesFor(): readonly string[] {
    return EFFORTS;
  }
</script>

<div class="reasoning">
  <div class="head">
    <span class="label">
      {MODELS_COPY.modelReasoning}
      <button type="button" class="help" aria-label={MODELS_COPY.modelReasoningHelp} title={MODELS_COPY.modelReasoningHelpText}>?</button>
    </span>
    <Switch
      checked={enabled}
      label={MODELS_COPY.modelReasoning}
      disabled={disabled}
      onChange={toggle}
    />
  </div>

  {#if enabled}
    {#if rows.length > 0}
      <div class="columns" aria-hidden="true">
        <span class="field-label">{MODELS_COPY.modelReasoningLevel}</span>
        <span class="field-label">{MODELS_COPY.modelReasoningValue}</span>
      </div>
    {/if}
    {#each rows as [level, wire] (level)}
      <div class="row">
        <span class="select-wrap">
          <select
            class="input select"
            value={level}
            aria-label={`${MODELS_COPY.modelReasoningLevel} ${level}`}
            disabled={disabled}
            onchange={(event) => changeLevel(level, event.currentTarget.value)}
          >
            {#each choicesFor() as choice (choice)}
              <option value={choice}>{effortLabel(choice)}</option>
            {/each}
          </select>
          <Icon glyph="chevron-down-outline" size={12} class="chevron" />
        </span>
        <input
          class="input value"
          type="text"
          value={wire}
          placeholder={level === "none" ? MODELS_COPY.modelReasoningOffValuePlaceholder : level}
          aria-label={`${effortLabel(level)} ${MODELS_COPY.modelReasoningValue}`}
          disabled={disabled || level === "none"}
          oninput={(event) => changeWire(level, event.currentTarget.value)}
        />
        <button
          type="button"
          class="icon danger"
          aria-label={`${MODELS_COPY.modelReasoningRemove} ${effortLabel(level)}`}
          title={MODELS_COPY.modelReasoningRemove}
          disabled={disabled}
          onclick={() => remove(level)}
        >
          <Icon glyph="trash-outline" size={14} />
        </button>
      </div>
    {/each}
    <button type="button" class="add" disabled={disabled || available.length === 0} onclick={add}>
      <Icon glyph="plus-outline" size={14} />
      {MODELS_COPY.modelReasoningAdd}
    </button>
  {/if}
</div>

<style>
  .reasoning {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-label-tertiary);
  }

  .help {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 16px;
    height: 16px;
    padding: 0;
    border: 0.5px solid var(--dsw-alias-border-l3);
    border-radius: 50%;
    background: transparent;
    font: inherit;
    font-size: 10px;
    line-height: 1;
    color: var(--dsw-alias-label-tertiary);
    cursor: help;
  }

  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) 28px;
    align-items: center;
    gap: 6px;
  }

  .field-label {
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-label-tertiary);
  }

  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) 28px;
    align-items: center;
    gap: 6px;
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

  .value {
    font-family: var(--dsh-font-family-code);
  }

  .select-wrap {
    position: relative;
    display: block;
    min-width: 0;
  }

  .select {
    appearance: none;
    padding-right: 26px;
    cursor: pointer;
  }

  .select-wrap :global(.chevron) {
    position: absolute;
    top: 50%;
    right: 8px;
    color: var(--dsw-alias-label-tertiary);
    pointer-events: none;
    transform: translateY(-50%);
  }

  .icon {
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

  @media (hover: hover) {
    .icon:hover:not(:disabled) {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  .icon.danger:hover:not(:disabled) {
    color: var(--dsw-alias-state-error-primary);
  }

  .icon:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .add {
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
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
    opacity: 0.4;
    cursor: default;
  }
</style>
