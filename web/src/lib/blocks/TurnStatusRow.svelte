<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";

  /**
   * 一轮结束后、过程行上方的过程壳。
   *
   * 几何取自 dsh `ui-chat/TurnProcessNodeView.module.css`：高 33、下内边距 8、
   * 底边 0.5px `--dsw-alias-border-l2`、tertiary 文字、14/24；
   * 文案与时长拼法取自 `message-chrome.ts` 的 `formatRunDuration`：≥60 秒出现「分」，
   * ≥1 小时出现「小时」，数字用等宽 tabular。没有可折叠内容时是纯文字，不出 chevron。
   */
  interface Props {
    /** 本轮耗时（ms）；没有耗时时只显示「已完成」。 */
    durationMs: number | null;
    /** 本轮是否被用户中断；中断时不显示耗时。 */
    cancelled?: boolean;
    /** 过程行是否可折叠。 */
    foldable: boolean;
    /** 当前是否展开。 */
    open: boolean;
    /** 切换展开态。 */
    onToggle: () => void;
  }

  let { durationMs, cancelled = false, foldable, open, onToggle }: Props = $props();

  /** 文案：「已中断」「已完成」或「已完成，用时 …」。 */
  const label = $derived(
    cancelled ? "已中断" : durationMs === null ? "已完成" : "已完成，用时 ",
  );

  /** 时长的数字/单位分段；中断的轮次没有完整耗时可报。 */
  const parts = $derived(durationParts(cancelled ? null : durationMs));

  /**
   * 把毫秒拆成数字与单位分段（dsh `formatRunDuration`）。
   * @param ms 耗时；null 表示没有。
   */
  function durationParts(ms: number | null): { text: string; numeric: boolean }[] {
    if (ms === null) return [];
    const total = Math.max(0, Math.floor(ms / 1000));
    const hours = Math.floor(total / 3600);
    const minutes = Math.floor(total / 60) % 60;
    const seconds = total % 60;
    const out: { text: string; numeric: boolean }[] = [];
    if (hours > 0) out.push({ text: String(hours), numeric: true }, { text: "小时", numeric: false });
    if (total >= 60) out.push({ text: String(minutes), numeric: true }, { text: "分", numeric: false });
    out.push({ text: String(seconds), numeric: true }, { text: "秒", numeric: false });
    return out;
  }
</script>

<button
  type="button"
  class="row"
  data-open={open || undefined}
  disabled={!foldable}
  aria-expanded={foldable ? open : undefined}
  onclick={() => foldable && onToggle()}
>
  <span class="label">
    {label}{#each parts as part}{#if part.numeric}<span class="duration">{part.text}</span
        >{:else}{part.text}{/if}{/each}
  </span>
  {#if foldable}
    <span class="chevron" class:flipped={open}><Icon glyph="chevron-down-outline" size={14} /></span>
  {/if}
</button>

<style>
  .row {
    display: flex;
    align-items: center;
    box-sizing: border-box;
    width: 100%;
    min-width: 0;
    height: calc(33px + var(--dsh-content-font-delta, 0px));
    padding: 0 0 8px;
    border: 0;
    border-bottom: 0.5px solid var(--dsw-alias-border-l2);
    background: transparent;
    color: var(--dsw-alias-label-tertiary);
    font-size: var(--dsh-content-font-size, 14px);
    font-family: inherit;
    text-align: left;
  }

  .row:disabled {
    cursor: default;
  }

  .label {
    min-width: 0;
  }

  .duration {
    font-variant-numeric: tabular-nums;
  }

  .chevron {
    display: inline-flex;
    align-items: center;
    margin-left: 4px;
    transition: transform 100ms ease;
  }

  .chevron.flipped {
    transform: rotate(180deg);
  }

  @media (prefers-reduced-motion: reduce) {
    .chevron {
      transition: none;
    }
  }
</style>
