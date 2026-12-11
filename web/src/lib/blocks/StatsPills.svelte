<script lang="ts">
  import { conversation } from "@/lib/conversation/conversation.svelte.ts";
  import { formatCacheHitPercent, formatTokens } from "@/lib/conversation/tokens";
  import Icon from "@/lib/ui/icons/Icon.svelte";

  /**
   * composer 下方的会话统计条。
   *
   * 结构与文案取自 dsh `ui-chat/StatsPills.tsx` 与 zh 字典：
   * - 活动片：仪表图标 + `{turns} 轮 {steps} 步`，有解码速度时再接 `{tps} tok/s`；
   * - 用量片：数据库图标 + `{total} tok`，再接 `缓存命中 {percent}%`；
   * - 两段之间是 `·`（`stats.counts` / `cacheHit` 的原样拼接）。
   *
   * 几何取自 `InputBar.module.css` 的 `.dock` 与 `StatsPills.module.css` 的 `.pill`：
   * 居中、间距 12、行高 22（20 行高 + 1 上下内边距）、pill `padding 1 8`、图标 14。
   */

  /** 会话累计里与展示相关的读数。 */
  const stats = $derived(conversation.session);

  /** 解码速度（tok/s）；没有耗时时为 null。 */
  const speed = $derived(stats.durationMs > 0 ? stats.output / (stats.durationMs / 1000) : null);

  /** 缓存命中率文案；没有输入时为 null。 */
  const cacheHit = $derived(formatCacheHitPercent(stats.cached, stats.input));

  /** 会话总 token。 */
  const total = $derived(stats.input + stats.output);

  /**
   * 解码速度文案：≥10 取整，否则保留一位小数（dsh `formatTokensPerSecond`）。
   * @param tps 每秒 token。
   */
  function formatSpeed(tps: number): string {
    return tps >= 10 ? String(Math.round(tps)) : String(Math.round(tps * 10) / 10);
  }
</script>

{#if stats.steps > 0}
  <div class="dock">
    <span class="pill">
      <Icon glyph="gauge-outline" size={14} />
      <span class="label">
        {stats.turns} 轮 {stats.steps} 步{#if speed !== null}<span class="sep" aria-hidden="true">·</span
          >{formatSpeed(speed)} tok/s{/if}
      </span>
    </span>
    {#if total > 0}
      <span class="pill">
        <Icon glyph="database-outline" size={14} />
        <span class="label">
          {formatTokens(total)} tok{#if cacheHit !== null}<span class="sep" aria-hidden="true">·</span>缓存命中
            {cacheHit}%{/if}
        </span>
      </span>
    {/if}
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
    font-size: calc(var(--dsh-content-font-size-secondary, 13px) - 1px);
    line-height: calc(20px + var(--dsh-content-font-delta-secondary, 0px));
  }

  .pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    box-sizing: border-box;
    max-width: 100%;
    padding: 1px 8px;
    border-radius: var(--dsw-radius-sm);
    color: var(--dsw-alias-label-tertiary);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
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
</style>
