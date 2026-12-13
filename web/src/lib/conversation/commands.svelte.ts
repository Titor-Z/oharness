import { CommandsClient } from "@/lib/api/commandClient";
import type { CommandDirectory, CommandRow, SkillRow } from "@/lib/api/commandClient";
import { settings } from "@/lib/settings/settings.svelte.ts";
import { rank } from "@/lib/conversation/fuzzy.ts";
import type { MenuItem } from "@/lib/blocks/menuItem.ts";
import type { IconGlyph } from "@/lib/ui/icons/artwork.ts";

/** 解析后的指令行。 */
export interface CommandLine {
  /** 指令名（不含斜杠）。 */
  name: string;
  /** 名字之后的原始输入。 */
  rawInput: string;
}

/** 输入框里正在输入的触发片段。 */
export interface TriggerHit {
  /** 触发字符在文本里的位置。 */
  start: number;
  /** 触发字符到光标之间的查询串。 */
  query: string;
  /** 是否位于文本开头。 */
  leading: boolean;
  /** 是否处于 `@"...` 引号态（路径含空白时用）。 */
  quoted: boolean;
}

/** 名字是否合法：小写字母、数字、`-`、`_` 或中文。 */
function validName(name: string): boolean {
  return (
    name !== "" &&
    [...name].every(
      (item) =>
        (item >= "a" && item <= "z") ||
        (item >= "0" && item <= "9") ||
        item === "-" ||
        item === "_" ||
        (item.codePointAt(0) ?? 0) > 0x2e80,
    )
  );
}

/**
 * 解析整段输入。
 * @param line 用户输入。
 * @returns 是合法指令行时给出名字与参数；否则 null（调用方按普通文本发送）。
 */
export function parseCommand(line: string): CommandLine | null {
  if (!line.startsWith("/")) return null;
  const rest = line.slice(1);
  const match = /^\S*/.exec(rest);
  const name = match === null ? "" : match[0];
  if (!validName(name)) return null;
  return { name, rawInput: rest.slice(name.length) };
}

/** 字符边界规则：开头、空白后、标点后才开指令；`//` 与 URL 的 `:/` 豁免。 */
function boundaryOk(draft: string, index: number): boolean {
  if (index === 0) return true;
  const previous = draft[index - 1] ?? "";
  if (/\s/.test(previous)) return true;
  if (/[\p{L}\p{N}_]/u.test(previous)) return false;
  if (previous === "/") return false;
  if (previous === ":") {
    const before = draft[index - 2];
    return before === undefined || /\s/.test(before);
  }
  return true;
}

/**
 * 在光标处识别触发。
 * @param draft 整段草稿。
 * @param caret 光标位置（字符下标）。
 * @param char 触发字符：`/` 指令或 `@` 引用。
 */
export function detectTrigger(
  draft: string,
  caret: number,
  char: "/" | "@" = "/",
): TriggerHit | null {
  const head = draft.slice(0, caret);
  if (char === "@") {
    // 引号态：`@"` 之后到光标可以含空白，直到出现收尾引号。
    const quote = head.lastIndexOf('@"');
    if (quote >= 0 && !head.slice(quote + 2).includes('"')) {
      return {
        start: quote,
        query: head.slice(quote + 2),
        leading: head.slice(0, quote).trim() === "",
        quoted: true,
      };
    }
  }
  const match = /[^\s]*$/.exec(head);
  const token = match === null ? "" : match[0];
  const offset = token.lastIndexOf(char);
  if (offset < 0) return null;
  const index = head.length - token.length + offset;
  if (!boundaryOk(draft, index)) return null;
  return {
    start: index,
    query: draft.slice(index + 1, caret),
    leading: draft.slice(0, index).trim() === "",
    quoted: false,
  };
}

/** 指令行的图标：与 dsh 的菜单字形对齐，未知指令回落星形。 */
const COMMAND_GLYPHS: Record<string, IconGlyph> = {
  plan: "agent-preset-outline",
  model: "sparkle",
  thinking: "think-outline",
  permission: "shield-outline",
  compact: "compact-outline",
  file: "paperclip-outline",
  new: "plus-outline",
  help: "question-outline",
};

/**
 * 行尾策略的名字：按「指令显示」偏好出英文、中文或两者。
 * @param name 指令名。
 * @param alias 中文别名。
 */
function labelsOf(name: string, alias: string): { name: string | null; alias: string | null } {
  switch (settings.commandLabels) {
    case "en":
      return { name, alias: null };
    case "zh":
      return { name: null, alias };
    default:
      return { name, alias: alias === name ? null : alias };
  }
}

