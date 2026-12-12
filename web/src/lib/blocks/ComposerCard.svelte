<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import TextShimmer from "@/lib/ui/text-shimmer/TextShimmer.svelte";
  import { models } from "@/lib/settings/models.svelte.ts";
  import ModelPanel from "@/lib/blocks/ModelPanel.svelte";
  import ThinkingPanel from "@/lib/blocks/ThinkingPanel.svelte";
  import PermissionPanel from "@/lib/blocks/PermissionPanel.svelte";
  import { settings } from "@/lib/settings/settings.svelte.ts";
  import { sessions } from "@/lib/conversation/sessions.svelte.ts";
  import { commands, detectTrigger, parseCommand } from "@/lib/conversation/commands.svelte.ts";
  import type { MenuRow } from "@/lib/conversation/commands.svelte.ts";
  import CommandMenu from "@/lib/blocks/CommandMenu.svelte";
  import { effortLabel } from "@/lib/conversation/presentation";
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
   * 模型与权限 chip 打开卡片内的选择面板（pi 式），不再是浮层下拉。
   * 面板态顶掉输入框、留在卡片里，`Esc` 收起后回到输入框。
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

  /** 卡片当前处于哪种形态：输入框或三种选择面板。 */
  let composerMode = $state<"input" | "model" | "thinking" | "permission">("input");

  // 面板收起后把焦点交还输入框；草稿与光标之外的一切都保持原样。
  $effect(() => {
    if (composerMode !== "input") return;
    editor?.focus();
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
  /** 指令被拒绝时的提示；非空时显示在输入框下方。 */
  let notice = $state<string | null>(null);
  /** 提示的自动清除定时器。 */
  let noticeTimer: ReturnType<typeof setTimeout> | null = null;
  /** 指令菜单是否展开。 */
  let paletteOpen = $state(false);
  /** 菜单候选行。 */
  let paletteRows = $state<MenuRow[]>([]);
  /** 菜单高亮下标。 */
  let paletteActive = $state(0);
  /** 触发 `/` 在草稿里的位置。 */
  let paletteStart = $state(0);
  /** 菜单打开时草稿是否以指令开头；决定的选中是执行还是补全。 */
  let paletteLeading = $state(false);
  /** 菜单是否还在等目录。 */
  let paletteLoading = $state(false);
  /** 目录加载失败文案。 */
  let paletteError = $state<string | null>(null);
  /** 卡片根元素；用于判定点击是否落在菜单外。 */
  let cardRoot: HTMLDivElement | undefined = $state();

  onMount(() => {
    void models.load();
    void commands.ensure();
  });

  /**
   * 显示一条提示，几秒后自动清除。
   * @param text 提示文案。
   */
  function showNotice(text: string): void {
    notice = text;
    if (noticeTimer !== null) clearTimeout(noticeTimer);
    noticeTimer = setTimeout(() => (notice = null), 4000);
  }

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

  /** 输入时同步草稿并自动增高（上限由样式表控制）；同时清掉旧提示并刷新菜单。 */
  function onInput(): void {
    notice = null;
    if (editor !== null) {
      editor.style.height = "auto";
      editor.style.height = `${editor.scrollHeight}px`;
    }
    refreshPalette();
  }

  // 点卡片以外的地方收起指令菜单；点卡片内部交给行自己的 onclick。
  $effect(() => {
    if (!paletteOpen) return;
    const onPointerDown = (event: PointerEvent): void => {
      if (cardRoot?.contains(event.target as Node) !== true) paletteOpen = false;
    };
    document.addEventListener("pointerdown", onPointerDown);
    return () => document.removeEventListener("pointerdown", onPointerDown);
  });

  /** 按当前光标刷新指令菜单。 */
  function refreshPalette(): void {
    if (editor === null) return;
    const hit = detectTrigger(draft, editor.selectionStart ?? draft.length);
    if (hit === null) {
      paletteOpen = false;
      return;
    }
    paletteStart = hit.start;
    paletteLeading = hit.leading;
    paletteOpen = true;
    void fillPalette(hit.query);
  }

  /**
   * 填菜单行；目录没就绪时先拉一次，拉完再填，失败则给出原因而不是一直转。
   * @param query 查询串。
   */
  async function fillPalette(query: string): Promise<void> {
    paletteLoading = !commands.ready && commands.error === null;
    paletteError = commands.error;
    if (!commands.ready && commands.error === null) await commands.ensure();
    paletteRows = commands.rows(query);
    paletteActive = 0;
    paletteLoading = false;
    paletteError = commands.error;
  }

  /** 打开空查询的菜单（`+` 按钮同一入口）。 */
  function openPalette(): void {
    paletteStart = draft.length;
    paletteLeading = false;
    paletteOpen = true;
    void fillPalette("");
    editor?.focus();
  }

  /** 关闭菜单。 */
  function closePalette(): void {
    paletteOpen = false;
  }

  /**
   * 选中菜单里的一行。
   *
   * 技能只补全到草稿（`/技能名 ` 会产生模型消息，交给人按发送）；
   * 指令在整段就是指令时直接执行，夹在文字中间时按补全处理。
   * @param row 选中的行。
   */
  function acceptRow(row: MenuRow): void {
    const caret = editor?.selectionStart ?? draft.length;
    const before = draft.slice(0, paletteStart);
    const after = draft.slice(caret);
    closePalette();
    // 整段以 `/` 开头时，选中即执行；`/` 之后剩下的文字当作指令参数。
    if (row.kind === "command" && paletteLeading) {
      void runCommand({ name: row.name, rawInput: after.trim() });
      return;
    }
    const insert = `${before}/${row.name} ${after}`;
    draft = insert;
    const position = before.length + row.name.length + 2;
    void Promise.resolve().then(() => {
      if (editor === null) return;
      editor.selectionStart = position;
      editor.selectionEnd = position;
      editor.style.height = "auto";
      editor.style.height = `${editor.scrollHeight}px`;
    });
  }

  /** 键盘：菜单展开时接管上下移动与确认，其余照旧。 */
  function onKeyDown(event: KeyboardEvent): void {
    if (paletteOpen && !event.isComposing) {
      const handled = paletteKey(event);
      if (handled) {
        event.preventDefault();
        return;
      }
    }
    if (event.key !== "Enter" || event.shiftKey || event.isComposing) return;
    event.preventDefault();
    send();
  }

  /**
   * 菜单展开时的按键处理。
   * @param event 键盘事件。
   * @returns 是否已被菜单消费。
   */
  function paletteKey(event: KeyboardEvent): boolean {
    switch (event.key) {
      case "ArrowDown":
        paletteActive = paletteRows.length === 0 ? 0 : (paletteActive + 1) % paletteRows.length;
        return true;
      case "ArrowUp":
        paletteActive =
          paletteRows.length === 0
            ? 0
            : (paletteActive - 1 + paletteRows.length) % paletteRows.length;
        return true;
      case "Enter":
      case "Tab": {
        const row = paletteRows[paletteActive];
        if (row === undefined) return false;
        acceptRow(row);
        return true;
      }
      case "Escape":
        closePalette();
        return true;
      default:
        return false;
    }
  }

  /** 清空草稿并复位高度。 */
  function clearDraft(): void {
    draft = "";
    // 草稿是受控状态，清空后要把 textarea 高度也复位（auto 后由 rows=1 自动定高）。
    if (editor !== null) editor.style.height = "auto";
  }

  /**
   * 发送并清空；整段是合法指令时改为执行指令，不发消息。
   *
   * 未知指令一律拦住并保留草稿——它不会被悄悄降级成一次模型请求。
   */
  function send(): void {
    if (empty) return;
    const line = parseCommand(draft);
    if (line === null) {
      onSend?.(draft);
      clearDraft();
      return;
    }
    void runCommand(line);
  }

  /**
   * 执行一条指令。
   * @param line 解析后的指令行。
   */
  async function runCommand(line: { name: string; rawInput: string }): Promise<void> {
    // 目录可能还没拉回来，先等一次，免得把刚输入的指令误判成未知。
    await commands.ensure();
    const row = commands.resolve(line.name);
    if (row === undefined) {
      showNotice(`未知指令 /${line.name}，输入 /help 查看`);
      return;
    }
    const argument = line.rawInput.trim();
    switch (row.kind) {
      case "model":
        if (argument === "") openPanel("model");
        else await applyModelArgument(argument);
        break;
      case "thinking":
        if (argument === "") openPanel("thinking");
        else await applyThinkingArgument(argument);
        break;
      case "permission":
        if (argument === "") openPanel("permission");
        else await applyPolicyArgument(argument);
        break;
      case "new":
        await sessions.create().catch((error: unknown) => {
          showNotice(error instanceof Error ? error.message : String(error));
        });
        break;
      case "help":
        showNotice(commands.helpText());
        break;
      case "compact":
        await compactNow(line.rawInput.trim());
        break;
    }
    clearDraft();
  }

  /** 打开面板：先收起其它浮层，再把卡片切成面板态。 */
  function openPanel(mode: "model" | "thinking" | "permission"): void {
    paletteOpen = false;
    composerMode = mode;
  }

  /**
   * 内联参数切模型：`/model 供应商/模型`。
   * @param argument 参数原文。
   */
  async function applyModelArgument(argument: string): Promise<void> {
    await models.load();
    const hit = models.models.find(
      (item) => `${item.provider}/${item.id}` === argument || `${item.provider}/${item.name}` === argument,
    );
    if (hit === undefined) {
      const names = models.models.map((item) => `${item.provider}/${item.id}`);
      showNotice(`没有这个模型：${argument}。可选：${names.slice(0, 6).join("、")}`);
      return;
    }
    if (sessions.currentId === null) await models.setDefault(hit.provider, hit.id);
    else await sessions.switchModel(sessions.currentId, hit.provider, hit.id);
    showNotice(`已切换到 ${hit.name}`);
  }

  /**
   * 内联参数切思考档：`/thinking high`。
   * @param argument 参数原文。
   */
  async function applyThinkingArgument(argument: string): Promise<void> {
    const effort =
      activeModel?.efforts.find((item) => item.level === argument.toLowerCase()) ??
      activeModel?.efforts.find((item) => effortLabel(item.level) === argument);
    if (effort === undefined) {
      const levels = (activeModel?.efforts ?? []).map((item) => item.level).join("、");
      showNotice(
        levels === ""
          ? "当前模型不支持思考"
          : `没有这个思考档：${argument}。可选：${levels}`,
      );
      return;
    }
    settings.thinking = effort.level;
    if (sessions.currentId !== null) await sessions.switchThinking(sessions.currentId, effort.level);
    showNotice(`思考档已切到 ${effortLabel(effort.level)}`);
  }

  /**
   * 内联参数切权限：`/permission workspace-write`。
   * @param argument 参数原文。
   */
  async function applyPolicyArgument(argument: string): Promise<void> {
    const option =
      POLICY_OPTIONS.find((item) => item.id === argument.toLowerCase()) ??
      POLICY_OPTIONS.find((item) => item.label === argument);
    if (option === undefined) {
      const names = POLICY_OPTIONS.map((item) => item.id).join("、");
      showNotice(`没有这个策略：${argument}。可选：${names}`);
      return;
    }
    await applyPolicy(option.id);
    showNotice(`权限已切到 ${option.label}`);
  }

  /**
   * 压缩当前会话；失败时保留草稿并提示原因。
   * @param focus 希望重点保留的内容。
   */
  async function compactNow(focus: string): Promise<void> {
    const id = sessions.currentId ?? sessions.pending?.id ?? null;
    if (id === null) {
      showNotice("当前没有会话，先发一条消息");
      return;
    }
    try {
      const text = await commands.compact(id, focus);
      showNotice(text);
      await sessions.open(id);
    } catch (error) {
      showNotice(error instanceof Error ? error.message : String(error));
    }
  }
</script>

<div
  class="glass-surface relative flex w-full flex-col gap-3 rounded-[28px] pt-2"
  bind:this={cardRoot}
>
  {#if composerMode === "input"}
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
  {:else if composerMode === "model"}
    <ModelPanel onDone={() => (composerMode = "input")} />
  {:else if composerMode === "thinking"}
    <ThinkingPanel onDone={() => (composerMode = "input")} />
  {:else}
    <PermissionPanel onDone={() => (composerMode = "input")} />
  {/if}

  {#if paletteOpen}
    <CommandMenu
      rows={paletteRows}
      active={paletteActive}
      loading={paletteLoading}
      error={paletteError}
      onAccept={acceptRow}
      onHover={(index) => (paletteActive = index)}
    />
  {/if}

  {#if notice !== null}
    <p class="px-3.5 text-[12px]/[18px] text-caption" role="status">{notice}</p>
  {/if}

  <div class="flex min-w-0 flex-wrap items-center justify-between gap-3 px-2 pt-1 pb-2">
    <div class="flex min-w-0 items-center gap-1">
      <button
        type="button"
        class="grid size-8 place-items-center rounded-full border-0 bg-selector text-ink transition-opacity duration-100 hover:opacity-90"
        aria-label="添加文件或调用指令"
        onclick={openPalette}
      >
        <Icon glyph="plus-outline" weight="medium" size={14} />
      </button>
      <button
        type="button"
        class="flex h-7 max-w-[220px] items-center gap-1 rounded-sm pl-2 pr-1 text-[13px]/[20px] font-medium text-ink-secondary transition-colors duration-100 hover:bg-hover disabled:cursor-default disabled:opacity-40"
        aria-haspopup="listbox"
        aria-expanded={composerMode === "permission"}
        disabled={composerMode !== "input"}
        onclick={() => openPanel("permission")}
      >
        <Icon glyph="shield-outline" size={14} />
        {policyLabel}
        <Icon glyph="chevron-down-outline" size={12} />
      </button>
    </div>

    <div class="flex min-w-0 items-center gap-2">
      <button
        type="button"
        class="flex h-7 max-w-[220px] items-center gap-1 rounded-sm pl-2 pr-1 text-[13px]/[20px] font-medium text-ink-secondary transition-colors duration-100 hover:bg-hover disabled:cursor-default disabled:opacity-40"
        aria-haspopup="listbox"
        aria-expanded={composerMode === "model"}
        disabled={composerMode !== "input"}
        onclick={() => openPanel("model")}
      >
        <span class="truncate">{modelName}</span>
        {#if effortName !== null}
          <span class="text-[11px] text-caption">{effortName}</span>
        {/if}
        <Icon glyph="chevron-down-outline" size={12} />
      </button>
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


