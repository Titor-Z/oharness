/**
 * 转录区的「跟底」意图。
 *
 * 规则对齐 dsh：距底部 25px 以内视为跟底（`use-chat-reading.ts:7` 的
 * `FOLLOW_THRESHOLD = 24`，实际用 `24 + 1`）；用户一旦上滚就脱离，之后新内容
 * 只增长不抢滚动位置；切会话或显式跳底时恢复跟底。
 */
const FOLLOW_THRESHOLD_PX = 25;

export class ScrollFollow {
  /** 绑定的滚动容器。 */
  private element: HTMLElement | null = null;

  /** 当前是否处于跟底状态。 */
  private following = true;

  /**
   * 绑定滚动容器。
   * @param element 滚动容器。
   */
  public bind(element: HTMLElement): void {
    this.element = element;
  }

  /** 按当前滚动位置更新跟底意图；由容器的 scroll 事件调用。 */
  public notifyScroll(): void {
    const element = this.element;
    if (element === null) return;
    const distance = element.scrollHeight - element.clientHeight - element.scrollTop;
    this.following = distance <= FOLLOW_THRESHOLD_PX;
  }

  /** 内容增长后调用：仅在跟底时贴到底部。 */
  public follow(): void {
    if (!this.following) return;
    this.scrollToBottom();
  }

  /** 强制跳到底部并恢复跟底（切换会话、首屏挂载时调用）。 */
  public jumpToBottom(): void {
    this.following = true;
    this.scrollToBottom();
  }

  /** 主动跳到历史位置时先脱离跟底，新内容不得抢回滚动位置。 */
  public release(): void {
    this.following = false;
  }

  /** 直接贴底。 */
  private scrollToBottom(): void {
    const element = this.element;
    if (element === null) return;
    element.scrollTop = element.scrollHeight;
  }
}
