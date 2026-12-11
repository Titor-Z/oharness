/**
 * 过程行的类别与分组标题。
 *
 * 照 dsh `ui-chat/src/client/chat/step-process.ts` 的 `processTitle` / `thinkingTitle`：
 * 取前三个类别拼标题（两个用「并」，三个以上用「，」，超过三个加「等」），
 * 「已」是共享前缀，第二个类别去掉它免得重复。
 */

/** 过程类别；与 dsh 的 `message.stepProcess.done.*` 键一一对应。 */
export type ProcessKind = "thinking" | "commands" | "read" | "edit" | "write" | "tools";

/** 工具名 → 类别。 */
const TOOL_KINDS: Readonly<Record<string, ProcessKind>> = {
  bash: "commands",
  read: "read",
  edit: "edit",
  write: "write",
};

/** 类别 → 已完成的标题。 */
const DONE_LABELS: Readonly<Record<ProcessKind, string>> = {
  thinking: "已完成分析",
  commands: "执行了命令",
  read: "已读取文件",
  edit: "修改了文件",
  write: "已写入文件",
  tools: "已调用工具",
};

/** 类别 → 进行中的标题。 */
const RUNNING_LABELS: Readonly<Record<ProcessKind, string>> = {
  thinking: "正在分析请求",
  commands: "正在运行命令",
  read: "正在读取文件",
  edit: "正在编辑文件",
  write: "正在写入文件",
  tools: "正在调用工具",
};

/**
 * 工具名对应类别；未知工具落到「工具」。
 * @param name 工具名。
 */
export function kindOfTool(name: string): ProcessKind {
  return TOOL_KINDS[name] ?? "tools";
}

/**
 * 一组过程里出现过的类别，按首次出现排序。
 * @param kinds 逐步的类别序列。
 */
export function categories(kinds: readonly ProcessKind[]): ProcessKind[] {
  return [...new Set(kinds)];
}

/**
 * 已结束的分组标题，例如「已完成分析并执行了命令」。
 * @param kinds 出现过的类别。
 */
export function processTitle(kinds: readonly ProcessKind[]): string {
  const labels = kinds.slice(0, 3).map((kind) => DONE_LABELS[kind]);
  const first = labels[0];
  if (first === undefined) return DONE_LABELS.thinking;
  const second = labels[1];
  if (second === undefined) return first;
  const continuation = (label: string): string => label.charAt(0).toLowerCase() + label.slice(1);
  if (labels.length === 2) {
    const shared = first.startsWith("已") && second.startsWith("已");
    return `${first}并${shared ? second.slice(1) : second}`;
  }
  const rest = labels.slice(1).map(continuation);
  const title = [first, ...rest].join("，");
  return kinds.length > 3 ? `${title}等` : title;
}

/**
 * 运行中的分组标题：还没做任何事时是「正在分析请求」，否则「{已完成的事}，正在思考下一步」。
 * @param kinds 出现过的类别。
 */
export function thinkingTitle(kinds: readonly ProcessKind[]): string {
  const first = kinds[0];
  if (first === undefined) return RUNNING_LABELS.thinking;
  return `${processTitle(kinds)}，正在思考下一步`;
}

/**
 * 运行中的单类别标题，供 `liveProcessDetail` 打开时使用。
 * @param kind 类别。
 */
export function runningTitle(kind: ProcessKind): string {
  return RUNNING_LABELS[kind];
}
