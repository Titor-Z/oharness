/**
 * Agent 预设的静态名册。名称与描述取自 dsh 的
 * ui-agent-preset/src/client/locales.ts（zh），不自编。
 * 「查看配置」的内容用 dsh guide 里的示例声明，供只读查看。
 */
import { PRESETS_COPY } from "./copy.ts";

export interface PresetEntry {
  /** 预设 id，卡片右上以等宽字展示。 */
  id: string;
  /** 显示名。 */
  name: string;
  /** 描述，最多展示 4 行。 */
  description: string;
  /** 是否为内置预设。 */
  builtIn: boolean;
  /** 「查看配置」的只读文本。 */
  config: string;
}

export const PRESETS: readonly PresetEntry[] = [
  {
    id: "standard",
    name: PRESETS_COPY.presetStandardName,
    description: PRESETS_COPY.presetStandardDescription,
    builtIn: true,
    config: `id: standard
description: 处理代码、文件和资料，适合大多数任务。
tools:
  - read
  - edit
  - glob
  - grep
  - bash
`,
  },
  {
    id: "ptc",
    name: PRESETS_COPY.presetPtcName,
    description: PRESETS_COPY.presetPtcDescription,
    builtIn: true,
    config: `id: ptc
description: 包含标准模式的所有能力，支持批量工具调用。
tools:
  - read
  - edit
  - glob
  - grep
  - bash
  - batch
`,
  },
  {
    id: "minimal",
    name: PRESETS_COPY.presetMinimalName,
    description: PRESETS_COPY.presetMinimalDescription,
    builtIn: true,
    config: `id: minimal
description: 仅终端与图片读取，支持上下文压缩。
tools:
  - bash
  - view_image
`,
  },
];
