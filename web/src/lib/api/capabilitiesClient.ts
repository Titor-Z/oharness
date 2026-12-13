import { request } from "@/lib/api/bridge";

/**
 * 能力层客户端：技能、MCP 与预设。
 *
 * 契约以仓库内 Rust 侧为准：`crates/oharness-serve/src/capabilities_api.rs`。
 * 能力全部是文件（`~/.oharness/skills`、`mcp.json`、`presets/`，只做全局级），接口只做清单与开关。
 */

/** 来源：内置 / 用户 / 项目。 */
export type CapabilitySource = "builtin" | "user" | "project";

/** 一个技能。 */
export interface CapabilitySkill {
  /** 技能名。 */
  name: string;
  /** 描述。 */
  description: string;
  /** `SKILL.md` 路径。 */
  path: string;
  /** 技能根目录。 */
  baseDir: string;
  /** 来源。 */
  source: CapabilitySource;
  /** 是否停用。 */
  disabled: boolean;
  /** 是否暴露给模型。 */
  modelInvocable: boolean;
  /** 接入点；空表示不需要网络。 */
  endpoint: string;
  /** 激活时允许的工具（只收窄）。 */
  tools: string[];
  /** 鉴权用的环境变量名，写成 `$NAME`。 */
  auth: string;
  /** 本技能需要调用的权限表条目 id。 */
  allow: string[];
  /** 随技能分发的脚本相对路径。 */
  scripts: string[];
  /** 最近修改时间，epoch 秒。 */
  updatedAt: number;
  /** 内置项是否被改过。 */
  userEdited: boolean;
}

/** 一条权限规则，形状照 opencode。 */
export interface PermissionRule {
  /** 动作：read / edit / shell / skill / mcp。 */
  action: string;
  /** 资源模式（当前只保存）。 */
  resource: string;
  /** 效果：allow / deny / ask（ask 按 deny 处理）。 */
  effect: string;
}

/** 一个智能体（原「预设」）。 */
export interface CapabilityPreset {
  /** 预设 id。 */
  id: string;
  /** 显示名。 */
  name: string;
  /** 描述。 */
  description: string;
  /** 由权限规则派生的工具名。 */
  tools: string[];
  /** 模式：`primary`（本轮只支持它）。 */
  mode: string;
  /** 模型：`provider/model` 或 `provider/model#level`；null 表示跟随会话。 */
  model: string | null;
  /** `system` 字段的追加段。 */
  system: string;
  /** 权限规则，按书写顺序取最后命中。 */
  permissions: PermissionRule[];
  /** 单轮步数上限（只保存，未接入）。 */
  steps: number | null;
  /** 是否在界面隐藏。 */
  hidden: boolean;
  /** 展示色。 */
  color: string | null;
  /** 是否停用。 */
  disabled: boolean;
  /** 追加的系统提示词段。 */
  promptSection: string;
  /** 来源。 */
  source: CapabilitySource;
  /** 文件路径。 */
  path: string;
  /** 不可用的原因；空表示可用。 */
  error: string | null;
  /** 内置项是否被改过。 */
  userEdited: boolean;
}

/** 一个 MCP 服务器。 */
export interface CapabilityServer {
  /** 服务器名。 */
  name: string;
  /** 传输方式。 */
  transport: "stdio" | "http";
  /** 是否启用。 */
  enabled: boolean;
  /** 启动命令。 */
  command: string | null;
  /** 参数。 */
  args: string[];
  /** 端点。 */
  url: string | null;
  /** 自定义头的名字（值不回显）。 */
  headerNames: string[];
  /** 环境变量的名字（值不回显）。 */
  envNames: string[];
  /** 来源文件。 */
  source: string;
}

/** 探测结果。 */
export interface ProbeResult {
  /** 是否成功。 */
  ok: boolean;
  /** 服务端名。 */
  serverName: string;
  /** 工具列表。 */
  tools: { name: string; description: string }[];
  /** 失败原因。 */
  error: string | null;
}

/** 一次取回的全部能力。 */
export interface Capabilities {
  /** 技能。 */
  skills: CapabilitySkill[];
  /** 预设。 */
  presets: CapabilityPreset[];
  /** MCP。 */
  mcp: { servers: CapabilityServer[]; diagnostics: string[]; file: string };
  /** 扫描诊断。 */
  diagnostics: string[];
  /** 关键路径。 */
  paths: { home: string; skills: string; presets: string };
}

/** 能力层客户端。 */
export class CapabilitiesClient {
  /** 取清单。 */
  public async load(): Promise<Capabilities> {
    return request<Capabilities>("GET", "/api/capabilities");
  }

  /** 取技能正文。 */
  public async skillBody(name: string): Promise<{ name: string; body: string; path: string }> {
    return request("GET", `/api/skills/${encodeURIComponent(name)}`);
  }

  /** 覆盖停用列表。 */
  public async setDisabled(names: string[]): Promise<void> {
    await request("POST", "/api/skills/disabled", { disabled: names });
  }

  /** 探测一个服务器。 */
  public async probe(name: string): Promise<ProbeResult> {
    return request<ProbeResult>("POST", "/api/mcp/probe", { name });
  }

  /** 把内置项恢复成种子内容。 */
  public async reset(unit: string): Promise<void> {
    await request("POST", "/api/capabilities/reset", { unit });
  }
}

/** 共用的单例。 */
export const capabilities = new CapabilitiesClient();
