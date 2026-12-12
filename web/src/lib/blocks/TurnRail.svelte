<script lang="ts">
  /**
   * 会话书签栏：贴在聊天区右边的定距刻度尺，每轮一枚短杠，悬停/聚焦出一张预览卡。
   *
   * 几何照 dsh 的 `ui-chat/chat/TurnNavigator`：28px 宽、垂直居中、
   * `max-height: min(100% - 64px, 420px)` 超出后栏内滚动，两端 24px 渐隐；
   * 刻度 20×2、`scaleX(0.6)` → 悬停 `0.9` → 当前轮 `1`。
   * 与 dsh 的差异只有一处：预览卡不是实心底板，改用 `.glass-surface`
   * （液态玻璃，见 `docs/spec/liquid-glass.md`）。
   */

  /** 一枚书签：一轮的编号、用户原话与回复摘要。 */
  interface RailItem {
    /** 轮的序号，同时用作定位锚点。 */
    turn: number;
    /** 用户原话（已折叠空白并截断）。 */
    prompt: string;
    /** 该轮最后一段非空回复，没有回复时为空串。 */
    response: string;
  }

  interface Props {
    /** 全部书签。 */
    items: RailItem[];
    /** 当前所在轮；无命中时为 null。 */
    activeTurn: number | null;
    /** 点击书签：跳到该轮。 */
    onJump: (turn: number) => void;
  }

  let { items, activeTurn, onJump }: Props = $props();

  /** 预览卡的 id，供 `aria-describedby` 指过去。 */
  const previewId = `turn-preview-${Math.random().toString(36).slice(2, 9)}`;

  /** 定位上下文（整个刻度尺盒子）。 */
  let frame = $state<HTMLElement | null>(null);

  /** 刻度尺自己的滚动盒，用来判断两端是否还有内容。 */
  let scroller = $state<HTMLElement | null>(null);

  /** 当前悬停（或键盘聚焦）的轮；null 表示不显示预览卡。 */
  let hovering = $state<number | null>(null);

  /** 预览卡的中线（相对 frame 的 px），由被指向的刻度实时量出。 */
  let center = $state(0);

  /** 上方 / 下方是否还能滚动，决定哪一端要渐隐。 */
  let moreAbove = $state(false);
  let moreBelow = $state(false);

  /** 当前展示的预览卡内容。 */
  const shown = $derived(hovering === null ? null : (items.find((item) => item.turn === hovering) ?? null));

  /** 按刻度与 frame 的位置换算预览卡中线；滚轮不移动卡片（同 dsh）。 */
  function showPreview(turn: number, event: Event): void {
    const target = event.currentTarget;
    if (!(target instanceof HTMLElement) || frame === null) return;
    const mark = target.getBoundingClientRect();
    const box = frame.getBoundingClientRect();
    center = mark.top + mark.height / 2 - box.top;
    hovering = turn;
  }

  /** 刷新两端的渐隐状态。 */
  function updateFades(): void {
    if (scroller === null) return;
    moreAbove = scroller.scrollTop > 1;
    moreBelow = scroller.scrollTop < scroller.scrollHeight - scroller.clientHeight - 1;
  }

  $effect(() => {
    if (scroller === null) return;
    updateFades();
    const observer = new ResizeObserver(() => updateFades());
    observer.observe(scroller);
    return () => observer.disconnect();
  });
</script>

