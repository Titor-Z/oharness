# 会话设计

> 本文定义会话是什么、存在哪里、事件怎么记、模型与思考档怎么切换、列表怎么来。
> 改动这里必须同步 `crates/oharness-core/src/{event,agent,session_meta,session_index}.rs`
> 与 `crates/oharness-serve/src/sessions_api.rs`。

## 一、定位

一个会话 = **一个工作区** + **一条 append-only 事件日志** + **一份可重建的索引文档**。

它同时是三个边界：

- **成本边界**：换模型会让前缀缓存整体失效，因此换模型是显式动作，不做按轮自动路由。
- **恢复边界**：进程崩溃后，会话可从日志逐行恢复，恢复后请求体前缀不变。
- **界面边界**：左栏一行即一个会话；新建会话不继承旧历史。

模型与思考档是**会话内的可变状态**：任意时刻可改，从下一次模型请求起生效，不需要新建会话。

## 二、存放位置

| 内容 | 路径 | 性质 |
|---|---|---|
| 事件日志（权威） | `~/.oharness/sessions/<workspaceKey>/<sessionId>.jsonl` | append-only；每进程各自追加，不加锁 |
| 会话索引（派生） | `~/.oharness/sessions/oharness.nodb` → 集合 `sessions` | 可整库删除、可用 `reindex` 重建；只由 serve 写 |
| 工作区映射 | `~/.oharness/sessions/workspaces.json` | 小文件，人类可读，CLI 也读 |
| 归档标记 | `~/.oharness/sessions/<workspaceKey>/<sessionId>.archived` | 空文件；让索引真可丢弃 |
| 改名标记 | `~/.oharness/sessions/<workspaceKey>/<sessionId>.title` | 用户改的名字；重建后保留 |

事件正文**不**进索引库：`.nodb` 单文件进程独占，多进程写会冲突；JSONL 是 Pi 的存档格式，
`emit` / `align` 与人工排查都依赖它。

## 三、事件模式

首行是会话头，其后每行一条事件：

```jsonc
{"type":"session","version":1,"id":"oh-1765500000000-3f9a","timestamp":"1765500000000",
 "cwd":"/Users/titor/harness","workspace":"1a2b3c4d","provider":"deepseek",
 "model":"deepseek-flash","reasoningEffort":"low"}
{"type":"model_change","timestamp":"...","provider":"zcode","modelId":"GLM-5.3"}
{"type":"thinking_level_change","timestamp":"...","level":"medium"}
{"type":"message","timestamp":"...","message":{"role":"assistant","provider":"zcode",
 "model":"GLM-5.3","thinkingLevel":"medium","usage":{...},"content":[...]}}
```

- 不新增 turn / step 事件：turn 由相邻 `user` 消息之间派生，step 即 assistant 消息条数。
- assistant 消息自带 `provider` / `model` / `thinkingLevel`，按步计价与审计不依赖事件顺序。
- 头里 `version` 预留迁移用；可选 `parentSession` 预留给将来的分支，现在不实现分支、压缩、历史改写。
- 老文件兼容：新增字段一律 `#[serde(default)]`，缺字段时从消息反推。

## 四、身份

- 会话 id：`oh-<epoch 毫秒>-<4 位十六进制>`，文件名安全、单调可排、永不复用。
- `workspaceKey`：工作目录绝对路径的短哈希；中文路径与特殊字符不进目录名。
- 会话归属工作区，不归属窗口；同一会话被两个客户端打开时，服务端按会话串行。

## 五、模型与思考档

