<script lang="ts">
  import DisclosureRow from "@/lib/ui/disclosure/DisclosureRow.svelte";
  import Markdown from "@/lib/markdown/Markdown.svelte";
  import { formatExactTokens, formatTokens } from "@/lib/conversation/tokens";
  import { reveal } from "@/lib/ui/motion/reveal.ts";
  import type { TurnMessage } from "@/lib/conversation/conversation.svelte.ts";

  /**
   * 压缩留痕卡：独立于对话消息的一张卡，折叠时一行摘要，点开看摘要正文与前后 token。
   * `running` 时表示正在压缩，只显示扫光标题，不可展开。
   */
  interface Props {
    /** 压缩留痕（`role: "compaction"`）；进行态不传。 */
    message?: TurnMessage;
    /** 是否正在压缩。 */
    running?: boolean;
  }

  let { message, running = false }: Props = $props();

  /** 展开态由读者控制，默认折叠。 */
  let expanded = $state(false);

  /** 正文去掉落盘用的包裹标签，其余前言与文件清单原样展示。 */
  const body = $derived(
    (message?.text ?? "")
      .replace(/^<compacted-summary>\s*/, "")
      .replace(/\s*<\/compacted-summary>\s*$/, ""),
  );

  /** 折叠摘要：有 token 读数就带压缩前后对比。 */
  const summary = $derived(
    message?.tokensBefore === undefined || message.tokensAfter === undefined
      ? "早期对话已摘要（点击展开）"
      : `早期对话已摘要 · ${formatTokens(message.tokensBefore)} → ${formatTokens(
          message.tokensAfter,
        )} tok`,
  );

  /** 展开后的元信息：精确 token 与缓存温度。 */
  const meta = $derived.by(() => {
    if (message === undefined) return "";
    const parts: string[] = [];
    if (message.tokensBefore !== undefined && message.tokensAfter !== undefined) {
      parts.push(
        `${formatExactTokens(message.tokensBefore)} → ${formatExactTokens(message.tokensAfter)} tok`,
      );
    }
    if (message.cache !== undefined && message.cache !== "") parts.push(`缓存 ${message.cache}`);
    return parts.join(" · ");
  });
</script>

<div class="root" use:reveal>
  <DisclosureRow
    icon="layers-outline"
    title={running ? "正在压缩上下文…" : "上下文已压缩"}
    open={running ? false : expanded}
    expandable={!running}
    {running}
    summary={running ? undefined : summary}
    onToggle={() => (expanded = !expanded)}
  >
    {#if !running && message !== undefined}
      <div class="body">
        {#if meta !== ""}
          <p class="meta">{meta}</p>
        {/if}
        <Markdown text={body} variant="compact" />
      </div>
    {/if}
  </DisclosureRow>
</div>

<style>
  /* 独立卡片：与上下对话拉开距离，避免被读成某一轮的过程行。 */
  .root {
    display: flex;
    flex-direction: column;
    width: 100%;
    min-width: 0;
    margin: 8px 0;
    padding: 8px 12px;
    border: 0.5px solid var(--dsw-alias-border-l2);
    border-radius: var(--dsw-radius-lg);
    background: var(--dsw-alias-card-fill);
  }

  /* 展开体缩进到标题下方：通用行是 16 图标盒 + 6 间距，故 22。 */
  .body {
    padding: 4px 0 0 calc(22px + var(--dsh-content-font-delta, 0px));
    min-width: 0;
  }

  .meta {
    margin: 0 0 4px;
    color: var(--dsw-alias-label-tertiary);
    font-size: calc(var(--dsh-content-font-size-secondary, 13px) - 1px);
    font-variant-numeric: tabular-nums;
    line-height: calc(20px + var(--dsh-content-font-delta, 0px));
  }
</style>
