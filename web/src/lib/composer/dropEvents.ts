/**
 * 文档级文件拖拽监听，照 dsh `ui-attachment/src/client/drop-events.ts` 移植。
 *
 * 用嵌套计数抵消子元素进出；只认 `Files` 类型；遮罩是纯装饰，事件照常落到页面。
 */

/**
 * 安装一份拖拽监听。
 * @param canAccept 当前是否接收拖入。
 * @param onFiles 收到文件时回调；目录不在这里出现。
 * @param onActive 是否处于文件拖拽中，驱动遮罩。
 * @returns 卸载函数。
 */
export function installComposerDrop(
  canAccept: () => boolean,
  onFiles: (files: File[]) => void,
  onActive: (active: boolean) => void,
): () => void {
  let depth = 0;

  /** 取文件拖拽的传输对象；非文件拖拽返回 null。 */
  const transferOf = (event: DragEvent): DataTransfer | null => {
    const transfer = event.dataTransfer;
    if (transfer === null || !transfer.types.includes("Files")) return null;
    return transfer;
  };

  /** 归零并收起遮罩。 */
  const reset = (): void => {
    depth = 0;
    onActive(false);
  };

  const onDragEnter = (event: DragEvent): void => {
    if (transferOf(event) === null) return;
    event.preventDefault();
    depth += 1;
    onActive(true);
  };

  const onDragOver = (event: DragEvent): void => {
    const transfer = transferOf(event);
    if (transfer === null) return;
    event.preventDefault();
    transfer.dropEffect = canAccept() ? "copy" : "none";
  };

  const onDragLeave = (event: DragEvent): void => {
    if (transferOf(event) === null) return;
    depth = Math.max(0, depth - 1);
    if (depth === 0) onActive(false);
    // 拖出窗口时子元素来不及逐个 leave，按坐标兜底清空。
    const left = event.clientX <= 0 || event.clientY <= 0
      || event.clientX >= window.innerWidth || event.clientY >= window.innerHeight;
    if ((event.target === document.documentElement || event.target === document.body) && left) reset();
  };

  const onDrop = (event: DragEvent): void => {
    const transfer = transferOf(event);
    if (transfer === null) return;
    event.preventDefault();
    reset();
    if (!canAccept()) return;
    const files = [...transfer.files];
    if (files.length > 0) onFiles(files);
  };

  document.addEventListener("dragenter", onDragEnter);
  document.addEventListener("dragover", onDragOver);
  document.addEventListener("dragleave", onDragLeave);
  document.addEventListener("drop", onDrop);
  window.addEventListener("dragend", reset);
  return () => {
    document.removeEventListener("dragenter", onDragEnter);
    document.removeEventListener("dragover", onDragOver);
    document.removeEventListener("dragleave", onDragLeave);
    document.removeEventListener("drop", onDrop);
    window.removeEventListener("dragend", reset);
  };
}
