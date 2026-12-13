<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import { isBottomModal, isTopModal, popModal, pushModal } from "./modalStack.ts";
  import { portal } from "@/lib/ui/portal.ts";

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

  /** 本层是否垫底：垫底的一层更实、叠上去的一层更透，避免两层玻璃糊成一片。 */
  let bottom = $state(false);

  $effect(() => {
    panel?.focus();
    const token = pushModal();
    bottom = isBottomModal(token);
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === "Escape" && isTopModal(token)) onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      popModal(token);
    };
  });
</script>

<div class="fixed inset-0 z-[1000] flex items-center justify-center" use:portal>
  <button type="button" class="mask absolute inset-0" aria-label="关闭" onclick={onClose}></button>

  <div
    bind:this={panel}
    class="panel glass-panel"
    class:bottom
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
  /*
   * 遮罩改成「微微透明的玻璃」：底色比 dsh 的 0.24 更淡，靠模糊把背后的界面压下去，
   * 这样面板再用半透明玻璃时，透上来的是被柔化的色块而不是刺眼的正文。
   */
  .mask {
    background: var(--modal-mask);
    -webkit-backdrop-filter: var(--modal-mask-blur);
    backdrop-filter: var(--modal-mask-blur);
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
     * 弹窗统一用玻璃：垫底那层不透明度更高（0.74 / 0.66），叠上去的那层更低
     * （0.60 / 0.52），靠边界与亮度差区分层级；文字仍然压在实色占比过半的底上，
     * 对比度不会被背后的正文拖垮。
     */
    border: 0.5px solid var(--modal-border);
    background: var(--modal-surface-stack);
    -webkit-backdrop-filter: var(--modal-blur);
    backdrop-filter: var(--modal-blur);
    box-shadow:
      var(--dsw-elevation-prominent),
      inset 0 0.5px 0 var(--modal-sheen);
  }

  .panel.bottom {
    background: var(--modal-surface);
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
