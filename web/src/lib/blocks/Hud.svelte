<script lang="ts">
  import { onMount } from "svelte";
  import { conversation } from "@/lib/conversation/conversation.svelte.ts";
  import { formatCacheHitPercent, formatExactTokens, formatTokens } from "@/lib/conversation/tokens";
  import { sessions } from "@/lib/conversation/sessions.svelte.ts";
  import { models } from "@/lib/settings/models.svelte.ts";
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import ContextMeter from "@/lib/blocks/ContextMeter.svelte";

  /**
   * HUD：composer 下方那一条读数栏（对应 dsh `InputBar.module.css` 的 `.dock`）。
   * 三组：活动（轮数/步数/解码速度）、用量（总 token/缓存命中）、上下文占用环。
   *
   * 结构与文案取自 dsh `ui-chat/StatsPills.tsx` 与 zh 字典：
   * - 活动片：仪表图标 + `{turns} 轮 {steps} 步`，有解码速度时再接 `{tps} tok/s`；
   * - 用量片：数据库图标 + `{total} tok`，再接 `缓存命中 {percent}%`；
   * - 两段之间是 `·`（`stats.counts` / `cacheHit` 的原样拼接）。
   * 点任一片在上方展开对应弹窗（`stats.dialog.*` 与 `message.turnUsage.*`），
   * 弹窗皮肤照 `stat-dialog.module.css`：标题行 + 细分隔线 + 两列读数。
   *
   * 几何取自 `InputBar.module.css` 的 `.dock` 与 `StatsPills.module.css` 的 `.pill`：
   * 居中、间距 12、行高 22（20 行高 + 1 上下内边距）、pill `padding 1 8`、图标 14。
   */

  /** 当前展开的弹窗；null 表示都收起（同一时刻最多一个）。 */
  let open = $state<"activity" | "usage" | null>(null);

  /** 统计条根元素；用于判定点击是否落在触发器与弹窗之外。 */
  let root: HTMLDivElement | undefined = $state();

  /** 会话累计里与展示相关的读数。 */
  const stats = $derived(conversation.session);

  /** 解码速度（tok/s）：dsh `formatTokensPerSecond(decodeTokens / decodeMs)`。 */
  const speed = $derived(stats.decodeMs > 0 ? stats.decodeTokens / (stats.decodeMs / 1000) : null);

  /** 首 token 平均延迟（ms）；没有步数记录时为 null。 */
  const ttftMs = $derived(stats.ttftSteps > 0 ? stats.ttftMs / stats.ttftSteps : null);

  /** 弹窗里是否有计时类明细；旧日志没有 `timing` 时只留标题行与轮次步数。 */
  const hasTimedReadings = $derived(
    stats.llmMs > 0 || stats.toolMs > 0 || ttftMs !== null || speed !== null,
  );

  /** 缓存命中率文案；没有输入时为 null。 */
  const cacheHit = $derived(formatCacheHitPercent(stats.cached, stats.input));

  /** 会话总 token。 */
  const total = $derived(stats.input + stats.output);

  /** 未命中缓存的输入 token。 */
  const uncached = $derived(Math.max(0, stats.input - stats.cached));

  /** 轮数与步数文案（dsh `stats.counts`）。 */
  const counts = $derived(`${stats.turns} 轮 ${stats.steps} 步`);

  /** 当前会话用的模型；没有会话时用新会话默认（与 composer 的模型 chip 同一套查找顺序）。 */
  const activeModel = $derived.by(() => {
    const row =
      sessions.pending ??
      sessions.active.find((item) => item.id === sessions.currentId) ??
      sessions.archived.find((item) => item.id === sessions.currentId) ??
      null;
    return row === null
      ? models.defaultModel
      : (models.models.find((item) => item.provider === row.provider && item.id === row.model) ??
          models.defaultModel);
  });

  /** 上下文窗口；模型未知时为 0（表盘不渲染）。 */
  const contextWindow = $derived(activeModel?.contextWindow ?? 0);

  onMount(() => {
    void models.load();
  });

  /** 外部点击与 Esc 收起弹窗；触发器与弹窗都在根元素内，点自己交给 onclick 翻转。 */
  $effect(() => {
    if (open === null) return;
    const onPointerDown = (event: PointerEvent): void => {
      if (root?.contains(event.target as Node) !== true) open = null;
    };
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === "Escape") open = null;
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKey);
    };
  });

  /**
   * 解码速度文案：≥10 取整，否则保留一位小数（dsh `formatTokensPerSecond`）。
   * @param tps 每秒 token。
   */
  function formatSpeed(tps: number): string {
    return tps >= 10 ? String(Math.round(tps)) : String(Math.round(tps * 10) / 10);
  }

  /**
   * 紧凑时长：不足一分钟写 `{seconds}秒`（一位小数），再往上写 `{minutes}分{seconds}秒`
   * （dsh `formatDuration`）。
   * @param ms 毫秒。
   */
  function formatDuration(ms: number): string {
    const seconds = ms / 1000;
    if (seconds < 60) return `${Math.round(seconds * 10) / 10}秒`;
    const whole = Math.round(seconds);
    return `${Math.floor(whole / 60)}分${whole % 60}秒`;
  }

  /**
   * 翻转一个弹窗。
   * @param id 弹窗标识。
   */
  function toggle(id: "activity" | "usage"): void {
    open = open === id ? null : id;
  }
