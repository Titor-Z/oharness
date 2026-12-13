import { request } from "./bridge";

/** 一条客户端指令。 */
export interface CommandRow {
  /** 注册名（不含斜杠）。 */
  name: string;
  /** 中文别名。 */
  aliases: string[];
  /** 显示标题。 */
  title: string;
  /** 一句话说明。 */
  description: string;
  /** 图标名。 */
  icon: string;
  /** 界面动作。 */
  kind: "model" | "thinking" | "permission" | "new" | "help" | "compact" | "attach" | "preset";
  /** 参数提示；无参数时为 null。 */
  inputHint: string | null;
}

/** 一条技能（`/技能名` 会展开成提示词）。 */
export interface SkillRow {
  /** 技能名。 */
  name: string;
  /** 显示标题。 */
  title: string;
  /** 说明。 */
  description: string;
  /** 是否被停用。 */
  disabled: boolean;
  /** 来源：user / project / builtin。 */
  source: string;
}

/** 指令与技能的合并清单。 */
export interface CommandDirectory {
  /** 客户端指令。 */
  commands: CommandRow[];
  /** 技能。 */
  skills: SkillRow[];
}

/** 压缩接口的返回。 */
export interface CompactResult {
  /** 给用户看的结果文本。 */
  text: string;
  /** 压缩前 token。 */
  tokensBefore: number;
  /** 压缩后 token。 */
  tokensAfter: number;
  /** 压缩前的缓存温度。 */
  cache: string;
}

/** 指令面接口客户端。 */
export class CommandsClient {
  /**
   * 拉目录。
   * @returns 指令与技能两份清单。
   */
  public async list(): Promise<CommandDirectory> {
    return request<CommandDirectory>("GET", "/api/commands");
  }

  /**
   * 手动压缩一个会话。
   * @param id 会话 id。
   * @param focus 希望重点保留的内容。
   */
  public async compact(id: string, focus: string): Promise<CompactResult> {
    return request<CompactResult>("POST", `/api/sessions/${id}/compact`, { focus });
  }
}
