<script lang="ts">
  import { untrack } from "svelte";
  import Button from "@/lib/ui/button/Button.svelte";
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import ModelList from "./ModelList.svelte";
  import DiscoverDialog from "./DiscoverDialog.svelte";
  import { MODELS_COPY } from "./copy.ts";
  import {
    PROVIDER_ID_PATTERN,
    capacityProblem,
    draftProblem,
    draftsOf,
    hasCompletionsSuffix,
    isHttpUrl,
    profilesOf,
    trimBaseUrl,
    type ModelDraft,
  } from "./models.ts";
  import { models as store } from "./models.svelte.ts";
  import type { DiscoverCandidate, ProviderProfile, ProviderView } from "@/lib/api/configClient";

  /**
   * 一家 OpenAI 兼容提供商的表单：新建与修改共用同一张面。
   * 创建时 Provider ID 可填；修改时只读。地址是「到 /v1 为止」的基地址，
   * 带 `/chat/completions` 后缀会即时标红——接口自己会拼这一段。
   */
  interface Props {
    /** 修改时为已存在的供应商，创建时为 null。 */
    provider: ProviderView | null;
    /** 已存在的 id 名单，用于拒绝重名。 */
    taken: string[];
    /** 是否正在保存。 */
    saving?: boolean;
    /** 保存失败的后端文案。 */
    error?: string | null;
    /** 取消。 */
    oncancel: () => void;
    /** 提交；`provider` 为 null 表示新建。 */
    onsubmit: (profile: ProviderProfile) => void;
  }

  let { provider, taken, saving = false, error = null, oncancel, onsubmit }: Props = $props();

  /** 打开表单那一刻的初值；此后表单只改自己的草稿，不跟随外部的刷新。 */
  const initial = untrack(() => ({
    route: provider?.id ?? "",
    name: provider === null || provider.name === provider.id ? "" : provider.name,
    baseUrl: provider?.baseUrl ?? "",
    drafts: provider === null ? [] : draftsOf(provider.models),
  }));

  /** 供应商 id。 */
  let route = $state(initial.route);
  /** 显示名。 */
  let name = $state(initial.name);
  /** 接口基地址。 */
  let baseUrl = $state(initial.baseUrl);
  /** 密钥草稿；留空表示不改动已存的密钥。 */
  let keyDraft = $state("");
  /** 密钥是否明文显示。 */
  let keyVisible = $state(false);
  /** 模型行草稿。 */
  let drafts = $state<ModelDraft[]>(initial.drafts);
  /** 是否已被拒绝过一次：此后实时标记未满足的必填项。 */
  let attempted = $state(false);
  /** 候选模型；非 null 表示选择器开着。 */
  let candidates = $state<DiscoverCandidate[] | null>(null);
  /** 候选里勾选的 id。 */
  let selected = $state<ReadonlySet<string>>(new Set());
  /** 是否正在询问提供商。 */
  let fetching = $state(false);
  /** 获取模型列表的失败文案。 */
  let fetchError = $state<string | null>(null);

  /** 去尾斜杠后的地址。 */
  const normalizedBaseUrl = $derived(trimBaseUrl(baseUrl));
  /** id 形状不合法。 */
  const routeInvalid = $derived(route !== "" && !PROVIDER_ID_PATTERN.test(route));
  /** id 已被别的供应商占用（改自己原来的 id 不算占用）。 */
  const routeTaken = $derived(route !== provider?.id && taken.includes(route));
  /** 地址带了 chat completions 后缀。 */
  const baseUrlHasSuffix = $derived(hasCompletionsSuffix(normalizedBaseUrl));
  /** 地址不是合法的 http(s)。 */
  const baseUrlInvalid = $derived(
    baseUrl !== "" && !baseUrlHasSuffix && !isHttpUrl(normalizedBaseUrl),
  );
  /** 模型列表的问题。 */
  const modelProblem = $derived(draftProblem(drafts));
  /** 容量填错的行下标。 */
  const capacityBad = $derived(
    drafts.flatMap((draft, index) => (capacityProblem([draft]) ? [index] : [])),
  );
  /** 是否可以保存。 */
  const ready = $derived(
    route !== "" &&
      !routeInvalid &&
      !routeTaken &&
      normalizedBaseUrl !== "" &&
      !baseUrlHasSuffix &&
      isHttpUrl(normalizedBaseUrl) &&
      modelProblem === null &&
      capacityBad.length === 0,
  );

  /** 某一项是否该报错：拒绝过一次或已被实时判为不合法。 */
  function reported(invalid: boolean, unmet: boolean): boolean {
    return invalid || (attempted && unmet);
  }

  /** 提交；未满足必填项时只做标记。 */
  function submit(): void {
    if (!ready) {
      attempted = true;
      return;
    }
    onsubmit({
      id: route.trim(),
      name: name.trim() === "" ? route.trim() : name.trim(),
      baseUrl: normalizedBaseUrl,
      ...(keyDraft.trim() === "" ? {} : { apiKey: keyDraft.trim() }),
      models: profilesOf(drafts),
    });
  }

  /** 向提供商索取模型列表，用表单里当前的地址与密钥。 */
  async function fetchModels(): Promise<void> {
    fetching = true;
    fetchError = null;
    const answer = await store.discover({
      baseUrl: normalizedBaseUrl,
      ...(keyDraft.trim() === "" ? {} : { apiKey: keyDraft.trim() }),
      ...(provider === null ? {} : { provider: provider.id }),
    });
    fetching = false;
    if (answer.error !== null) {
      fetchError = answer.error;
      return;
    }
    if (answer.models.length === 0) {
      fetchError = MODELS_COPY.fetchEmpty;
      return;
    }
    const known = new Set(drafts.map((draft) => draft.id));
    selected = new Set(
      drafts.length === 0
        ? answer.models.map((candidate) => candidate.id)
        : answer.models.filter((candidate) => known.has(candidate.id)).map((candidate) => candidate.id),
    );
    candidates = answer.models;
  }

  /** 把勾选的候选合进草稿：已配的保留原值，未配的按候选补上，未勾的移除。 */
  function adoptPicked(): void {
    if (candidates === null) return;
    const listed = new Set(candidates.map((candidate) => candidate.id));
    const kept = drafts.filter((draft) => !listed.has(draft.id) || selected.has(draft.id));
    const keptIds = new Set(kept.map((draft) => draft.id));
    const added = candidates
      .filter((candidate) => selected.has(candidate.id) && !keptIds.has(candidate.id))
      .map((candidate) => ({
        id: candidate.id,
        name: candidate.name ?? "",
        contextWindow: candidate.contextWindow === undefined ? "" : String(candidate.contextWindow),
        maxTokens: candidate.maxTokens === undefined ? "" : String(candidate.maxTokens),
        levels: {},
        defaultLevel: "",
      }));
    drafts = [...kept, ...added];
    candidates = null;
  }

  /** 切换某个候选的勾选。 */
  function toggleCandidate(id: string): void {
    const next = new Set(selected);
    if (!next.delete(id)) next.add(id);
    selected = next;
  }

  /** 整体勾选 / 取消当前候选。 */
  function selectAll(picked: boolean): void {
    if (candidates === null) return;
    selected = new Set(picked ? candidates.map((candidate) => candidate.id) : []);
  }