- 绑定：`{ providerId, modelId, thinkingLevel }`，存在内存里的 `Arc<RwLock<..>>`，由切换接口与 agent 循环共享。
- 生效：agent **每一步**读一次绑定，因此切换从下一次请求起生效，本轮跑到一半也能切。
- 恢复优先级：最后一个 `model_change` / `thinking_level_change` > 会话头 > 配置默认。
- 白名单：无。菜单列出配置里的全部模型；供应商未配 key 也可切换（与 pi 一致），错误在下一步请求时返回并带字段路径。
- 思考档阶梯：`none` / `low` / `medium` / `high` / `xhigh` / `max`；可用档由模型自己声明（可带 API 参数值），`none` 表示不下发推理参数。
- 夹取：切模型时按最近可用档换算，平局取更强的一档，且自动夹取**不落到 `none`**（省钱需人显式选择）；夹取结果写回会话并落事件日志。
- 默认值：`agent.reasoningEffort`（默认 `low`），环境变量 `OHARNESS_REASONING_EFFORT` 可覆盖（parity 跑用）。
- 历史回放：两个通道都不回放 thinking 块，跨模型续聊安全，不污染请求体。

## 六、索引文档

```jsonc
{ "_id":"oh-..." , "id":"oh-...", "workspaceKey":"1a2b3c4d", "workspacePath":"/Users/titor/harness",
  "title":"把 numbers.txt 里的 1 改成 2", "titleSource":"derived",
  "createdAt":1765500000000, "updatedAt":1765500012345,
  "messageCount":7, "turns":3,
  "provider":"zcode", "model":"GLM-5.3", "thinkingLevel":"medium",
  "usage":{"input":0,"output":0,"cacheRead":0,"cacheWrite":0},
  "models":[{"provider":"deepseek","model":"deepseek-flash","steps":2,"usage":{...}}],
  "archived":false, "schemaVersion":1 }
```

- 索引：`workspaceKey + updatedAt(-1)`、`updatedAt(-1)`。
- 左栏两桶：`GET /api/sessions?includeArchived=1` 一次拉齐，前端按 `archived` 拆成「活跃」与「已归档」；后者置于列表底部折叠分组。
- `pending` 行：列表只返回 `messageCount > 0` 的会话，刚新建的空会话由前端本地持有并置顶，跑完第一轮后改由服务端列表接手。
- 标题：`titleSource=derived` 时取首条 user 文本（压空白、截 30 字）；用户改名后为 `user`；改回空串回落 derived。不调模型生成标题。
- 归档 = 隐藏：文件保留，列表默认不返回；`includeArchived=1` 可见；物理清理留给后续命令。
- `rebuild` 从日志重建全部；`reconcile` 增量对齐：重扫全部日志（别的进程可能追加过），补上漏掉的、摘掉已消失的。
- `titleSource=user` 与 `archived` 都落旁路标记文件，所以索引库可以整目录删掉重建而不丢用户数据。

## 七、并发与降级

- serve 内：`Sessions { root, index, runtimes }`；同会话串行、不同会话并行。
- 跨进程：JSONL 追加互不影响；`.nodb` 被占用时**降级为目录扫描**（列表仍可用），并打印 warning。
- CLI 的 `run` 不打开索引库，只写 JSONL；serve 启动时 `reconcile` 把 CLI 建的会话捡进列表。
- CLI 的 `sessions list|reindex|archive` 会打开索引库，因此 serve 在跑时会失败并提示先退出（单文件独占）。

## 八、接口

| 方法 | 路径 | 说明 |
|---|---|---|
| GET | `/api/sessions?workspace=&includeArchived=` | 摘要列表，`updatedAt` 倒序 |
| POST | `/api/sessions` | 新建空会话，`{provider?,model?,cwd?}` |
| GET | `/api/sessions/{id}` | `{meta, messages}`，消息已映射成前端契约 |
| PATCH | `/api/sessions/{id}` | `{title}` |
| POST | `/api/sessions/{id}/model` | `{provider,model}`，追加 `model_change` |
| POST | `/api/sessions/{id}/thinking` | `{level}`，追加 `thinking_level_change` |
| POST | `/api/sessions/{id}/archive` / `unarchive` | 归档 / 取消归档 |
| POST | `/api/turn` | `{sessionId, text}`，SSE 流式 |

错误统一 `{"message": "..."}`，文案带字段路径（如 `providers.zcode.apiKey`）。
