<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import Select from "@/lib/ui/select/Select.svelte";
  import Switch from "@/lib/ui/switch/Switch.svelte";
  import type { IconGlyph } from "@/lib/ui/icons/artwork.ts";
  import { onMount } from "svelte";
  import { applySettings, settings, type ThemePreference } from "./settings.svelte.ts";
  import { models } from "./models.svelte.ts";
  import { workspaces } from "@/lib/conversation/workspaces.svelte.ts";
  import DirectoryDialog from "@/lib/ui/modal/DirectoryDialog.svelte";
  import { effortLabel } from "@/lib/conversation/presentation";
  import {
    COLLAPSE_TIMINGS,
    COMMAND_LABELS,
    FOLDED_REPLIES,
    TRANSCRIPT_MODES,
  } from "@/lib/conversation/presentation";
  import type { CommandLabelMode } from "@/lib/conversation/presentation";

  /**
   * 通用设置。结构对齐 dsh 实机：无页标题、无卡片容器，整页是平铺的行 +
   * 半像素分隔线，分组标题（外观）像普通行一样提在块前面；
   * 两行行（标题+说明）上下 16，单行行上下 24。选项文案取自 dsh 的 locale。
   */
  const CUBES: readonly { id: ThemePreference; label: string; glyph: IconGlyph }[] = [
    { id: "light", label: "浅色", glyph: "light-outline" },
    { id: "dark", label: "深色", glyph: "dark-outline" },
    { id: "system", label: "跟随系统", glyph: "followsystem-outline" },
  ];

  /** 选项都是 dsh 的原文，id 与文案一致。 */
  const asOptions = (labels: readonly string[]): { id: string; label: string }[] =>
    labels.map((label) => ({ id: label, label }));

  const PERMISSIONS = asOptions(["仅可查看", "工作区内修改", "完全权限", "自动审查"]);
  const LANGUAGES = asOptions(["中文"]);
  // 三个工作过程偏好：选项文案沿用 dsh locale，值用内部 id（见 conversation/presentation.ts）。
  const TRANSCRIPTS = TRANSCRIPT_MODES.map((item) => ({ id: item.id, label: item.label }));
  const COLLAPSES = COLLAPSE_TIMINGS.map((item) => ({ id: item.id, label: item.label }));
  const FOLDED = FOLDED_REPLIES.map((item) => ({ id: item.id, label: item.label }));
  const COMMAND_LABEL_OPTIONS = COMMAND_LABELS.map((item) => ({ id: item.id, label: item.label }));

  const MIN_FONT_SIZE = 12;
  const MAX_FONT_SIZE = 20;

  onMount(() => {
    void models.load();
    void workspaces.load();
  });

  /** 下拉里的「新建工作区…」哨兵值，不写进偏好。 */
  const NEW_WORKSPACE = "__new__";

  /** 目录浏览器是否打开。 */
  let pickerOpen = $state(false);

  /**
   * 路径末段，用作「已移除」项的显示名。
   * @param path 绝对路径。
   */
  function leafName(path: string): string {
    const parts = path.split("/").filter((item) => item !== "");
    return parts.at(-1) ?? path;
  }

  /** 默认工作区下拉项：不指定 + 已登记的工作区 + 新建入口。 */
  const WORKSPACE_OPTIONS = $derived.by(() => {
    const saved = settings.defaultWorkspace;
    const rows = [
      { id: "", label: "不指定（沿用上次）" },
      ...workspaces.items.map((item) => ({ id: item.path, label: item.name })),
    ];
    // 已保存的工区被移除后不留空值，标出来让用户重选。
    if (saved !== "" && !workspaces.items.some((item) => item.path === saved)) {
      rows.push({ id: saved, label: `${leafName(saved)}（已移除）` });
    }
    rows.push({ id: NEW_WORKSPACE, label: "新建工作区…" });
    return rows;
  });

  /**
   * 选默认工作区：新建入口开目录浏览器，其余写偏好并立刻切过去。
   * @param id 工作区路径、空串（不指定）或 `NEW_WORKSPACE`。
   */
  function chooseDefaultWorkspace(id: string): void {
    if (id === NEW_WORKSPACE) {
      pickerOpen = true;
      return;
    }
    settings.defaultWorkspace = id;
    applySettings();
    if (id !== "") workspaces.switchTo(id);
  }

  /**
   * 新建目录后登记为工作区，并写成默认。
   * @param path 绝对路径。
   * @param name 缺省显示名。
   */
  async function addDefaultWorkspace(path: string, name: string): Promise<void> {
    pickerOpen = false;
    await workspaces.add(path, name);
    settings.defaultWorkspace = path;
    applySettings();
  }

  /** 新会话默认模型的思考档列表；不支持思考时为空。 */
  const EFFORTS = $derived(
    (models.defaultModel?.efforts ?? []).map((item) => ({
      id: item.level,
      label: effortLabel(item.level),
    })),
  );

  /** 当前默认思考档是否落在该模型的档位里，避免切换模型后显示空值。 */
  const effort = $derived(
    EFFORTS.some((item) => item.id === settings.thinking)
      ? settings.thinking
      : (models.defaultModel?.defaultEffort ?? "off"),
  );

  /** 默认模型的上下文窗口，按千 / 百万缩写；没有模型时显示破折号。 */
  const contextLabel = $derived(
    models.defaultModel === null ? "—" : formatCapacity(models.defaultModel.contextWindow),
  );

  /**
   * 把 token 数缩成 `128K` / `1M` 这种形式（同 dsh 模型页的容量写法）。
   * @param tokens token 数。
   */
  function formatCapacity(tokens: number): string {
    if (tokens >= 1_000_000) return `${Math.round(tokens / 100_000) / 10}M`;
    if (tokens >= 1_000) return `${Math.round(tokens / 1_000)}K`;
    return String(tokens);
  }

  /** 选中主题：写偏好并立刻生效。 */
  function chooseTheme(id: ThemePreference): void {
    settings.preference = id;
    applySettings();
  }

  /** 字号加减。 */
  function stepFont(delta: number): void {
    const next = Math.min(MAX_FONT_SIZE, Math.max(MIN_FONT_SIZE, settings.contentFontSize + delta));
    if (next === settings.contentFontSize) return;
    settings.contentFontSize = next;
    applySettings();
  }
  /** 默认会话条数：取整后夹取 1–99；空串与非法值忽略。 */
  function setSessionRows(event: Event): void {
    const raw = Number((event.currentTarget as HTMLInputElement).value);
    if (!Number.isFinite(raw)) return;
    settings.sessionRows = Math.min(99, Math.max(1, Math.floor(raw)));
    applySettings();
  }

  /** 单次附件数：取整后夹取 1–100。 */
  function setAttachmentMaxFiles(event: Event): void {
    const raw = Number((event.currentTarget as HTMLInputElement).value);
    if (!Number.isFinite(raw)) return;
    settings.attachmentMaxFiles = Math.min(100, Math.max(1, Math.floor(raw)));
    applySettings();
  }

  /** 单文件上限：取整后夹取 1–50 MiB，与服务端硬上限一致。 */
  function setAttachmentMaxMiB(event: Event): void {
    const raw = Number((event.currentTarget as HTMLInputElement).value);
    if (!Number.isFinite(raw)) return;
    settings.attachmentMaxMiB = Math.min(50, Math.max(1, Math.floor(raw)));
    applySettings();
  }
