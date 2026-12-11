<script lang="ts">
  import "@/lib/markdown/markdown.css";
  import "@/lib/markdown/code-block.css";
  import { renderMarkdown } from "@/lib/markdown/render";

  /**
   * Markdown 正文。样式表拷自 dsh `MarkdownText.module.css`（根类 `.md`）与
   * `CodeBlock.module.css`（类名前缀 `cb-`）。
   *
   * 流式期间每来一段增量就整段重解析；dsh 的增量解析留到后面单独一步。
   */
  interface Props {
    /** markdown 原文。 */
    text: string;
    /** 正文口径：`body` 是回答正文，`compact` 是过程行里的紧凑正文（思考块用）。 */
    variant?: "body" | "compact";
  }

  let { text, variant = "body" }: Props = $props();

  const html = $derived(renderMarkdown(text));
  /** 复制成功后的复位定时器，组件销毁时清掉。 */
  let revert: ReturnType<typeof setTimeout> | undefined;

  /**
   * 处理代码块的复制按钮：写剪贴板并把文案换成「复制成功」，1.5 秒后复位。
   * 代码原文放在 `data-code` 里（URL 编码），避免随文本变化重新绑定监听。
   */
  async function onClick(event: MouseEvent): Promise<void> {
    const button = (event.target as HTMLElement).closest<HTMLButtonElement>(".cb-copy");
    if (button === null) return;

    if (await copy(decodeURIComponent(button.dataset.code ?? "")) === false) return;
    button.textContent = button.dataset.done ?? "";
    clearTimeout(revert);
    revert = setTimeout(() => {
      button.textContent = button.dataset.idle ?? "";
    }, 1500);
  }

  /**
   * 写剪贴板。优先异步 API，权限不可用时退回选区复制。
   * @returns 是否写入成功。
   */
  async function copy(text: string): Promise<boolean> {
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

  $effect(() => () => clearTimeout(revert));
</script>

<!-- 事件委托在根节点：代码块是 HTML 字符串，按钮不参与 Svelte 的绑定。 -->
<div class={variant === "compact" ? "md md-compact" : "md"} onclick={onClick} role="presentation">{@html html}</div>
