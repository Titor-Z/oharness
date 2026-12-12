import { capabilities, type CapabilityPreset } from "@/lib/api/capabilitiesClient";

/**
 * Agent 预设的名册，来自本地桥（`GET /api/capabilities`）。
 *
 * 预设是文件：`~/.oharness/presets/<id>.toml` 或工作目录下的 `.oharness/presets/`。
 * 内置三条随程序发布并物化到用户目录，因此也能被修改；改过的项带 `userEdited` 标记。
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
  /** 工具白名单。 */
  tools: string[];
  /** 策略名。 */
  policy: string;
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
  const lines = [
    `# ${preset.path}`,
    `id = "${preset.id}"`,
    `name = "${preset.name}"`,
    `description = "${preset.description}"`,
    `tools = [${preset.tools.map((tool) => `"${tool}"`).join(", ")}]`,
    `policy = "${preset.policy}"`,
  ];
  if (preset.promptSection !== "") {
    lines.push(`promptSection = """${preset.promptSection}"""`);
  }
  return {
    id: preset.id,
    name: preset.name,
    description: preset.description,
    builtIn: preset.source === "builtin",
    config: lines.join("\n"),
    tools: preset.tools,
    policy: preset.policy,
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
