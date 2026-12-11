/**
 * 模型页的静态部分：重试策略选项。
 * 供应商与模型一律来自后端配置接口（见 `models.svelte.ts`），前端不留静态名册。
 */
import { MODELS_COPY } from "./copy.ts";

/** 重试策略的两个模式。 */
export const RETRY_MODES: readonly { id: string; label: string }[] = [
  { id: "normal", label: MODELS_COPY.retryModeNormal },
  { id: "always", label: MODELS_COPY.retryModeAlways },
];
