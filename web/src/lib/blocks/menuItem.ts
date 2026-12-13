import type { IconGlyph } from "@/lib/ui/icons/artwork.ts";

/**
 * 输入触发菜单的一行。`/` 指令与 `@` 引用共用同一形态，菜单组件只认这个类型。
 */
export interface MenuItem {
  /**
   * 行的类别；决定补全动作与分组标题。
   * `session` 是 `@` 菜单的会话引用，`attach` 是选本地文件（不插 chip）；
   * `menu` 是两级菜单的根行（模型 / 推理等级，带下钻），`model` 与 `effort` 是下钻后的选项。
   */
  kind: "command" | "skill" | "file" | "dir" | "session" | "attach" | "menu" | "model" | "effort";
  /** 唯一键，供 each 块复用。 */
  key: string;
  /** 分组标题；与前一行相同则不重复渲染。 */
  group: string;
  /** 行首图标。 */
  icon: IconGlyph;
  /** 补全用的注册名（指令名或相对路径）。 */
  name: string;
  /** 主文案。 */
  title: string;
  /** 次文案（说明或所在目录）。 */
  detail: string;
  /** 行尾英文名（`/name`），无则不渲染。 */
  nameLabel: string | null;
  /** 行尾中文别名，无则不渲染。 */
  aliasLabel: string | null;
  /** 是否可下钻（目录行）。 */
  drill?: boolean;
  /** 是否是当前选中项（模型 / 档位列表里打勾）。 */
  checked?: boolean;
}
