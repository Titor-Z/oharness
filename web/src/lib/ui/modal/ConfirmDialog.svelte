<script lang="ts">
  import Modal from "@/lib/ui/modal/Modal.svelte";
  import Button from "@/lib/ui/button/Button.svelte";

  /**
   * 二次确认弹窗。结构照 dsh `ui-workspace/.../WorkspaceDialogs.tsx` 的删除分支：
   * 标题 + 说明文字 + 右下两个 outline 按钮（取消 / 危险动作），危险动作按钮单独染色。
   *
   * 不用浏览器原生 `confirm`：原生弹窗无法对齐 dsh 的材质、按钮与文案。
   */
  interface Props {
    /** 标题。 */
    title: string;
    /** 说明文案。 */
    description: string;
    /** 危险动作按钮文案。 */
    confirmLabel: string;
    /** 取消按钮文案。 */
    cancelLabel?: string;
    /** 是否正在执行；为真时两个按钮都禁用。 */
    pending?: boolean;
    /** 确认。 */
    onConfirm: () => void;
    /** 取消或关闭。 */
    onCancel: () => void;
  }

  let {
    title: heading,
    description,
    confirmLabel,
    cancelLabel = "取消",
    pending = false,
    onConfirm,
    onCancel,
  }: Props = $props();
</script>

<Modal width="min(420px, 100%)" labelledBy="confirm-dialog-title" onClose={onCancel}>
  {#snippet title()}
    {heading}
  {/snippet}

  {#snippet children()}
    <p class="desc" id="confirm-dialog-desc">{description}</p>
  {/snippet}

  {#snippet footer()}
    <Button variant="outline" disabled={pending} onclick={onCancel}>{cancelLabel}</Button>
    <Button
      variant="outline"
      class="text-danger"
      style="--dsh-button-outline-color: var(--color-danger)"
      disabled={pending}
      onclick={onConfirm}
    >
      {confirmLabel}
    </Button>
  {/snippet}
</Modal>

<style>
  .desc {
    margin: 0;
    font-size: 13px;
    line-height: 20px;
    color: var(--dsw-alias-label-secondary);
  }
</style>
