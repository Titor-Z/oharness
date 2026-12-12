<script lang="ts">
  import Modal from "@/lib/ui/modal/Modal.svelte";
  import Button from "@/lib/ui/button/Button.svelte";
  import type { PresetEntry } from "./presets.svelte.ts";

  /**
   * 「查看配置」弹窗：只读展示一条预设的声明文本。
   * 尺寸与内容面取自 dsh 的 AgentPresetSection（`.dialog { width: min(720px, 100%) }`、
   * 正文等宽 12px、面板底 `bg-module-platform`）。
   */
  interface Props {
    /** 要查看的预设。 */
    preset: PresetEntry;
    /** 关闭。 */
    onClose: () => void;
  }

  let { preset, onClose }: Props = $props();
</script>

<Modal width="min(720px, 100%)" labelledBy="preset-config-title" {onClose}>
  {#snippet title()}
    <span id="preset-config-title">查看配置 · {preset.name}</span>
  {/snippet}

  <pre class="code">{preset.config}</pre>

  {#snippet footer()}
    <Button variant="outline" onclick={onClose}>关闭</Button>
  {/snippet}
</Modal>

<style>
  .code {
    margin: 0;
    max-height: min(60vh, 520px);
    overflow: auto;
    padding: 14px 16px;
    border-radius: var(--dsw-radius-lg);
    background: var(--dsw-alias-bg-module-platform);
    color: var(--dsw-alias-label-primary);
    font-family: var(--dsh-font-family-code);
    font-size: 12px;
    line-height: 20px;
    white-space: pre;
  }
</style>
