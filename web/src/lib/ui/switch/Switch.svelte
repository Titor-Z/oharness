<script lang="ts">
  import "./switch.css";

  /**
   * 两态开关。规格见 ./switch.spec.md（来源 ui-primitives/Switch）。
   * 外观只读 aria-checked，避免视觉状态与无障碍状态不一致。
   */
  interface Props {
    /** 当前状态，完全受控。 */
    checked: boolean;
    /** 请求切换到下一状态。 */
    onChange: (next: boolean) => void;
    /** 无障碍名称。 */
    label: string;
    /** 是否禁用。 */
    disabled?: boolean;
    /** 悬停说明，通常是锁定原因。 */
    title?: string;
    /** 附加类名。 */
    class?: string;
  }

  let { checked, onChange, label, disabled = false, title, class: className }: Props = $props();
</script>

<button
  type="button"
  role="switch"
  aria-checked={checked}
  aria-label={label}
  {title}
  {disabled}
  class={[
    "switch relative box-border flex-none w-9 h-5 p-0.5 border-0 rounded-full corner-round cursor-pointer bg-border-l3",
    "aria-checked:bg-brand-primary disabled:cursor-default disabled:opacity-50",
    className,
  ]
    .filter(Boolean)
    .join(" ")}
  onclick={() => onChange(!checked)}
>
  <span
    class="thumb block size-4 rounded-full corner-round bg-label-primary-foreground transition-transform duration-[120ms] ease-[ease]"
  ></span>
</button>
