/**
 * 三栏列宽解算。规则与 deepseek-harness 的 ui-layout/columns.ts 完全一致：
 * 先压缩右栏，再让右栏让出轨道，最后才允许中栏低于最小宽度；左栏在这些步骤里不让步。
 */

/** 一次解算得到的列宽。 */
export interface Columns {
  sidebar: number;
  center: number;
  rightbar: number;
}

/** 右栏打开时中栏保留的最小宽度。 */
export const CENTER_MIN = 400;
/** 左栏拖拽下限。 */
export const SIDEBAR_MIN = 264;
/** 左栏拖拽上限。 */
export const SIDEBAR_MAX = 420;
/** 左栏默认宽度。 */
export const SIDEBAR_DEFAULT = 280;
/** 左栏收起后的图标轨道宽度（Windows 形态）。 */
export const SIDEBAR_COLLAPSED = 56;
/** 低于此视口宽度，左栏改为覆盖式抽屉。 */
export const SIDEBAR_DRAWER_BREAKPOINT = 768;
/** 低于此视口宽度，左栏自动收起。 */
export const SIDEBAR_AUTO_COLLAPSE = 1024;
/** 右栏拖拽下限。 */
export const RIGHTBAR_MIN = 300;
/** 右栏最大宽度占视口比例。 */
export const RIGHTBAR_MAX_RATIO = 0.7;
/** 右栏首次打开时的默认宽度：取左栏之外剩余区域的一半。 */
export const RIGHTBAR_DEFAULT_SPLIT = 0.5;

/** 把宽度夹到区间内并取整。 */
export function clampWidth(px: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, Math.round(px)));
}

/**
 * 解算三栏宽度。
 * @param viewport 视口宽度
 * @param sidebar 左栏偏好宽度（0 表示收起）
 * @param rightbar 右栏请求宽度（0 表示无轨道）
 * @param collapsedWidth 收起后的轨道宽度；macOS 传 0 表示整列消失
 * @returns 实际列宽
 */
export function computeColumns(
  viewport: number,
  sidebar: number,
  rightbar: number,
  collapsedWidth = SIDEBAR_COLLAPSED,
): Columns {
  const s = sidebar === 0 ? collapsedWidth : clampWidth(sidebar, SIDEBAR_MIN, SIDEBAR_MAX);
  const available = viewport - s - CENTER_MIN;
  const r =
    rightbar === 0 || available < RIGHTBAR_MIN
      ? 0
      : Math.min(available, clampWidth(rightbar, RIGHTBAR_MIN, viewport * RIGHTBAR_MAX_RATIO));
  return { sidebar: s, center: Math.max(0, viewport - s - r), rightbar: r };
}
