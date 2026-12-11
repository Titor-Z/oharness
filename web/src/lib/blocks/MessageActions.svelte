<script lang="ts">
  import { formatMessageClock } from "@/lib/conversation/clock";
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import type { Snippet } from "svelte";

  /**
   * 消息行 footer：时钟 + 复制（+ 由调用方塞进来的尾部内容）。
   *
   * 几何取自 dsh `ui-chat/MessageIconActions.module.css`：
   * 行高 28、图标间距 8、按钮 28×28、图标 15（`clock="end"` 时 16）、
   * 时钟 13px tertiary；用户侧时钟在左（`padding-right 12`），助手侧在右。
   */
  interface Props {
    /** 复制按钮写入的纯文本。 */
    text: string;
    /** 该消息的本地时间（epoch ms）。 */
    time: number;
    /** 时钟放在图标之前（用户）还是之后（助手）。 */
    clock: "start" | "end";
    /** 在复制与分支之间插入赞/踩两个按钮（助手消息）。 */
    feedback?: boolean;
    /** 图标簇末尾的附加内容（用量、时间等）。 */
    children?: Snippet;
  }

  let { text, time, clock, feedback = false, children }: Props = $props();

  /** 是否处于「已复制」的一秒提示窗口。 */
  let copied = $state(false);
  let revert: ReturnType<typeof setTimeout> | undefined;

  /** 写剪贴板；权限不可用时退回选区复制。 */
  async function copy(): Promise<boolean> {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      const area = document.createElement("textarea");
      area.value = text;
      area.setAttribute("readonly", "");
      area.style.position = "fixed";
      area.style.opacity = "0";
      document.body.append(area);
      area.select();
      const ok = document.execCommand("copy");
      area.remove();
      return ok;
    }
  }

  /** 点击复制：成功后把图标换成对勾，一段时间后复位。 */
  async function onClick(): Promise<void> {
    if ((await copy()) === false) return;
    copied = true;
    clearTimeout(revert);
    revert = setTimeout(() => (copied = false), 1600);
  }

  $effect(() => () => clearTimeout(revert));
</script>

<div class="actions" data-clock={clock}>
  {#if clock === "start"}
    <span class="time-start">{formatMessageClock(time)}</span>
  {/if}
  <button type="button" class="action" aria-label={copied ? "复制成功" : "复制"} onclick={onClick}>
    <Icon glyph={copied ? "check-outline" : "copy-outline"} />
  </button>
  {#if feedback}
    <button type="button" class="action" aria-label="好的回答">
      <Icon glyph="like-outline" />
    </button>
    <button type="button" class="action" aria-label="有问题的回答">
      <Icon glyph="dislike-outline" />
    </button>
    <button type="button" class="action" aria-label="在新对话中分支">
      <Icon glyph="branch-outline" />
    </button>
  {/if}
  {#if clock === "end"}
    <span class="end-info">{@render children?.()}</span>
  {/if}
</div>

<style>
  .actions {
    display: flex;
    align-items: center;
    gap: 8px;
    height: calc(28px + var(--dsh-content-font-delta, 0px));
  }

  .time-start {
    padding-right: 12px;
    color: var(--dsw-alias-label-tertiary);
    font-size: var(--dsh-content-font-size-secondary, 13px);
    line-height: calc(24px + var(--dsh-content-font-delta, 0px));
    white-space: nowrap;
  }

  .end-info {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    margin-left: 8px;
    color: var(--dsw-alias-label-tertiary);
  }

  .action {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: calc(28px + var(--dsh-content-font-delta, 0px));
    height: calc(28px + var(--dsh-content-font-delta, 0px));
    padding: 6px;
    border: none;
    border-radius: var(--dsw-radius-sm);
    background: transparent;
    color: var(--dsw-alias-label-tertiary);
    cursor: pointer;
  }

  /* 图标跟随正文字号增量。 */
  .action :global(svg) {
    width: calc(15px + var(--dsh-content-font-delta, 0px));
    height: calc(15px + var(--dsh-content-font-delta, 0px));
  }

  .actions[data-clock="end"] .action :global(svg) {
    flex: none;
    width: calc(16px + var(--dsh-content-font-delta, 0px));
    height: calc(16px + var(--dsh-content-font-delta, 0px));
  }

  @media (hover: hover) {
    .action:hover {
      background: var(--dsw-alias-interactive-bg-hover);
      color: var(--dsw-alias-label-secondary);
    }
  }
</style>
