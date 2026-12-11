import { request } from "@/lib/api/bridge";

/**
 * 配置接口客户端。
 *
 * 契约以仓库内 Rust 侧为准：`crates/oharness-serve/src/config_api.rs`。
 * 后端只返回脱敏后的凭证状态（`apiKeyConfigured`），本文件从不接收密钥原文。
 */

/** 一个可选思考档。 */
export interface EffortView {
  /** 档位 id：`none` / `low` / `medium` / `high` / `xhigh` / `max`。 */
  level: string;
  /** 真正写进请求体的取值；缺省或 null 表示该档不下发推理参数（`none`）。 */
  wire?: string | null;
}

/** 模型条目（只读视图）。 */
export interface ModelView {
  /** 模型 ID。 */
  id: string;
  /** 显示名。 */
  name: string;
  /** 是否支持思考。 */
  reasoning: boolean;
  /** 可选思考档；不支持思考时为空数组。 */
  efforts: EffortView[];
  /** 新会话默认思考档。 */
  defaultEffort: string;
  /** 上下文窗口。 */
  contextWindow: number;
  /** 输出上限。 */
  maxTokens: number;
  /** 计价表里的模型名；null 表示未定价。 */
  pricingModel: string | null;
}

/** 供应商条目（只读视图）。 */
export interface ProviderView {
  /** 供应商 id。 */
  id: string;
  /** 显示名。 */
  name: string;
  /** 是否来自内置目录。 */
  builtIn: boolean;
  /** 接口基地址。 */
  baseUrl: string;
  /** 协议形态。 */
  api: "openai-completions" | "anthropic-messages";
  /** 是否已配置凭证。 */
  apiKeyConfigured: boolean;
  /** 模型列表。 */
  models: ModelView[];
}

/** 扁平模型条目。 */
export interface ModelSummary extends ModelView {
  /** 所属供应商 id。 */
  provider: string;
  /** 是否为新会话默认模型。 */
  default: boolean;
}

/** 配置文件的形状（脱敏；`apiKey` 缺省）。 */
export interface ConfigShape {
  /** 新会话默认供应商。 */
  defaultProvider: string;
  /** 新会话默认模型。 */
  defaultModel: string;
  /** 模型选择范围。 */
  enabledModels: string[];
  /** 本地桥。 */
  server: { port: number };
  /** agent 参数。 */
  agent: { policy: "read-only" | "workspace-write" | "ask" };
  /** 目录。 */
  paths: { sessions: string; pricing: string; docsRoot: string };
  /** 供应商覆盖；键为供应商 id。 */
  providers: Record<string, Record<string, unknown>>;
}

/** 配置接口客户端。 */
export class ConfigClient {

  /** 读取完整配置（脱敏）。 */
  public async config(): Promise<ConfigShape> {
    return this.request<ConfigShape>("GET", "/api/config");
  }

  /** 读取当前审批策略。 */
  public async policy(): Promise<{ policy: "read-only" | "workspace-write" | "full-access" }> {
    return this.request("GET", "/api/policy");
  }

  /** 切换审批策略，下一轮对话生效。 */
  public async setPolicy(
    policy: "read-only" | "workspace-write" | "full-access",
  ): Promise<{ policy: "read-only" | "workspace-write" | "full-access" }> {
    return this.request("POST", "/api/policy", { policy });
  }

  /** 写入完整配置；`providers` 中省略 `apiKey` 的项会保留原凭证。 */
  public async saveConfig(config: ConfigShape): Promise<ConfigShape> {
    const body = {
      ...config,
      providers: Object.fromEntries(
        Object.entries(config.providers).map(([id, provider]) => [
          id,
          stripKeyState(provider),
        ]),
      ),
    };
    return this.request<ConfigShape>("PUT", "/api/config", body);
  }

  /** 供应商与模型名册。 */
  public async providers(): Promise<ProviderView[]> {
    return this.request<ProviderView[]>("GET", "/api/providers");
  }

  /** 扁平模型列表。 */
  public async models(): Promise<ModelSummary[]> {
    return this.request<ModelSummary[]>("GET", "/api/models");
  }

  /**
   * 改单个模型的容量参数。
   * @param provider 供应商 id。
   * @param model 模型 id。
   * @param patch 上下文窗口 / 输出上限。
   */
  public async patchModel(
    provider: string,
    model: string,
    patch: {
      contextWindow?: number;
      maxTokens?: number;
      levels?: { level: string; wire?: string | null }[];
      defaultLevel?: string;
    },
  ): Promise<ModelView> {
    return this.request<ModelView>(
      "PATCH",
      `/api/providers/${encodeURIComponent(provider)}/models/${encodeURIComponent(model)}`,
      patch,
    );
  }

  /** 设置凭证。 */
  public async setKey(provider: string, apiKey: string): Promise<void> {
    await this.request("PUT", `/api/providers/${encodeURIComponent(provider)}/key`, { apiKey });
  }

  /** 清除凭证。 */
  public async clearKey(provider: string): Promise<void> {
    await this.request("DELETE", `/api/providers/${encodeURIComponent(provider)}/key`);
  }

  /** 发请求并解 JSON；非 2xx 抛带后端文案的错误。 */
  private async request<T>(method: string, path: string, body?: unknown): Promise<T> {
    return request<T>(method, path, body);
  }
}

/** 去掉只读状态字段，避免回传时被后端当成未知字段。 */
function stripKeyState(provider: Record<string, unknown>): Record<string, unknown> {
  const clone: Record<string, unknown> = { ...provider };
  delete clone.apiKeyConfigured;
  return clone;
}
