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
  /** 最近修改时间，epoch 秒。 */
  updatedAt: number;
  /** 内置项是否被改过。 */
  userEdited: boolean;
}

/** 一个预设。 */
export interface CapabilityPreset {
  /** 预设 id。 */
  id: string;
  /** 显示名。 */
  name: string;
  /** 描述。 */
  description: string;
  /** 工具白名单。 */
  tools: string[];
  /** 策略名。 */
  policy: string;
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
