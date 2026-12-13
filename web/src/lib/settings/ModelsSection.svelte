<script lang="ts">
  import { onMount } from "svelte";
  import Button from "@/lib/ui/button/Button.svelte";
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import ConfirmDialog from "@/lib/ui/modal/ConfirmDialog.svelte";
  import ProviderForm from "./ProviderForm.svelte";
  import { MODELS_COPY } from "./copy.ts";
  import { models } from "./models.svelte.ts";
  import type { ProviderProfile, ProviderView } from "@/lib/api/configClient";

  /**
   * 模型页：一家供应商一张卡，展开即表单；新建走底部「添加模型提供商」。
   * 没有任何内置模型——名册完全来自用户添加的 OpenAI 兼容地址。
   * 尺寸沿用 dsh 的 ModelsSection：section gap 24 / max-width 720，
   * 行卡 padding 12 14、展开态 padding 14 16 且换成模块底色。
   */
  /** 正在编辑的供应商 id；null 表示没有。 */
  let openId = $state<string | null>(null);
  /** 添加卡是否打开。 */
  let creating = $state(false);
  /** 待确认删除的供应商。 */
  let deleting = $state<ProviderView | null>(null);
  /** 是否有写操作在飞。 */
  let saving = $state(false);

  onMount(() => {
    void models.load();
  });

  /** 名册里所有 id，用于拒绝重名。 */
  const taken = $derived(models.providers.map((provider) => provider.id));

  /** 新建一家供应商；成功后收起添加卡。 */
  async function create(profile: ProviderProfile): Promise<void> {
    saving = true;
    const ok = await models.create(profile);
    saving = false;
    if (ok) creating = false;
  }

  /** 修改一家供应商；成功后收起表单。 */
  async function update(id: string, profile: ProviderProfile): Promise<void> {
    saving = true;
    const ok = await models.update(id, profile);
    saving = false;
    if (ok) openId = null;
  }

  /** 删除一家供应商。 */
  async function confirmDelete(): Promise<void> {
    if (deleting === null) return;
    saving = true;
    const ok = await models.remove(deleting.id);
    saving = false;
    if (ok) {
      deleting = null;
      openId = null;
    }
  }

  /** 供应商的可见名：显示名与 id 不同时两者都给。 */
  function providerLabel(provider: ProviderView): string {
    return provider.name === provider.id ? provider.id : `${provider.name} (${provider.id})`;
  }

  /** 把 dsh 文案里的 `{provider}` 换成具体供应商。 */
  function providerCopy(template: string, provider: ProviderView): string {
    return template.replace("{provider}", providerLabel(provider));
  }
</script>

<div class="section">
  <div class="header">
    <h2 class="title">{MODELS_COPY.title}</h2>
    <p class="intro">{MODELS_COPY.intro}</p>
    {#if models.error !== null}
      <p class="error-banner" role="alert">{models.error}</p>
    {/if}
  </div>

  <ul class="rows">
    {#each models.providers as provider (provider.id)}
      <li class:open={openId === provider.id} class="card">
        <div class="row-head">
          <span class="identity">
            <span class="row-name">{provider.name}</span>
            {#if openId === provider.id && provider.name !== provider.id}
              <span class="editor-route">{provider.id}</span>
            {/if}
            <span class="row-tag">{MODELS_COPY.customTag}</span>
            {#if provider.apiKeyConfigured}
              <span class="dot" role="img" aria-label={MODELS_COPY.credentialConfigured}
              ></span>
            {:else}
              <span class="credential-missing">
                <span class="dot missing" aria-hidden="true"></span>
                {MODELS_COPY.credentialMissing}
              </span>
            {/if}
          </span>
          {#if openId !== provider.id}
            <span class="row-actions">
              <Button variant="outline" size="sm" onclick={() => (openId = provider.id)}
                >{MODELS_COPY.edit}</Button
              >
              <button
                type="button"
                class="danger"
                aria-label={`${MODELS_COPY.remove} ${provider.name}`}
                onclick={() => (deleting = provider)}>{MODELS_COPY.remove}</button
              >
            </span>
          {/if}
        </div>

        {#if openId === provider.id}
          <ProviderForm
            {provider}
            {taken}
            {saving}
            error={null}
            oncancel={() => (openId = null)}
            onsubmit={(profile) => void update(provider.id, profile)}
          />

        {/if}
      </li>
    {/each}
  </ul>

  {#if creating}
    <div class="card open">
      <div class="row-head">
        <span class="identity">
          <span class="row-name">{MODELS_COPY.customBaseLabel}</span>
          <span class="row-tag">{MODELS_COPY.customTag}</span>
        </span>
      </div>
      <ProviderForm
        provider={null}
        {taken}
        {saving}
        error={null}
        oncancel={() => (creating = false)}
        onsubmit={(profile) => void create(profile)}
      />
    </div>
  {:else}
    <button type="button" class="add" disabled={saving} onclick={() => (creating = true)}>
      <Icon glyph="plus-outline" size={14} />
      {MODELS_COPY.add}
    </button>
  {/if}
  {#if models.providers.length === 0 && !creating}
    <p class="empty">{MODELS_COPY.empty}</p>
  {/if}
</div>

{#if deleting !== null}
  <ConfirmDialog
    title={providerCopy(MODELS_COPY.deleteTitle, deleting)}
    description={providerCopy(MODELS_COPY.deleteDescription, deleting)}
    confirmLabel={providerCopy(MODELS_COPY.deleteConfirm, deleting)}
    pending={saving}
    onConfirm={() => void confirmDelete()}
    onCancel={() => (deleting = null)}
  />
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

  .error-banner {
    margin: 0;
    font-size: 13px;
    line-height: 20px;
    color: var(--dsw-alias-state-error-primary);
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

  .editor-route {
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-label-tertiary);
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

  .credential-missing {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-state-error-primary);
  }

  .row-actions {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-left: auto;
  }

  /* 删除是文字动作：红字无描边，与 dsh 的 dangerButton 同档。 */
  .danger {
    box-sizing: border-box;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: 28px;
    padding: 0 10px;
    border: none;
    border-radius: var(--dsw-radius-sm);
    background: transparent;
    font: inherit;
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-state-error-primary);
    cursor: pointer;
  }

  @media (hover: hover) {
    .danger:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  .add {
    box-sizing: border-box;
    display: inline-flex;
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
    .add:hover:not(:disabled) {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  .add:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .empty {
    margin: 0;
    font-size: 13px;
    line-height: 20px;
    color: var(--dsw-alias-label-tertiary);
  }
</style>
