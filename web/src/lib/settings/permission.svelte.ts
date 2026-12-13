import { ConfigClient } from "@/lib/api/configClient";

/** 审批策略机器值；与后端 `Policy` 的 serde 名一一对应。 */
export type PolicyChoice = "read-only" | "workspace-write" | "full-access";

/** 一档策略的界面信息。文案照 dsh `ui-permission-presets` 的 locale。 */
export interface PolicyOption {
  /** 机器值。 */
  id: PolicyChoice;
  /** 界面文案。 */
  label: string;
  /** 一句话说明。 */
  hint: string;
}

/** 只读档，也是未知值的回落项。 */
const READ_ONLY: PolicyOption = {
  id: "read-only",
  label: "仅可查看",
  hint: "只放行读取，任何写入与命令都会被拒绝",
};

/** 三档策略；`ask` 没有交互审批通道，不做成假入口。 */
export const POLICY_OPTIONS: readonly PolicyOption[] = [
  READ_ONLY,
  { id: "workspace-write", label: "工作区内修改", hint: "放行读、写、编辑文件；命令执行仍被拒绝" },
  { id: "full-access", label: "完全权限", hint: "不设沙箱，读写与命令全部放行" },
];

/** 按机器值取界面信息；未知值回落到只读，避免界面出现空档。 */
export function policyOption(id: string): PolicyOption {
  return POLICY_OPTIONS.find((option) => option.id === id) ?? READ_ONLY;
}

/**
 * 目录权限（沙盒）状态。它是全局设置：改的是「工具能读写本机哪些目录」，
 * 与具体会话无关；写后端成功后，服务端会把新规则推给已打开的会话。
 */
class PermissionStore {
  /** 当前策略机器值。 */
  current = $state<PolicyChoice>("read-only");
  /** 是否正在写入后端。 */
  saving = $state(false);
  /** 最近一次加载失败的原因；成功时为 null。 */
  error = $state<string | null>(null);

  private client = new ConfigClient();

  /** 从后端读当前策略。 */
  async load(): Promise<void> {
    try {
      this.current = (await this.client.policy()).policy;
      this.error = null;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    }
  }

  /** 切换策略；写后端成功后才改界面值。 */
  async set(policy: PolicyChoice): Promise<void> {
    this.saving = true;
    try {
      this.current = (await this.client.setPolicy(policy)).policy;
      this.error = null;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    } finally {
      this.saving = false;
    }
  }
}

export const permission = new PermissionStore();
