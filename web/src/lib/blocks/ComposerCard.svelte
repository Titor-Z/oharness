<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import TextShimmer from "@/lib/ui/text-shimmer/TextShimmer.svelte";
  import { models } from "@/lib/settings/models.svelte.ts";
  import ModelMenu from "@/lib/settings/ModelMenu.svelte";
  import { settings } from "@/lib/settings/settings.svelte.ts";
  import { sessions } from "@/lib/conversation/sessions.svelte.ts";
  import { effortLabel } from "@/lib/conversation/presentation";
  import ConfirmDialog from "@/lib/ui/modal/ConfirmDialog.svelte";
  import {
    POLICY_OPTIONS,
    permission,
    policyOption,
    type PolicyChoice,
  } from "@/lib/settings/permission.svelte.ts";

  /**
   * Composer 卡片（hero 形态）。结构与尺寸对齐 ui-conversation 的 InputBar：
   * 28px 大圆角、顶 8px 内边距、文本区与按钮行之间 12px、
   * 按钮行 padding 4px 8px 8px、左右两组之间 gap 12px。
   *
   * 模型 chip 打开 `ModelMenu`：两级菜单可切模型与推理等级，已有会话改会话本身。
   */
  interface Props {
    /** 占位文案。 */
    placeholder?: string;
    /** 发送回调。 */
    onSend?: (text: string) => void;
    /** 中断回调；运行中显示停止按钮。 */
    onStop?: () => void;
    /** 是否正在等待回复；为真时禁止再次发送。 */
    busy?: boolean;
  }

  /** 权限菜单是否展开。 */
  let policyOpen = $state(false);
  /** 模型菜单是否展开。 */
  let menuOpen = $state(false);
  /** 权限 chip 的根元素；用于判定点击是否落在菜单外。 */
  let policyRoot: HTMLDivElement | undefined = $state();
  /** 模型 chip 的根元素；用于判定点击是否落在菜单外。 */
  let modelRoot: HTMLDivElement | undefined = $state();
  /** 待确认的「完全权限」；非空时显示二次确认。 */
  let pendingFullAccess = $state(false);

  /**
   * 两个菜单共用一个外部点击处理器：任一菜单展开时监听 `pointerdown` 与 `keydown`。
   * 判定用各自的根元素包含关系，因此点自己的触发器不会被当成外部点击（交给 onclick 翻转）。
   */
  $effect(() => {
    if (!policyOpen && !menuOpen) return;
    const onPointerDown = (event: PointerEvent): void => {
      const target = event.target as Node;
      if (policyOpen && policyRoot?.contains(target) !== true) policyOpen = false;
      if (menuOpen && modelRoot?.contains(target) !== true) menuOpen = false;
    };
    const onKey = (event: KeyboardEvent): void => {
      if (event.key !== "Escape") return;
      policyOpen = false;
      menuOpen = false;
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKey);
    };
  });

  /** 当前会话；与模型 chip 同一套查找顺序。 */
  const currentSession = $derived(
    sessions.pending ??
      sessions.active.find((item) => item.id === sessions.currentId) ??
      sessions.archived.find((item) => item.id === sessions.currentId) ??
      null,
  );

  /** 界面显示的策略：会话自己的优先，没有会话时用新会话默认。 */
  const shownPolicy = $derived(currentSession?.policy || permission.current);

  /** 当前策略的界面文案。 */
  const policyLabel = $derived(policyOption(shownPolicy).label);

  onMount(() => {
    void permission.load();
  });

  /** 选策略：完全权限需二次确认，其余立即切换。有会话改会话，没有会话改默认。 */
  function choosePolicy(id: PolicyChoice): void {
    policyOpen = false;
    if (id === shownPolicy) return;
    if (id === "full-access") {
      pendingFullAccess = true;
      return;
    }
    void applyPolicy(id);
  }

  /** 落点分两种：已有会话改会话本身，空态改新会话默认。 */
  async function applyPolicy(id: PolicyChoice): Promise<void> {
    if (currentSession === null) {
      await permission.set(id);
      return;
    }
    await sessions.switchPolicy(currentSession.id, id);
  }

  let {
    placeholder = "描述你想要构建的内容，/ 调用指令，@ 文件或对话",
    onSend,
    onStop,
    busy = false,
  }: Props = $props();

  let draft = $state("");
  let editor = $state<HTMLTextAreaElement | null>(null);

  onMount(() => {
    void models.load();
  });

  /** 当前会话摘要：新建但还没发消息的会话在 `pending` 里。 */
  const current = $derived(
    sessions.pending ??
      sessions.active.find((row) => row.id === sessions.currentId) ??
      sessions.archived.find((row) => row.id === sessions.currentId) ??
      null,
  );

  /** 当前会话用的模型；没有会话时用新会话默认。 */
  const activeModel = $derived(
    current === null
      ? models.defaultModel
      : (models.models.find(
          (item) => item.provider === current.provider && item.id === current.model,
        ) ?? models.defaultModel),
  );

  /** chip 文案：模型名。 */
  const modelName = $derived(activeModel?.name ?? "请选择模型");

  /** 当前思考档的中文名；模型不支持思考时不显示。 */
  const effortName = $derived.by(() => {
    if (activeModel === null || activeModel.efforts.length === 0) return null;
    const level = current?.thinkingLevel ?? settings.thinking;
    return effortLabel(level);
  });

  const empty = $derived(draft.trim() === "" || busy);

  /** 输入时同步草稿并自动增高（上限由样式表控制）。 */
  function onInput(): void {
    if (editor === null) return;
    editor.style.height = "auto";
    editor.style.height = `${editor.scrollHeight}px`;
  }

  /** Enter 发送，Shift+Enter 换行。 */
  function onKeyDown(event: KeyboardEvent): void {
    if (event.key !== "Enter" || event.shiftKey || event.isComposing) return;
    event.preventDefault();
    send();
  }

  /** 发送并清空。 */
  function send(): void {
    if (empty) return;
    onSend?.(draft);
    draft = "";
    // 草稿是受控状态，清空后要把 textarea 高度也复位（auto 后由 rows=1 自动定高）。
    if (editor !== null) editor.style.height = "auto";
  }
