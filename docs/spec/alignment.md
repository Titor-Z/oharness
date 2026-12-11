# 请求体对齐方案（M1）

## 目标

让 `parity` 轨在**同一条会话事件记录**下，构造出与 Pi 相同的 provider 请求体。
判据不是字节相等，而是**规范化 JSON 深度相等**：对象键顺序与空白无关，
数组顺序、字段取值、字段存在性严格比较。

理由：provider 不关心键顺序；`serde_json` 默认按字母序排列对象键，
若以字节为判据会引入无意义的失败。

## 三层判据

| 层 | 内容 | 判据 | 状态 |
|---|---|---|---|
| A 构造性对齐 | 同一事件日志 → 同一请求体 | `oharness align` 输出 `normalized-equal` | **未验证**，缺少参考请求体 |
| B 机制对齐 | 预热决策、TTL 判定、未命中归因同构 | 假时钟单测 | 未开始（M3） |
| C 统计对齐 | 同任务多次运行总花费均值 | ±1% | 未开始（M5） |

## 参考请求体的获取方式

Pi 提供 `before_provider_request` 钩子，触发于请求发出前、payload 构建完成后，
`event.payload` 即完整请求体。录制扩展位于 `tools/pi-capture/dump-payload.ts`，
以 `-e` 临时加载，不修改 Pi 配置：

```bash
pi -e /Users/titor/harness/oharness/tools/pi-capture/dump-payload.ts
```

产物默认写入 `/tmp/oharness-payload/`，可用 `OHARNESS_PAYLOAD_DIR` 覆盖。

## 执行方式

```bash
# 1. 从 Pi 会话存档组装 OHarness 侧请求体
oharness emit --session <会话.jsonl> --cwd <工作目录> \
  --docs-root <Pi 安装目录> --out /tmp/oharness-payload.json

# 2. 与 Pi 录制的请求体比较
oharness align --left /tmp/oharness-payload.json --right /tmp/oharness-payload/pi-payload-*.json
```

`--docs-root` 必须指向 Pi 的安装目录（含 `README.md`、`docs/`、`examples/`），
否则系统提示词中的 `docs` 分段路径与 Pi 不一致。源码仓库下取
`pi/packages/coding-agent`；npm 安装取 `node_modules/@earendil-works/pi-coding-agent`。

## 已确认（有代码与单测支撑）

- 会话 JSONL 的结构：首行为 `session` 头，其后为事件行；消息体位于 `message` 字段。
- 消息角色：`user`、`assistant`、`toolResult`、`system`。
- `assistant` 的 `content` 为内容块数组，块类型含 `thinking`、`text`、`toolCall`；
  `toolCall` 带 `id`、`name`、`arguments`。
- `assistant` 消息带 `usage`（`input`、`output`、`cacheRead`、`cacheWrite`、`reasoning`、`cost`）。
- 系统提示词的分段与拼接规则：分段按 preamble、tools、rules、docs、model、cwd 顺序，
  preamble 不带标签，其余包成同名标签，段间以两个换行分隔。

## 已校准（以实录请求体为准）

2026-12-11 用 `pi -p` 加录制扩展取得两份真实请求体（首轮与工具返回后的第二轮），
逐条校准结果如下：

| 项 | 实录结果 | 处理 |
|---|---|---|
| 顶层字段 | `model`、`messages`、`stream`、`stream_options`、`max_tokens`、`tools`、`thinking`、`reasoning_effort` | 已实现 |
| `stream_options` | `{"include_usage": true}` | 已实现 |
| `thinking` | `{"type":"enabled"}` | 已实现，可关闭 |
| `reasoning_effort` | `"low"` | 已实现，可配置 |
| `max_tokens` | `384000` | 已实现，可配置 |
| 系统消息 | `{"role":"system","content":"<完整文本>"}` 字符串 | 已实现 |
| `model` 分段 | 默认不出现 | 已改为可选，不再自动生成 |
| 用户消息 content | 内容块数组 `[{"type":"text","text":...}]` | 已实现 |
| assistant 消息 | `content: null` + `tool_calls` + `reasoning_content: ""` | 已实现 |
| 工具消息 | `{"role":"tool","content":"...","tool_call_id":"..."}` | 已实现 |
| 会话内 system 消息 | 不进入 provider 消息 | 已跳过 |
| 工具 schema | 全部属性列入 `required`；可选参数为 `anyOf:[<类型>,{"type":"null"}]`；`additionalProperties:false`；`strict:true` | 已实现 |
| thinking 块回放 | 不重放，`reasoning_content` 恒为空串 | 已实现 |

## 验收记录

```
$ oharness emit --session <Pi 会话> --cwd <工作目录> --docs-root <Pi 安装目录> --upto 2
$ oharness align --left emit.json --right pi-payload-<首轮>.json
差异条数：0
结论：normalized-equal

$ oharness emit ... --upto 4
$ oharness align --left emit.json --right pi-payload-<工具返回后第二轮>.json
差异条数：0
结论：normalized-equal
```

两份请求体规范化后均为 5812 / 6133 字节，与 Pi 侧完全一致。
`--upto N` 用于截取会话前 N 条消息，逐轮对齐历史请求体。

## 已知限制

- **压缩会话未对齐**：`compaction` 事件会改变历史起点。`emit` 会报告压缩事件次数，
  但对压缩后的历史重建尚未实现，此类会话不对齐。
- 图片内容块、`context_edit` 事件尚未处理。

## 状态

A 层判据（构造性对齐）**已达成**：同一 Pi 会话在首轮与工具返回后第二轮均输出
`normalized-equal`。B 层（成本机制）与 C 层（统计对齐）分别在 M3、M5 进行。
