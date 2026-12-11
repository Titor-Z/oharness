<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import Button from "@/lib/ui/button/Button.svelte";
  import Select from "@/lib/ui/select/Select.svelte";
  import { MODELS_COPY } from "./copy.ts";
  import { RETRY_MODES } from "./models.ts";
  import { models } from "./models.svelte.ts";
  import type { ModelView } from "@/lib/api/configClient";
  import { effortLabel } from "@/lib/conversation/presentation";
  import { EFFORTS } from "@/lib/conversation/presentation";

  /**
   * 模型页。结构与尺寸对齐 dsh 的 ModelsSection：
   * section gap 24 / max-width 720，标题 16/24，intro 14/22 tertiary，
   * 供应商行卡 gap 12（0.5px 描边 + radius-xl + padding 12 14 + gap 16），
   * 展开态改成 bg-module-platform、无描边、padding 14 16。
   * 数据来自后端配置接口；本页不保存任何密钥副本。
   */
  let editingId = $state<string | null>(null);
  let keyDraft = $state("");
  let keyVisible = $state(false);
  let advanced = $state(false);
  let retryMode = $state(RETRY_MODES[0]!.id);
  let saving = $state(false);
  /** 正在编辑容量的模型；null 表示没有。 */
  let editing = $state<{ provider: string; model: string; contextWindow: string; maxTokens: string } | null>(
    null,
  );

  /** 正在编辑推理档的模型；null 表示没有。 */
  let levelsFor = $state<{
    provider: string;
    model: string;
    /** 勾选的档位；键是档位 id，值是 API 参数值（`none` 恒为空串）。 */
    picked: Record<string, string>;
    defaultLevel: string;
  } | null>(null);

  /** 阶梯：勾选框按这个顺序排。 */
  const LADDER = EFFORTS;

  /** 进入某个模型的档位编辑。 */
  function beginLevels(provider: string, model: ModelView): void {
    const picked: Record<string, string> = {};
    for (const effort of model.efforts) {
      picked[effort.level] = effort.wire ?? "";
    }
    levelsFor = {
      provider,
      model: model.id,
      picked,
      defaultLevel: model.defaultEffort,
    };
  }

  /** 勾选 / 取消某一档；取消默认档时把默认挪到剩下的第一档。 */
  function toggleLevel(level: string): void {
    if (levelsFor === null) return;
    if (level in levelsFor.picked) {
      delete levelsFor.picked[level];
      if (levelsFor.defaultLevel === level) {
        levelsFor.defaultLevel = Object.keys(levelsFor.picked)[0] ?? "none";
      }
      return;
    }
    levelsFor.picked[level] = level === "none" ? "" : level;
  }

  /** 保存档位：按阶梯顺序提交，`none` 不带参数值。 */
  async function saveLevels(): Promise<void> {
    if (levelsFor === null) return;
    const levels = LADDER.filter((level) => level in (levelsFor?.picked ?? {})).map((level) => ({
      level,
      ...(level === "none" ? {} : { wire: (levelsFor?.picked[level] ?? "").trim() || level }),
    }));
    if (levels.length === 0) return;
    saving = true;
    const ok = await models.patchModel(levelsFor.provider, levelsFor.model, {
      levels,
      defaultLevel: levelsFor.defaultLevel,
    });
    saving = false;
    if (ok) levelsFor = null;
  }

  /** 把 token 数缩成 `128K` / `1M`。 */
  function capacity(tokens: number): string {
    if (tokens >= 1_000_000) return `${Math.round(tokens / 100_000) / 10}M`;
    if (tokens >= 1_000) return `${Math.round(tokens / 1_000)}K`;
    return String(tokens);
  }

  /** 进入某个模型的容量编辑。 */
  function beginCapacity(provider: string, model: ModelView): void {
    editing = {
      provider,
      model: model.id,
      contextWindow: String(model.contextWindow),
      maxTokens: String(model.maxTokens),
    };
  }

  /** 保存容量：只提交有变化且为正整数的字段。 */
  async function saveCapacity(): Promise<void> {
    if (editing === null) return;
    const patch: { contextWindow?: number; maxTokens?: number } = {};
    const contextWindow = Number(editing.contextWindow);
    const maxTokens = Number(editing.maxTokens);
    const model = models.models.find(
      (item) => item.provider === editing?.provider && item.id === editing?.model,
    );
    if (Number.isInteger(contextWindow) && contextWindow > 0 && contextWindow !== model?.contextWindow) {
      patch.contextWindow = contextWindow;
    }
    if (Number.isInteger(maxTokens) && maxTokens > 0 && maxTokens !== model?.maxTokens) {
      patch.maxTokens = maxTokens;
    }
    if (Object.keys(patch).length === 0) {
      editing = null;
      return;
    }
    saving = true;
    const ok = await models.patchModel(editing.provider, editing.model, patch);
    saving = false;
    if (ok) editing = null;
  }

  onMount(() => {
    void models.load();
  });

  /** 打开某个供应商的编辑器。 */
  function openEditor(id: string): void {
    editingId = id;
    keyDraft = "";
    keyVisible = false;
    advanced = false;
  }

  /** 保存凭证；成功才关闭编辑器。 */
  async function apply(): Promise<void> {
    if (editingId === null) return;
    saving = true;
    const id = editingId;
    const ok = keyDraft.trim() === "" ? true : await models.saveKey(id, keyDraft.trim());
    saving = false;
    if (ok) {
      editingId = null;
      keyDraft = "";
    }
  }

  /** 清除已有凭证。 */
  async function clear(): Promise<void> {
    if (editingId === null) return;
    saving = true;
    const ok = await models.clearKey(editingId);
    saving = false;
    if (ok) editingId = null;
  }
