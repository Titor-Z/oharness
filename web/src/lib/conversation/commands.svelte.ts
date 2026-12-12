import { CommandsClient } from "@/lib/api/commandClient";
import type { CommandDirectory, CommandRow, SkillRow } from "@/lib/api/commandClient";
import { settings } from "@/lib/settings/settings.svelte.ts";

/** 解析后的指令行。 */
export interface CommandLine {
  /** 指令名（不含斜杠）。 */
  name: string;
  /** 名字之后的原始输入。 */
  rawInput: string;
}

/** 输入框里正在输入的触发片段。 */
export interface TriggerHit {
  /** `/` 在文本里的字符位置。 */
  start: number;
  /** `/` 到光标之间的查询串。 */
  query: string;
  /** 是否位于文本开头。 */
  leading: boolean;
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
 */
export function detectTrigger(draft: string, caret: number): TriggerHit | null {
  const head = draft.slice(0, caret);
  const match = /[^\s]*$/.exec(head);
  const token = match === null ? "" : match[0];
  const offset = token.lastIndexOf("/");
  if (offset < 0) return null;
  const index = head.length - token.length + offset;
  if (!boundaryOk(draft, index)) return null;
  return {
    start: index,
    query: draft.slice(index + 1, caret),
    leading: draft.slice(0, index).trim() === "",
  };
}

/** 菜单里的一行。 */
export interface MenuRow {
  /** 行属于哪一类。 */
  kind: "command" | "skill";
  /** 注册名（不含斜杠），用于显示与补全。 */
  name: string;
  /** 显示标题。 */
  title: string;
  /** 一句话说明。 */
  description: string;
  /** 参数提示；没有时为空串。 */
  hint: string;
}

/** 是否是有序子序列匹配（大小写不敏感）。 */
function subsequence(haystack: string, needle: string): boolean {
  let index = 0;
  const target = needle.toLowerCase();
  for (const item of haystack.toLowerCase()) {
    if (item === target[index]) index += 1;
    if (index === target.length) return true;
  }
  return target.length === 0;
}

/** 一行的匹配档位：0 前缀、1 子序列、2 不匹配。 */
function rank(text: string, query: string): number {
  if (query === "") return 0;
  const lowered = text.toLowerCase();
  if (lowered.startsWith(query.toLowerCase())) return 0;
  return subsequence(text, query) ? 1 : 2;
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
  public rows(query: string): MenuRow[] {
    const commands = this.commands
      .map((row) => ({
        rank: Math.min(
          rank(row.name, query),
          rank(row.title, query),
          ...row.aliases.map((alias) => rank(alias, query)),
        ),
        row: {
          kind: "command" as const,
          name: row.name,
          title: row.title,
          description: row.description,
          hint: row.aliases[0] ?? row.name,
        },
      }))
      .filter((item) => item.rank < 2)
      .sort((left, right) => left.rank - right.rank)
      .map((item) => item.row);
    const skills = this.skills
      .filter((row) => !row.disabled)
      .map((row) => ({
        rank: Math.min(rank(row.name, query), rank(row.title, query)),
        row: {
          kind: "skill" as const,
          name: row.name,
          title: row.title,
          description: row.description,
          hint: row.name,
        },
      }))
      .filter((item) => item.rank < 2)
      .sort((left, right) => left.rank - right.rank)
      .map((item) => item.row);
    return [...commands, ...skills];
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
