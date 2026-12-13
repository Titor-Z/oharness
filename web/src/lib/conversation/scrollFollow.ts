/**
 * 转录区的「跟底」意图。
 *
 * 规则对齐 dsh：距底部 25px 以内视为跟底（`use-chat-reading.ts:7` 的
 * `FOLLOW_THRESHOLD = 24`，实际用 `24 + 1`）；用户一旦上滚就脱离，之后新内容
 * 只增长不抢滚动位置；切会话或显式跳底时恢复跟底。
 *
 * 关键细节：流式打印时内容高度一直在长，滚动位置追不上，`scroll` 事件报出来的
 * 距离必然大于阈值。若只看距离就等于「一打印就脱离跟底」，滚动条会停在上面。
 * 因此只有「内容没变高且位置往回走」才算用户上滚。
 */
const FOLLOW_THRESHOLD_PX = 25;

export class ScrollFollow {
  /** 绑定的滚动容器。 */
  private element: HTMLElement | null = null;

  /** 当前是否处于跟底状态。 */
  private following = true;

  /** 上一次观察到的滚动位置。 */
  private lastTop = 0;

  /** 上一次观察到的内容高度。 */
  private lastHeight = 0;

  /**
   * 绑定滚动容器。
   * @param element 滚动容器。
   */
  public bind(element: HTMLElement): void {
    this.element = element;
    this.lastTop = element.scrollTop;
    this.lastHeight = element.scrollHeight;
  }

  /** 按当前滚动位置更新跟底意图；由容器的 scroll 事件调用。 */
  public notifyScroll(): void {
    const element = this.element;
    if (element === null) return;
    const top = element.scrollTop;
    const height = element.scrollHeight;
    const distance = height - element.clientHeight - top;
    const grew = height > this.lastHeight;
    if (!grew && top < this.lastTop) this.following = false;
    if (distance <= FOLLOW_THRESHOLD_PX) this.following = true;
    this.lastTop = top;
    this.lastHeight = height;
  }

  /** 内容增长后调用：仅在跟底时贴到底部，并在下一帧再校一次（等布局完成）。 */
  public follow(): void {
    if (!this.following) return;
    this.scrollToBottom();
    requestAnimationFrame(() => {
      if (this.following) this.scrollToBottom();
    });
  }

  /** 强制跳到底部并恢复跟底（切换会话、首屏挂载、一轮结束时调用）。 */
  public jumpToBottom(): void {
    this.following = true;
    this.scrollToBottom();
  }

  /** 主动跳到历史位置时先脱离跟底，新内容不得抢回滚动位置。 */
  public release(): void {
    this.following = false;
  }

  /** 是否仍在跟底；调用方据此决定要不要在收尾时补一次贴底。 */
  public isFollowing(): boolean {
    return this.following;
  }

  /** 直接贴底，并同步观察值，避免自己的滚动被当成用户上滚。 */
  private scrollToBottom(): void {
    const element = this.element;
    if (element === null) return;
    element.scrollTop = element.scrollHeight;
    this.lastTop = element.scrollTop;
    this.lastHeight = element.scrollHeight;
  }
}