/** 指令目录：客户端指令与技能。 */
export class CommandsStore {
  /** 客户端指令。 */
  public commands = $state<CommandRow[]>([]);
  /** 技能。 */
  public skills = $state<SkillRow[]>([]);
  /** 最近一次失败文案。 */
  public error = $state<string | null>(null);

  /** 接口客户端。 */
  private readonly client = new CommandsClient();
  /** 目录是否已就绪（拉取成功过一次）。 */
  public ready = $state(false);

  /** 拉目录；失败时记文案但不抛。 */
  public async load(): Promise<void> {
    try {
      const directory: CommandDirectory = await this.client.list();
      this.commands = directory.commands;
      this.skills = directory.skills;
      this.error = null;
      this.ready = true;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
      this.ready = false;
    }
  }

  /** 确保目录已加载；已就绪时立即返回。 */
  public async ensure(): Promise<void> {
    if (!this.ready) await this.load();
  }

  /**
   * 按名字或别名查指令：精确名优先。
   * @param name 指令名（不含斜杠）。
   */
  public resolve(name: string): CommandRow | undefined {
    return (
      this.commands.find((row) => row.name === name) ??
      this.commands.find((row) => row.aliases.includes(name))
    );
  }

  /**
   * 按名字查技能。
   * @param name 技能名。
   */
  public skill(name: string): SkillRow | undefined {
    return this.skills.find((row) => row.name === name);
  }

  /**
   * 按查询串给出菜单行：指令在前、技能在后，各自按匹配档位排序。
   * @param query `/` 之后到光标的查询串。
   */
  public rows(query: string): MenuItem[] {
    const commands = this.commands
      .map((row) => ({
        rank: Math.min(
          rank(row.name, query),
          rank(row.title, query),
          ...row.aliases.map((alias) => rank(alias, query)),
        ),
        row: this.commandItem(row),
      }))
      .filter((item) => item.rank < 2)
      .sort((left, right) => left.rank - right.rank)
      .map((item) => item.row);
    const skills = this.skills
      .filter((row) => !row.disabled)
      .map((row) => ({
        rank: Math.min(rank(row.name, query), rank(row.title, query)),
        row: this.skillItem(row),
      }))
      .filter((item) => item.rank < 2)
      .sort((left, right) => left.rank - right.rank)
      .map((item) => item.row);
    return [...commands, ...skills];
  }

  /**
   * 指令行的菜单形态；行尾名字按「指令显示」偏好出英文、中文或两者。
   * @param row 目录里的指令行。
   */
  private commandItem(row: CommandRow): MenuItem {
    const alias = row.aliases[0] ?? row.name;
    const labels = labelsOf(row.name, alias);
    return {
      kind: row.kind === "attach" ? "attach" : "command",
      key: `command/${row.name}`,
      group: "指令",
      icon: COMMAND_GLYPHS[row.name] ?? "sparkle",
      name: row.name,
      title: row.title,
      detail: row.description,
      nameLabel: labels.name,
      aliasLabel: labels.alias,
    };
  }

  /**
   * 技能行的菜单形态。
   * @param row 目录里的技能行。
   */
  private skillItem(row: SkillRow): MenuItem {
    return {
      kind: "skill",
      key: `skill/${row.name}`,
      group: "技能",
      icon: "skill-outline",
      name: row.name,
      title: row.title,
      detail: row.description,
      nameLabel: settings.commandLabels === "zh" ? null : `/${row.name}`,
      aliasLabel: null,
    };
  }

  /** 全部指令的单行速查，供 `/help` 用；命令名口径与 `/` 菜单一致。 */
  public helpText(): string {
    const names = this.commands.map((row) => {
      const alias = row.aliases[0] ?? row.name;
      switch (settings.commandLabels) {
        case "en":
          return `/${row.name}`;
        case "zh":
          return `/${alias}`;
        default:
          return alias === row.name ? `/${row.name}` : `/${row.name}(${alias})`;
      }
    });
    return `可用指令：${names.join(" ")}`;
  }

  /**
   * 手动压缩当前会话。
   * @param id 会话 id。
   * @param focus 希望重点保留的内容。
   */
  public async compact(id: string, focus: string): Promise<string> {
    const result = await this.client.compact(id, focus);
    return result.text;
  }
}

/** 全局指令目录。 */
export const commands = new CommandsStore();
