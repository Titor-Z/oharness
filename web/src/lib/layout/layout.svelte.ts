import { RIGHTBAR_DEFAULT_SPLIT, SIDEBAR_COLLAPSED, SIDEBAR_MAX, SIDEBAR_MIN, SIDEBAR_DEFAULT, clampWidth } from "./columns.ts";

/**
 * 界面外壳的布局状态：视口宽度、左右两栏的宽度与开合。
 * 这是本仓库自己的状态，不依赖任何外部运行时。
 */
class ShellLayout {
  /** 外壳实测宽度（等于视口宽度）。 */
  viewport = $state(0);
  /** 左栏偏好宽度。 */
  sidebar = $state(SIDEBAR_DEFAULT);
  /** 左栏是否收起。 */
  collapsed = $state(false);
  /** 右栏偏好宽度。 */
  rightbar = $state(360);
  /** 右栏是否打开。 */
  rightbarShown = $state(false);
  /** 是否正在拖拽（拖拽期间关闭过渡）。 */
  dragging = $state(false);

  /** 打开右栏：取左栏之外剩余区域的一半。 */
  openRightbar(): void {
    const content =
      this.viewport > 0
        ? this.viewport - (this.collapsed ? SIDEBAR_COLLAPSED : clampWidth(this.sidebar, SIDEBAR_MIN, SIDEBAR_MAX))
        : 720;
    this.rightbar = Math.round(content * RIGHTBAR_DEFAULT_SPLIT);
    this.rightbarShown = true;
  }

  /** 收起左栏。 */
  toggleSidebar(): void {
    this.collapsed = !this.collapsed;
  }

  /** 开合右栏。 */
  toggleRightbar(): void {
    if (this.rightbarShown) this.rightbarShown = false;
    else this.openRightbar();
  }

  /** 拖拽左栏：写偏好宽度，并夹在列的区间里。 */
  setSidebar(width: number): void {
    this.sidebar = width;
    this.collapsed = false;
  }

  /** 拖拽右栏：写偏好宽度。 */
  setRightbar(width: number): void {
    this.rightbar = width;
  }
}

/** 全局唯一的布局状态。 */
export const layout = new ShellLayout();
