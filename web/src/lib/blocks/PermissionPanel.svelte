<script lang="ts">
  import CheckMark from "@/lib/ui/icons/CheckMark.svelte";
  import ComposerPanel from "@/lib/blocks/ComposerPanel.svelte";
  import ConfirmDialog from "@/lib/ui/modal/ConfirmDialog.svelte";
  import { sessions } from "@/lib/conversation/sessions.svelte.ts";
  import {
    POLICY_OPTIONS,
    permission,
    type PolicyChoice,
  } from "@/lib/settings/permission.svelte.ts";

  /**
   * 卡片内的权限面板。
   *
   * 三档里「完全权限」开沙箱外的口子，因此仍走一次二次确认。
   */
  interface Props {
    /** 选完、取消或确认后回到输入框。 */
    onDone: () => void;
  }

  let { onDone }: Props = $props();

  /** 高亮下标。 */
  let active = $state(0);
  /** 待确认的完全权限。 */
  let confirming = $state(false);

  /** 当前会话摘要。 */
  const current = $derived(
    sessions.pending ??
      sessions.active.find((item) => item.id === sessions.currentId) ??
      sessions.archived.find((item) => item.id === sessions.currentId) ??
      null,
  );

  /** 界面显示的策略：会话自己的优先，没有会话时用新会话默认。 */
  const shown = $derived(current?.policy || permission.current);

  /** 确认当前高亮档。 */
  function pick(): void {
    const option = POLICY_OPTIONS[active];
    if (option === undefined) {
      onDone();
      return;
    }
    choose(option.id);
  }

  /**
   * 选一档：完全权限先确认，其余立即生效。
   * @param id 策略机器值。
   */
  function choose(id: PolicyChoice): void {
    if (id === shown) {
      onDone();
      return;
    }
    if (id === "full-access") {
      confirming = true;
      return;
    }
    void apply(id);
  }

  /**
   * 落点：有会话改会话，空态改默认。
   * @param id 策略机器值。
   */
  async function apply(id: PolicyChoice): Promise<void> {
    onDone();
    if (current === null) {
      await permission.set(id);
      return;
    }
    await sessions.switchPolicy(current.id, id);
  }
</script>

<ComposerPanel
  title="选择权限"
  count={POLICY_OPTIONS.length}
  {active}
  onMove={(index) => (active = index)}
  onPick={pick}
  onCancel={onDone}
>
  {#each POLICY_OPTIONS as option, index (option.id)}
    {@const selected = option.id === shown}
    <button
      type="button"
      class="row"
      class:active={index === active}
      class:selected
      role="option"
      aria-selected={index === active}
      onmouseenter={() => (active = index)}
      onclick={() => choose(option.id)}
    >
      <span class="text">
        <span class="name">{option.label}</span>
        <span class="hint">{option.hint}</span>
      </span>
      {#if selected}
        <span class="mark" aria-hidden="true">
          <CheckMark />
        </span>
      {/if}
    </button>
  {/each}
</ComposerPanel>

{#if confirming}
  <ConfirmDialog
    title="启用完全权限"
    description="完全权限不设沙箱：模型可以读写任意路径，并执行任意命令。仅在你信任本次任务时使用。"
    confirmLabel="启用"
    onConfirm={() => {
      confirming = false;
      void apply("full-access");
    }}
    onCancel={() => (confirming = false)}
  />
{/if}

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 6px 10px;
    border: 0;
    border-radius: var(--dsw-radius-md);
    background: transparent;
    color: var(--dsw-alias-label-primary);
    cursor: pointer;
    text-align: left;
  }

  .row.active {
    background: var(--dsw-alias-interactive-bg-hover);
  }
  /* 当前选中行：名称与行尾对勾同用品牌色；说明文字保持 caption 色。 */
  .row.selected .name {
    color: var(--dsw-alias-state-business-primary);
    font-weight: 500;
  }

  .text {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .name {
    font-size: 13px;
    line-height: 20px;
  }

  .hint {
    font-size: 11px;
    line-height: 16px;
    color: var(--dsw-alias-label-caption);
  }
  /* 当前选中项的对勾用品牌色，浅暗主题都指向同一个语义变量。 */
  .mark {
    display: inline-flex;
    flex: none;
    color: var(--dsw-alias-state-business-primary);
  }
</style>
