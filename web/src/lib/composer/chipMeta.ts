import type { IconGlyph } from "@/lib/ui/icons/artwork.ts";

/** chip 的类别；决定马卡龙配色与图标。 */
export type ChipKind = "file" | "dir" | "command" | "skill" | "mcp" | "session";

/** 一枚 chip 的数据。 */
export interface Chip {
  /** 类别。 */
  kind: ChipKind;
  /** 序列化文本（`@src/a.ts` / `@"a b.ts"` / `@dir/` / `/compact`）。 */
  text: string;
  /** 界面显示名（路径或指令名）。 */
  label: string;
}

/** 各类 chip 的图标，取自 dsh 图标集。 */
export const CHIP_GLYPHS: Record<ChipKind, IconGlyph> = {
  file: "code-outline",
  dir: "folder-close",
  command: "plan-outline",
  skill: "skill-outline",
  mcp: "plugin-pinwheel-outline",
  session: "queue-outline",
};