</script>

{#if stats.steps > 0}
  <div class="dock" bind:this={root}>
    <span class="anchor">
      <button
        type="button"
        class="pill"
        aria-haspopup="dialog"
        aria-expanded={open === "activity"}
        aria-label={counts}
        onclick={() => toggle("activity")}
      >
        <Icon glyph="gauge-outline" size={14} />
        <span class="label">
          {counts}{#if speed !== null}<span class="sep" aria-hidden="true">·</span>{formatSpeed(speed)} tok/s{/if}
        </span>
      </button>
      {#if open === "activity"}
        <div class="panel glass-surface stat-panel" role="dialog" aria-label="会话统计">
          <div class="stat-panel-title">
            <span class="stat-panel-title-label">
              <Icon glyph="gauge-outline" size={14} />
              会话统计
            </span>
            <span class="stat-panel-title-value">{counts}</span>
          </div>
          {#if hasTimedReadings}
            <div class="stat-panel-rule" aria-hidden="true"></div>
            <dl class="stat-panel-details">
              {#if stats.llmMs > 0}
                <dt>模型用时</dt>
                <dd>{formatDuration(stats.llmMs)}</dd>
              {/if}
              {#if stats.toolMs > 0}
                <dt>工具调用用时</dt>
                <dd>{formatDuration(stats.toolMs)}</dd>
              {/if}
              {#if ttftMs !== null}
                <dt>首 token 平均（TTFT）</dt>
                <dd>{formatDuration(ttftMs)}</dd>
              {/if}
              {#if speed !== null}
                <dt>输出速度（TPS）</dt>
                <dd>{formatSpeed(speed)} tok/s</dd>
              {/if}
            </dl>
          {/if}
        </div>
      {/if}
    </span>
    {#if total > 0}
      <span class="anchor">
        <button
          type="button"
          class="pill"
          aria-haspopup="dialog"
          aria-expanded={open === "usage"}
          aria-label={`${formatTokens(total)} tok`}
          onclick={() => toggle("usage")}
        >
          <Icon glyph="database-outline" size={14} />
          <span class="label">
            {formatTokens(total)} tok{#if cacheHit !== null}<span class="sep" aria-hidden="true">·</span>缓存命中 {cacheHit}%{/if}
          </span>
        </button>
        {#if open === "usage"}
          <div class="panel glass-surface stat-panel" role="dialog" aria-label="Token 用量">
            <div class="stat-panel-title">
              <span class="stat-panel-title-label">
                <Icon glyph="database-outline" size={14} />
                Token 用量
              </span>
              <span class="stat-panel-title-value">{formatExactTokens(total)} tok</span>
            </div>
            <div class="stat-panel-rule" aria-hidden="true"></div>
            <dl class="stat-panel-details">
              {#if cacheHit !== null}
                <dt>缓存命中</dt>
                <dd>{cacheHit}%</dd>
              {/if}
              <dt>未缓存输入</dt>
              <dd>{formatExactTokens(uncached)}</dd>
              <dt>缓存读取</dt>
              <dd>{formatExactTokens(stats.cached)}</dd>
              <dt>输出</dt>
              <dd>{formatExactTokens(stats.output)}</dd>
            </dl>
          </div>
        {/if}
      </span>
    {/if}
    <ContextMeter context={conversation.context} {contextWindow} />
  </div>
{/if}

<style>
  .dock {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
    max-width: 100%;
    min-height: calc(22px + var(--dsh-content-font-delta-secondary, 0px));
    padding-top: 4px;
    padding-bottom: 4px;
    font-size: calc(var(--dsh-content-font-size-secondary, 13px) - 1px);
    line-height: calc(20px + var(--dsh-content-font-delta-secondary, 0px));
  }

  /* 弹窗的定位基准。 */
  .anchor {
    position: relative;
    display: inline-flex;
    min-width: 0;
  }

  .pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    box-sizing: border-box;
    max-width: 100%;
    padding: 1px 8px;
    border: 0;
    border-radius: var(--dsw-radius-sm);
    background: transparent;
    color: var(--dsw-alias-label-tertiary);
    font: inherit;
    font-variant-numeric: tabular-nums;
    line-height: inherit;
    white-space: nowrap;
  }

  /* 只有能开弹窗的那片才有悬停与指针反馈（dsh `button.pill`）。 */
  .pill[aria-haspopup] {
    cursor: pointer;
  }

  .pill[aria-expanded="true"] {
    background: var(--dsw-alias-interactive-bg-hover);
    color: var(--dsw-alias-label-secondary);
  }

  @media (hover: hover) {
    .pill[aria-haspopup]:hover {
      background: var(--dsw-alias-interactive-bg-hover);
      color: var(--dsw-alias-label-secondary);
    }
  }

  .label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .sep {
    margin: 0 6px;
    color: var(--dsw-alias-separator-primary);
  }

  /* 弹窗：照 `stat-dialog.module.css` 的 `.panel`，皮肤取共享的 `.stat-panel`。 */
  .panel {
    position: absolute;
    bottom: calc(100% + 8px);
    left: 0;
    z-index: 30;
    width: max-content;
    min-width: min(300px, calc(100vw - 24px));
    max-width: min(440px, calc(100vw - 24px));
    padding: 16px;
    line-height: 18px;
  }
</style>
