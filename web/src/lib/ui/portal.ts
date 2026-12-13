/**
 * 把节点挂到 `body` 下。
 *
 * 弹窗常在输入区里被打开，而输入区上层有好几层 `backdrop-filter` 与 `overflow-hidden`
 * 的容器：它们会把固定定位的遮罩关进自己的堆叠上下文与裁剪层，左侧栏、顶栏这类
 * 兄弟节点就会压在弹窗之上。挂到 `body` 后 `z-index` 重新在根上下文里比较。
 * 照 dsh `ImageLightbox.tsx` 的 `createPortal(..., document.body)`。
 * @param node 要搬运的节点。
 */
export function portal(node: HTMLElement): { destroy: () => void } {
  document.body.appendChild(node);
  return { destroy: () => node.remove() };
}