</script>

<div class="section">
  <div class="header">
    <h2 class="title">{MODELS_COPY.title}</h2>
    <p class="intro">{MODELS_COPY.intro}</p>
    {#if models.error}
      <p class="intro" role="alert">{models.error}</p>
    {/if}
  </div>

  <ul class="rows">
    {#each models.providers as provider (provider.id)}
      <li class:open={editingId === provider.id} class="card">
        <div class="row-head">
          <span class="identity">
            <span class="row-name">{provider.name}</span>
            {#if provider.builtIn}
              <span class="row-tag">{MODELS_COPY.builtIn}</span>
            {/if}
            <span class="dot" class:missing={!provider.apiKeyConfigured}></span>
          </span>
          {#if editingId !== provider.id}
            <Button variant="outline" size="sm" onclick={() => openEditor(provider.id)}
              >编辑</Button
            >
          {/if}
        </div>

        {#if editingId === provider.id}
          <div class="editor">
            <div class="field">
              <span class="field-label">{MODELS_COPY.keyInput}</span>
              <div class="key-row">
                <input
                  class="input"
                  type={keyVisible ? "text" : "password"}
                  placeholder={MODELS_COPY.keyPlaceholder}
                  bind:value={keyDraft}
                />
                <button
                  type="button"
                  class="icon-btn"
                  aria-label={keyVisible ? MODELS_COPY.keyHide : MODELS_COPY.keyReveal}
                  onclick={() => (keyVisible = !keyVisible)}
                >
                  <Icon glyph={keyVisible ? "eye-off-outline" : "eye-outline"} size={16} />
                </button>
              </div>
              {#if provider.apiKeyConfigured}
                <button type="button" class="fold" onclick={clear} disabled={saving}>
                  清除凭证
                </button>
              {/if}
            </div>

            <div class="field">
              <span class="field-label">{MODELS_COPY.models}</span>
              <ul class="model-rows">
                {#each provider.models as model (model.id)}
                  {@const flat = models.models.find(
                    (item) => item.provider === provider.id && item.id === model.id,
                  )}
                  <li class="model-row">
                    {#if editing !== null && editing.provider === provider.id && editing.model === model.id}
                      <label class="cap-field">
                        上下文
                        <input class="input cap" type="number" min="1" bind:value={editing.contextWindow} />
                      </label>
                      <label class="cap-field">
                        输出
                        <input class="input cap" type="number" min="1" bind:value={editing.maxTokens} />
                      </label>
                      <span class="model-actions">
                        <Button variant="outline" size="sm" onclick={() => (editing = null)}
                          >取消</Button
                        >
                        <Button variant="primary" size="sm" onclick={saveCapacity} disabled={saving}
                          >保存</Button
                        >
                      </span>
                    {:else}
                      <span class="model-id">{model.id}</span>
                      <span class="model-name">{model.name}</span>
                      <span class="model-context">
                        {capacity(model.contextWindow)} 上下文 · {capacity(model.maxTokens)} 输出
                      </span>
                      {#if model.reasoning}
                        <span class="model-efforts">
                          {model.efforts.map((item) => effortLabel(item.level)).join(" / ")}
                        </span>
                      {/if}
                      <span class="model-actions">
                        {#if flat?.default !== true}
                          <button
                            type="button"
                            class="link"
                            onclick={() => models.setDefault(provider.id, model.id)}
                            >设为默认</button
                          >
                        {:else}
                          <span class="model-default">默认</span>
                        {/if}
                        <button
                          type="button"
                          class="link"
                          onclick={() => beginCapacity(provider.id, model)}
                          >容量</button
                        >
                        {#if model.reasoning}
                          <button
                            type="button"
                            class="link"
                            onclick={() => beginLevels(provider.id, model)}
                            >推理档</button
                          >
                        {/if}
                      </span>
                    {/if}
                    {#if levelsFor !== null && levelsFor.provider === provider.id && levelsFor.model === model.id}
                      <div class="levels-editor">
                        <div class="levels-head">
                          <span class="levels-title">支持的推理档</span>
                          <span class="levels-hint">勾选的档位会出现在模型菜单里</span>
                        </div>
                        {#each LADDER as level (level)}
                          <label class="level-row">
                            <input
                              type="checkbox"
                              checked={level in levelsFor.picked}
                              onchange={() => toggleLevel(level)}
                            />
                            <span class="level-name">{effortLabel(level)}</span>
                            {#if level !== "none" && level in levelsFor.picked}
                              <input
                                class="input level-wire"
                                placeholder={level}
                                value={levelsFor.picked[level]}
                                oninput={(event) =>
                                  (levelsFor!.picked[level] = event.currentTarget.value)}
                              />
                            {/if}
                            {#if level in levelsFor.picked}
                              <button
                                type="button"
                                class="link"
                                class:given={levelsFor.defaultLevel === level}
                                onclick={() => (levelsFor!.defaultLevel = level)}
                                >{levelsFor.defaultLevel === level ? "默认" : "设为默认"}</button
                              >
                            {/if}
                          </label>
                        {/each}
                        <div class="levels-footer">
                          <Button variant="outline" size="sm" onclick={() => (levelsFor = null)}
                            >取消</Button
                          >
                          <Button variant="primary" size="sm" onclick={saveLevels} disabled={saving}
                            >保存</Button
                          >
                        </div>
                      </div>
                    {/if}
                  </li>
                {/each}
              </ul>
            </div>

            <button type="button" class="fold" onclick={() => (advanced = !advanced)}>
              <Icon glyph="chevron-down-outline" size={12} class={advanced ? "rot" : ""} />
              {MODELS_COPY.customized}
            </button>

            {#if advanced}
              <div class="field">
                <span class="field-label">{MODELS_COPY.baseUrl}</span>
                <input class="input" value={provider.baseUrl} readonly />
              </div>
              <div class="field">
                <span class="field-label">{MODELS_COPY.retryPolicy}</span>
                <Select
                  label={MODELS_COPY.retryPolicy}
                  value={retryMode}
                  options={RETRY_MODES}
                  variant="field"
                  onchange={(id) => (retryMode = id)}
                />
              </div>
            {/if}

            <div class="editor-footer">
              <Button variant="outline" onclick={() => (editingId = null)}
                >{MODELS_COPY.cancel}</Button
              >
              <Button variant="primary" onclick={apply} disabled={saving}>
                {MODELS_COPY.apply}
              </Button>
            </div>
          </div>
        {/if}
      </li>
    {/each}
  </ul>

  <button type="button" class="add" disabled>
    <Icon glyph="plus-outline" size={14} />
    {MODELS_COPY.add}
  </button>
</div>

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

  .rows {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .card {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 12px 14px;
    border: 0.5px solid var(--dsw-alias-settings-card-stroke);
    border-radius: var(--dsw-radius-xl);
    background: var(--dsw-alias-settings-card-fill);
  }

  .card.open {
    padding: 14px 16px;
    border-color: transparent;
    background: var(--dsw-alias-bg-module-platform);
  }

  .row-head {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 28px;
  }

  .identity {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .row-name {
    font-size: 14px;
    font-weight: 500;
    line-height: 22px;
  }

  .row-tag {
    flex: none;
    padding: 1px 6px;
    border: 0.5px solid var(--dsw-alias-border-l3);
    border-radius: var(--dsw-radius-xs);
    font-size: 11px;
    line-height: 16px;
    color: var(--dsw-alias-label-secondary);
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    corner-shape: round;
    background: var(--dsw-alias-state-success-primary);
  }

  .dot.missing {
    background: var(--dsw-alias-state-error-primary);
  }

  .card > .row-head :global(button) {
    margin-left: auto;
  }

  /* 编辑器面：模块底、圆角 lg、内边距 14 16、字段纵向 gap 14。 */
  .editor {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .field-label {
    font-size: 12px;
    font-weight: 500;
    line-height: 18px;
    color: var(--dsw-alias-label-secondary);
  }

  .key-row {
    position: relative;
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

  .key-row .input {
    padding-right: 34px;
  }

  .icon-btn {
    position: absolute;
    top: 4px;
    right: 4px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: none;
    border-radius: var(--dsw-radius-xs);
    background: transparent;
    color: var(--dsw-alias-label-tertiary);
    cursor: pointer;
  }

  @media (hover: hover) {
    .icon-btn:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  .editor-footer {
    display: flex;
    justify-content: space-between;
    gap: 8px;
  }

  .model-rows {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
  }

  .model-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 0;
    border-bottom: 0.5px solid var(--dsw-alias-border-l2);
    font-size: 13px;
    line-height: 20px;
  }

  .model-row:last-child {
    border-bottom: none;
  }

  .model-id {
    font-family: var(--dsh-font-family-code);
    font-size: 12px;
    color: var(--dsw-alias-label-primary);
  }

  .model-name {
    min-width: 0;
    flex: 1;
    overflow: hidden;
    color: var(--dsw-alias-label-secondary);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .model-context {
    flex: none;
    font-size: 12px;
    color: var(--dsw-alias-label-tertiary);
  }

  /* 推理档清单：比容量再淡一档，只读。 */
  .model-efforts {
    flex: none;
    font-size: 12px;
    color: var(--dsw-alias-label-caption);
  }

  .model-actions {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 8px;
  }

  .model-default {
    font-size: 12px;
    color: var(--dsw-alias-label-tertiary);
  }

  /* 行内文字按钮：与 dsh 模型页的轻量动作同档。 */
  .link {
    padding: 0;
    border: 0;
    background: transparent;
    font: inherit;
    font-size: 12px;
    color: var(--dsw-alias-label-secondary);
    cursor: pointer;
  }

  @media (hover: hover) {
    .link:hover {
      color: var(--dsw-alias-label-primary);
      text-decoration: underline;
    }
  }

  /* 推理档编辑器：跟模型行同宽，缩进一格。 */
  .levels-editor {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px 0 12px 12px;
    border-top: 0.5px dashed var(--dsw-alias-border-l2);
  }

  .levels-head {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }

  .levels-title {
    font-size: 12px;
    color: var(--dsw-alias-label-primary);
  }

  .levels-hint {
    font-size: 11px;
    color: var(--dsw-alias-label-tertiary);
  }

  .level-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--dsw-alias-label-secondary);
  }

  .level-name {
    min-width: 64px;
  }

  .level-wire {
    width: 120px;
    height: 24px;
  }

  .link.given {
    color: var(--dsw-alias-label-primary);
    font-weight: 500;
  }

  .levels-footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding-top: 4px;
  }

  .cap-field {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--dsw-alias-label-tertiary);
  }

  .input.cap {
    width: 108px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .fold {
    display: inline-flex;
    align-self: flex-start;
    align-items: center;
    gap: 4px;
    padding: 2px 0;
    border: none;
    background: transparent;
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-label-secondary);
    cursor: pointer;
  }

  .fold :global(.rot) {
    transform: rotate(180deg);
  }

  .add {
    box-sizing: border-box;
    display: inline-flex;
    align-self: flex-start;
    align-items: center;
    justify-content: center;
    gap: 4px;
    height: 36px;
    padding: 0 14px;
    border: 0.5px solid var(--dsw-alias-border-l3);
    border-radius: var(--dsw-radius-md);
    background: transparent;
    font: inherit;
    font-size: 14px;
    line-height: 22px;
    color: var(--dsw-alias-label-primary);
    cursor: pointer;
  }

  @media (hover: hover) {
    .add:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }
</style>
