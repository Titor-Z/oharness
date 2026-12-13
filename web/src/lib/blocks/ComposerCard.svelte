<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import TextShimmer from "@/lib/ui/text-shimmer/TextShimmer.svelte";
  import { models } from "@/lib/settings/models.svelte.ts";
  import PermissionPanel from "@/lib/blocks/PermissionPanel.svelte";
  import { saveSettings, settings } from "@/lib/settings/settings.svelte.ts";
  import { sessions } from "@/lib/conversation/sessions.svelte.ts";
  import { conversation } from "@/lib/conversation/conversation.svelte.ts";
  import { workspaces } from "@/lib/conversation/workspaces.svelte.ts";
  import { commands, detectTrigger, parseCommand } from "@/lib/conversation/commands.svelte.ts";
  import type { TriggerHit } from "@/lib/conversation/commands.svelte.ts";
  import type { MenuItem } from "@/lib/blocks/menuItem.ts";
  import CommandMenu from "@/lib/blocks/CommandMenu.svelte";
  import ModelMenu from "@/lib/blocks/ModelMenu.svelte";
  import DraftEditor from "@/lib/composer/DraftEditor.svelte";
  import AttachmentRail from "@/lib/composer/AttachmentRail.svelte";
  import DropOverlay from "@/lib/composer/DropOverlay.svelte";
  import { attachments } from "@/lib/composer/attachments.svelte.ts";
  import { installComposerDrop } from "@/lib/composer/dropEvents";
  import type { AttachmentRef } from "@/lib/api/attachmentsClient";
  import FilePreview from "@/lib/composer/FilePreview.svelte";
  import type { DraftAttachment } from "@/lib/composer/attachments.svelte.ts";
  import { references } from "@/lib/conversation/references.svelte.ts";
  import type { Chip } from "@/lib/composer/chipMeta";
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
    /** 发送回调；返回 false 表示未发送（例如缺少工作区），草稿与附件要保留。 */
    onSend?: (text: string, attachments: AttachmentRef[]) => boolean | void;
    /** 中断回调；运行中显示停止按钮。 */
    onStop?: () => void;
    /** 是否正在等待回复；为真时禁止再次发送。 */
    busy?: boolean;
  }

  /** 卡片当前处于哪种形态：输入框或权限面板（模型与档位走输入框上方的列表菜单）。 */
  let composerMode = $state<"input" | "model" | "permission">("input");

  /**
   * 收起弹窗并把焦点、光标交还输入框。
   *
   * 焦点要等一帧再放：弹窗里的行被移除时浏览器会把焦点退回 body，
   * 同一帧内设的焦点会被这次退回覆盖。
   */
  function closePanel(): void {
    composerMode = "input";
    requestAnimationFrame(() => editor?.focus());
  }

  /** 当前会话；与模型 chip 同一套查找顺序。 */
  const currentSession = $derived(
    sessions.pending ??
      sessions.active.find((item) => item.id === sessions.currentId) ??
      sessions.archived.find((item) => item.id === sessions.currentId) ??
      null,
  );

  /** 当前全局目录权限。 */
  const shownPolicy = $derived(permission.current);

  /** 当前智能体：有会话看会话，没会话看「新任务默认」；空态也显示胶囊。 */
  const planActive = $derived((currentSession?.preset ?? settings.defaultPreset) === "plan");

  /**
   * 切计划智能体：有会话改会话，没会话改「新任务默认」。
   */
  async function togglePlan(): Promise<void> {
    const target = planActive ? "standard" : "plan";
    const id = currentSession?.id ?? null;
    if (id === null) {
      settings.defaultPreset = target;
      saveSettings();
      showNotice(target === "plan" ? "新会话将使用计划智能体" : "新会话将使用标准智能体");
      return;
    }
    await sessions.switchPreset(id, target);
  }

  /** 当前策略的界面文案。 */
  const policyLabel = $derived(policyOption(shownPolicy).label);

  onMount(() => {
    void permission.load();
  });

  /** 写全局目录权限；服务端会把新规则推给已打开的会话。 */
  async function applyPolicy(id: PolicyChoice): Promise<void> {
    await permission.set(id);
  }

  let {
    placeholder = "描述你想要构建的内容，/ 调用指令，@ 文件或对话",
    onSend,
    onStop,
    busy = false,
  }: Props = $props();

  /** 草稿文本（编辑器序列化结果）。 */
  let draft = $state("");
  /** 编辑器实例；文本操作都走它。 */
  let editor = $state<
    | {
        readText: () => string;
        replaceText: (start: number, end: number, text: string) => void;
        insertChip: (chip: Chip, start: number, end: number) => void;
        insertText: (text: string) => void;
        focus: () => void;
        clear: () => void;
        undo: () => void;
        redo: () => void;
      }
    | undefined
  >();
  /** 指令被拒绝时的提示；非空时显示在输入框下方。 */
  let notice = $state<string | null>(null);
  /** 提示的自动清除定时器。 */
  let noticeTimer: ReturnType<typeof setTimeout> | null = null;
  /** 当前展开的是哪种触发：`/` 指令或 `@` 引用。 */
  let paletteKind = $state<"slash" | "at" | "model" | "effort" | null>(null);
  /** 触发片段。 */
  let paletteHit = $state<TriggerHit | null>(null);
  /** 菜单高亮下标。 */
  let paletteActive = $state(0);
  /**
   * 上一次挪高亮是不是键盘做的。
   *
   * 指针停在列表上时，键盘把列表滚到别处，新滚进来的行会在指针底下触发
   * `mouseenter`，把高亮又抢回指针所在的行 —— 看起来就是「上键跳不到最后一个」。
   * 键盘挪过之后先忽略指针的 hover，直到指针真的动了才交还控制权。
   */
  let paletteViaKeys = $state(false);
  /** 菜单筛选词：默认跟着触发器后面的输入走，也可在菜单搜索栏里直接改。 */
  let paletteQuery = $state("");
  /** 被 Esc 关掉的触发片段；同片段重新出现时不自动弹回。 */
  let paletteDismissed = $state<TriggerHit | null>(null);
  /** 菜单是 `+` 按钮开出来的合成菜单：没有触发片段，落点取光标。 */
  let paletteSynth = $state(false);
  /** 合成菜单的一次性豁免：草稿未变时的那次无触发重算不关菜单。 */
  let paletteSynthDraft: string | null = $state(null);
  /** 卡片根元素；用于判定点击是否落在卡片与外层弹窗内。 */
  let cardRoot: HTMLDivElement | undefined = $state();
  /** 隐藏的文件选择框；`/文件` 与 `+` 菜单里的「文件」行共用。 */
  let fileInput = $state<HTMLInputElement>();

  /** 是否正拖着文件悬在页面上。 */
  let dragActive = $state(false);

  /** 正在预览的草稿附件；null 表示没开预览。 */
  let preview = $state<DraftAttachment | null>(null);

  onMount(() => {
    void models.load();
    void commands.ensure();
    void workspaces.load();
    return installComposerDrop(
      () => !busy,
      (files) => addFiles(files),
      (active) => (dragActive = active),
    );
  });

  /**
   * 拖入的文件先按设置筛选：超大小的跳过，超数量的只收前几个。
   * @param files 拖入的文件列表。
   */
  function addFiles(files: readonly File[]): void {
    const maxFiles = Math.max(1, settings.attachmentMaxFiles);
    const maxBytes = Math.max(1, settings.attachmentMaxMiB) * 1024 * 1024;
    const usable = files.filter((file) => file.size > 0);
    const oversized = usable.filter((file) => file.size > maxBytes);
    const selected = usable.filter((file) => file.size <= maxBytes).slice(0, maxFiles);
    const overflow = usable.length - oversized.length - selected.length;
    if (oversized.length > 0) {
      showNotice(`有 ${oversized.length} 个文件超过 ${settings.attachmentMaxMiB} MB，已跳过`);
    } else if (overflow > 0) {
      showNotice(`一次最多 ${maxFiles} 个文件，已加入前 ${selected.length} 个`);
    }
    if (selected.length > 0) attachments.add(selected);
  }

  /**
   * 打开系统文件选择框；运行中不开。
   */
  function pickFiles(): void {
    if (busy || fileInput === undefined) return;
    fileInput.click();
  }

  /**
   * 选完文件后交给同一条附件入口，并清空值以便重选同一个文件。
   */
  function onFilesPicked(): void {
    if (fileInput === undefined || fileInput.files === null) return;
    addFiles([...fileInput.files]);
    fileInput.value = "";
  }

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

  /**
   * 引用候选的根目录：当前会话的工作区优先；
   * 还没建会话（首启直接打 `@`）时用左栏当前工作区，否则 `@` 永远查不到文件。
   */
  const cwd = $derived.by(() => {
    const path = current?.workspacePath ?? workspaces.current;
    return path === "" ? null : path;
  });

  /** 当前会话用的模型；没有会话时用新会话默认。 */
  const activeModel = $derived(
    current === null
      ? models.defaultModel
      : (models.models.find(
          (item) => item.provider === current.provider && item.id === current.model,
        ) ?? models.defaultModel),
  );

  /** chip 文案：模型名；名册为空时明确说“未配置模型”。 */
  const modelName = $derived(
    activeModel?.name ?? (models.models.length === 0 ? "未配置模型" : "请选择模型"),
  );

  /** 当前思考档的中文名；模型不支持思考时不显示。 */
  const effortName = $derived.by(() => {
    if (activeModel === null || activeModel.efforts.length === 0) return null;
    const level = current?.thinkingLevel ?? settings.thinking;
    return effortLabel(level);
  });

  const empty = $derived((draft.trim() === "" && attachments.ready.length === 0) || busy);

  /** 光标位置；补全与执行都要按它切分草稿。 */
  let caretAt = $state(0);

  /** 菜单标题：`/` 是「指令」，`@` 是「引用文件」，模型与档位各有自己的标题。 */
  const paletteTitle = $derived.by(() => {
    switch (paletteKind) {
      case "at":
        return "引用文件";
      case "slash":
        return "指令";
      case "model":
        return "模型";
      case "effort":
        return "推理等级";
      default:
        return "";
    }
  });

  /** 容量缩写，供模型行右侧显示。 */
  function capacityLabel(tokens: number): string {
    if (tokens >= 1_000_000) return `${Math.round(tokens / 100_000) / 10}M`;
    if (tokens >= 1_000) return `${Math.round(tokens / 1_000)}K`;
    return String(tokens);
  }

  /** 模型列表：按供应商分组，行尾是容量；菜单里带搜索时按筛选词过滤。 */
  const modelRows = $derived<MenuItem[]>(
    models.models
      .filter((item) => {
        const needle = (paletteKind === "model" ? paletteQuery : "").trim().toLowerCase();
        if (needle === "") return true;
        return item.name.toLowerCase().includes(needle) || item.id.toLowerCase().includes(needle);
      })
      .map((item) => ({
      kind: "model",
      key: `model:${item.provider}/${item.id}`,
      group: models.providers.find((provider) => provider.id === item.provider)?.name ?? item.provider,
      icon: "data-outline",
      name: `${item.provider}/${item.id}`,
      title: item.name,
      detail: capacityLabel(item.contextWindow),
        nameLabel: null,
        aliasLabel: null,
      })),
  );

  /** 当前档：会话自己的优先，否则用新会话默认。 */
  const currentLevel = $derived(currentSession?.thinkingLevel ?? settings.thinking);

  /** 档位列表：当前模型声明的档位，行尾是真正写进请求体的取值。 */
  const effortRows = $derived<MenuItem[]>(
    (activeModel?.efforts ?? []).map((effort) => ({
      kind: "effort",
      key: `effort:${effort.level}`,
      group: "",
      icon: "think-outline",
      name: effort.level,
      title: effortLabel(effort.level),
      detail:
        effort.wire !== null && effort.wire !== undefined && effort.wire !== effort.level
          ? effort.wire
          : "",
      nameLabel: null,
      aliasLabel: null,
      checked: effort.level === currentLevel,
    })),
  );

  /**
   * 打开（同一个再点一次收起）模型 / 档位列表。
   * 这两个列表与 `/`、`@` 用同一个弹窗：贴在输入卡片上方、自带键盘导航，
   * 不再往右下角 chip 下面挂一层浮层。
   * @param kind 要打开的列表。
   */
  function openPaletteList(kind: "model" | "effort"): void {
    notice = null;
    // 不调 closePanel()：它会把焦点排到下一帧交给编辑器，抢走搜索框的焦点。
    composerMode = "input";
    if (paletteKind === kind) {
      closePalette();
      return;
    }
    paletteDismissed = null;
    paletteSynth = true;
    paletteSynthDraft = draft;
    paletteKind = kind;
    paletteHit = {
      start: caretAt,
      query: "",
      leading: draft.slice(0, caretAt).trim() === "",
      quoted: false,
    };
    paletteQuery = "";
    paletteActive = 0;
    if (kind === "model") void models.load();
  }

  /** 菜单行：`/` 取指令目录，`@` 取引用候选，模型与档位各取自己的列表。 */
  const paletteRows = $derived.by<MenuItem[]>(() => {
    switch (paletteKind) {
      case "at":
        return references.items();
      case "slash":
        return commands.rows(paletteQuery);
      case "model":
        return modelRows;
      case "effort":
        return effortRows;
      default:
        return [];
    }
  });

  /** 菜单是否还在等目录。 */
  const paletteLoading = $derived(
    paletteKind === "at" ? references.loading : paletteKind === "slash" ? !commands.ready : false,
  );

  /** 目录加载失败文案。 */
  const paletteError = $derived(
    paletteKind === "at" ? references.error : paletteKind === "slash" ? commands.error : null,
  );

  // 指针真的移动过（不是被滚动扫到的行）才恢复 hover 控制高亮。
  $effect(() => {
    if (paletteKind === null) return;
    const onMove = (): void => {
      paletteViaKeys = false;
    };
    document.addEventListener("pointermove", onMove);
    return () => document.removeEventListener("pointermove", onMove);
  });

  /** 查询串变化时把高亮收回第一行。 */
  $effect(() => {
    void paletteHit?.query;
    paletteActive = 0;
  });

  // 点卡片以外的地方收起菜单；点卡片内部交给行自己的 onclick。
  $effect(() => {
    if (paletteKind === null) return;
    const onPointerDown = (event: PointerEvent): void => {
      if (cardRoot?.contains(event.target as Node) === true) return;
      dismissPalette();
    };
    document.addEventListener("pointerdown", onPointerDown);
    return () => document.removeEventListener("pointerdown", onPointerDown);
  });

  /**
   * 编辑器回报草稿与光标：同步状态并重算触发。
   * @param info 草稿文本与光标偏移。
   */
  function onEditorCaret(info: { text: string; caret: number }): void {
    notice = null;
    draft = info.text;
    caretAt = info.caret;
    refreshPalette(info.text, info.caret);
  }

  /**
   * 按光标识别触发并刷新菜单。
   * @param text 草稿文本。
   * @param caret 光标偏移。
   */
  function refreshPalette(text: string, caret: number): void {
    const hit = detectHit(text, caret);
    if (hit === null) {
      // 按钮刚把菜单打开时，恢复焦点会立刻重算一次未改动的草稿，这一下不能关掉它。
      if (paletteSynth && text === paletteSynthDraft) return;
      closePalette();
      return;
    }
    paletteSynth = false;
    paletteSynthDraft = null;
    if (
      paletteDismissed !== null &&
      paletteDismissed.start === hit.hit.start &&
      paletteDismissed.query === hit.hit.query
    ) {
      closePalette();
      return;
    }
    paletteDismissed = null;
    paletteKind = hit.kind;
    paletteHit = hit.hit;
    // 每次重新触发都从编辑器里的词重新起算，不继承上一次搜索栏的内容。
    paletteQuery = hit.hit.query;
    if (hit.kind === "slash") void commands.ensure();
    else references.search(cwd, hit.hit.query);
  }

  /**
   * 取离光标最近的一个触发。
   * @param text 草稿文本。
   * @param caret 光标偏移。
   */
  function detectHit(
    text: string,
    caret: number,
  ): { kind: "slash" | "at"; hit: TriggerHit } | null {
    const slash = detectTrigger(text, caret, "/");
    const at = detectTrigger(text, caret, "@");
    if (slash === null && at === null) return null;
    if (slash === null) return at === null ? null : { kind: "at", hit: at };
    if (at === null) return { kind: "slash", hit: slash };
    return at.start > slash.start ? { kind: "at", hit: at } : { kind: "slash", hit: slash };
  }

  /** 打开/收起 `/` 菜单：按钮开出来的菜单不往草稿里写字符。 */
  function openPalette(): void {
    notice = null;
    editor?.focus();
    if (paletteKind === "slash") {
      closePalette();
      return;
    }
    paletteDismissed = null;
    paletteSynth = true;
    paletteSynthDraft = draft;
    paletteKind = "slash";
    paletteHit = {
      start: caretAt,
      query: "",
      leading: draft.slice(0, caretAt).trim() === "",
      quoted: false,
    };
    paletteQuery = "";
    paletteActive = 0;
    void commands.ensure();
  }

  /** 关闭菜单。 */
  function closePalette(): void {
    paletteKind = null;
    paletteHit = null;
    paletteQuery = "";
    paletteSynth = false;
    paletteSynthDraft = null;
  }

  /**
   * 用户主动收起菜单：记下被关掉的触发片段，同片段不自动弹回。
   *
   * 按钮开出来的合成菜单没有触发片段，它那个空的 hit 会与任何位置 0、空查询的
   * `/` 或 `@` 撞上，把后续的菜单永久拦住，所以这种情况下不记。
   */
  function dismissPalette(): void {
    paletteDismissed = paletteSynth ? null : paletteHit;
    closePalette();
  }

  /**
   * 把一条引用路径序列化成 mention 文本。
   * @param path 相对路径（目录带尾斜杠）。
   */
  function mentionText(path: string): string {
    return /\s/.test(path) ? `@"${path}"` : `@${path}`;
  }

  /**
   * 选中菜单里的一行。
   *
   * 指令在整段就是指令时直接执行，夹在文字中间时按补全处理；
   * 技能、文件与目录一律插成 chip，后续参数继续在 chip 后面打。
   * @param row 选中的行。
   */
  function acceptRow(row: MenuItem): void {
    // 模型与档位是独立列表的行：它们不碰草稿，也不需要触发片段。
    if (row.kind === "model") {
      const cut = row.name.indexOf("/");
      const provider = row.name.slice(0, cut);
      const modelId = row.name.slice(cut + 1);
      closePalette();
      if (sessions.currentId === null) void models.setDefault(provider, modelId);
      else void sessions.switchModel(sessions.currentId, provider, modelId);
      editor?.focus();
      return;
    }
    if (row.kind === "effort") {
      closePalette();
      settings.thinking = row.name;
      if (sessions.currentId !== null) void sessions.switchThinking(sessions.currentId, row.name);
      editor?.focus();
      return;
    }
    const hit = paletteHit;
    if (hit === null || editor === undefined) return;
    // 按钮开的合成菜单没有触发片段：落点收在光标处，起点与终点重合。
    const synth = paletteSynth;
    const start = synth ? caretAt : hit.start;
    const after = draft.slice(caretAt);
    // 合成菜单下只有空草稿才当「整段是指令」执行，否则会把已有文字一并清掉。
    const leading = synth ? draft.trim() === "" : hit.leading;
    closePalette();
    if (row.kind === "attach") {
      editor.replaceText(start, caretAt, "");
      pickFiles();
      return;
    }
    if (row.kind === "command" && leading) {
      void runCommand({ name: row.name, rawInput: after.trim() });
      return;
    }
    switch (row.kind) {
      case "command":
        editor.insertChip({ kind: "command", text: `/${row.name}`, label: `/${row.name}` }, start, caretAt);
        break;
      case "skill":
        editor.insertChip({ kind: "skill", text: `/${row.name}`, label: `/${row.name}` }, start, caretAt);
        break;
      case "session":
        // 会话引用只发 `@session:<id>`，正文由服务端在 v2 展开。
        editor.insertChip(
          { kind: "session", text: `@session:${row.name}`, label: row.title },
          start,
          caretAt,
        );
        break;
      case "dir":
      case "file": {
        const path = row.name;
        editor.insertChip(
          {
            kind: row.kind === "dir" ? "dir" : "file",
            text: mentionText(path),
            label: path,
          },
          start,
          caretAt,
        );
        if (row.kind === "file" && cwd !== null) references.confirm(cwd, path);
        break;
      }
    }
  }

  /**
   * 菜单搜索栏输入：只改筛选词，不动编辑器里的 `@` 触发片段。
   * @param value 新的筛选词。
   */
  function setPaletteQuery(value: string): void {
    paletteQuery = value;
    paletteActive = 0;
    if (paletteKind === "at") references.search(cwd, value);
  }

  /**
   * 菜单搜索栏里的按键：上下移动、回车确认、Esc 收起并回到编辑器。
   * @param event 键盘事件。
   */
  function onSearchKey(event: KeyboardEvent): void {
    if (event.isComposing) return;
    if (paletteKey(event)) {
      event.preventDefault();
      // Esc 关掉菜单后必须把焦点还给编辑器，否则接着打字会落进已卸载的搜索栏。
      if (event.key === "Escape") editor?.focus();
      return;
    }
    if (event.key !== "Escape") return;
    event.preventDefault();
    closePalette();
    editor?.focus();
  }

  /**
   * 下钻目录：把触发片段换成 `@dir/` 纯文本，菜单留在原位继续筛。
   * @param row 目录行。
   */
  function drillRow(row: MenuItem): void {
    const hit = paletteHit;
    if (hit === null || editor === undefined) return;
    paletteDismissed = null;
    editor.replaceText(hit.start, caretAt, `@${row.name}`);
  }

  /** 键盘：菜单展开时接管上下移动与确认，其余照旧。 */
  function onKeyDown(event: KeyboardEvent): void {
    if (event.isComposing) return;
    const mod = event.metaKey || event.ctrlKey;
    if (mod && event.key.toLowerCase() === "z") {
      event.preventDefault();
      if (event.shiftKey) editor?.redo();
      else editor?.undo();
      return;
    }
    if (paletteKind !== null) {
      const handled = paletteKey(event);
      if (handled) {
        event.preventDefault();
        return;
      }
      // 菜单开着但一行没有（比如刚下钻到空目录）：回车既不发送也不执行。
      if (event.key === "Enter") {
        event.preventDefault();
        return;
      }
    }
    if (event.key !== "Enter") return;
    event.preventDefault();
    if (event.shiftKey) editor?.insertText("\n");
    else send();
  }

  /**
   * 菜单展开时的按键处理。
   * @param event 键盘事件。
   * @returns 是否已被菜单消费。
   */
  function paletteKey(event: KeyboardEvent): boolean {
    switch (event.key) {
      case "ArrowDown":
        paletteViaKeys = true;
        paletteActive = (paletteActive + 1) % paletteRows.length;
        return true;
      case "ArrowUp":
        paletteViaKeys = true;
        paletteActive = (paletteActive - 1 + paletteRows.length) % paletteRows.length;
        return true;
      case "Enter": {
        const row = paletteRows[paletteActive];
        if (row === undefined) return false;
        acceptRow(row);
        return true;
      }
      case "Tab": {
        const row = paletteRows[paletteActive];
        if (row === undefined) return false;
        if (row.drill === true) drillRow(row);
        else acceptRow(row);
        return true;
      }
      case "Escape":
        dismissPalette();
        return true;
      default:
        return false;
    }
  }

  /** 清空草稿文本，但不动菜单（指令切到列表时用）。 */
  function clearText(): void {
    draft = "";
    caretAt = 0;
    editor?.clear();
  }

  /** 清空草稿。 */
  function clearDraft(): void {
    draft = "";
    caretAt = 0;
    closePalette();
    editor?.clear();
  }

  /**
   * 发送并清空；整段是合法指令时改为执行指令，不发消息。
   *
   * 未知指令一律拦住并保留草稿——它不会被悄悄降级成一次模型请求。
   */
  function send(): void {
    if (empty) return;
    // 没有任何模型时不发请求：服务端必然报错，先把去处告诉用户。
    if (models.models.length === 0) {
      showNotice("请先在 设置 → 模型 里添加模型");
      return;
    }
    if (attachments.uploading) {
      showNotice("附件还在上传，请稍候");
      return;
    }
    const text = editor?.readText() ?? draft;
    const refs = attachments.ready;
    const line = parseCommand(text);
    if (line === null) {
      const accepted = onSend?.(text, refs) !== false;
      if (!accepted) return;
      closePalette();
      clearDraft();
      attachments.reset();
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
      const skill = commands.skill(line.name);
      if (skill === undefined) {
        showNotice(`未知指令 /${line.name}，输入 /help 查看`);
        return;
      }
      if (skill.disabled) {
        showNotice(`技能 ${line.name} 已停用，请到 设置 → 内置插件 里开启`);
        return;
      }
      // 技能不是客户端指令：原样交给服务端，由 `expand_skill` 展开正文并跑一轮。
      const text = editor?.readText() ?? draft;
      const accepted = onSend?.(text, attachments.ready) !== false;
      if (!accepted) return;
      closePalette();
      clearDraft();
      attachments.reset();
      return;
    }
    const argument = line.rawInput.trim();
    switch (row.kind) {
      case "model":
        if (argument === "") {
          // 清掉指令文本再开列表：列表本身就是这次交互的界面。
          clearText();
          openPaletteList("model");
          return;
        }
        await applyModelArgument(argument);
        break;
      case "thinking":
        if (argument === "") {
          clearText();
          openPaletteList("effort");
          return;
        }
        await applyThinkingArgument(argument);
        break;
      case "permission":
        if (argument === "") openPanel("permission");
        else await applyPolicyArgument(argument);
        break;
      case "preset":
        await applyPresetArgument(argument);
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
      case "attach":
        pickFiles();
        break;
    }
    clearDraft();
  }

  /**
   * 打开/收起小弹窗：同一个 chip 再点一次收起，输入框始终留在原位。
   * @param mode 弹窗类别。
   */
  function openPanel(mode: "model" | "permission"): void {
    closePalette();
    if (composerMode === mode) {
      closePanel();
      return;
    }
    composerMode = mode;
  }

  // 弹窗开着时点卡片以外的地方收起。
  $effect(() => {
    if (composerMode === "input") return;
    const onPointerDown = (event: PointerEvent): void => {
      // 点弹窗内部交给行自己处理；点 chip 交给它的 onclick 翻转，避免闪一下又开。
      // 二次确认弹窗挂在 body 上（不属卡片），点它时不能先把弹窗收起。
      const target = event.target as Element | null;
      if (target?.closest?.(".popover") != null) return;
      if (target?.closest?.("[aria-haspopup]") != null) return;
      if (target?.closest?.('[role="dialog"]') != null) return;
      closePanel();
    };
    document.addEventListener("pointerdown", onPointerDown);
    return () => document.removeEventListener("pointerdown", onPointerDown);
  });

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
   * 切换智能体：`/plan` 进入、`/plan off` 退出。
   * 有会话改会话，没会话改「新任务默认」——plan 与标准是同一层的智能体。
   * @param argument 参数原文。
   */
  async function applyPresetArgument(argument: string): Promise<void> {
    const wanted = argument.toLowerCase();
    // 空参数与 on / 名字都算当前指令自己的智能体（计划模式）。
    const target = wanted === "off" || wanted === "退出" || wanted === "standard" ? "standard" : "plan";
    const id = currentSession?.id ?? null;
    if (id === null) {
      settings.defaultPreset = target;
      saveSettings();
      showNotice(target === "plan" ? "新会话将使用计划智能体" : "新会话将使用标准智能体");
      return;
    }
    if ((currentSession?.preset ?? "standard") === target) {
      showNotice(target === "plan" ? "已经是计划模式" : "已退出计划模式");
      return;
    }
    await sessions.switchPreset(id, target);
    showNotice(target === "plan" ? "计划模式已开启" : "计划模式已关闭");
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
    // 完全权限会放开整机文件，命令行不给快捷口子，必须在权限菜单里二次确认。
    if (option.id === "full-access") {
      showNotice("完全权限会放开整机文件，请在左下角的权限菜单里二次确认");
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
    if (conversation.compacting) {
      showNotice("正在压缩，请稍候");
      return;
    }
    conversation.compacting = true;
    try {
      await commands.compact(id, focus);
      // 压缩卡由历史回放渲染，不再弹一次性提示。
      await sessions.open(id);
    } catch (error) {
      showNotice(error instanceof Error ? error.message : String(error));
    } finally {
      conversation.compacting = false;
    }
  }
</script>

<div class="composer-shell relative flex w-full flex-col" bind:this={cardRoot}>
  <!--
    卡片本体只装输入面与按钮行。玻璃不能套玻璃：Chromium 里带 `backdrop-filter` 的元素
    是后代的 backdrop root，嵌在里面的浮层只能采样本层（那层 12% 的底色），磨砂就没了。
    因此三个小弹窗与 `/` `@` 菜单放在卡片外、与本壳同层，几何仍由本壳定位。
  -->
  <div class="glass-surface flex w-full flex-col gap-3 rounded-[28px] pt-2">
    {#if attachments.items.length > 0}
      <AttachmentRail
        items={attachments.items}
        onRemove={(key) => {
          if (preview?.key === key) preview = null;
          attachments.remove(key);
        }}
        onRetry={(key) => attachments.retry(key)}
        onOpen={(item) => (preview = item)}
      />
    {/if}
    <DraftEditor
      bind:this={editor}
      {placeholder}
      onDraft={(text) => (draft = text)}
      onCaret={onEditorCaret}
      onKey={onKeyDown}
    />

    {#if notice !== null}
      <div class="notice-bubble glass-surface" role="status">{notice}</div>
    {/if}

    <div class="flex min-w-0 flex-wrap items-center justify-between gap-3 px-2 pt-1 pb-2">
      <div class="flex min-w-0 items-center gap-1">
        <button
          type="button"
          class="grid size-8 place-items-center rounded-full border-0 bg-selector text-ink transition-opacity duration-100 hover:opacity-90 disabled:cursor-default disabled:opacity-40"
          aria-label="添加文件或调用指令"
          aria-haspopup="listbox"
          aria-expanded={paletteKind === "slash" && paletteSynth}
          disabled={busy}
          onclick={openPalette}
        >
          <Icon glyph="plus-outline" weight="medium" size={14} />
        </button>
        <input bind:this={fileInput} type="file" multiple hidden onchange={onFilesPicked} />
        <button
          type="button"
          class="flex h-7 max-w-[220px] items-center gap-1 rounded-sm pl-2 pr-1 text-[13px]/[20px] font-medium text-ink-secondary transition-colors duration-100 hover:bg-hover disabled:cursor-default disabled:opacity-40"
          aria-haspopup="listbox"
          aria-expanded={composerMode === "permission"}
          onclick={() => openPanel("permission")}
        >
          <Icon glyph="shield-outline" size={14} />
          {policyLabel}
          <Icon glyph="chevron-down-outline" size={12} />
        </button>
        {#if planActive}
          <span class="plan-pill">
            <span class="plan-pill-glyph" aria-hidden="true">
              <span class="rest-glyph"><Icon glyph="plan-outline" size={14} /></span>
              <span class="hover-glyph"><Icon glyph="close-circle-fill" size={14} /></span>
            </span>
            计划
            <button
              type="button"
              class="plan-pill-x"
              aria-label="退出计划模式"
              title="点击 × 退出计划模式（/plan off）"
              onclick={() => void togglePlan()}
            ></button>
          </span>
        {/if}
      </div>

      <div class="flex min-w-0 items-center gap-2">
        <button
          type="button"
          class="flex h-7 max-w-[220px] items-center gap-1 rounded-sm pl-2 pr-1 text-[13px]/[20px] font-medium text-ink-secondary transition-colors duration-100 hover:bg-hover disabled:cursor-default disabled:opacity-40"
          aria-haspopup="listbox"
          aria-expanded={composerMode === "model"}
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
            <TextShimmer active text="正在运行">正在运行</TextShimmer>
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

  {#if composerMode !== "input"}
    <div class="popover glass-surface" class:popover-right={composerMode === "model"}>
      {#if composerMode === "model"}
        <ModelMenu onDone={closePanel} />
      {:else}
        <PermissionPanel onDone={closePanel} />
      {/if}
    </div>
  {/if}

  {#if paletteKind !== null}
    <CommandMenu
      rows={paletteRows}
      active={paletteActive}
      title={paletteTitle}
      searchable={paletteKind === "at" || paletteKind === "model"}
      query={paletteKind === "at" || paletteKind === "model" ? paletteQuery : ""}
      placeholder={paletteKind === "model" ? "搜索模型" : "搜索"}
      onQuery={setPaletteQuery}
      onSearchKey={onSearchKey}
      autofocusFilter={paletteKind === "model"}
      loading={paletteLoading}
      error={paletteError}
      onAccept={acceptRow}
      onDrill={drillRow}
      onHover={(index) => {
        if (!paletteViaKeys) paletteActive = index;
      }}
    />
  {/if}

  <DropOverlay open={dragActive} disabled={busy} maxFiles={settings.attachmentMaxFiles} maxMiB={settings.attachmentMaxMiB} />
  <FilePreview item={preview} onClose={() => (preview = null)} />
</div>


<style>
  /* 计划智能体胶囊：状态位，不是按钮——只有悬停/聚焦时出现的 × 能关掉它。 */
  .plan-pill {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 28px;
    padding: 0 10px 0 8px;
    border: 0.5px solid var(--chip-file-border);
    border-radius: 999px;
    background: var(--chip-file-bg);
    color: var(--chip-file-fg);
    font-size: 13px;
    line-height: 20px;
    font-weight: 500;
    cursor: default;
    user-select: none;
  }

  /* 一个 14px 字形槽：两个图标叠在同一格；静止只有计划图标。 */
  .plan-pill-glyph {
    display: inline-grid;
    flex: 0 0 auto;
    place-items: center;
    width: 14px;
    height: 14px;
  }

  .plan-pill-glyph > span {
    display: inline-flex;
    grid-area: 1 / 1;
    transition:
      opacity 140ms ease-out,
      transform 140ms ease-out;
  }

  .hover-glyph {
    opacity: 0;
    transform: scale(0.7);
  }

  .rest-glyph {
    opacity: 1;
    transform: scale(1);
  }

  /* 关闭热区：只在悬停或键盘聚焦时出现，点它才退；点标签无效。 */
  .plan-pill-x {
    position: absolute;
    top: 50%;
    left: 2px;
    width: 24px;
    height: 24px;
    border: 0;
    border-radius: 999px;
    background: transparent;
    padding: 0;
    opacity: 0;
    pointer-events: none;
    transform: translateY(-50%);
    cursor: pointer;
    transition: opacity 140ms ease-out;
  }

  @media (hover: hover) {
    .plan-pill:hover .plan-pill-x {
      opacity: 1;
      pointer-events: auto;
    }

    .plan-pill:hover .rest-glyph {
      opacity: 0;
      transform: scale(0.7);
    }

    .plan-pill:hover .hover-glyph {
      opacity: 1;
      transform: scale(1);
    }
  }

  .plan-pill-x:focus-visible {
    opacity: 1;
    pointer-events: auto;
    outline: 2px solid var(--chip-file-border);
    outline-offset: 2px;
  }

  .plan-pill:has(.plan-pill-x:focus-visible) .rest-glyph {
    opacity: 0;
    transform: scale(0.7);
  }

  .plan-pill:has(.plan-pill-x:focus-visible) .hover-glyph {
    opacity: 1;
    transform: scale(1);
  }

  /* 提示冒泡：贴在卡片上方，自动消失；不挤占输入区布局。 */
  .notice-bubble {
    position: absolute;
    bottom: calc(100% + 8px);
    left: 50%;
    z-index: 30;
    box-sizing: border-box;
    max-width: min(560px, calc(100vw - 32px));
    padding: 6px 12px;
    border-radius: var(--dsw-radius-lg);
    color: var(--dsw-alias-label-secondary);
    font-size: 12px;
    line-height: 18px;
    text-align: center;
    transform: translateX(-50%);
    animation: notice-pop 120ms ease-out;
  }

  @keyframes notice-pop {
    from {
      opacity: 0;
      transform: translate(-50%, 4px);
    }
    to {
      opacity: 1;
      transform: translate(-50%, 0);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .notice-bubble {
      animation: none;
    }
  }

  /* 权限 / 模型 / 思考档的小弹窗：贴在按钮行上方，左侧 chip 靠左、右侧 chip 靠右。 */
  .popover {
    position: absolute;
    bottom: 48px;
    left: 8px;
    z-index: 40;
    box-sizing: border-box;
    width: 340px;
    max-width: calc(100% - 16px);
    padding: 4px;
    border-radius: var(--dsw-radius-lg);
  }

  /* 右侧 chip（模型）的弹窗贴右边，与触发按钮对齐。 */
  .popover-right {
    right: 8px;
    left: auto;
  }
</style>
