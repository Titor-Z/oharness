/**
 * 过程行的出现动画。
 *
 * 数值照 dsh `ui-chat/src/client/chat/flow-motion.ts` 的 `reveal`：新行从高度 0、
 * 外边距 0、透明度 0 长到自然尺寸，`110ms cubic-bezier(0.4, 0, 0.2, 1)`、延迟 50ms。
 * 只在挂载时跑一次；`prefers-reduced-motion` 下直接跳过。
 */

/** 长高与淡入的时长。 */
const REVEAL_MS = 110;
/** 起点延迟：让上一行的变化先落位。 */
const REVEAL_DELAY_MS = 50;
/** 收尾余量，保证样式一定被清掉。 */
const SETTLE_SLACK_MS = 80;
/** 与 dsh 相同的缓动。 */
const EASING = "cubic-bezier(0.4, 0, 0.2, 1)";

/**
 * 让元素以 dsh 的方式长出来。
 * @param node 新出现的行。
 */
export function reveal(node: HTMLElement): void {
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const height = node.offsetHeight;
  if (height === 0) return;
  const marginTop = Number.parseFloat(getComputedStyle(node).marginTop) || 0;

  node.style.transition = "none";
  node.style.overflow = "hidden";
  node.style.opacity = "0";
  node.style.height = "0px";
  node.style.marginTop = "0px";

  const clear = (): void => {
    for (const property of ["transition", "overflow", "opacity", "height", "margin-top"]) {
      node.style.removeProperty(property);
    }
  };

  // 读一次布局，确保起始值先落到帧上，再切过渡。
  void node.offsetHeight;
  node.style.transition =
    `height ${REVEAL_MS}ms ${EASING} ${REVEAL_DELAY_MS}ms, ` +
    `margin-top ${REVEAL_MS}ms ${EASING} ${REVEAL_DELAY_MS}ms, ` +
    `opacity ${REVEAL_MS}ms ${EASING} ${REVEAL_DELAY_MS}ms`;
  node.style.height = `${height}px`;
  node.style.marginTop = `${marginTop}px`;
  node.style.opacity = "1";

  const timer = window.setTimeout(clear, REVEAL_DELAY_MS + REVEAL_MS + SETTLE_SLACK_MS);
  node.addEventListener(
    "transitionend",
    (event) => {
      if (event.target !== node || event.propertyName !== "height") return;
      window.clearTimeout(timer);
      clear();
    },
    { once: true },
  );
}
