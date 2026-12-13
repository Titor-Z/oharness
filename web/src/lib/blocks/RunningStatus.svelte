<script lang="ts">
  import TextShimmer from "@/lib/ui/text-shimmer/TextShimmer.svelte";

  /**
   * 运行中的尾巴：蓝色「深度求索中，用时 …」。
   *
   * 结构与数值照 dsh `ui-chat/src/client/chat/RunningStatus.tsx` 与
   * `ChatView.module.css` 的 `.running`：行高 28、字号比正文小 2、左侧 14px 鲸鱼图标、
   * 上方 0.5px 分隔线（绝对定位在 28px 槽位之上，显隐不改高度）。
   */
  interface Props {
    /** 本轮起始时刻（ms）；没有时只显示「深度求索中」。 */
    startTime: number | null;
  }

  let { startTime }: Props = $props();

  /** 当前时刻，每秒刷新一次驱动计时。 */
  let now = $state(Date.now());

  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });

  /** 文案：带上钳到 1 秒起的耗时。 */
  const label = $derived(
    startTime === null ? "深度求索中" : `深度求索中，用时 ${elapsed(startTime, now)}`,
  );

  /** 鲸鱼尾巴的静态路径，取自 dsh `RunningWhaleTail.tsx`。 */
  const REST_PATH =
    "M8.844 13.742C8.967 12.328 8.45 10.4 8.45 9.65C8.45 8.94 8.88 8.43 9.6 8.43C11.285 8.43 12.106 8.281 12.685 8.104C13.71 7.791 14.585 6.768 15.055 5.945C15.137 5.803 14.99 5.641 14.829 5.671C13.829 5.86 12.828 5.376 11.827 4.978C10.659 4.514 9.491 4.707 8.935 4.876C8.805 4.915 8.658 4.819 8.636 4.686C8.468 3.643 7.405 2.615 5.498 2.238C4.54 2.048 3.748 1.574 3.347 1.202C3.252 1.113 3.088 1.125 3.03 1.242C2.628 2.059 2.168 3.82 5.248 6.115C5.82 6.494 6.31 6.785 6.574 7.637C6.72 8.104 6.157 9.168 6.061 9.368C5.157 11.27 5.089 12.19 4.926 13.742";

  /**
   * 耗时文案，与 `TurnStatusRow` 的分段规则一致。
   * @param start 起始时刻。
   * @param at 当前时刻。
   */
  function elapsed(start: number, at: number): string {
    const total = Math.floor(Math.max(1000, at - start) / 1000);
    const minutes = Math.floor(total / 60) % 60;
    const seconds = total % 60;
    if (total >= 3600) return `${Math.floor(total / 3600)}小时${minutes}分`;
    return total >= 60 ? `${minutes}分${seconds}秒` : `${seconds}秒`;
  }
</script>

<div class="running" data-chat-running>
  <span class="divider" aria-hidden="true"></span>
  <span class="content">
    <span class="icon" aria-hidden="true">
      <svg width="100%" height="100%" viewBox="0 0 16 16" fill="none">
        <path d={REST_PATH} stroke="currentColor" stroke-width={1} />
      </svg>
    </span>
    <TextShimmer active text={label}>{label}</TextShimmer>
  </span>
</div>

<style>
  .running {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    --dsw-alias-label-shimmer: var(--dsw-alias-label-deep-diving-shimmer);
    color: var(--dsw-alias-label-deep-diving);
    font-size: calc(var(--dsh-content-font-size, 14px) - 2px);
    line-height: calc(22px + var(--dsh-content-font-delta, 0px));
    user-select: none;
  }

  /* 画在状态行上方的 28px 槽位里，显隐不改变尾部高度。 */
  .divider {
    position: absolute;
    top: -4px;
    left: 0;
    right: 0;
    height: 0.5px;
    background: color-mix(in srgb, var(--dsw-alias-border-l1) 75%, var(--dsw-alias-border-l2));
    pointer-events: none;
  }

  .content {
    display: inline-flex;
    align-items: center;
    min-width: 0;
    gap: 6px;
    margin-top: 4px;
    height: calc(28px + var(--dsh-content-font-delta, 0px));
  }

  .icon {
    display: inline-flex;
    flex: none;
    width: calc(14px + var(--dsh-content-font-delta, 0px));
    height: calc(14px + var(--dsh-content-font-delta, 0px));
  }
</style>
