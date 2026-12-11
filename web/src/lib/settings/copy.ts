/**
 * 设置页的中文文案，逐条摘自 dsh 的 locale（不自行改写）：
 * - 模型：ui-settings-models/src/client/locales.ts（zh）
 * - 预设：ui-agent-preset/src/client/locales.ts、guide-locales.ts（zh）
 */

/** 模型页。 */
export const MODELS_COPY = {
  nav: "模型",
  title: "模型",
  intro: "填入各提供商的 API 密钥即可使用其模型。",
  add: "添加模型提供商",
  builtIn: "内置",
  keyInput: "API 密钥",
  keyReveal: "显示密钥",
  keyHide: "隐藏密钥",
  keyPlaceholder: "输入 API 密钥",
  keyReplacementPlaceholder: "输入新的 API 密钥",
  keyReplace: "更换 API 密钥",
  keyClear: "清除 API 密钥",
  models: "模型",
  modelId: "模型 ID",
  modelName: "显示名",
  customized: "高级设置",
  baseUrl: "API 地址",
  retryPolicy: "重试策略",
  retryModeNormal: "仅临时错误",
  retryModeAlways: "所有错误",
  retryMaxRetries: "最大重试次数",
  apply: "保存",
  cancel: "取消",
} as const;

/** Agent 预设页。 */
export const PRESETS_COPY = {
  nav: "Agent 预设",
  intro: "选择 Agent 的工具和工作方式。日常任务用「标准模式」，扩展 DSH 的能力用「创造模式」。",
  builtInGroup: "内置",
  customGroup: "自定义",
  presetStandardName: "标准模式",
  presetStandardDescription:
    "处理代码、文件和资料，适合大多数任务。Agent 会按需使用检索、编辑和终端等工具。",
  presetPtcName: "PTC 模式",
  presetPtcDescription:
    "包含标准模式的所有能力，更适合批量调用工具，并对结果进行筛选、整理、去重、统计或汇总的任务。",
  presetMinimalName: "极简模式",
  presetMinimalDescription: "Agent 使用终端和图片读取工具，并支持上下文压缩，适合测试和对比其基础表现。",
  presetCordisName: "创造模式",
  setDefault: "设为新任务默认",
  inUse: "新任务默认",
  view: "查看配置",
  modeExplanation: "模式说明",
  howToUse: "如何使用",
  noDescription: "暂无描述。",
  creatorDraft: "让 Agent 帮我创建预设模式",
  close: "关闭",
} as const;