</script>

<div class="section">
  <div class="row">
    <div class="row-text">
      <div class="row-title">权限</div>
      <div class="row-desc">选择新会话的默认权限模式</div>
    </div>
    <Select
      label="权限"
      value={settings.permission}
      options={PERMISSIONS}
      onchange={(id) => (settings.permission = id)}
    />
  </div>

  <div class="row single">
    <div class="row-text">
      <div class="row-title">语言</div>
    </div>
    <Select
      label="语言"
      value={settings.language}
      options={LANGUAGES}
      onchange={(id) => (settings.language = id)}
    />
  </div>

  <div class="group">
    <div class="group-title">外观</div>
    <div class="cube-row">
      {#each CUBES as cube (cube.id)}
        <button
          type="button"
          class="cube"
          class:selected={settings.preference === cube.id}
          aria-pressed={settings.preference === cube.id}
          onclick={() => chooseTheme(cube.id)}
        >
          <Icon glyph={cube.glyph} size={16} />
          {cube.label}
        </button>
      {/each}
    </div>
  </div>

  <div class="row">
    <div class="row-text">
      <div class="row-title">字号大小</div>
      <div class="row-desc">仅影响会话内容的字号</div>
    </div>
    <div class="control">
      <div class="stepper">
        <span class="step-value">{settings.contentFontSize}</span>
        <span class="arrows">
          <button
            type="button"
            class="arrow"
            aria-label="增大字号"
            disabled={settings.contentFontSize >= MAX_FONT_SIZE}
            onclick={() => stepFont(1)}
          >
            <Icon glyph="chevron-up-outline" size={9} />
          </button>
          <button
            type="button"
            class="arrow"
            aria-label="减小字号"
            disabled={settings.contentFontSize <= MIN_FONT_SIZE}
            onclick={() => stepFont(-1)}
          >
            <Icon glyph="chevron-down-outline" size={9} />
          </button>
        </span>
      </div>
      <span class="unit">px</span>
    </div>
  </div>

  <div class="row">
    <div class="row-text">
      <div class="row-title">默认会话条数</div>
      <div class="row-desc">左栏每组默认显示的会话数，点「展开其余」每次再加载这么多条</div>
    </div>
    <input
      class="number"
      type="number"
      min="1"
      max="99"
      aria-label="默认会话条数"
      value={settings.sessionRows}
      oninput={setSessionRows}
    />
  </div>

  <div class="row">
    <div class="row-text">
      <div class="row-title">单次拖入文件数</div>
      <div class="row-desc">一次拖入最多接收几个附件；超出的会提示跳过</div>
    </div>
    <input
      class="number"
      type="number"
      min="1"
      max="100"
      aria-label="单次拖入文件数"
      value={settings.attachmentMaxFiles}
      oninput={setAttachmentMaxFiles}
    />
  </div>

  <div class="row">
    <div class="row-text">
      <div class="row-title">单个文件大小上限</div>
      <div class="row-desc">超过上限的文件在拖入时直接跳过，不会上传</div>
    </div>
    <div class="measure">
      <input
        class="number"
        type="number"
        min="1"
        max="50"
        aria-label="单个文件大小上限"
        value={settings.attachmentMaxMiB}
        oninput={setAttachmentMaxMiB}
      />
      <span class="unit">MB</span>
    </div>
  </div>

  <div class="row">
    <div class="row-text">
      <div class="row-title">默认工作区</div>
      <div class="row-desc">进入应用时自动切换到的工作区；不指定则沿用上次使用的工作区</div>
    </div>
    <Select
      label="默认工作区"
      value={settings.defaultWorkspace}
      options={WORKSPACE_OPTIONS}
      onchange={chooseDefaultWorkspace}
    />
  </div>

  {#if models.defaultModel !== null}
    {#if EFFORTS.length > 0}
      <div class="row">
        <div class="row-text">
          <div class="row-title">新会话推理等级</div>
          <div class="row-desc">新会话默认的思考强度；已有会话在对话框的模型菜单里单独切换</div>
        </div>
        <Select
          label="新会话推理等级"
          value={effort}
          options={EFFORTS}
          onchange={(id) => (settings.thinking = id)}
        />
      </div>
    {/if}
  {/if}

  <div class="row single">
    <div class="row-text">
      <div class="row-title">上下文窗口</div>
      <div class="row-desc">当前默认模型可容纳的上下文长度</div>
    </div>
    <span class="capacity">{contextLabel}</span>
  </div>

  <div class="row">
    <div class="row-text">
      <div class="row-title">指令显示</div>
      <div class="row-desc">输入框 / 菜单里命令名的显示方式</div>
    </div>
    <Select
      label="指令显示"
      value={settings.commandLabels}
      options={COMMAND_LABEL_OPTIONS}
      onchange={(id) => (settings.commandLabels = id as CommandLabelMode)}
    />
  </div>

  <div class="row">
    <div class="row-text">
      <div class="row-title">工作步骤展示</div>
      <div class="row-desc">选择希望看到多少工具调用细节</div>
    </div>
    <Select
      label="工作步骤展示"
      value={settings.transcript}
      options={TRANSCRIPTS}
      onchange={(id) => (settings.transcript = id as typeof settings.transcript)}
    />
  </div>

  <div class="row">
    <div class="row-text">
      <div class="row-title">显示思考</div>
      <div class="row-desc">关闭后思考过程整块不显示，回答正文不受影响</div>
    </div>
    <Switch
      checked={settings.showThinking}
      label="显示思考"
      onChange={(next) => {
        settings.showThinking = next;
        applySettings();
      }}
    />
  </div>

  <div class="row">
    <div class="row-text">
      <div class="row-title">工作步骤收起时机</div>
      <div class="row-desc">选择何时自动收起工作步骤</div>
    </div>
    <Select
      label="工作步骤收起时机"
      value={settings.collapse}
      options={COLLAPSES}
      onchange={(id) => (settings.collapse = id as typeof settings.collapse)}
    />
  </div>

  <div class="row">
    <div class="row-text">
      <div class="row-title">收起后显示的回复</div>
      <div class="row-desc">工作步骤收起后，保留哪些助手回复</div>
    </div>
    <Select
      label="收起后显示的回复"
      value={settings.foldedReplies}
      options={FOLDED}
      onchange={(id) => (settings.foldedReplies = id as typeof settings.foldedReplies)}
    />
  </div>
</div>

{#if pickerOpen}
  <DirectoryDialog onCancel={() => (pickerOpen = false)} onPick={addDefaultWorkspace} />
{/if}

<style>
  .section {
    display: flex;
    flex-direction: column;
    padding-top: 8px;
    color: var(--dsw-alias-label-primary);
  }

  /* 行：两行行上下 16；单行行上下 24（dsh 实机就是这样）。 */
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 16px 0;
    border-bottom: 0.5px solid var(--dsw-alias-border-l2);
  }

  .row.single {
    padding: 24px 0;
  }

  .row-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding-right: 48px;
  }

  .row-title {
    font-size: 14px;
    font-weight: 400;
    line-height: 22px;
    color: var(--dsw-alias-label-primary);
  }

  /* 只读数值：与下拉框右对齐、同一档字号。 */
  .capacity {
    flex: none;
    font-size: 13px;
    line-height: 20px;
    color: var(--dsw-alias-label-secondary);
    font-variant-numeric: tabular-nums;
  }

  .row-desc {
    font-size: 12px;
    font-weight: 400;
    line-height: 18px;
    color: var(--dsw-alias-label-tertiary);
  }

  /* 带单位的数值行：数字框 + 单位文字。 */
  .measure {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 8px;
  }

  /* 默认会话条数输入框：窄宽右对齐，数字等宽。 */
  .number {
    box-sizing: border-box;
    flex: none;
    width: 96px;
    height: 32px;
    padding: 0 10px;
    border: 0.5px solid var(--dsw-alias-border-l3);
    border-radius: var(--dsw-radius-sm);
    background: var(--dsw-alias-bg-layer-1);
    font: inherit;
    font-size: 13px;
    line-height: 18px;
    text-align: right;
    color: var(--dsw-alias-label-primary);
    font-variant-numeric: tabular-nums;
  }

  /* 外观块：标题 + 三块主题，底部与其它行一样收一条分隔线。 */
  .group {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 16px 0;
    border-bottom: 0.5px solid var(--dsw-alias-border-l2);
  }

  .group-title {
    font-size: 13px;
    font-weight: 500;
    line-height: 22px;
    color: var(--dsw-alias-label-tertiary);
  }

  .cube-row {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
  }

  .cube {
    box-sizing: border-box;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 4px;
    padding: 20px 12px;
    border: 0.5px solid transparent;
    border-radius: var(--dsw-radius-xl);
    background: var(--dsw-alias-bg-module-platform);
    font-size: 14px;
    line-height: 22px;
    color: var(--dsw-alias-label-primary);
    cursor: pointer;
  }

  @media (hover: hover) {
    .cube:hover:not(.selected) {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  .cube.selected {
    background: var(--dsw-alias-appearance-selected-fill);
    border-color: var(--dsw-alias-appearance-selected-border);
  }

  /* 字号控件：72 宽步进器 + 外部单位。 */
  .control {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 8px;
  }

  .stepper {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 72px;
    height: 36px;
    border-radius: var(--dsw-radius-md);
    background: var(--dsw-alias-bg-module-platform);
  }

  .step-value {
    min-width: 18px;
    text-align: center;
    font-size: 14px;
    line-height: 22px;
    font-variant-numeric: tabular-nums;
    color: var(--dsw-alias-label-primary);
  }

  .unit {
    font-size: 14px;
    line-height: 22px;
    color: var(--dsw-alias-label-secondary);
  }

  /* 箭头列默认透明，悬停或聚焦时出现；数值始终居中。 */
  .arrows {
    position: absolute;
    right: 8px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    opacity: 0;
  }

  @media (hover: hover) {
    .stepper:hover .arrows {
      opacity: 1;
    }
  }

  .stepper:focus-within .arrows {
    opacity: 1;
  }

  .arrow {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 17px;
    height: 12px;
    padding: 0;
    border: none;
    border-radius: var(--dsw-radius-xs);
    background: color-mix(in srgb, var(--dsw-alias-bg-layer-1) 75%, transparent);
    color: var(--dsw-alias-label-primary);
    cursor: pointer;
  }

  @media (hover: hover) {
    .arrow:hover:not(:disabled) {
      background: var(--dsw-alias-bg-layer-1);
    }
  }

  .arrow:disabled {
    color: var(--dsw-alias-label-caption);
    cursor: default;
  }
</style>
