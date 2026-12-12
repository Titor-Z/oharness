<script lang="ts">
  import { formatTokens } from "@/lib/conversation/tokens";
  import type { ContextUsage } from "@/lib/api/events";
  import { StatDialog } from "@/lib/blocks/statDialog.svelte";

  /**
   * HUD 右侧的上下文占用表：14px 环 + 百分比，点开是上下文构成面板。
   *
   * 几何与配色取自 dsh `ui-conversation/ContextMeter.tsx` 与 `ContextMeter.module.css`：
   * 环 viewBox 14、线宽 2、半径 5.5、从 12 点方向起画；轨道 `border-l3`、进度 `label-tertiary`。
   * 面板 264 宽、padding 12、12/20 字号，标题行 + 4px 分段条 + 三行读数；
   * 分段与色块用 `chart-system` / `chart-tools` / `chart-messages`。
   * dsh 在拿不到用量或窗口容量时整块不渲染，这里保持一致。
   */
  interface Props {
    /** 最后一步的上下文构成；为 null 时整块不渲染。 */
    context: ContextUsage | null;
    /** 当前模型的上下文窗口；未知时传 0。 */
    contextWindow: number;
  }

  let { context, contextWindow }: Props = $props();

  /** 环半径（dsh `RADIUS`）。 */
  const RADIUS = 5.5;
  /** 环周长，用来换算描边长度。 */
  const CIRCUMFERENCE = 2 * Math.PI * RADIUS;

  /** 是否展开构成面板。 */
  const dialog = new StatDialog();

  /** 占用百分比；容量未知时为 null。 */
  const percent = $derived(
    context !== null && contextWindow > 0
      ? Math.min(100, Math.round((context.used / contextWindow) * 100))
      : null,
  );

  /** 三段构成是否可用；旧日志只有总量时面板不列三段。 */
  const hasBreakdown = $derived(
    context !== null && context.system + context.tools + context.messages > 0,
  );

  /** 三段构成；合计为 0 时不分段，只画整条（dsh 的 `parts` 回退）。 */
  const parts = $derived.by(() => {
    if (context === null) return [];
    const total = context.system + context.tools + context.messages;
    if (total === 0 || percent === null) return [{ key: "total", tone: "", width: percent ?? 0 }];
    return [
      { key: "system", tone: "system", width: (percent * context.system) / total },
      { key: "tools", tone: "tools", width: (percent * context.tools) / total },
      { key: "messages", tone: "messages", width: (percent * context.messages) / total },
    ].filter((part) => part.width > 0);
  });

  /** 外部点击与 Esc 收起面板；触发器与面板都是本座位自己的。 */
  $effect(() => dialog.watch());
</script>

