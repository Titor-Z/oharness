<script lang="ts">
  import Icon from "../icons/Icon.svelte";
  import "./state-dot.css";

  /**
   * 状态点。规格见 ./state-dot.spec.md（来源 ui-primitives/StateDot）。
   * done / warning / error / idle 画一个 6px 实心点；ongoing 画一个持续旋转的加载环。
   */
  type State = "done" | "warning" | "ongoing" | "error" | "idle";

  interface Props {
    /** 要显示的状态。 */
    state: State;
    /** 外径像素；ongoing 默认 14，实心点默认 10。 */
    size?: number;
    /** 形态：dot 为实心点，step 为流程节点（done 时显示对勾）。 */
    appearance?: "dot" | "step";
    /** 附加类名。 */
    class?: string;
  }

  let { state: dotState, size, appearance = "dot", class: className }: Props = $props();

  const edge = $derived(size ?? (dotState === "ongoing" ? 14 : 10));

  /** 加载环的尺寸与描边都由外径推导，保持 dsh 的 24 单位比例。 */
  const spinnerStyle = $derived(
    `width:${edge}px;height:${edge}px;--dsh-state-dot-stroke:${edge / 12}px;--dsh-state-dot-inset:${edge / 16}px`,
  );

  let spinnerRoot = $state<HTMLSpanElement | null>(null);

  // 同一屏上的多个加载环共享相位：用负延迟对齐到 1.5s 周期内的当前位置。
  $effect(() => {
    if (dotState !== "ongoing" || spinnerRoot === null) return;
    const period = 1500;
    spinnerRoot.style.setProperty("--dsh-state-dot-phase", `${-((performance.now() % period))}ms`);
  });
</script>

{#if dotState === "ongoing"}
  <span
    bind:this={spinnerRoot}
    class={["spinner", className].filter(Boolean).join(" ")}
    data-state="ongoing"
    style={spinnerStyle}
    aria-hidden="true"
  >
    <span class="spinnerTrack"></span>
    <span class="spinnerRotor">
      <span class="spinnerClip" data-side="left"><span class="spinnerArc"></span></span>
      <span class="spinnerClip" data-side="right"><span class="spinnerArc"></span></span>
    </span>
  </span>
{:else}
  <span
    class={[appearance === "step" ? "step" : "dot", className].filter(Boolean).join(" ")}
    data-state={dotState}
    style={`width:${edge}px;height:${edge}px`}
    aria-hidden="true"
  >
    {#if appearance === "step" && dotState === "done"}
      <Icon glyph="check-outline" size={edge - 2} />
    {/if}
  </span>
{/if}
