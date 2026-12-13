<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import FileCard from "@/lib/composer/FileCard.svelte";
  import type { DraftAttachment } from "@/lib/composer/attachments.svelte.ts";

  /**
   * 草稿附件条：图片走 64×64 缩略图，其它文件走卡片，横向滚动不换行。
   */
  interface Props {
    /** 草稿附件，按加入顺序。 */
    items: DraftAttachment[];
    /** 移除一条。 */
    onRemove: (key: string) => void;
    /** 重试失败的上传。 */
    onRetry: (key: string) => void;
    /** 查看文件内容。 */
    onOpen: (item: DraftAttachment) => void;
  }

  let { items, onRemove, onRetry, onOpen }: Props = $props();
</script>

<div class="rail">
  {#each items as item (item.key)}
    {#if item.previewUrl !== null}
      <div class="image" title={item.name}>
        <button
          type="button"
          class="image-open"
          aria-label={`预览 ${item.name}`}
          onclick={() => onOpen(item)}
        >
          <img src={item.previewUrl} alt={item.name} />
        </button>
        {#if item.status === "uploading"}
          <span class="image-progress" aria-hidden="true"></span>
        {/if}
        <button
          type="button"
          class="image-remove"
          aria-label="移除附件"
          onclick={() => onRemove(item.key)}
        >
          <Icon glyph="close-outline" size={12} />
        </button>
      </div>
    {:else}
      <FileCard
        {item}
        onRemove={() => onRemove(item.key)}
        onRetry={() => onRetry(item.key)}
        onOpen={() => onOpen(item)}
      />
    {/if}
  {/each}
</div>

<style>
  .rail {
    display: flex;
    gap: 8px;
    box-sizing: border-box;
    width: 100%;
    padding: 0 10px 2px;
    overflow-x: auto;
    overflow-y: hidden;
  }

  .image {
    position: relative;
    flex: none;
    width: 64px;
    height: 64px;
    border: 0.5px solid var(--dsw-alias-border-l2);
    border-radius: var(--dsw-radius-md);
    background: var(--dsw-alias-card-fill);
    overflow: hidden;
  }

  .image img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .image-open {
    display: block;
    width: 100%;
    height: 100%;
    padding: 0;
    border: 0;
    background: transparent;
    cursor: pointer;
  }

  .image-progress {
    position: absolute;
    inset: 0;
    background: rgba(0, 0, 0, 0.28);
  }

  .image-remove {
    position: absolute;
    top: 4px;
    right: 4px;
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    padding: 0;
    border: 0;
    border-radius: 999px;
    background: rgba(0, 0, 0, 0.48);
    color: #fff;
    cursor: pointer;
  }
</style>
