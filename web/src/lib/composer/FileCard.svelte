<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import type { DraftAttachment } from "@/lib/composer/attachments.svelte.ts";

  /**
   * 草稿里的一份文件：类型图标、文件名、大小或上传进度，尾随移除按钮。
   */
  interface Props {
    /** 草稿附件。 */
    item: DraftAttachment;
    /** 移除这一行。 */
    onRemove: () => void;
    /** 重试失败的上传。 */
    onRetry: () => void;
    /** 查看文件内容。 */
    onOpen: () => void;
  }

  let { item, onRemove, onRetry, onOpen }: Props = $props();

  /** 文件名点后的扩展名，最多 8 个字符。 */
  const extension = $derived.by(() => {
    const dot = item.name.lastIndexOf(".");
    return dot > 0 ? item.name.slice(dot + 1).toUpperCase().slice(0, 8) : "";
  });

  /** 字节数的紧凑写法。 */
  const sizeText = $derived.by(() => {
    if (item.bytes < 1024) return `${item.bytes} B`;
    if (item.bytes < 1024 * 1024) return `${(item.bytes / 1024).toFixed(1)} KB`;
    return `${(item.bytes / 1024 / 1024).toFixed(1)} MB`;
  });

  /** 右侧说明：上传中显示进度，失败显示原因。 */
  const meta = $derived(
    item.status === "uploading"
      ? "上传中…"
      : item.status === "error"
        ? (item.error ?? "上传失败")
        : [extension, sizeText].filter((part) => part !== "").join(" "),
  );

  /** 进度条宽度。 */
  const progress = $derived(
    item.total <= 0 ? 0 : Math.min(1, item.loaded / item.total) * 100,
  );
</script>

<div class="card" class:failed={item.status === "error"} title={item.name}>
  <span class="icon" aria-hidden="true">
    {#if item.status === "uploading"}
      <Icon glyph="loading-outline" size={16} />
    {:else}
      <Icon glyph="plan-outline" size={16} />
    {/if}
  </span>
  {#if item.status === "error"}
    <button type="button" class="body" aria-label="重试上传" onclick={onRetry}>
      <span class="name">{item.name}</span>
      <span class="meta meta-failed">{meta}</span>
    </button>
  {:else}
    <button type="button" class="body" aria-label={`预览 ${item.name}`} onclick={onOpen}>
      <span class="name">{item.name}</span>
      <span class="meta">{meta}</span>
    </button>
  {/if}
  <button type="button" class="remove" aria-label="移除附件" onclick={onRemove}>
    <Icon glyph="close-outline" size={12} />
  </button>
  {#if item.status === "uploading"}
    <span class="track" aria-hidden="true"><span class="bar" style:width={`${progress}%`}></span></span>
  {/if}
</div>

<style>
  .card {
    position: relative;
    display: flex;
    align-items: center;
    gap: 8px;
    box-sizing: border-box;
    width: 240px;
    height: 64px;
    padding: 0 8px 0 10px;
    border: 0.5px solid var(--dsw-alias-border-l2);
    border-radius: var(--dsw-radius-lg);
    background: var(--dsw-alias-card-fill);
    color: var(--dsw-alias-label-primary);
    overflow: hidden;
  }

  .card.failed {
    border-color: var(--dsw-alias-state-error-primary);
  }

  .icon {
    display: inline-flex;
    flex: none;
    color: var(--dsw-alias-label-tertiary);
  }

  .body {
    display: flex;
    flex-direction: column;
    min-width: 0;
    gap: 2px;
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .name {
    overflow: hidden;
    font-size: 13px;
    line-height: 18px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta {
    overflow: hidden;
    color: var(--dsw-alias-label-tertiary);
    font-size: 11px;
    line-height: 16px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta-failed {
    color: var(--dsw-alias-state-error-primary);
  }

  .remove {
    display: grid;
    flex: none;
    place-items: center;
    width: 20px;
    height: 20px;
    margin-left: auto;
    padding: 0;
    border: 0;
    border-radius: 999px;
    background: transparent;
    color: var(--dsw-alias-label-tertiary);
    cursor: pointer;
  }

  .remove:hover {
    background: var(--dsw-alias-interactive-bg-hover);
  }

  .track {
    position: absolute;
    right: 0;
    bottom: 0;
    left: 0;
    height: 2px;
    background: var(--dsw-alias-border-l2);
  }

  .bar {
    display: block;
    height: 100%;
    background: var(--dsw-alias-button-primary-fill);
    transition: width 120ms linear;
  }
</style>
