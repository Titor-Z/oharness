<script lang="ts">
  import "./segmented-tabs.css";

  /** 一个页签。 */
  export interface SegmentedTabItem {
    /** 取值。 */
    value: string;
    /** 显示文本。 */
    label: string;
    /** 页签自身 id。 */
    id: string;
    /** 所属面板 id。 */
    panelId: string;
  }

  /**
   * 等宽分段页签。规格见 ./segmented-tabs.spec.md（来源 ui-primitives/SegmentedTabs）。
   * 选中指示条按页签宽度滑动，方向键 / Home / End 切换并移动焦点。
   */
  interface Props {
    /** 有序页签，至少一项。 */
    items: readonly SegmentedTabItem[];
    /** 当前选中值。 */
    value: string;
    /** 选中变化。 */
    onChange: (value: string) => void;
    /** 页签列表的无障碍名称。 */
    label: string;
    /** sm 为 30px 页签、2px 内缩；md 为 34px、4px 内缩。 */
    size?: "sm" | "md";
    /** 附加类名。 */
    class?: string;
  }

  let { items, value, onChange, label, size = "md", class: className }: Props = $props();

  let root = $state<HTMLDivElement | null>(null);

  const selectedIndex = $derived(items.findIndex((item) => item.value === value));
  const inset = $derived(size === "sm" ? 2 : 4);
  const tabHeight = $derived(size === "sm" ? 30 : 34);

  /** 键盘切换：移动焦点并提交选中。 */
  function onKeyDown(event: KeyboardEvent, index: number): void {
    let next: number;
    switch (event.key) {
      case "ArrowLeft":
        next = (index + items.length - 1) % items.length;
        break;
      case "ArrowRight":
        next = (index + 1) % items.length;
        break;
      case "Home":
        next = 0;
        break;
      case "End":
        next = items.length - 1;
        break;
      default:
        return;
    }
    event.preventDefault();
    event.stopPropagation();
    const nextItem = items[next];
    if (root === null || nextItem === undefined) return;
    root.querySelectorAll<HTMLButtonElement>('[role="tab"]').item(next)?.focus();
    onChange(nextItem.value);
  }
</script>

<div
  bind:this={root}
  role="tablist"
  data-size={size}
  aria-label={label}
  class={[
    "tabs relative grid bg-bg-module-platform",
    size === "md" ? "p-1 rounded-lg" : "p-0.5 rounded-md",
    className,
  ]
    .filter(Boolean)
    .join(" ")}
>
  <span
    class="indicator absolute box-border border-[0.5px] border-border-l3 rounded-md bg-bg-layer-3 pointer-events-none transition-transform duration-[180ms] ease-[ease]"
    aria-hidden="true"
    style={`top:${inset}px;bottom:${inset}px;left:${inset}px;width:calc((100% - 2 * ${inset}px) / ${items.length});transform:translateX(${selectedIndex * 100}%)`}
  ></span>
  {#each items as item, index (item.value)}
    <button
      type="button"
      id={item.id}
      role="tab"
      class={[
        "tab relative justify-center px-3 rounded-md bg-transparent text-[14px]/[20px] text-label-secondary",
        "transition-colors duration-[180ms] ease-[ease]",
        "aria-selected:text-label-primary aria-selected:font-medium hover:text-label-primary",
      ].join(" ")}
      style={`height:${tabHeight}px`}
      aria-selected={value === item.value}
      aria-controls={item.panelId}
      tabindex={value === item.value ? 0 : -1}
      onclick={() => onChange(item.value)}
      onkeydown={(event) => onKeyDown(event, index)}
    >
      {item.label}
    </button>
  {/each}
</div>