</script>

<div class="form">
  <div class="field-pair">
    <label class="field">
      <span class="label">{MODELS_COPY.customRoute}</span>
      <input
        class="input"
        type="text"
        placeholder="acme-gateway"
        aria-label={MODELS_COPY.customRoute}
        aria-invalid={reported(routeInvalid || routeTaken, route === "")}
        value={route}
        disabled={saving}
        oninput={(event) => (route = event.currentTarget.value)}
      />
      {#if routeInvalid || routeTaken || (attempted && route === "")}
        <span class="error" role="alert"
          >{routeTaken ? MODELS_COPY.customRouteTaken : MODELS_COPY.customRouteInvalid}</span
        >
      {:else}
        <span class="hint">{MODELS_COPY.customRouteHint}</span>
      {/if}
    </label>
    <label class="field">
      <span class="label">{MODELS_COPY.customDisplayName}</span>
      <input
        class="input"
        type="text"
        value={name}
        placeholder={route === "" ? MODELS_COPY.customDisplayName : route}
        aria-label={MODELS_COPY.customDisplayName}
        disabled={saving}
        oninput={(event) => (name = event.currentTarget.value)}
      />
    </label>
  </div>

  <label class="field">
    <span class="label">{MODELS_COPY.baseUrl}</span>
    <input
      class="input"
      type="text"
      value={baseUrl}
      placeholder={MODELS_COPY.baseUrlPlaceholder}
      aria-label={MODELS_COPY.baseUrl}
      aria-invalid={reported(baseUrlInvalid || baseUrlHasSuffix, normalizedBaseUrl === "")}
      disabled={saving}
      oninput={(event) => (baseUrl = event.currentTarget.value)}
    />
    {#if baseUrlHasSuffix}
      <span class="error" role="alert">{MODELS_COPY.baseUrlNoCompletions}</span>
    {:else if baseUrlInvalid}
      <span class="error" role="alert">{MODELS_COPY.baseUrlInvalid}</span>
    {:else if attempted && normalizedBaseUrl === ""}
      <span class="error" role="alert">{MODELS_COPY.customNeedsBaseUrl}</span>
    {/if}
  </label>

  <div class="field">
    <span class="label">{MODELS_COPY.keyInput}</span>
    <div class="key-row">
      <input
        class="input"
        type={keyVisible ? "text" : "password"}
        placeholder={
          provider?.apiKeyConfigured === true
            ? MODELS_COPY.keyReplacementPlaceholder
            : MODELS_COPY.keyPlaceholder
        }
        aria-label={MODELS_COPY.keyInput}
        bind:value={keyDraft}
        disabled={saving}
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
    {#if provider !== null && provider.apiKeyConfigured}
      <button
        type="button"
        class="link"
        disabled={saving}
        onclick={() => void store.clearKey(provider.id)}
        >{MODELS_COPY.keyClear}</button
      >
    {/if}
  </div>

  <ModelList
    {drafts}
    disabled={saving}
    failure={attempted
      ? modelProblem === "empty"
        ? MODELS_COPY.modelsRequired
        : modelProblem === "idDuplicate"
          ? MODELS_COPY.modelIdDuplicate
          : modelProblem === "idMissing"
            ? MODELS_COPY.modelIdRequired
            : capacityBad.length > 0
              ? MODELS_COPY.capacityInvalid
              : null
      : null}
    capacityInvalid={capacityBad}
    {fetching}
    canFetch={normalizedBaseUrl !== "" && !baseUrlHasSuffix && isHttpUrl(normalizedBaseUrl)}
    fetchHint={baseUrlHasSuffix ? MODELS_COPY.baseUrlNoCompletions : MODELS_COPY.fetchNeedsBaseUrl}
    onfetch={() => void fetchModels()}
    onchange={(next) => (drafts = next)}
  />

  {#if fetchError !== null}
    <p class="error" role="alert">{fetchError}</p>
  {/if}
  {#if error !== null}
    <p class="error" role="alert">{error}</p>
  {/if}

  <div class="footer">
    <Button variant="outline" disabled={saving} onclick={oncancel}>{MODELS_COPY.cancel}</Button>
    <Button variant="primary" disabled={saving} onclick={submit}>
      {provider === null ? MODELS_COPY.create : MODELS_COPY.apply}
    </Button>
  </div>
</div>

{#if candidates !== null}
  <DiscoverDialog
    {candidates}
    {selected}
    confirmable={selected.size > 0}
    ontoggle={toggleCandidate}
    onselectall={selectAll}
    onconfirm={adoptPicked}
    onclose={() => (candidates = null)}
  />
{/if}

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .field-pair {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .label {
    font-size: 12px;
    font-weight: 500;
    line-height: 18px;
    color: var(--dsw-alias-label-secondary);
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

  .input[aria-invalid="true"] {
    border-color: var(--dsw-alias-state-error-primary);
  }

  .key-row {
    position: relative;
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

  .hint {
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-label-tertiary);
  }

  .error {
    margin: 0;
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-state-error-primary);
  }

  .link {
    align-self: flex-start;
    padding: 0;
    border: none;
    background: transparent;
    font: inherit;
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-label-tertiary);
    cursor: pointer;
  }

  @media (hover: hover) {
    .link:hover {
      color: var(--dsw-alias-label-primary);
    }
  }

  .footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