</script>

<div
  class="relative flex w-full flex-col gap-3 rounded-[28px] bg-input-major pt-2 shadow-[var(--dsw-elevation-soft)]"
  style="--dsw-elevation-stroke-color: var(--dsw-alias-border-l2)"
>
  <textarea
    bind:this={editor}
    bind:value={draft}
    rows="1"
    class="min-h-[52px] w-full resize-none border-0 bg-transparent px-3.5 pt-1 pb-0 text-[length:var(--dsh-content-font-size,14px)]/[24px] text-ink outline-none placeholder:text-caption"
    {placeholder}
    oninput={onInput}
    onkeydown={onKeyDown}
    aria-label="消息输入"
  ></textarea>

  <div class="flex min-w-0 flex-wrap items-center justify-between gap-3 px-2 pt-1 pb-2">
    <div class="flex min-w-0 items-center gap-1">
      <button
        type="button"
        class="grid size-8 place-items-center rounded-full border-0 bg-selector text-ink transition-opacity duration-100 hover:opacity-90"
        aria-label="添加文件或调用指令"
      >
        <Icon glyph="plus-outline" weight="medium" size={14} />
      </button>
      <div class="relative" bind:this={policyRoot}>
        <button
          type="button"
          class="flex h-7 max-w-[220px] items-center gap-1 rounded-sm pl-2 pr-1 text-[13px]/[20px] font-medium text-ink-secondary transition-colors duration-100 hover:bg-hover"
          aria-haspopup="menu"
          aria-expanded={policyOpen}
          onclick={() => (policyOpen = !policyOpen)}
        >
          <Icon glyph="shield-outline" size={14} />
          {policyLabel}
          <Icon glyph="chevron-down-outline" size={12} />
        </button>
        {#if policyOpen}
          <div class="policy-menu glass-surface" role="menu">
            {#each POLICY_OPTIONS as option (option.id)}
              <button
                type="button"
                class="policy-row"
                role="menuitemradio"
                aria-checked={shownPolicy === option.id}
                onclick={() => choosePolicy(option.id)}
              >
                <span class="policy-text">
                  <span class="policy-name">{option.label}</span>
                  <span class="policy-hint">{option.hint}</span>
                </span>
              </button>
            {/each}
          </div>
        {/if}
      </div>
    </div>

    <div class="flex min-w-0 items-center gap-2">
      <div class="relative" bind:this={modelRoot}>
        <button
          type="button"
          class="flex h-7 max-w-[220px] items-center gap-1 rounded-sm pl-2 pr-1 text-[13px]/[20px] font-medium text-ink-secondary transition-colors duration-100 hover:bg-hover"
          aria-haspopup="listbox"
          aria-expanded={menuOpen}
          onclick={() => (menuOpen = !menuOpen)}
        >
          <span class="truncate">{modelName}</span>
          {#if effortName !== null}
            <span class="text-[11px] text-caption">{effortName}</span>
          {/if}
          <Icon glyph="chevron-down-outline" size={12} />
        </button>
        {#if menuOpen}
          <ModelMenu onClose={() => (menuOpen = false)} />
        {/if}
      </div>
      {#if busy}
        <span class="flex h-7 items-center text-[12px]/[18px] text-caption">
          <TextShimmer active>正在运行</TextShimmer>
        </span>
        <button
          type="button"
          class="grid size-8 place-items-center rounded-full border-0 bg-send-fill text-on-color transition-opacity duration-100 hover:opacity-90"
          aria-label="中断当前轮"
          onclick={() => onStop?.()}
        >
          <Icon glyph="stop-fill" size={14} />
        </button>
      {:else}
        <button
          type="button"
          class="grid size-8 place-items-center rounded-full border-0 bg-send-fill text-on-color transition-colors duration-100 disabled:cursor-default disabled:opacity-40"
          aria-label="发送"
          disabled={empty}
          onclick={send}
        >
          <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
            <path
              d="M8.3125 0.980183C8.66767 1.0531 8.97902 1.20418 9.2627 1.43233C9.48724 1.61297 9.73029 1.85793 9.97949 2.10714L14.707 6.83468L13.293 8.24874L9 3.95577V15.0417H7V3.95577L2.70703 8.24874L1.29297 6.83468L6.02051 2.10714C6.26971 1.85793 6.51277 1.61297 6.7373 1.43233C6.97662 1.23986 7.28445 1.04402 7.6875 0.980183C7.8973 0.947006 8.1031 0.95516 8.3125 0.980183Z"
              fill="currentColor"
            />
          </svg>
        </button>
      {/if}
    </div>
  </div>
</div>

{#if pendingFullAccess}
  <ConfirmDialog
    title="启用完全权限"
    description="完全权限不设沙箱：模型可以读写任意路径，并执行任意命令。仅在你信任本次任务时使用。"
    confirmLabel="启用"
    onConfirm={() => {
      pendingFullAccess = false;
      void applyPolicy("full-access");
    }}
    onCancel={() => (pendingFullAccess = false)}
  />
{/if}

<style>
  /* 权限菜单：与模型菜单同一套材质与几何，向上展开。 */
  .policy-menu {
    position: absolute;
    bottom: calc(100% + 6px);
    left: 0;
    z-index: 30;
    display: flex;
    flex-direction: column;
    min-width: 260px;
    padding: 4px;
    border-radius: var(--dsw-radius-lg);
  }

  .policy-row {
    display: flex;
    align-items: center;
    width: 100%;
    padding: 6px 8px;
    border: 0;
    border-radius: var(--dsw-radius-md);
    background: transparent;
    text-align: left;
    cursor: pointer;
  }

  .policy-row[aria-checked="true"] {
    background: var(--dsw-alias-interactive-bg-hover);
  }

  .policy-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .policy-name {
    font-size: 13px;
    line-height: 18px;
    color: var(--dsw-alias-label-primary);
  }

  .policy-hint {
    font-size: 11px;
    line-height: 16px;
    color: var(--dsw-alias-label-caption);
  }

  @media (hover: hover) {
    .policy-row:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }
</style>
