import {
  capabilities,
  type CapabilityPreset,
  type PermissionRule,
} from "@/lib/api/capabilitiesClient";

/**
 * Agent 预设的名册，来自本地桥（`GET /api/capabilities`）。
 *
 * 智能体是文件：全局级 `~/.oharness/agents/<id>.md`（YAML frontmatter + 正文当提示词段）。
 * 内置两个随程序发布并物化到用户目录，因此也能被修改；改过的项带 `userEdited` 标记。
 */

/** 界面用的预设条目。 */
export interface PresetEntry {
  /** 预设 id。 */
  id: string;
  /** 显示名。 */
  name: string;
  /** 描述。 */
  description: string;
  /** 是否为内置预设。 */
  builtIn: boolean;
  /** 「查看配置」的声明文本。 */
  config: string;
  /** 由权限规则派生的工具名。 */
  tools: string[];
  /** 模式。 */
  mode: string;
  /** 模型；空表示跟随会话。 */
  model: string;
  /** 权限规则。 */
  permissions: PermissionRule[];
  /** 不可用的原因；空表示可用。 */
  error: string | null;
  /** 内置项是否被改过。 */
  userEdited: boolean;
}

/**
 * 把接口条目转成界面条目，并拼出可读的声明文本。
 * @param preset 接口返回的预设。
 */
export function toEntry(preset: CapabilityPreset): PresetEntry {
  // 后端旧版本缺字段时按默认值处理，避免整份名册加载失败。
  const permissions = preset.permissions ?? [];
  const lines = [
    "---",
    `name: ${preset.id}`,
    `description: ${preset.description}`,
    `mode: ${preset.mode ?? "primary"}`,
    `model: ${preset.model ?? "default"}`,
    "permissions:",
    ...permissions.map(
      (rule) =>
        `  - action: ${rule.action}\n    resource: "${rule.resource}"\n    effect: ${rule.effect}`,
    ),
    "---",
  ];
  if (preset.promptSection !== "") {
    lines.push("", preset.promptSection);
  }
  return {
    id: preset.id,
    name: preset.name,
    description: preset.description,
    builtIn: preset.source === "builtin",
    config: lines.join("\n"),
    tools: preset.tools,
    mode: preset.mode ?? "primary",
    model: preset.model ?? "",
    permissions,
    error: preset.error,
    userEdited: preset.userEdited,
  };
}

/** 预设名册 store。 */
export class PresetsStore {
  /** 已加载的预设。 */
  public entries = $state<PresetEntry[]>([]);
  /** 是否正在加载。 */
  public loading = $state(false);
  /** 最近一次错误。 */
  public error = $state<string | null>(null);

  /** 重新拉取。 */
  public async load(): Promise<void> {
    this.loading = true;
    try {
      const data = await capabilities.load();
      this.entries = data.presets.map(toEntry);
      this.error = null;
    } catch (problem) {
      this.error = problem instanceof Error ? problem.message : String(problem);
    } finally {
      this.loading = false;
    }
  }

  /**
   * 按 id 找预设。
   * @param id 预设 id。
   */
  public find(id: string): PresetEntry | null {
    return this.entries.find((item) => item.id === id) ?? null;
  }
}

/** 共用的单例。 */
export const presets = new PresetsStore();
