<script lang="ts">
  import Modal from "@/lib/ui/modal/Modal.svelte";
  import { AttachmentsClient } from "@/lib/api/attachmentsClient";
  import type { DraftAttachment } from "@/lib/composer/attachments.svelte.ts";

  /**
   * 草稿附件预览：图片直接显示，文本类按纯文本展示，其它类型给出说明。
   */
  interface Props {
    /** 要预览的附件；null 时不渲染。 */
    item: DraftAttachment | null;
    /** 关闭。 */
    onClose: () => void;
  }

  let { item, onClose }: Props = $props();

  /** 文本预览的字符上限，避免一次渲染几十 MB。 */
  const TEXT_LIMIT = 200_000;

  /** 按扩展名判断是否按文本展示。 */
  const TEXT_EXTENSIONS = new Set([
    "txt", "log", "md", "markdown", "csv", "tsv", "json", "jsonl", "yaml", "yml",
    "toml", "ini", "conf", "xml", "html", "htm", "css", "js", "mjs", "cjs", "ts",
    "tsx", "jsx", "svelte", "vue", "rs", "py", "go", "java", "c", "h", "cpp", "hpp",
    "sh", "bash", "zsh", "sql", "gitignore",
  ]);

  /** 文本内容；未加载时为 null。 */
  let text = $state<string | null>(null);
  /** 读取失败文案。 */
  let error = $state<string | null>(null);
  /** 是否正在读取。 */
  let loading = $state(false);

  /** 扩展名小写。 */
  const extension = $derived.by(() => {
    const dot = (item?.name ?? "").lastIndexOf(".");
    return dot > 0 ? (item?.name ?? "").slice(dot + 1).toLowerCase() : "";
  });

  /** 是否按图片展示：草稿期用本地预览地址。 */
  const isImage = $derived(item?.previewUrl !== null && item?.previewUrl !== undefined);
  /** 是否按文本展示。 */
  const isText = $derived(TEXT_EXTENSIONS.has(extension));
  /** 是否已截断。 */
  const truncated = $derived(text !== null && text.length > TEXT_LIMIT);

  $effect(() => {
    const current = item;
    text = null;
    error = null;
    loading = false;
    if (current === null || current.id === "" || current.previewUrl !== null) return;
    if (!TEXT_EXTENSIONS.has(extension)) return;
    const controller = new AbortController();
    loading = true;
    void new AttachmentsClient()
      .text(current.id, current.name)
      .then((body) => {
        if (!controller.signal.aborted) text = body;
      })
      .catch((reason: unknown) => {
        if (!controller.signal.aborted) {
          error = reason instanceof Error ? reason.message : String(reason);
        }
      })
      .finally(() => {
        if (!controller.signal.aborted) loading = false;
      });
    return () => controller.abort();
  });
</script>

{#if item !== null}
  <Modal
    width="min(920px, calc(100vw - 48px))"
    labelledBy="attachment-preview-title"
    onClose={onClose}
  >
    {#snippet title()}
      <span class="heading" id="attachment-preview-title">{item.name}</span>
    {/snippet}

    {#snippet children()}
      <div class="preview">
        {#if isImage}
          <img class="image" src={item.previewUrl ?? ""} alt={item.name} />
        {:else if item.status === "uploading"}
          <p class="hint">上传完成后可预览。</p>
        {:else if isText}
          {#if loading}
            <p class="hint">正在读取…</p>
          {:else if error !== null}
            <p class="hint error">{error}</p>
          {:else if text !== null}
            <pre class="text">{truncated ? text.slice(0, TEXT_LIMIT) : text}</pre>
            {#if truncated}
              <p class="hint">内容过长，只显示前 {TEXT_LIMIT.toLocaleString()} 个字符</p>
            {/if}
          {/if}
        {:else}
          <p class="hint">
            此类型暂不支持预览。文件已上传，发送后模型可用 read 工具按路径读取。
          </p>
        {/if}
      </div>
    {/snippet}
  </Modal>
{/if}

<style>
  .heading {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .preview {
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-height: min(70vh, 640px);
    min-height: 0;
    overflow: auto;
  }

  .image {
    display: block;
    max-width: 100%;
    max-height: min(70vh, 640px);
    margin: 0 auto;
    border-radius: var(--dsw-radius-md);
    object-fit: contain;
  }

  .text {
    margin: 0;
    padding: 12px 14px;
    border: 0.5px solid var(--dsw-alias-border-l2);
    border-radius: var(--dsw-radius-md);
    background: var(--dsw-alias-bg-layer-1);
    color: var(--dsw-alias-label-primary);
    font-family: var(--dsh-mono-font, ui-monospace, SFMono-Regular, Menlo, monospace);
    font-size: 12px;
    line-height: 18px;
    white-space: pre-wrap;
    word-break: break-word;
  }

  .hint {
    margin: 0;
    color: var(--dsw-alias-label-tertiary);
    font-size: 13px;
    line-height: 20px;
  }

  .hint.error {
    color: var(--dsw-alias-state-error-primary);
  }
</style>
