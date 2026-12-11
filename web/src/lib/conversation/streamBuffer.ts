/**
 * 流式增量合并器。
 *
 * 桥每 40–80ms 推一段 `textDelta`，而每次写入都会让整段 Markdown 重新解析、
 * 重新高亮。直接透传时主线程被这些重算填满，文字会成批跳出而不是逐字出现。
 * 这里把增量先攒起来，按动画帧合并成一次写入，渲染成本就从「每个 token 一次」
 * 降到「每帧最多一次」。
 */
export class StreamBuffer {
  /** 待写入的增量。 */
  private pending = "";
  /** 当前排队的帧回调；null 表示没有排队。 */
  private frame: number | null = null;

  /**
   * @param sink 合并后的增量接收方（写进会话状态）。
   */
  constructor(private readonly sink: (text: string) => void) {}

  /**
   * 收一段增量；同一帧内的后续调用只入队，不额外排队。
   * @param delta 增量文本。
   */
  public push(delta: string): void {
    this.pending += delta;
    if (this.frame !== null) return;
    this.frame = requestAnimationFrame(() => {
      this.frame = null;
      this.emit();
    });
  }

  /** 立刻写出剩余增量（一轮结束时调用，避免最后一帧没画就结束）。 */
  public flush(): void {
    this.cancel();
    this.emit();
  }

  /** 丢弃剩余增量并取消排队（出错时调用）。 */
  public stop(): void {
    this.cancel();
    this.pending = "";
  }

  /** 把队列里的增量交给接收方。 */
  private emit(): void {
    if (this.pending === "") return;
    const text = this.pending;
    this.pending = "";
    this.sink(text);
  }

  /** 取消已排队的帧回调。 */
  private cancel(): void {
    if (this.frame === null) return;
    cancelAnimationFrame(this.frame);
    this.frame = null;
  }
}
