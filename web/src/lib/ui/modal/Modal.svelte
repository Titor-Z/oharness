<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "@/lib/ui/icons/Icon.svelte";

  /**
   * 模态层：满视口遮罩 + 居中面板。
   * 遮罩与面板材质取自 dsh 的 Modal / SettingsRoot：遮罩 `bg-mask-1` + `--dsw-mask-blur`，
   * 面板 `radius-panel` + `elevation-prominent` + `bg-layer-2`。
   * 关闭路径：遮罩点击、Esc、调用方自己的关闭钮。
   */
  interface Props {
    /** 面板宽度（CSS 值），默认 min(720px, 100%)。 */
    width?: string;
    /** 无障碍标题元素 id。 */
    labelledBy: string;
    /** 关闭回调。 */
    onClose: () => void;
    /** 标题。 */
    title?: Snippet;
    /** 头部右侧内容（关闭钮之前）。 */
    actions?: Snippet;
    /** 面板内容。 */
    children?: Snippet;
    /** 底部内容。 */
    footer?: Snippet;
  }

  let {
    width = "min(720px, 100%)",
    labelledBy,
    onClose,
    title,
    actions,
    children,
    footer,
  }: Props = $props();

  let panel: HTMLDivElement | undefined = $state();

  $effect(() => {
    panel?.focus();
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });
</script>

<div class="fixed inset-0 z-[1000] flex items-center justify-center">
  <button type="button" class="mask absolute inset-0" aria-label="关闭" onclick={onClose}></button>

  <div
    bind:this={panel}
    class="panel"
    role="dialog"
    aria-modal="true"
    aria-labelledby={labelledBy}
    tabindex="-1"
    style={`width:${width}`}
  >
    <div class="head">
      <h2 id={labelledBy} class="title">{@render title?.()}</h2>
      <div class="actions">{@render actions?.()}</div>
      <button type="button" class="close" aria-label="关闭" onclick={onClose}>
        <Icon glyph="close-outline" size={16} />
      </button>
    </div>
    <div class="body">{@render children?.()}</div>
    {#if footer}
      <div class="foot">{@render footer()}</div>
    {/if}
  </div>
</div>

<style>
  .mask {
    background: var(--dsw-alias-bg-mask-1);
    backdrop-filter: var(--dsw-mask-blur);
    cursor: default;
  }

  .panel {
    position: relative;
    display: flex;
    max-height: calc(100vh - 48px);
    flex-direction: column;
    overflow: hidden;
    border-radius: var(--dsw-radius-panel);
    /*
     * 对话框不能用半透明底：它下面是一层 `rgba(0,0,0,0.24)` 遮罩，不是页面白底。
     * 白色 0.68 混上被遮罩压暗的背景会算出 rgb(233,234,234) 的灰，`backdrop-filter`
     * 还会把遮罩的黑一起模糊成雾。所以对话框保持不透明（同 dsh 的 bg-layer-2），
     * 玻璃质感只留给浮在内容上的小卡片（菜单、下拉）。
     */
    border: 0.5px solid var(--dsw-alias-border-l1);
    background: var(--dsw-alias-bg-layer-2);
    box-shadow: var(--dsw-elevation-prominent);
  }

  .panel:focus {
    outline: none;
  }

  .head {
    display: flex;
    flex: none;
    align-items: center;
    gap: 8px;
    padding: 18px 14px 8px 20px;
  }

  .title {
    flex: 1;
    min-width: 0;
    margin: 0;
    overflow: hidden;
    font-size: 16px;
    font-weight: 500;
    line-height: 24px;
    color: var(--dsw-alias-label-primary);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .actions {
    display: flex;
    flex: none;
    align-items: center;
    gap: 8px;
  }

  .close {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: none;
    border-radius: var(--dsw-radius-sm);
    background: transparent;
    color: var(--dsw-alias-label-primary);
    cursor: pointer;
  }

  @media (hover: hover) {
    .close:hover {
      background-color: var(--dsw-alias-interactive-bg-hover);
    }
  }

  .body {
    min-height: 0;
    overflow-y: auto;
    padding: 0 20px 16px;
  }

  .foot {
    display: flex;
    flex: none;
    justify-content: flex-end;
    gap: 8px;
    padding: 0 20px 18px;
  }
</style>