{#if items.length >= 2}
  <div class="rail-slot">
    <nav class="rail-frame" aria-label="会话书签" bind:this={frame}>
      <div
        class="rail-scroller"
        class:rail-fade-top={moreAbove}
        class:rail-fade-bottom={moreBelow}
        bind:this={scroller}
        onscroll={updateFades}
      >
        <div class="rail-marks">
          {#each items as item (item.turn)}
            <button
              type="button"
              class="rail-mark"
              class:rail-previewing={hovering === item.turn}
              class:rail-current={item.turn === activeTurn}
              aria-label={`跳到第 ${item.turn + 1} 轮`}
              aria-current={item.turn === activeTurn ? "true" : undefined}
              aria-describedby={hovering === item.turn ? previewId : undefined}
              onpointerenter={(event) => showPreview(item.turn, event)}
              onpointerleave={() => (hovering = null)}
              onfocus={(event) => showPreview(item.turn, event)}
              onblur={() => (hovering = null)}
              onclick={() => onJump(item.turn)}
            ></button>
          {/each}
        </div>
      </div>

      {#if shown !== null}
        <div
          id={previewId}
          role="tooltip"
          class="rail-preview glass-surface"
          style={`--preview-center:${center}px`}
        >
          <div class="rail-prompt">{shown.prompt}</div>
          {#if shown.response !== ""}
            <div class="rail-response">{shown.response}</div>
          {/if}
        </div>
      {/if}
    </nav>
  </div>
{/if}

<style>
  /* 只让刻度尺收事件，其余浮层区域穿透，正文照常可点。 */
  .rail-slot {
    position: absolute;
    inset: 0;
    z-index: 7;
    pointer-events: none;
  }

  .rail-frame {
    position: absolute;
    top: 50%;
    right: 12px;
    width: 28px;
    max-height: min(calc(100% - 64px), 420px);
    padding: 6px 0;
    box-sizing: border-box;
    contain: layout;
    pointer-events: auto;
    transform: translateY(-50%);
  }

  .rail-scroller {
    position: relative;
    max-height: inherit;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: none;
  }

  .rail-scroller::-webkit-scrollbar {
    display: none;
  }

  /* 两端还有内容时的 24px 渐隐，长度同 dsh。 */
  .rail-fade-top {
    mask-image: linear-gradient(to bottom, transparent 0, #000 24px, #000 100%);
  }

  .rail-fade-bottom {
    mask-image: linear-gradient(to bottom, #000 0, #000 calc(100% - 24px), transparent 100%);
  }

  .rail-fade-top.rail-fade-bottom {
    mask-image: linear-gradient(
      to bottom,
      transparent 0,
      #000 24px,
      #000 calc(100% - 24px),
      transparent 100%
    );
  }

  .rail-marks {
    position: relative;
  }

  .rail-mark {
    position: relative;
    display: block;
    width: 100%;
    height: 10px;
    padding: 0;
    border: 0;
    border-radius: 8px;
    background: transparent;
    cursor: pointer;
  }

  .rail-mark::before {
    content: "";
    position: absolute;
    top: 50%;
    left: 0;
    width: 20px;
    height: 2px;
    border-radius: 2px;
    background: var(--dsw-alias-border-l4);
    transform: translateY(-50%) scaleX(0.6);
    transform-origin: left center;
    transition:
      transform 140ms ease,
      background-color 140ms ease;
  }

  .rail-mark.rail-previewing::before {
    transform: translateY(-50%) scaleX(0.9);
    background: var(--dsw-alias-label-tertiary);
  }

  .rail-mark.rail-current::before {
    transform: translateY(-50%) scaleX(1);
    background: var(--dsw-alias-label-primary);
  }

  /* 键盘焦点压过两种悬停态，用品牌色 + 内描边环保证在正文上看得见。 */
  .rail-mark:focus-visible {
    outline: none;
  }

  .rail-mark:focus-visible::before {
    transform: translateY(-50%) scaleX(1);
    background: var(--dsw-focus-ring-color, var(--dsw-alias-state-business-primary));
  }

  .rail-mark:focus-visible::after {
    content: "";
    position: absolute;
    inset: 0 auto 0 0;
    width: 20px;
    border-radius: inherit;
    outline: 1px solid var(--dsw-focus-ring-color, var(--dsw-alias-state-business-primary));
    outline-offset: -1px;
  }

  /*
   * 预览卡：材质全部交给 `.glass-surface`（液态玻璃，唯一来源在 app.css），
   * 这里只管定位、圆角、内边距与排版。卡片浮在实心正文上，不属于玻璃叠玻璃。
   */
  .rail-preview {
    position: absolute;
    top: clamp(0px, calc(var(--preview-center) - 50px), calc(100% - 100px));
    right: calc(100% + 10px);
    box-sizing: border-box;
    width: min(300px, calc(100cqw - 120px));
    max-height: 100px;
    overflow: hidden;
    padding: 10px 12px;
    border-radius: var(--dsw-radius-lg);
    color: var(--dsw-alias-label-primary);
    pointer-events: none;
    animation: turn-preview-enter 120ms ease-out;
    transition: top 140ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }

  .rail-prompt,
  .rail-response {
    display: -webkit-box;
    overflow: hidden;
    -webkit-box-orient: vertical;
  }

  .rail-prompt {
    font-size: 13px;
    font-weight: 500;
    line-height: 18px;
    line-clamp: 1;
    -webkit-line-clamp: 1;
  }

  .rail-response {
    margin-top: 4px;
    color: var(--dsw-alias-label-caption);
    font-size: 12px;
    line-height: 16px;
    line-clamp: 3;
    -webkit-line-clamp: 3;
  }

  @keyframes turn-preview-enter {
    from {
      opacity: 0;
      transform: translateX(-4px);
    }

    to {
      opacity: 1;
      transform: translateX(0);
    }
  }

  /* 窄窗收掉整栏，同 dsh 的 900px 断点。 */
  @container (max-width: 900px) {
    .rail-frame {
      display: none;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .rail-mark::before,
    .rail-preview {
      transition: none;
      animation: none;
    }
  }
</style>
