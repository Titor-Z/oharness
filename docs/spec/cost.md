# 成本核算规格

> 本文所述金额均由计价表推算，实际付费以 provider 账单为准。
> 计价语义直接复用 `~/.pi/model-pricing.json`，不另建一套。

## 一、计价表

四层结构，自下而上：

| 层 | 字段 | 说明 |
|---|---|---|
| 价格 `rate` | `inputMiss` / `inputHit` / `output` | 元 / 百万 token，三档分离 |
| 日历 `calendar` | `dates` | 支持 `YYYY-MM-DD` 与每年循环的 `MM-DD` |
| 规则 `rule` | `timezone`、`weekdays`、`ranges`、`include/excludeCalendars`、`include/excludeDates`、`validUntil` | 全条件与运算；时段为半开区间 |
| 方案 `plan` | `ruleIds` 有序数组 | 首个命中者生效 |
| 绑定 `models` | `provider` + `model` → `planId` | 一个模型一个方案 |

解析函数：`PricingTable::resolve(provider, model, at) -> Option<ResolvedRate>`。

**兜底策略**：当时间落在此方案所有规则窗口之外（例如只定义了工作日高峰与法定假日），
取方案内首条规则估值，并把结果标记为 `fallback: true`，终端显示「（兜底）」。
不静默返回零费用，避免账本丢数。

## 二、账本

每轮一条，JSONL 追加。字段见 `oharness-cost/src/ledger.rs` 的 `LedgerRecord`：

- 身份：`turn_no`、`ts`、`provider`、`model`、`price_rule`
- 用量：`input_miss`、`input_hit`、`output`、`cost`
- 构成：`composition`（system / tools / history / tool_outputs / user）
- 缓存：`cache_hit_rate`、`idle_ms`
- 归因：`turn_cause`（first / tool_result / retry / compaction / model_switch）

**构成的计算方式**：provider 给出的提示词总量是准确的，因此不独立估算各部分
token，而是按各部分字符数占比把总量分摊下去（`ledger::attribute`）。
这样总量精确、占比可用于归因。

## 三、缓存统计

口径与 Pi 一致：

- **未命中** = 上一轮提示词总量 − 本轮从缓存读到的 token。
- **未命中代价** = 未命中 token × （未命中价 − 命中价）。
- 归因字段：`idle_ms`（空闲过久）、`model_changed`（换模型）。

## 四、预热决策

`cache::decide_warm`：

```
缓存仍有效：warm_cost = prompt × 命中价
缓存已过期：warm_cost = prompt × 未命中价
expected_miss_cost = prompt × 未命中价 × 续用概率
expected_saving = expected_miss_cost − warm_cost
should_warm = expected_saving > 阈值
```

阈值与续用概率由调用方给出。当前 CLI 尚未自动预热，仅提供决策函数与单测（M3 范围）。

## 五、实测样例

2026-12-11 一次两轮调用（`deepseek-flash`，命中「全时谷价（兜底）」）：

| 步 | 未命中 | 命中 | 输出 | 费用 |
|---|---|---|---|---|
| 1 | 146 | 1408 | 55 | ¥0.000394 |
| 2 | 214 | 1408 | 17 | ¥0.000310 |
| 合计 | 360 | 2816 | 72 | ¥0.000704 |

构成占比：system 676 字符、tools 922 字符、history 10、tool_outputs 1、user 14。
说明在短任务里 **工具 schema 的常数开销占比最高**；长会话中会被历史摊薄。

## 六、待办

- 自动预热调度（按 provider TTL 排程）尚未接入循环。
- `idle_ms` 与实际间隔尚未贯通，当前恒为 0。
- 跨轮 `model_changed` 归因尚未接入。
- 与 Pi 的逐轮账本对照在 M5 完成。
