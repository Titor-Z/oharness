/**
 * 工作过程的展示策略。
 *
 * 数值与语义照 dsh `ui-chat/src/client/presentation-policy.ts:27-58`：
 * 四档「工作步骤展示」各自开关下面这些能力，收起时机与保留回复是与之正交的两个偏好。
 */

/** 思考档阶梯，与后端 `model::EFFORTS` 保持一致。 */
export const EFFORTS: readonly string[] = ["none", "low", "medium", "high", "xhigh", "max"];

/** 工作步骤展示档位。 */
export type TranscriptMode = "compact" | "standard" | "detailed" | "verbose";

/** 何时把已结束的轮收起。 */
export type CollapseTiming = "completion" | "next-input";

/** 收起后保留哪些助手回复。 */
export type FoldedReplies = "all" | "final";

/** 一档展示策略。 */
export interface PresentationPolicy {
  /** 是否在轮结束后收起过程。 */
  readonly foldCompletedTurns: boolean;
  /** 过程行是否包进分组头：全部轮 / 仅历史轮 / 不分组。 */
  readonly stepGrouping: "collapsed" | "history" | "none";
  /** 分组头是否显示运行中的详情（命令、路径、查询）。 */
  readonly liveProcessDetail: boolean;
  /** 已结束的思考行是否在标题右侧预览首行。 */
  readonly settledReasoningPreview: boolean;
}

/** 四档策略，逐条对应 dsh 的 POLICIES 表。 */
const POLICIES: Readonly<Record<TranscriptMode, PresentationPolicy>> = {
  compact: {
    foldCompletedTurns: true,
    stepGrouping: "collapsed",
    liveProcessDetail: false,
    settledReasoningPreview: false,
  },
  standard: {
    foldCompletedTurns: true,
    stepGrouping: "collapsed",
    liveProcessDetail: true,
    settledReasoningPreview: true,
  },
  detailed: {
    foldCompletedTurns: true,
    stepGrouping: "history",
    liveProcessDetail: true,
    settledReasoningPreview: true,
  },
  verbose: {
    foldCompletedTurns: false,
    stepGrouping: "none",
    liveProcessDetail: false,
    settledReasoningPreview: true,
  },
};

/** 设置里的中文档位 → 内部 id。 */
export const TRANSCRIPT_MODES: readonly { id: TranscriptMode; label: string }[] = [
  { id: "compact", label: "简洁" },
  { id: "standard", label: "标准" },
  { id: "detailed", label: "详细" },
  { id: "verbose", label: "完全展开" },
];

/** 收起时机：id 与中文文案。 */
export const COLLAPSE_TIMINGS: readonly { id: CollapseTiming; label: string }[] = [
  { id: "completion", label: "回答结束后" },
  { id: "next-input", label: "下次有新消息时" },
];

/** 收起后保留的回复：id 与中文文案。 */
export const FOLDED_REPLIES: readonly { id: FoldedReplies; label: string }[] = [
  { id: "all", label: "全部回复" },
  { id: "final", label: "仅最终回答" },
];

/** `/` 菜单里命令名的显示方式。 */
export type CommandLabelMode = "en" | "zh" | "both";

/** 指令显示偏好：id 与中文文案。 */
export const COMMAND_LABELS: readonly { id: CommandLabelMode; label: string }[] = [
  { id: "en", label: "只显示英文" },
  { id: "zh", label: "只显示中文" },
  { id: "both", label: "中英文全显示" },
];

/**
 * 取一档策略。
 * @param mode 展示档位。
 */
export function policyFor(mode: TranscriptMode): PresentationPolicy {
  return POLICIES[mode];
}

/**
 * 档位标签：`none` 是唯一需要翻译的一档，其余一律显示 id（与 pi、dsh、FreeHand 一致）。
 * @param level 档位 id。
 */
export function effortLabel(level: string): string {
  return level === "none" ? "关闭思考" : level;
}

/**
 * 档位清单里是否只支持「开 / 关」两态（只有 none 与一个思考档）。
 * @param levels 档位 id 列表。
 */
export function toggleOnly(levels: readonly string[]): boolean {
  return levels.length === 2 && levels.includes("none");
}

/**
 * 本轮过程是否需要分组头。
 * @param policy 当前策略。
 * @param open 本轮是否还在跑。
 * @param deferred 是否属于「刚结束、等下次输入再收起」的那一轮。
 */
export function stepRunsGrouped(policy: PresentationPolicy, open: boolean, deferred: boolean): boolean {
  return policy.stepGrouping === "collapsed" || (policy.stepGrouping === "history" && !open && !deferred);
}
