/**
 * 模型页的数据形状与草稿转换。
 * 供应商与模型一律来自后端配置接口（见 `models.svelte.ts`），前端不留静态名册。
 */

import type { ModelProfile, ModelView } from "@/lib/api/configClient";
import { EFFORTS } from "@/lib/conversation/presentation";

/** 供应商 id 形状：小写字母开头，之后小写字母、数字与短横线。 */
export const PROVIDER_ID_PATTERN = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;

/** 地址尾部多出来的 chat completions 路径。 */
const COMPLETIONS_SUFFIX = /\/chat\/completions\/?$/i;

/** 表单里的一个模型行；容量按文本存，便于留空。 */
export interface ModelDraft {
  /** 模型 ID。 */
  id: string;
  /** 显示名。 */
  name: string;
  /** 上下文窗口。 */
  contextWindow: string;
  /** 输出上限。 */
  maxTokens: string;
  /** 勾选的推理档；键是档位 id，值是写进请求体的取值（`none` 恒为空串）。空对象表示不支持思考。 */
  levels: Record<string, string>;
  /** 默认档；空串表示交给后端取第一个非 `none` 档。 */
  defaultLevel: string;
}

/** 地址是否为 http(s)。 */
export function isHttpUrl(value: string): boolean {
  try {
    const protocol = new URL(value).protocol;
    return protocol === "http:" || protocol === "https:";
  } catch {
    return false;
  }
}

/** 地址是否带了 `/chat/completions` 后缀（必须省略，接口会自己拼）。 */
export function hasCompletionsSuffix(value: string): boolean {
  return COMPLETIONS_SUFFIX.test(value.trim());
}

/** 去掉尾部斜杠与空白后的地址。 */
export function trimBaseUrl(value: string): string {
  return value.trim().replace(/\/+$/, "");
}

/** 已保存的模型转成表单草稿。 */
export function draftsOf(models: readonly ModelView[]): ModelDraft[] {
  return models.map((model) => {
    const levels: Record<string, string> = {};
    for (const effort of model.efforts) levels[effort.level] = effort.wire ?? "";
    return {
      id: model.id,
      name: model.name === model.id ? "" : model.name,
      contextWindow: formatCapacity(model.contextWindow),
      maxTokens: formatCapacity(model.maxTokens),
      levels,
      defaultLevel: model.reasoning ? model.defaultEffort : "",
    };
  });
}

/** 表单草稿转成待提交的模型定义；留空的容量与显示名不下发。 */
export function profilesOf(drafts: readonly ModelDraft[]): ModelProfile[] {
  const profiles: ModelProfile[] = [];
  for (const draft of drafts) {
    const profile: ModelProfile = { id: draft.id.trim() };
    const name = draft.name.trim();
    if (name !== "") profile.name = name;
    const contextWindow = usable(draft.contextWindow);
    if (contextWindow !== null) profile.contextWindow = contextWindow;
    const maxTokens = usable(draft.maxTokens);
    if (maxTokens !== null) profile.maxTokens = maxTokens;
    const picked = EFFORTS.filter((level) => level in draft.levels);
    if (picked.length > 0) {
      profile.reasoning = true;
      profile.levels = picked.map((level) => ({
        level,
        ...(level === "none" ? {} : { wire: (draft.levels[level] ?? "").trim() || level }),
      }));
      profile.defaultLevel =
        draft.defaultLevel !== "" && picked.includes(draft.defaultLevel)
          ? draft.defaultLevel
          : (picked.find((level) => level !== "none") ?? picked[0]);
    }
    profiles.push(profile);
  }
  return profiles;
}

/** 容量的十进制进位：`K` 与 `M` 都按 1000 / 1000000 算。 */
const CAPACITY_SCALE = { k: 1_000, m: 1_000_000 };

/** 容量文本：数字 + 可选的 `K` / `M` 后缀（`131072`、`256K`、`1M`、`2.5M`）。 */
const CAPACITY_PATTERN = /^(\d+(?:\.\d+)?)\s*([kKmM]?)$/;

/**
 * 解析容量文本。
 * @param text 用户输入。
 * @returns 留空给 `null`，非法给 `Number.NaN`，否则给正数。
 */
export function parseCapacity(text: string): number | null {
  const trimmed = text.trim();
  if (trimmed === "") return null;
  const match = CAPACITY_PATTERN.exec(trimmed);
  if (match === null) return Number.NaN;
  const [, digits = "", suffix = ""] = match;
  const scale = suffix.toLowerCase() === "m" ? CAPACITY_SCALE.m : suffix.toLowerCase() === "k" ? CAPACITY_SCALE.k : 1;
  const scaled = Number(digits) * scale;
  const rounded = Math.round(scaled);
  return Math.abs(scaled - rounded) < 1e-6 ? rounded : scaled;
}

/** 把容量写回最短形式；不是整千整百万的照原样写出。 */
export function formatCapacity(value: number): string {
  if (!Number.isInteger(value) || value <= 0) return String(value);
  if (value % CAPACITY_SCALE.m === 0) return `${String(value / CAPACITY_SCALE.m)}M`;
  if (value % CAPACITY_SCALE.k === 0) return `${String(value / CAPACITY_SCALE.k)}K`;
  return String(value);
}

/** 容量文本可用于提交时给正数，留空给 null，非法给 null（由界面先拦住）。 */
function usable(text: string): number | null {
  const value = parseCapacity(text);
  return value !== null && Number.isFinite(value) && value > 0 ? value : null;
}

/** 两处容量是否有填错的地方。 */
export function capacityProblem(drafts: readonly ModelDraft[]): boolean {
  return drafts.some((draft) => {
    const context = parseCapacity(draft.contextWindow);
    const tokens = parseCapacity(draft.maxTokens);
    return (context !== null && Number.isNaN(context)) || (tokens !== null && Number.isNaN(tokens));
  });
}

/** 模型行的校验：至少一行、ID 非空、ID 不重复。 */
export function draftProblem(drafts: readonly ModelDraft[]): "empty" | "idMissing" | "idDuplicate" | null {
  if (drafts.length === 0) return "empty";
  const seen = new Set<string>();
  for (const draft of drafts) {
    const id = draft.id.trim();
    if (id === "") return "idMissing";
    if (seen.has(id)) return "idDuplicate";
    seen.add(id);
  }
  return null;
}
