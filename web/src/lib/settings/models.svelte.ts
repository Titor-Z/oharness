/**
 * 模型与凭证状态。数据全部来自后端配置接口，不在前端留任何密钥。
 */

import {
  ConfigClient,
  type DiscoverCandidate,
  type ModelSummary,
  type ProviderProfile,
  type ProviderView,
} from "@/lib/api/configClient";

/** 模型页与模型选择共用的一份状态。 */
export class ModelsStore {
  /** 供应商名册。 */
  public providers = $state<ProviderView[]>([]);
  /** 扁平模型列表。 */
  public models = $state<ModelSummary[]>([]);
  /** 是否正在请求。 */
  public loading = $state(false);
  /** 最近一次错误。 */
  public error = $state<string | null>(null);

  /** 接口客户端；端口与后端配置一致。 */
  private readonly client = new ConfigClient();

  /** 新会话默认模型。 */
  public get defaultModel(): ModelSummary | null {
    return this.models.find((model) => model.default) ?? this.models[0] ?? null;
  }

  /** 拉取名册；已在加载中则复用同一轮请求。 */
  public async load(): Promise<void> {
    if (this.loading) return;
    this.loading = true;
    this.error = null;
    try {
      const [providers, models] = await Promise.all([
        this.client.providers(),
        this.client.models(),
      ]);
      this.providers = providers;
      this.models = models;
    } catch (error) {
      this.error = String(error instanceof Error ? error.message : error);
    } finally {
      this.loading = false;
    }
  }

  /** 新建一家提供商并刷新名册。 */
  public async create(profile: ProviderProfile): Promise<boolean> {
    return this.write(() => this.client.createProvider(profile));
  }

  /** 整份修改一家提供商并刷新名册。 */
  public async update(id: string, profile: ProviderProfile): Promise<boolean> {
    return this.write(() => this.client.updateProvider(id, profile));
  }

  /** 删除一家提供商并刷新名册。 */
  public async remove(id: string): Promise<boolean> {
    return this.write(() => this.client.deleteProvider(id));
  }

  /**
   * 向提供商索取可用模型列表。
   * @param target 表单里的地址与密钥；`provider` 给出时可从已存配置回填。
   * @returns 成功时给候选模型，失败时给错误文案。
   */
  public async discover(target: {
    baseUrl?: string;
    apiKey?: string;
    provider?: string;
  }): Promise<{ models: DiscoverCandidate[]; error: string | null }> {
    try {
      return { models: await this.client.discoverModels(target), error: null };
    } catch (error) {
      return { models: [], error: String(error instanceof Error ? error.message : error) };
    }
  }

  /** 写操作统一收口：成功后刷新名册，失败记错误。 */
  private async write(run: () => Promise<unknown>): Promise<boolean> {
    this.error = null;
    try {
      await run();
      await this.load();
      return true;
    } catch (error) {
      this.error = String(error instanceof Error ? error.message : error);
      return false;
    }
  }

  /** 保存某个供应商的凭证并刷新状态。 */
  public async saveKey(provider: string, key: string): Promise<boolean> {
    try {
      await this.client.setKey(provider, key);
      await this.load();
      return true;
    } catch (error) {
      this.error = String(error instanceof Error ? error.message : error);
      return false;
    }
  }

  /** 清除某个供应商的凭证并刷新状态。 */
  public async clearKey(provider: string): Promise<boolean> {
    try {
      await this.client.clearKey(provider);
      await this.load();
      return true;
    } catch (error) {
      this.error = String(error instanceof Error ? error.message : error);
      return false;
    }
  }

  /**
   * 改某个模型的容量参数并刷新名册。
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
  ): Promise<boolean> {
    try {
      await this.client.patchModel(provider, model, patch);
      await this.load();
      return true;
    } catch (error) {
      this.error = String(error instanceof Error ? error.message : error);
      return false;
    }
  }

  /** 把某个模型设为新会话默认。 */
  public async setDefault(provider: string, model: string): Promise<boolean> {
    try {
      const config = await this.client.config();
      config.defaultProvider = provider;
      config.defaultModel = model;
      await this.client.saveConfig(config);
      await this.load();
      return true;
    } catch (error) {
      this.error = String(error instanceof Error ? error.message : error);
      return false;
    }
  }
}

/** 全局唯一实例。 */
export const models = new ModelsStore();
