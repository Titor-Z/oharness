<script lang="ts">
  import DisclosureRow from "@/lib/ui/disclosure/DisclosureRow.svelte";
  import Markdown from "@/lib/markdown/Markdown.svelte";
  import { reasoningSummary, reasoningText } from "@/lib/conversation/reasoning";
  import { reveal } from "@/lib/ui/motion/reveal.ts";

  /**
   * 思考（推理）折叠行。
   *
   * 结构与数值照 dsh `ui-chat/src/client/chat/ReasoningRow.tsx` 与 `ReasoningRow.module.css`：
   * 折叠态高 `24px + delta`，标题「思考」走通用过程行；摘要 preview 由策略的
   * `settledReasoningPreview` 控制（流式中恒显示），展开体 `padding: 4px 0 4px calc(22px + delta)`，
   * 正文用 compact 口径的 Markdown。
   */
  interface Props {
    /** 原始思考文本。 */
    text: string;
    /** 是否还在流式增长。 */
    running: boolean;
    /** 已结束的思考行是否预览首行（来自「工作步骤展示」档位）。 */
    previewSettled: boolean;
  }

  let { text, running, previewSettled }: Props = $props();

  /** 展开态由读者控制，默认折叠。 */
  let expanded = $state(false);

  /** 裁剪掉的签名文本不渲染。 */
  const body = $derived(reasoningText(text));

  /** 摘要只在流式中或策略允许时出现。 */
  const summary = $derived.by(() => {
    if (!running && !previewSettled) return undefined;
    const line = reasoningSummary(body, running);
    return line === "" ? undefined : line;
  });
</script>

{#if body !== "" || running}
  <div class="root" data-variant="think" data-state={running ? "running" : "ok"} use:reveal>
    <DisclosureRow
      icon="think-outline"
      title="思考"
      open={expanded}
      expandable
      running={running}
      {summary}
      onToggle={() => (expanded = !expanded)}
    >
      <div class="think-body">
        <Markdown text={body} variant="compact" />
      </div>
    </DisclosureRow>
  </div>
{/if}

<style>
  .root {
    display: flex;
    flex-direction: column;
    width: 100%;
    min-width: 0;
  }

  /* 展开体缩进到标题下方：通用行是 16 图标盒 + 6 间距，故 22。 */
  .think-body {
    padding: 4px 0 4px calc(22px + var(--dsh-content-font-delta, 0px));
    min-width: 0;
  }
</style>
