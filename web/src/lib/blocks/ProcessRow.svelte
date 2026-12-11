<script lang="ts">
  import DisclosureRow from "@/lib/ui/disclosure/DisclosureRow.svelte";
  import type { IconGlyph } from "@/lib/ui/icons/artwork.ts";
  import type { TurnToolCall } from "@/lib/conversation/conversation.svelte.ts";
  import { reveal } from "@/lib/ui/motion/reveal.ts";

  /**
   * 过程行里的一条工具调用。
   *
   * 结构照 dsh `ui-chat/src/client/chat/CommandStatusRow.tsx` 与 `.module.css`：
   * 标题是「正在…/已…」的短句，折叠态紧跟一条摘要（命令原文或文件路径），
   * 展开体是 `max-height: 260px` 的等宽正文块（背景 `--dsw-alias-markdown-code-block`）。
   * 文案取自 dsh `locale.ts` 的 `message.stepProcess.*`。
   */
  interface Props {
    /** 工具调用。 */
    call: TurnToolCall;
  }

  let { call }: Props = $props();

  /** 展开态由读者控制，默认折叠。 */
  let expanded = $state(false);

  /** 工具名到「进行中 / 已完成」文案与图标的映射；未知工具回落到通用文案。 */
  const SHAPES: Readonly<Record<string, { running: string; done: string; icon: IconGlyph }>> = {
    bash: { running: "正在运行命令", done: "执行了命令", icon: "api-outline" },
    read: { running: "正在读取文件", done: "已读取文件", icon: "eye-outline" },
    edit: { running: "正在编辑文件", done: "修改了文件", icon: "edit-outline" },
    write: { running: "正在写入文件", done: "已写入文件", icon: "save-outline" },
  };

  /** 当前工具的形状；未知工具用通用文案。 */
  const shape = $derived(
    SHAPES[call.name] ?? {
      running: "正在调用工具",
      done: "已调用工具",
      icon: "ellipsis-outline" as IconGlyph,
    },
  );

  /** 标题按运行态取词。 */
  const title = $derived(call.running ? shape.running : shape.done);

  /** 折叠摘要：命令原文或调用参数里的路径。 */
  const summary = $derived(describe(call));

  /** 展开体：结果正文；空结果不提供展开。 */
  const body = $derived(call.output.trim() === "" ? null : call.output);

  /**
   * 摘要取参数里最像「定位」的那个字段。
   * @param call 工具调用。
   */
  function describe(call: TurnToolCall): string {
    const args = parseArguments(call.arguments);
    const command = args.command;
    if (typeof command === "string") return command;
    const path = args.path ?? args.file_path ?? args.filePath;
    if (typeof path === "string") return path;
    return "";
  }

  /** 参数是 JSON 文本，坏数据当成空对象。 */
  function parseArguments(text: string): Record<string, unknown> {
    try {
      return JSON.parse(text) as Record<string, unknown>;
    } catch {
      return {};
    }
  }
</script>

<div class="root" data-state={call.running ? "running" : call.isError ? "error" : "ok"} use:reveal>
  <DisclosureRow
    icon={shape.icon}
    {title}
    open={expanded && body !== null}
    expandable={body !== null}
    running={call.running}
    error={call.isError}
    summary={summary}
    onToggle={() => (expanded = !expanded)}
  >
    {#if body !== null}
      <pre class="body" class:error={call.isError}>{body}</pre>
    {/if}
  </DisclosureRow>
</div>

<style>
  .root {
    display: flex;
    flex-direction: column;
    width: 100%;
    min-width: 0;
  }

  /* 正文块：dsh 的 CommandStatusRow `.body`，缩进到标题下方 4px。 */
  .body {
    max-height: 260px;
    margin: 4px 0 4px 4px;
    padding: 12px 16px;
    overflow: auto;
    border: 0.5px solid var(--dsw-alias-border-l1);
    border-radius: var(--dsw-radius-lg);
    background: var(--dsw-alias-markdown-code-block);
    color: var(--dsw-alias-label-primary);
    font: var(--dsw-font-markdown-code-block-small);
    white-space: pre-wrap;
  }

  .body.error {
    color: var(--dsw-alias-state-error-primary);
  }
</style>
