/**
 * 通用设置的状态：主题偏好、正文字号与其余界面偏好。
 * 主题由 body[data-ds-dark-theme] 驱动（dsh 的做法），字号写 dsh 的两个字体变量。
 * `?theme=dark|light` 仍然可以强制指定初始偏好，方便截图。
 * 偏好存在 localStorage；供应商与模型等运行配置在后端 `~/.oharness/config.json`。
 */

import { COLLAPSE_TIMINGS, FOLDED_REPLIES, TRANSCRIPT_MODES } from "@/lib/conversation/presentation";
import type { CommandLabelMode } from "@/lib/conversation/presentation";
import type { CollapseTiming, FoldedReplies, TranscriptMode } from "@/lib/conversation/presentation";

export type ThemePreference = "light" | "dark" | "system";

const media = window.matchMedia("(prefers-color-scheme: dark)");
const forced = new URLSearchParams(window.location.search).get("theme");
const STORAGE_KEY = "oharness.settings";

/** 读取上次保存的偏好；解析失败时返回空对象。 */
function loadSaved(): Record<string, unknown> {
  try {
    const text = window.localStorage.getItem(STORAGE_KEY);
    return text === null ? {} : (JSON.parse(text) as Record<string, unknown>);
  } catch {
    return {};
  }
}

/** 旧版把中文文案直接存进偏好；读出来时换回内部 id。 */
function migrate(saved: Record<string, unknown>): Record<string, unknown> {
  const transcript = TRANSCRIPT_MODES.find((item) => item.label === saved.transcript);
  const collapse = COLLAPSE_TIMINGS.find((item) => item.label === saved.collapse);
  const foldedReplies = FOLDED_REPLIES.find((item) => item.label === saved.foldedReplies);
  return {
    ...saved,
    ...(transcript === undefined ? {} : { transcript: transcript.id }),
    ...(collapse === undefined ? {} : { collapse: collapse.id }),
    ...(foldedReplies === undefined ? {} : { foldedReplies: foldedReplies.id }),
  };
}

export const settings = $state({
  preference: "system" as ThemePreference,
  contentFontSize: 14,
  /** 新会话默认权限模式。 */
  permission: "工作区内修改",
  /** 界面语言。 */
  language: "中文",
  /** 工作步骤展示详细程度，值为 `TranscriptMode`。 */
  transcript: "detailed" as TranscriptMode,
  /** 工作步骤收起时机，值为 `CollapseTiming`。 */
  collapse: "completion" as CollapseTiming,
  /** 收起后显示的回复，值为 `FoldedReplies`；只留最终回答，过程里零零碎碎的过渡句收进工作过程。 */
  foldedReplies: "final" as FoldedReplies,
  /** 是否显示思考视图；关掉后思考行整块不渲染，正文不受影响。 */
  showThinking: true,
  /** `/` 菜单里命令名的显示方式。 */
  commandLabels: "both" as CommandLabelMode,
  /** 新会话默认思考档；已有会话用会话自己的档。 */
  thinking: "low",
  /** 新任务默认的 Agent 预设 id。 */
  defaultPreset: "standard",
  /** 左栏分组方式：按工作区 / 按工作区树 / 单列表。 */
  groupBy: "workspace" as "workspace" | "tree" | "flat",
  /** 左栏排序方式；`manual` 时可以直接拖行改顺序。 */
  orderBy: "updated" as "updated" | "manual",
  /** 左栏归档筛选：隐藏 / 全部 / 仅已归档。 */
  archivedFilter: "hide" as "hide" | "all" | "only",
  /** 左栏每组默认显示的会话条数，点「展开其余」每次再加载同样条数。 */
  sessionRows: 15,
  /** 一次拖入最多接收的附件数。 */
  attachmentMaxFiles: 20,
  /** 单个附件的大小上限（MiB，不超过服务端 50 MiB 硬上限）。 */
  attachmentMaxMiB: 50,
  /** 当前工作区路径；新建会话落在它里面。 */
  currentWorkspace: "",
  /** 启动时的默认工作区路径；空串表示沿用上次使用的工作区。 */
  defaultWorkspace: "",
  /** 左栏工作区分组是否展开。 */
  workspaceOpen: true,
});

Object.assign(settings, migrate(loadSaved()));
if (forced !== null) settings.preference = forced as ThemePreference;

/** 把偏好写回 localStorage。 */
export function saveSettings(): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(settings));
  } catch {
    // 隐私模式下写入会失败，忽略即可；不阻断界面。
  }
}

/** 把当前偏好落到 body。 */
export function applySettings(): void {
  const isDark =
    settings.preference === "system" ? media.matches : settings.preference === "dark";
  document.body.toggleAttribute("data-ds-dark-theme", isDark);
  document.body.style.setProperty("--dsh-content-font-size", `${settings.contentFontSize}px`);
  // 行高随字号同比平移：dsh 的正文 14/24、气泡 14/22 都以 14px 为基准。
  document.body.style.setProperty(
    "--dsh-content-font-delta",
    `${settings.contentFontSize - 14}px`,
  );
  saveSettings();
}

// 关页前再存一次，覆盖未经过 applySettings 的直接修改。
window.addEventListener("beforeunload", saveSettings);

/** 跟随系统时，系统切换要重算。 */
export function followSystemTheme(): void {
  media.addEventListener("change", () => {
    if (settings.preference === "system") applySettings();
  });
}