{#if percent !== null && context !== null}
  <span class="meter" bind:this={dialog.root}>
    <button
      type="button"
      class="trigger"
      aria-label={`上下文已用 ${percent}%`}
      aria-haspopup="dialog"
      aria-expanded={dialog.open}
      onclick={() => dialog.toggle()}
    >
      <svg viewBox="0 0 14 14" width="14" height="14" aria-hidden="true">
        <circle class="track" cx="7" cy="7" r={RADIUS} />
        <circle
          class="fill"
          cx="7"
          cy="7"
          r={RADIUS}
          stroke-dasharray={`${(CIRCUMFERENCE * percent) / 100} ${CIRCUMFERENCE}`}
          transform="rotate(-90 7 7)"
        />
      </svg>
      <span>{percent}%</span>
    </button>
    {#if dialog.open}
      <div
        class="panel glass-surface stat-panel"
        role="dialog"
        aria-label="上下文已用"
        bind:this={dialog.panel}
      >
        <div class="head">
          <span class="headline">上下文已用</span>
          <span class="percent">{percent}%</span>
          <span class="figures">
            ~{formatTokens(context.used)} / {formatTokens(contextWindow)}
          </span>
        </div>
        <div class="bar">
          {#each parts as part (part.key)}
            <div class="segment {part.tone}" style={`width: ${part.width}%`}></div>
          {/each}
        </div>
        <dl class="rows">
          {#if hasBreakdown}
            <div class="row">
              <dt><span class="swatch system" aria-hidden="true"></span>系统提示词</dt>
              <dd>~{formatTokens(context.system)}</dd>
            </div>
            <div class="row">
              <dt><span class="swatch tools" aria-hidden="true"></span>工具定义</dt>
              <dd>~{formatTokens(context.tools)}</dd>
            </div>
            <div class="row">
              <dt><span class="swatch messages" aria-hidden="true"></span>对话消息</dt>
              <dd>~{formatTokens(context.messages)}</dd>
            </div>
          {/if}
        </dl>
      </div>
    {/if}
  </span>
{/if}

<style>
  /* 触发器与面板的共用定位基准。 */
  .meter {
    position: relative;
    display: inline-flex;
    flex: none;
  }

  .trigger {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex: none;
    padding: 1px 8px;
    border: 0;
    border-radius: var(--dsw-radius-sm);
    background: transparent;
    color: var(--dsw-alias-label-tertiary);
    font-family: inherit;
    font-size: calc(var(--dsh-content-font-size-secondary, 13px) - 1px);
    font-weight: 400;
    font-variant-numeric: tabular-nums;
    line-height: calc(20px + var(--dsh-content-font-delta-secondary, 0px));
    white-space: nowrap;
    cursor: pointer;
  }

  .trigger[aria-expanded="true"] {
    background: var(--dsw-alias-interactive-bg-hover);
    color: var(--dsw-alias-label-secondary);
  }

  @media (hover: hover) {
    .trigger:hover {
      background: var(--dsw-alias-interactive-bg-hover);
      color: var(--dsw-alias-label-secondary);
    }
  }

  .track {
    fill: none;
    stroke: var(--dsw-alias-border-l3);
    stroke-width: 2;
  }

  .fill {
    fill: none;
    stroke: var(--dsw-alias-label-tertiary);
    stroke-width: 2;
    stroke-linecap: round;
  }

  /* 面板：照 `ContextMeter.module.css` 的 `.panel`，皮肤取共享的 `.stat-panel`。 */
  .panel {
    position: absolute;
    bottom: calc(100% + 8px);
    right: 0;
    z-index: 30;
    width: min(264px, calc(100vw - 24px));
    padding: 12px;
    line-height: 20px;
  }

  .head {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .headline {
    color: var(--dsw-alias-label-tertiary);
  }

  .percent {
    color: var(--dsw-alias-label-primary);
    font-weight: 500;
  }

  .figures {
    margin-left: auto;
    color: var(--dsw-alias-label-primary);
    font-weight: 500;
    font-variant-numeric: tabular-nums;
  }

  .bar {
    display: flex;
    gap: 1px;
    margin: 10px 0 12px;
    height: 4px;
    border-radius: 999px;
    corner-shape: round;
    background: var(--dsw-alias-interactive-bg-hover);
    overflow: hidden;
  }

  .segment {
    flex: none;
    min-width: 2px;
    height: 100%;
    border-radius: 1px;
    background: var(--meter-tint, var(--dsw-alias-label-tertiary));
  }

  .system {
    --meter-tint: var(--dsw-alias-chart-system);
  }

  .tools {
    --meter-tint: var(--dsw-alias-chart-tools);
  }

  .messages {
    --meter-tint: var(--dsw-alias-chart-messages);
  }

  .rows {
    margin: 0;
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 2px 0;
  }

  .row dt {
    color: var(--dsw-alias-label-secondary);
  }

  .row dd {
    margin: 0;
    color: var(--dsw-alias-label-primary);
    font-variant-numeric: tabular-nums;
  }

  .swatch {
    display: inline-block;
    margin-right: 6px;
    width: 8px;
    height: 8px;
    border-radius: 2px;
    background: var(--meter-tint);
    vertical-align: baseline;
  }
</style>
