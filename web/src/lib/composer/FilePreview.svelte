<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import { portal } from "@/lib/ui/portal.ts";
  import { AttachmentsClient } from "@/lib/api/attachmentsClient";
  import type { DraftAttachment } from "@/lib/composer/attachments.svelte.ts";

  /**
   * 草稿附件预览。
   *
   * 外壳照 dsh 的 `ImageLightbox`（`ui-primitives/src/client/ImageLightbox.tsx`）：
   * 满视口的 `z-index: 1000` 层、内层 40px 内边距的舞台、舞台下铺满的遮罩、
   * 右上角 20/20 的圆形关闭钮、图片最大 `min(100%, 1600px)` 且不放大。
   * 图片以外的类型 dsh 不预览，这里用同一套外壳装一张居中卡片（标题 + 正文），
   * 保证「图片是裸图、文本是卡片」不互相打架。
   *
   * 关闭路径：遮罩按下、Esc、关闭钮；打开时焦点落在关闭钮，卸载时还给打开它的元素。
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
  /** 关闭钮；打开时接管焦点。 */
  let closeButton = $state<HTMLButtonElement>();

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

  // 焦点交接：打开时记下是谁开的，关闭时还回去。
  let opener: HTMLElement | null = null;
  $effect(() => {
    if (item === null) return;
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    return () => {
      opener?.focus();
      opener = null;
    };
  });

  // 关闭钮就位后接管焦点。
  $effect(() => {
    if (item !== null) closeButton?.focus();
  });

  // Esc 关闭；照 dsh `ImageLightbox` 的捕获阶段监听。
  $effect(() => {
    if (item === null) return;
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      onClose();
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  });
</script>

{#if item !== null}
  <div class="backdrop" role="dialog" aria-modal="true" aria-label={item.name} use:portal>
    <div class="stage">
      <div class="mask" aria-hidden="true" onmousedown={onClose}></div>
      {#if isImage}
        <img class="image" src={item.previewUrl ?? ""} alt={item.name} />
      {:else}
        <section class="sheet">
          <header class="head">
            <span class="name" title={item.name}>{item.name}</span>
          </header>
          <div class="body">
            {#if item.status === "uploading"}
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
        </section>
      {/if}
      <button
        bind:this={closeButton}
        type="button"
        class="close"
        aria-label="关闭"
        onclick={onClose}
      >
        <Icon glyph="close-outline" size={16} />
      </button>
    </div>
  </div>
{/if}

<style>
  /* 满视口层：挡住背后的一切点击。 */
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 1000;
  }

  /* 舞台：图片与卡片的居中容器。 */
  .stage {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 40px;
  }

  /* 遮罩铺在内容与关闭钮之下。 */
  .mask {
    position: absolute;
    inset: 0;
    background: var(--modal-mask);
    -webkit-backdrop-filter: var(--modal-mask-blur);
    backdrop-filter: var(--modal-mask-blur);
  }

  /* 图片：裸图浮在遮罩上，尺寸上限照 dsh，小图不放大。 */
  .image {
    position: relative;
    max-width: min(100%, 1600px);
    max-height: 100%;
    border-radius: var(--dsw-radius-lg);
    background: var(--dsw-specific-input-major);
    object-fit: contain;
    box-shadow: var(--dsw-elevation-prominent);
  }

  /* 文本与其它类型的卡片：与图片同一舞台，改成一张可滚动的面板。 */
  .sheet {
    position: relative;
    display: flex;
    width: min(920px, 100%);
    max-height: 100%;
    flex-direction: column;
    overflow: hidden;
    border: 0.5px solid var(--modal-border);
    border-radius: var(--dsw-radius-panel);
    background: var(--modal-surface);
    -webkit-backdrop-filter: var(--modal-blur);
    backdrop-filter: var(--modal-blur);
    box-shadow:
      var(--dsw-elevation-prominent),
      inset 0 0.5px 0 var(--modal-sheen);
  }

  .head {
    display: flex;
    flex: none;
    align-items: center;
    gap: 8px;
    padding: 14px 20px 8px;
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--dsw-alias-label-primary);
    font-size: 14px;
    font-weight: 500;
    line-height: 20px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .body {
    min-height: 0;
    overflow: auto;
    padding: 0 20px 18px;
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

  /* 关闭钮：右上角 20/20、36px 圆、半透明底，压在遮罩上。 */
  .close {
    position: absolute;
    top: 20px;
    right: 20px;
    z-index: 1;
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border: 0.5px solid var(--dsw-alias-border-l2-darkmode-thin);
    border-radius: 999px;
    background: var(--dsw-specific-input-major);
    color: var(--dsw-alias-label-primary);
    cursor: pointer;
  }

  .close:focus-visible {
    outline: var(--dsw-focus-ring-width) solid
      var(--dsw-focus-ring-color, var(--dsw-alias-state-business-primary));
    outline-offset: 3px;
  }
</style>
