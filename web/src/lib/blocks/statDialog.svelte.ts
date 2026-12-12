/**
 * 统计弹窗的座位。逐条对齐 dsh 的 `useStatDialog`
 * （`ui-chat/src/client/chat/stat-dialog.ts`）：
 *
 * - 座位自己持展开状态与两个元素引用（触发器 root、弹出的面板）；
 * - 收起靠 document 上的 `pointerdown`、`keydown`（Esc）与捕获阶段的 `click`；
 * - 「外部」只按本座位自己的 root/panel 判定，所以点兄弟弹窗的触发器天然算外部，
 *   同一时刻最多一个面板开着。
 *
 * 消费方式（必须在组件里调用，effect 才有归属）：
 *
 * ```svelte
 * const dialog = new StatDialog();
 * $effect(() => dialog.watch());
 * ```
 */

/** 一个统计弹窗的座位。 */
export class StatDialog {
  /** 面板是否展开。 */
  public open = $state(false);

  /** 触发器根元素；用于判定点击是否落在自己身上。 */
  public root = $state<HTMLElement | undefined>();

  /** 面板元素；与触发器一样算「内部」。 */
  public panel = $state<HTMLElement | undefined>();

  /** 翻转展开状态。 */
  public toggle(): void {
    this.open = !this.open;
  }

  /** 收起面板。 */
  public close(): void {
    this.open = false;
  }

  /**
   * 展开时挂上全局收起监听，收起时摘掉。
   * @returns effect 的清理函数。
   */
  public watch(): () => void {
    if (!this.open) return () => {};
    const inside = (target: Node): boolean =>
      this.root?.contains(target) === true || this.panel?.contains(target) === true;
    const onPointerDown = (event: PointerEvent): void => {
      if (!inside(event.target as Node)) this.open = false;
    };
    // 键盘激活兄弟触发器只发 click 不发 pointerdown，捕获阶段在这里补齐。
    const onClick = (event: MouseEvent): void => {
      if (!inside(event.target as Node)) this.open = false;
    };
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.key === "Escape") this.open = false;
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("click", onClick, true);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("click", onClick, true);
      document.removeEventListener("keydown", onKeyDown);
    };
  }
}
