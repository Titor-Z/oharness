<script lang="ts">
  /**
   * 列宽拖拽手柄。规格同 dsh 的 AppFrame .handle：
   * 8px 命中区、左偏移 4px 骑在列的边界上、col-resize 光标。
   */
  interface Props {
    /** 手柄所在的横坐标（px）。 */
    left: number;
    /** 开始拖拽。 */
    onStart: () => void;
    /** 拖拽位移。 */
    onDrag: (deltaX: number) => void;
    /** 结束拖拽。 */
    onEnd: () => void;
  }

  let { left, onStart, onDrag, onEnd }: Props = $props();

  let startX = 0;

  /** 按下即捕获指针，之后按位移回调。 */
  function onPointerDown(event: PointerEvent): void {
    startX = event.clientX;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    onStart();
  }

  /** 位移换算成列宽变化。 */
  function onPointerMove(event: PointerEvent): void {
    if (!(event.currentTarget as HTMLElement).hasPointerCapture(event.pointerId)) return;
    onDrag(event.clientX - startX);
  }

  /** 释放指针并结束拖拽。 */
  function onPointerUp(event: PointerEvent): void {
    (event.currentTarget as HTMLElement).releasePointerCapture(event.pointerId);
    onEnd();
  }
</script>

<div
  role="separator"
  aria-orientation="vertical"
  class="absolute inset-y-0 z-11 w-2 -ml-1 cursor-col-resize touch-none"
  style={`left:${left}px`}
  onpointerdown={onPointerDown}
  onpointermove={onPointerMove}
  onpointerup={onPointerUp}
></div>
