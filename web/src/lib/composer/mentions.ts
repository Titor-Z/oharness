import type { Chip } from "@/lib/composer/chipMeta";

/** 气泡里的片段：纯文本或一枚引用 chip。 */
export type MentionSegment = { type: "text"; value: string } | { type: "chip"; chip: Chip };

/** 判定与渲染所需的上下文。 */
export interface MentionOptions {
  /** 会话工作目录；未知时不渲染文件 chip。 */
  cwd: string | null;
  /** 该路径是否已被本页确认过（菜单选过的才算）。 */
  isConfirmed: (cwd: string, path: string) => boolean;
  /** 技能名，用于把 `/name` 认成技能 chip。 */
  skillNames: string[];
}

/** 触发词前的字符必须是开头或空白，避免邮箱与路径误命中。 */
function boundaryOk(text: string, index: number): boolean {
  if (index === 0) return true;
  return /\s/.test(text[index - 1] ?? "");
}

/**
 * 把发送出去的文本切成片段：只把已确认的引用与已知技能渲染成 chip。
 *
 * 手打的 `@foo`、不存在的路径与普通指令保持原文——不做额外请求去确认。
 * @param text 用户消息原文。
 * @param options 上下文。
 */
export function parseMentions(text: string, options: MentionOptions): MentionSegment[] {
  const segments: MentionSegment[] = [];
  const pattern = /@(?:"([^"\n]+)"|([^\s@]+))|\/([a-zA-Z0-9_-]+)/g;
  let cursor = 0;
  const pushText = (value: string): void => {
    if (value === "") return;
    const last = segments[segments.length - 1];
    if (last?.type === "text") last.value += value;
    else segments.push({ type: "text", value });
  };
  for (const match of text.matchAll(pattern)) {
    const index = match.index ?? 0;
    if (!boundaryOk(text, index)) continue;
    const quoted = match[1];
    const bare = match[2];
    const skill = match[3];
    if (skill !== undefined) {
      if (!options.skillNames.includes(skill)) continue;
      pushText(text.slice(cursor, index));
      segments.push({ type: "chip", chip: { kind: "skill", text: `/${skill}`, label: `/${skill}` } });
      cursor = index + match[0].length;
      continue;
    }
    const path = quoted ?? bare;
    if (path === undefined || options.cwd === null) continue;
    if (!options.isConfirmed(options.cwd, path)) continue;
    pushText(text.slice(cursor, index));
    segments.push({
      type: "chip",
      chip: {
        kind: path.endsWith("/") ? "dir" : "file",
        text: quoted === undefined ? `@${path}` : `@"${path}"`,
        label: path,
      },
    });
    cursor = index + match[0].length;
  }
  pushText(text.slice(cursor));
  return segments;
}
