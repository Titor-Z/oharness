# 讨论记录

> 记录方式：会议记录员口吻、陈述句、知识点与重点提炼、剔除情感语句与语气词。
> 每条讨论绑定一个 `TaolunID`，用于与进度、发布历史互相追溯。

---

## TL20261211T034519 — OHarness 立项与技术路线

- 参与方：用户、AI
- 时间：2026-12-11
- 议题：自研 harness 的动机、技术选型、agent 基座选型、成本策略、插件形态、项目规范

### 议题一：项目动机

- 结论：自行实现 harness。现有商业 harness 面向自家模型定制，功能持续叠加，资源占用偏高。
- 用户判据：性能优先，且成本优先于性能。
- 记录：目标形态为桌面应用，底层为自研 agent 运行时。

### 议题二：技术栈

- 结论：底层 Rust，桌面外壳 Tauri，前端 Svelte 5 + Tailwind + TypeScript。
- 结论：Bun 仅作为前端工程环境（包管理与 Vite 构建），不作为运行时出现。
- 结论：数据库选用 `nosqlite`（Rust crate `nodblite`，仓库 `Titor-Z/nosqlite`，tag `v0.7.2`，redb 3 之上的文档语义层）。
- 勘误（TL20261211T034519 补记）：`nodblite` 的文件由进程独占，同库不可多进程写。因此它只承载会话索引与可变元数据，会话正文仍以 JSONL 事件日志为权威（见 `docs/spec/session.md`）。
- 知识点：Tauri 形态下运行时只有两个进程——Tauri 宿主与 WebView；若引入 Bun sidecar 会形成三进程，与低内存目标冲突。
- 知识点：WebView 自身即构成 80–150MB 的空闲内存基线，因此性能目标应定义为「会话增长时内存不退化」，而非「启动更快」。

### 议题三：参考项目定位

- 结论：项目目录下存在三个参考仓库，定位如下。
- `deepseek-harness`：产品化全家桶。60+ 子包、3384 个非测试 TS 文件，覆盖 ACP、browser-use、sandbox、team、LSP、MCP、插件市场等。价值在 UI 与交互范式，反例在规模。
- `FreeHand`（Microsoft）：研究导向的最小 harness。模型可见运行时说明约 200 词、仅一个 `bash` 工具、上下文以「模型可编辑的 transcript 文件」形式提供。仓内规则明文禁止 plan mode、todo、sub-agent、自动压缩、审批提示。价值在减法边界。
- `pi`：当前日常使用的 TUI agent。5466 个非测试 TS 文件、12 个包、无插件市场。价值在成本机制与工具行为细节，是本项目的蓝图基线。
- 知识点：三者均为 MIT 许可，逐字复用 prompt 与工具描述在许可范围内，需保留版权声明。

### 议题四：agent 基座选型

- 结论：不以 Pi 的代码为基座，改以 Pi 为**行为规格**基座，用 Rust 重写。不采用源码移植。
- 结论：明确排除「Pi 作为引擎子进程」路线，因其引入常驻 Node 进程与双进程 IPC，与低内存目标冲突。
- 知识点：agent 循环本体规模有限。FreeHand 运行时合计约 5,284 行 Python，其中主循环 1,890 行；deepseek-harness 的循环实现 `agent-loop/src/agent.ts` 为 727 行。复杂度主要来自 UI、集成与插件体系。
- 知识点：跨语言移植存在异步语义不对应问题（TS `async` / Python `asyncio` 与 tokio 的取消、流、选择语义无一一映射），逐行翻译产物质量低于重写。

### 议题五：从 deepseek-harness 吸收的架构范式

- 结论：采用 append-only 会话事件日志 + 派生历史。
- 结论：采用 turn / step 两级语义：step 为一次模型请求及其工具调用，turn 为零到多个 step。
- 结论：采用 system prompt 分段组装，段按 id 确定性排序。
- 结论：采用工具三段流水线（pre / execute / post），审批挂载于 pre 阶段。
- 结论：不采用 Cordis 插件树、多 profile / bundle 合成机制、Electron 组织方式。
- 知识点：deepseek-harness 的核心原则为「模型可见即已记录」——模型所见上下文必须能从日志重建，历史由纯函数派生，永不就地改写。
- 知识点：Rust 侧不得实现运行时插件树，扩展点应使用 struct + impl + trait 的编译期装配，避免动态派发与注册表遍历。

### 议题六：成本机制分析

- 取材：用户 `~/.pi/model-pricing.json`（单位：¥/百万 token）。

| 模型 | 时段 | 输入未命中 | 输入命中 | 输出 |
|---|---|---|---|---|
| deepseek-v4-flash | 谷 | 1 | 0.02 | 4 |
| deepseek-v4-flash | 峰 | 2 | 0.04 | 8 |
| deepseek-v4-pro | 谷 | 4.5 | 0.15 | 13.5 |
| deepseek-v4-pro | 峰 | 9 | 0.3 | 27 |
| glm-5.3-flash | 标准 | 0.8 | 0.23 | 2.8 |
| mimo-v2.6-flash | 标准 | 1 | 0.02 | 2 |
| Ling-3.2-flash | 免费期至 2026-11-17 | 0 | 0 | 0 |

- 知识点：缓存命中价与未命中价相差约 50 倍（deepseek-v4-flash 为 0.02 对 1）。峰谷价差为 2 倍。模型档位差约 4.5 倍。
- 知识点：以 30k 上下文、400 token 输出、flash 谷价计，缓存全命中一轮约 ¥0.0022；缓存未命中一轮约 ¥0.032。一次未命中约等于 14 轮正常请求。
- 知识点：缓存命中状态下输出占单轮成本约 73%，输入成本接近可忽略。
- 知识点：压缩策略回本周期约 50 轮（一次重写 20k 前缀的未命中成本 ¥0.02，每轮节省 ¥0.0004）。故自动压缩在长会话中为负收益。
- 知识点：glm-5.3-flash 的缓存折扣仅 3.5 倍。解不等式 `0.02H + 4O < 0.23H + 2.8O` 得 `H > 5.7O`；输出 400 token 时上下文超过约 2,300 token，deepseek-v4-flash 即更便宜。glm 仅适用于极短的一次性调用。
- 知识点：mimo-v2.6-flash 与 deepseek-v4-flash 的输入价相同，输出价为其一半，稳态成本约为后者的 63%。
- 知识点：更换模型会使整段前缀缓存失效。因此「按轮次选择最便宜模型」为负收益策略。
- 勘误（TL20261211T034519 补记）：上一行结论「模型选择只能发生在会话边界」作废。模型与思考档改为会话内可变状态，任意时刻可改、从下一次请求生效（对齐 Pi TUI 的手感）；仍然不做按轮自动路由。每次切换的缓存失效代价在界面上提示，不阻止。
- 知识点：频繁新建会话将反复支付首轮全量未命中成本。一个 50 轮长会话的成本低于拆分为 10 个 5 轮短会话。
- 结论：成本优化杠杆按收益排序为——保持缓存连续（数量级）、控制输出长度（大）、工具输出截断（大）、按时段与任务难度选档（中）、缩减每轮常数 token（小）。

### 议题七：Pi 的成本机制清单（基线）

- 结论：以下机制为 `parity` 轨必须复刻的内容。
- `cache-warmer`：以 `warmCost` 对 `missCost × 续用概率` 计算期望收益，超过最小期望节省阈值才发送预热请求。
- `cache-stats`：逐条检测未命中，归因至空闲时长与模型更换，累计浪费 token 与金额。
- 按 provider 区分缓存 TTL。
- 工具输出双阈值截断：2000 行与 50KB 先到者胜，不返回残缺行；grep 匹配行上限 500 字符。
- 输出长度守卫。
- 动态工具加载，不活跃工具不进入 schema。
- token 估算与用量归集。
- 知识点：在 50 倍缓存价差下，预热机制的收益高于 Pi 自身所面对的场景，是本项目唯一可能优于 Pi 的环节。
- 结论：Pi 的自动压缩策略不予采纳，改为默认关闭、仅在接近上下文窗口上限时触发。

### 议题八：插件与扩展形态

- 结论：目标为自有能力沉淀，不做对外插件生态。
- 结论：主进程不加载任何外部代码。扩展形态限定为三类——声明式 TOML 规则、外部脚本（stdin/stdout 单行 JSON）、编译期 trait 实现。
- 结论：钩子集合限定为五个：`session_start`、`pre_request`、`pre_tool`、`post_tool`、`turn_end`。
- 结论：脚本动作限定为四个：`pass`、`replace`、`block`、`inject`。
- 知识点：Pi 的扩展为进程内 TS 模块，具备 40 个生命周期事件与完整 OS 权限，其能力依赖 JS 的动态导入与进程内对象访问，Rust 无法亦不应复制。
- 知识点：Rust 无稳定 ABI，进程内插件方案（`abi_stable`、`stabby`）会使插件与编译器版本绑定。
- 知识点：wasm 的定位是沙箱而非能力扩展。需要执行命令、访问文件系统或网络的长任务不适合 wasm；纯函数类扩展（价格规则、文本变换）适合作为后续可选项。
- 知识点：Bun 已作为前端工程环境引入，可直接充当外部脚本扩展的运行时，无需新增依赖。

### 议题九：成本基线与验收判据

- 结论：端到端单次运行无法达到 ±1%，因模型采样导致 turn 数波动。
- 结论：±1% 判据拆分为三层——构造性对齐（同一事件日志构造出的请求体规范化后深度相等）、机制对齐（预热决策、TTL 判定、未命中归因同构）、统计对齐（同任务多次运行的总花费均值在 ±1% 内）。
- 结论：验收阶段必须产出租金日志对比报告，作为 2.0 版本设计目标的输入。
- 知识点：为达成构造性对齐，system prompt 文本、工具 description、工具参数 schema、截断常数须逐字复用 Pi 原文。
- 知识点：比较判据应为规范化 JSON 深度相等（键排序、空白无关），而非字节相等，以规避序列化细节差异。
- 知识点：Pi 提供 `before_provider_request` 钩子，可直接 dump 原始请求体，无需抓包代理。
- 知识点：双方 usage 字段命名不同（Pi 为 `input`/`cacheRead`/`cacheWrite`/`output`；DeepSeek 为 `prompt_cache_hit_tokens`/`prompt_cache_miss_tokens`；Anthropic 为 `cache_read_input_tokens`/`cache_creation_input_tokens`），须归一化为同一账本结构后再比较。

### 议题十：双轨策略

- 结论：设立 `parity` 轨与 `gains` 轨。`parity` 轨与 Pi 请求体一致，为成本基线；`gains` 轨逐项开启改进，每项独立开关。
- 结论：默认启用 `parity` 轨，`gains` 轨全部关闭。
- 结论：改进项分为两类。A 类不改变请求体，可默认开启（事件日志与派生历史、turn/step 词汇、工具三段流水线、prompt 分段组装、禁止自动压缩、Rust 运行时优化）。B 类改变请求体，须独立开关并量化（prompt 精简、模型可编辑 transcript、工具集裁剪、截断阈值调整、压缩阈值策略、模型路由与时段路由）。
- 知识点：任何改变 prompt 文本、工具 schema 或消息序列的改进都会使 ±1% 判据失效，故须与基线隔离。

### 议题十一：开发起点

- 结论：先实现 CLI 形态，桌面形态后置。
- 结论：第一个可执行里程碑为「请求体对齐」，先于任何模型调用。
- 知识点：成本证据只能从 CLI 形态获得，桌面 UI 不产生成本数据；先做桌面的结果是在数周内无法回答成本差异问题。
- 知识点：若请求体无法对齐，则 ±1% 目标自起点即不成立，后续实现失去依据。

### 议题十二：项目规范

- 结论：项目名为 OHarness。根目录 `AGENTS.md` 承载进度看板、开发规范、开发流程与 2.0 目标区块，不纳入版本控制。
- 结论：`docs/Taolun.md` 存放讨论记录，`docs/Cognition.md` 存放认知修正，`docs/Release.md` 存放版本记录，`CHANGELOG.md` 仅保留最新版本。
- 结论：Rust 代码遵循 Google Rust Style Guide（行宽 100、禁止 glob import、enum 优于 bool、`expect` 优于 `unwrap`、借用优于深拷贝）。
- 结论：里程碑序列为 M1 请求体对齐、M2 最小循环、M3 账本与成本引擎、M4 工具与审批、M5 验收对照、M6 增益量化、M7 桌面、M8 定 2.0 目标。

### 议题十三：左栏接入真实会话（TL20261212T010910）

- 现状：M1–M6 已完成；M7 与 M7b 的未完成项重复指向同一批界面口子，其中左栏会话列表仍是硬编码两行。
- 结论：优先补左栏，因其后端接口（列表 / 新建 / 读取 / 改名 / 归档 / 切模型 / 切思考档）已全部就绪，是唯一「只差前端接线」的项。
- 结论：本轮范围固定为列表、新建、打开并回放历史、重命名、归档与取消归档；删除会话、右键菜单、多工作区分组、排序切换、拖拽排序、轨迹面板、Tauri 宿主均不在本轮。
- 结论：「已归档」入口放在左栏列表底部的折叠分组，归档后行消失，展开可取消归档，避免归档成为单向黑洞。
- 结论：重命名复用 `InlineEditor`（Enter 保存、Esc 取消、IME 组合期不提交）；保存空串即取消改名，由后端回落到派生标题。
- 结论：后端列表只返回「有消息」的会话，因此刚新建的空会话不经过服务端列表，改由前端本地持有 `pending` 行，跑完第一轮后由列表接手。
- 结论：桥地址收敛到 `web/src/lib/api/bridge.ts` 一处常量，两个客户端共用同一请求层。
- 知识点：现状中存在两处接线缺陷——`turnClient` 默认端口仍为 8787（配置已改 8788），且请求体不含 `sessionId`，导致每轮都在后端新建会话，左栏永远接不上。
- 知识点：`session_meta.rs` 用 `rename_all = "camelCase"`；其内嵌的 `Usage`（`event.rs`）只有 `cacheRead` / `cacheWrite` 两字段带显式 `rename`，实际响应也是 camelCase，TS 类型按 camelCase 写。旧文件缺这两个字段时由 `default` 补零。
- 知识点：`/api/sessions/{id}` 返回 `{ meta, messages }`，其中 assistant 消息的 `usage` 是 `{input, cached, output}`（`input` 已是「未命中 + 命中」之和），与 `done` 帧的口径一致。
- 知识点：`POST /api/sessions` 会先用配置里的默认供应商构建 agent，供应商无凭证时直接返回「缺少 apiKey」；前端把这类失败显示在左栏底部错误行。

### 议题十四：左栏对齐 dsh 行结构与菜单（TL20261212T011752）

- 现状：以用户提供的四张 dsh 截图（`01.11.26` / `01.11.35` / `01.11.45` / `01.12.08`）为参照，左栏与 dsh 在行尾信息、悬停动作条、菜单项与快捷键上存在差距。
- 结论：本轮只对齐行结构与菜单，不动横向尺寸；已归档仍用折叠分组（方案 A），视为已知偏差并记入台账。
- 结论：会话菜单保留三项——重命名、复制 Session ID、归档；置顶、分叉、在应用中打开因后端无对应能力，按 2.6「未实现入口删除」不渲染。
- 结论：快捷键只做 ⌘N 新建、⌥⌘G 改名、⌥⌘A 归档，输入框聚焦时不拦截。
- 知识点：dsh 的行本体是 `div` 而非 `button`，因为行内要嵌动作条按钮；按钮不能嵌套，故我们的行也一并改为 `div` 加 `role="button"`，动作按钮内自行吞冒泡。
- 知识点：dsh 的行尾是「静息态时间」与「悬停动作条」二选一（`.rowResting` / `.rowActions`），不是叠加；空会话（`row.blank`）两样都不渲染。
- 知识点：行内相对时间不带「前」后缀，只有 hover 卡片用 `time.ago` 模板；阈值依次为 1 分钟 / 1 小时 / 1 天 / 30 天 / 365 天。
- 知识点：`--dsh-workspace-indent` 在 `ui-workspace` 的 CSS 里引用但未找到定义处，dsh 行文字的净落点无法仅凭源码复算，故横向值继续沿用截图实测。

### 议题十五：未配凭证时的新建会话与错误呈现（TL20261212T012505）

- 现象：点击工作区行的新建会话钮后，列表没有出现新行，而是在会话行位置冒出一行红色「供应商 deepseek 缺少 apiKey」。
- 结论：两个独立问题。其一，`ProviderConfig::from_resolved` 对空 `apiKey` 直接报错，与 `docs/spec/session.md` 第五节「未配 key 也可切换」相矛；其二，错误行被渲染在会话列表流内，看起来像一条会话行。
- 结论：空凭证放行，错误延后到 `stream_completion` 首次请求时报出并带供应商 id；左栏错误提示从列表流移到列表下方（带底色与关闭钮）。
- 知识点：新建会话与切模型的共同前置都是构建 `ProviderConfig`，因此凭证校验放在那里会把「未配 key 就不能建会话」写进行为，而 pi 的行为是允许先建后报。

### 议题十六：会话面三缺陷（TL20261212T013106）

- 现象：回车后输入框文字不清空；助手回答不是逐字出现而是成批跳出；内容增长时视图不跟随滚动。
- 缺陷一结论：`ComposerCard` 的 `textarea` 是非受控元素，`send()` 只清空 `draft` 状态，DOM 值不变。改为受控绑定 `bind:value={draft}`，发送后由状态驱动清空并复位高度。
- 缺陷二取证：直连 `/api/turn` 按帧打时间戳，9 帧分布在 430ms（间隔 40–80ms），后端逐帧 `flush` 正常。问题在前端：每个增量都让整段 Markdown 重新 parse + 高亮。
- 缺陷二测量：`renderMarkdown` 单次耗时 500 字符 9.3ms、2000 字符 16.9ms、5000 字符 34.0ms、10000 字符 54.2ms、20000 字符 69.6ms。按 15–25 帧/秒的增量频率，每个 token 一次全量重算会把主线程打满，文字成批跳出。
- 缺陷二修法：新增 `StreamBuffer`，增量先入队、按动画帧合并成一次写入，渲染成本从「每个 token 一次」降到「每帧最多一次」；一轮结束时 `flush()` 补齐最后一帧。
- 缺陷二降载判断：实测跳过 shiki 高亮对成本影响不足 10%（含代码块 6840 字符 49.5ms，纯段落 8640 字符 42.4ms，归一化后同档），瓶颈在 micromark 解析本身。因此不做「流式期间退化为纯文本」，保持 Markdown 实时渲染；超长回答（>10k 字符）帧率降到 14–18fps，属可接受范围。
- 缺陷三结论：转录区只有 `overflow-y: auto`，没有任何跟底逻辑，新内容长在视口外。新增 `ScrollFollow`（阈值 25px，对齐 dsh `use-chat-reading.ts:7` 的 `FOLLOW_THRESHOLD = 24`，实际用 24+1）：跟底时贴底，用户上滚即脱离，切会话与首屏强制跳底，`ResizeObserver` 覆盖 composer 增高与窗口缩放。

### 议题十七：会话可删除、幽灵行剪除、空会话丢弃（TL20261212T013726）

- 需求三项：左栏要有删除会话的入口；源日志已消失的会话不应继续留在列表里；新建后没发过任何内容就切走的空会话应被丢弃。
- 后端结论：新增 `DELETE /api/sessions/{id}`，一次删掉日志、`.title` 与 `.archived` 标记并同步摘除索引文档；`list` 每次返回前对每条索引记录做一次日志存在性校验，缺文件的记录直接摘索引，等于把「幽灵行」的清理从启动时的一次 reconcile 扩展到每次列表。
- 前端结论：`SessionsStore.remove()` 删除并回落空态；`discardPending()` 在 `create()` 与 `open()` 前清掉未发消息的空会话（本地行与服务端日志一起删），保证只有「有内容」的会话才留下。
- 删除入口放在行菜单的危险项（带分隔线与危险色），执行前用原生 `confirm` 二次确认——因为它是唯一会真正删除磁盘文件的动作。
- 知识点：dsh 没有「删除会话」菜单项（只有工作区的删除），此项是按产品需求新增，不构成对 dsh 的偏差，但需要在 `ui-diff.md` 台账注明来源。

### 议题十八：确认弹窗改用自有组件（TL20261212T014001）

- 结论：删除会话的二次确认不使用浏览器原生 `confirm`。新增 `web/src/lib/ui/modal/ConfirmDialog.svelte`，由既有 `Modal`（遮罩 + 面板材质 + Esc 关闭）加两个 outline 按钮组成，结构照 dsh `ui-workspace/.../WorkspaceDialogs.tsx` 的删除分支：标题 + 说明 + 右下「取消 / 删除」，危险动作按钮文字与描边改错误色。
- 实现细节：`Button` 补一个可选 `style` 属性，用于把 `--dsh-button-outline-color` 覆成危险色；outline 按钮的边框由该变量驱动（`button.css` 的 hairline box-shadow），改 `border-color` 无效。
- 知识点：Svelte 5 里 `{#snippet title()}` 的 snippet 名会遮蔽同名 prop，导致「声明未使用」报错。需要把 prop 解构改名（`title: heading`）后再在 snippet 里引用。

### 议题十九：工作过程与思考渲染（TL20261212T014650）

- 需求：左栏之后的会话正文要能看到 dsh 那样的工作过程——「已完成，用时 X 秒」可折叠的过程壳、过程行（已完成分析 / 已读取文件 / 执行了命令 / 已写入工具）、以及「思考」折叠块；且这些展示必须与设置页的「工作步骤展示」「工作步骤收起时机」「收起后显示的回复」三项相互作用。
- 现状缺口：上游已解析 `reasoning_content` 与 `thinking_delta` 并写进 JSONL 的 `ContentBlock::Thinking`，但服务端只推文本增量，历史回放只挑 Text 块，前端消息也没有 thinking / 工具字段；设置页那三个选择器只写 localStorage，没有消费方。
- 展示策略照 dsh `ui-chat/src/client/presentation-policy.ts:27-58` 的四档映射，不自行发明：
  - 简洁：折叠完成轮、过程分组成组头、无运行中详情、无已结束思考摘要预览；
  - 标准：同上，打开运行中详情与已结束思考摘要预览；
  - 详细（dsh 默认）：仅历史轮分组；
  - 完全展开：不折叠完成轮、不分组的平铺、程序调用行常开。
- 收起时机取 `chat-settings.ts`：`completion`（回答结束后立即收起）与 `next-input`（下次有新消息时收起）；收起后保留的回复取 `all`（全部回复）与 `final`（仅最终回答）。
- 结论：不照搬 dsh 的节点快照加订阅架构（那是为多视图与插件位准备的），我们按「行为对齐 + 自有 store」实现：后端推事件、前端按轮组织渲染，同一套字段足够表达 dsh 的可见行为。设置页的中文文案要与内部 id 映射，旧数据（存的是中文）做一次迁移。

### 议题二十：推理等级与模型能力上桌（TL20261212T020632）

- 反馈：界面里既不能在设置切推理等级，也不能在对话框切；上下文长度同样无处可见。
- 事实核定（真实接口探测，非推断）：
  - 我们的请求体本身是对的：`thinking: {type: "enabled"}` + `reasoning_effort` 能拿到 `reasoning_content`；只发 `reasoning_effort` 或都不发时上游不返回推理。
  - 推理为空的真实原因是档位没经过模型映射，以及部分轮次模型自己不出推理（同一份请求重复两次，一次有推理一次没有，属模型行为）。
  - 缺的是产品面：默认档 `low` 被直接写进请求体，没有查模型的 `thinkingLevelMap`；配置接口只暴露 `reasoning` 布尔，没有可选档位清单；界面没有切换入口。
- 结论：
  - 请求体按 pi 的 `openai-completions.ts` 规则处理档位：`off` 不下发；映射给字符串用映射值；映射为 `null` 或缺档回落到档位名。
  - 配置接口 `/api/models` 与 `/api/providers` 为每个模型给出 `efforts`（档位 id、中文名、真正写进请求体的 `wire`）与 `defaultEffort`。
  - 新建会话接受 `thinkingLevel`，并在走默认供应商 / 模型时也要覆盖档位（首版漏了这一步，实测会话仍是 `low`，已修）。
  - 界面：composer 的模型 chip 改为两级菜单（模型 / 推理等级），对齐 dsh `ModelSelect.tsx` 的根面板；已有会话切的是会话本身（`POST /sessions/{id}/model|thinking`），没有会话时改新会话默认。设置页新增「新会话推理等级」与只读的「上下文窗口」。
- 认知修正：上下文长度不是请求参数，而是模型能力。dsh 与 pi 都把它当作模型元数据（挑窗口更大的模型，或在模型设置里改 contextWindow / maxTokens）。所以本轮做「可见」，不做「可切」；真正的编辑入口属于模型设置页，另立任务。

### 议题二十一：模型设置页与会话内切换闭环（TL20261212T020955）

- 需求：设置里要能改模型的容量与凭证；对话框切模型/推理等级后，界面各处要一致。
- 后端新增 `PATCH /api/providers/{provider}/models/{model}`，body 只接受 `contextWindow` 与 `maxTokens`，写进 `providers[provider].modelOverrides[model]` 后走一遍 `Config::validate`。这两项是模型元数据，与 pi / dsh 的存放位置一致。
- `ModelPatch` 的序列化补 `skip_serializing_if = "Option::is_none"`：此前把一份只改 `contextWindow` 的覆盖写进磁盘会带出十个 `null` 字段，配置越写越脏。
- 模型页（`ModelsSection`）此前只能看不能改。现在每个模型行给出容量（`1M 上下文 · 384K 输出`）、推理档清单、`设为默认` 与 `容量` 编辑；容量编辑直接写回配置文件并重读名册。
- 会话内切换的断点：`SessionsStore.patch()` 遇到 `pending` 会话时把本地那一行置空，导致新建会话里切模型后整行从左栏消失。改为原地更新。
- composer chip 与模型菜单都改读「pending → 活跃 → 已归档」三段查找，因此新建会话、历史会话、归档会话都能正确显示当前模型与档位。

### 议题二十二：配置入嵌入式库与思考档位重做（TL20261212T023225）

- 教训：`nodblite` 是嵌入式数据库（SQLite 同类，进程内零配置），此前以「需要单独服务」为由把配置留在 `config.json`，是用错了库的形态。
- 存储结论：`~/.oharness/oharness.nodb` 为唯一真相，集合 `config`（单文档，含 `schemaVersion`）与 `sessions`（既有索引）同库；每次写入后导出只读镜像 `config.export.json`，镜像里的字面量凭证替换为占位，`$ENV` / `!command` 原样保留。首启若只有旧的 `config.json`，导入后把原文件改名 `config.json.imported`。访问一律「惰性开关 + 退避重试」，服务端与命令行可交替使用。
- 档位结论（比较 pi / dsh / FreeHand 后取长补短）：
  - 阶梯用 FreeHand 的 `none, low, medium, high, xhigh, max`（去掉 `minimal`，pi 老配置读入时映射为 `low`）；
  - 可用档由模型自己声明（dsh 的做法），每档带可选 API 参数值（pi 的做法），`none` 表示不下发推理参数；
  - 夹取用 FreeHand `fit_effort`：最近的可用档、平局取更强的一档，且**自动夹取不落到 `none`**——省钱由人显式选择；
  - 显式选 `none` 立即生效并落事件日志，切模型时把夹取结果写回会话，界面不显示假档位。
- 界面结论：档位标签只翻译 `none`（「关闭思考」），其余显示 id；模型菜单与设置页都读后端给的档位列表；模型页可编辑档位（勾选、填参数值、标默认）。

### 议题二十三：档位声明纠正与覆盖可清除（TL20261212T023522）

- 用户指出 `deepseek-flash` 档位数量不对。核对 pi 内置目录：`DEEPSEEK_V4_FLASH_THINKING_LEVEL_MAP` 是 `low/high/max`（`minimal`、`medium` 为 null），我此前按 `none/low/high` 声明，漏了 `max`，已补齐为 `none/low/high/max`（默认 `low`）；`deepseek-v4-pro` 仍为 `none/high/max`（默认 `high`）。
- 现场核对：直接向 DeepSeek 探针六档都"接受"，说明上游不校验取值，档位集合只能来自厂商文档与内置目录，不能靠试探推断。
- 新增 `levels: null` 语义：`PATCH /api/providers/{p}/models/{m}` 传 `levels: null` 时清掉用户覆盖里的档位声明，回到内置目录接管。此前一旦改过档位，内置目录更新就再也传不到界面。
- 顺手清掉了本机库里残留的 flash 档位覆盖（只保留 `contextWindow` 覆盖）。

### 议题二十四：取消单轮步数上限（TL20261212T024138）

- 用户报错「超过最大步数限制：20」，并指出 dsh 没有这种限制。
- 核对：dsh 全仓无 `maxSteps` / `max_turns` 一类上限；FreeHand 有 `max_turns`，但默认 1000、交互式会话显式设为 `None`（注释：不设上限，人随时可以打断）。
- 结论：步数上限不是产品功能，是无人值守批处理才需要的东西。oharness 改为 `agent.maxSteps` 默认 `0`＝不限；设置页给一行「单轮步数上限」（0 表示不限），供需要时收紧。
- 撤回：先前我自造的「同参数连续三次即判原地打转」的保护已删除——那是替模型做判断，没有依据。
- 中止时的文案改为可操作：说明本轮达到上限、可在设置放宽或直接回复「继续」；界面在错误行旁给「继续」按钮，一键重发「继续」。

### 议题二十五：删除单轮步数上限功能（TL20261212T024423）

- 结论：该功能整体删除，不只是改默认值。`agent.maxSteps` 字段、`AgentConfig.max_steps`、循环上限与对应错误、设置页那一行、「继续」按钮全部移除；`run_turn` 改为无上限循环。
- 迁移：旧配置文档里的 `agent.maxSteps` 在读取时丢弃，避免 `deny_unknown_fields` 拒绝已存在的库。

### 议题二十六：权限 chip 接入（TL20261212T025329）

- 现状问题：输入框下方「工作区内修改」是写死的装饰按钮，没有菜单、没有接口；后端 `agent_config` 只接受 `read-only`，其余策略直接报「桥暂不支持」，所以写操作一律被拦。
- 做法：策略枚举改为 `read-only` / `workspace-write` / `full-access`（`ask` 没有交互审批通道，删除而不是留假开关，符合「未实现删除而非替代」）；新增 `GET|POST /api/policy`；`workspace_write()` 放行 read/write/edit、命令仍需显式规则，`full-access` 等价 `permissive()`。
- 界面：chip 变成三档菜单，文案照 dsh `ui-permission-presets` 的 locale（仅可查看 / 工作区内修改 / 完全权限）；选「完全权限」先用 `ConfirmDialog` 二次确认（dsh 同样有风险闸门）。
- 口径：策略是全局配置、下一轮对话生效（工具注册表每轮按当前配置重建），不做会话内独立策略——dsh 是会话内切换，这里是有意收窄，已在 `ui-diff.md` 登记。

### 议题二十七：权限改为会话级（TL20261212T025824）

- 参照 dsh：权限预设 = 「沙箱模式」× 「审批策略」两个独立旋钮的捆绑，切换写会话事件（`permission/preset`、`sandbox/mode`、`approval/policy`），当前值由会话投影折叠；可选项来自进程级目录。
- 参照 FreeHand（Microsoft）：没有沙箱也没有审批提示，边界由用户画（容器 / 虚拟机），边界内一切决策归模型。
- oharness 取 dsh 的结构（会话级 + 事件溯源）、取 FreeHand 的克制（不做假审批）：策略存进会话日志（`PolicyChange` 事件），`SessionMeta.policy` 由日志折叠；配置里的 `agent.policy` 降级为「新会话默认」。
- 实现：`Runtime` 同时持有审批规则与策略名，工具调用按当前规则逐次判定（不再缓存注册表）；`Agent::set_policy` 写事件；新增 `POST /api/sessions/{id}/policy`；建会话时无论是否与默认相同都落一条策略事件，保证回读有值。
- 实测：建会话带 `read-only` → 回读 `read-only`；切 `workspace-write` → 回读 `workspace-write`，write 工具落盘成功；重启进程后策略仍在。

### 议题二十八：浮层玻璃材质与液态玻璃规范（TL20261212T035543）

- 现象一：暗色下权限菜单是白底。测量值 `rgba(252,253,254,.52)`，文字却是暗色主题的浅色。原因：语义名写成 `@theme` 里的 `--color-glass-surface: var(--glass-surface)`，该声明落在 `:root`，CSS 自定义属性里的 `var()` 在**声明处**求值，`:root` 上只有亮色值，暗色的 `body[data-ds-dark-theme]` 覆盖对它无效。修法：亮暗两套直接定义 `--color-glass-surface` / `--color-glass-border`，不再经别名转发。
- 现象二：六个菜单各写一份材质声明，观感不统一。做法：材质收成 `app.css` 的 `.glass-surface` 单一来源，组件只留定位、圆角与内边距。
- 参考 Apple HIG「Materials」与 Liquid Glass：玻璃层靠模糊、饱和、顶部掠光、发丝描边、投影立起来，而不是靠加深底色。取值：暗色底 `rgba(40,41,46,.2)`、亮色 `rgba(252,253,254,.3)`，掠光暗 `rgba(255,255,255,.08)` / 亮 `.6`，`blur(30px) saturate(170~180%)`，`inset 0 .5px 0` 内高光边。
- 两个坑：`-webkit-backdrop-filter` 必须写在标准属性前面，否则 CSS 压缩会把标准属性当冗余删掉（产物只剩 `-webkit-`，Firefox 没模糊）；对话框不能上玻璃——底下压着黑色遮罩，半透明底会算出亮灰面板。
- 左侧栏菜单仍显得比 composer 上的菜单「实」：它底下的侧栏是不透明底，没有内容可模糊。属于环境差异，不为它单独调 alpha。
- 规范落成 `docs/spec/liquid-glass.md`（原理、取值、用法、禁令、验证方法），`ui-kit.md` 开头加指路。

### 议题二十九：输入框运行状态与中断（TL20261212T035543）

- 现状：运行时输入框右下角只有一枚被禁用的发送按钮，既看不出正在跑，也没有任何停下手段。
- 做法：`busy` 时右下角改为「正在运行」（`TextShimmer` 扫光）加停止按钮；发送与回车在运行中被拦，草稿仍可继续写。
- 中断分两条路：本地 `AbortController` 掐断 SSE 读取，界面立刻结束流式态；同时 `POST /api/turn/cancel` 通知服务端。
- 服务端用中断纪数（`AtomicU64`）而不是布尔量：每轮开始记下当时的值，停止就自增，正在跑的轮次发现值变了就停。这样上一轮遗留的中断不会误伤下一轮，也不必按会话维护状态。检查点两处：每步开始前、每次执行工具前；流式读取时每读一帧也检查，命中后 `sse::for_each_event` 遇错即断。
- 界面口径：被中断的一轮过程壳显示「已中断」（不报耗时），若一步都没完成则补一个「（已中断）」占位气泡。已流出的部分正文留在界面上；服务端只记录已完成的步，重开会话会丢掉这段残料。
- 实测：运行中出现「正在运行」与停止按钮；点停止后 3 秒内界面文字不再增长；停止后立刻发下一条能正常开始并完成——说明服务端确实释放了会话锁，不是只在本地断开。
- 校验：`cargo test --workspace` 全绿（core 99、serve 12、契约 6），`cargo fmt --check` 通过，`svelte-check` 0/0，`vite build` 通过。

### 议题三十：能力层（技能 / MCP / 预设）落成文件（TL20261212T041756）

- 先纠正一处：旧文档把 `ui-plugin-manager`、`ui-skill` 列为删除，理由是「不做运行时插件树」。MCP 本质就是运行时装配外部工具，那条禁令自相矛盾，作废；改口径为「不做市场、不加载 npm 包、不做插件树，但做技能与 MCP 的发现、装配与降级」。
- 存放：技能、MCP、预设**全部是文件**，库只留 `config` 与 `sessions` 索引。理由四条：技能是文件树（正文 + `references/` 同伴文件，模型要 `read`）、配置要能 git/diff/从别处粘贴、`.nodb` 独占锁会被高频读抢锁、MCP 里常有 token 放文件配 `$ENV` 与 0600 更干净。
- 内置项：随程序编译进二进制（`assets/builtin/`），首次物化到用户目录，`.seed.json` 记 `seedVersion` 与 `digest`。摘要相等说明没改过、升级可覆盖；不等视为 `userEdited`、绝不覆盖，只提示「有更新」并允许恢复默认。这样「内置也能改」与「升级不吞改动」同时成立。
- 装配：`CapabilitySet` 在建会话时快照并写 `PresetChange` 事件（携带工具名与提示词段），会话内不变。原因：`tools` 数组在 system 之后、history 之前，一变整段前缀缓存作废；MCP 的 `tools/list` 同理要在会话边界冻结。
- 预设：`presets/<id>.toml`（`tools` / `policy` / `promptSection`），内置 `standard`（四工具全开、workspace-write）、`plan`（只读工具 + 「先给计划」段）、`minimal`（read + read-only）。`standard` 的提示词段为空且不进前缀，parity 基线逐字不变。
- 技能两个入口：用户 `/name`（在 `run()` 里展开成原文 + `<skill>` 正文，只动后缀不动 system）与模型侧 `skill(name)` 工具（仅预设显式允许 `skill` 时才装配）。界面显示展开后的整段文本，dsh 是卡片，记为差异。
- MCP 分期：P1 配置与探测已落地（stdio 起进程握手 `initialize` + `tools/list`，超时 10 秒，SSE 与纯 JSON 都解析，探测完回收子进程）；P2 工具注入已落地（预设写 `mcp:<server>`，建会话时探测并把名字与 schema 冻结进 `PresetChange`，工具名 `mcp__<server>__<tool>`，`tools/call` 走一次性会话）；P3 Streamable HTTP 调用已可用，长连接与 OAuth 未做。
- 实测：设置 → 内置插件页列出技能/MCP/预设并带开关；`/api/capabilities` 返回三组清单；新建会话带 `preset=plan` 后回读为 `plan`，同一轮里模型只输出计划、未创建文件（工具白名单成立）。
- 校验：`cargo test --workspace` 全绿（core 107、serve 12、契约 6）、`cargo fmt --check` 通过、`svelte-check` 0/0、`vite build` 通过。

### TodoIDS[]

- TD-c4c0f21f-5cc9-4fae-906e-99e4c51f055f M8g 浮层玻璃材质与规范

- TD-926596ee-17b1-4574-8b31-e4050f7aab6c M9a 能力层与内置种子

- TD-73e13a1c-7cab-4e3a-a6f9-85adf4b725b5 M9b 技能加载与预设进请求

- TD-934430bf-621b-4f82-9189-10552ff17b36 M9c MCP 配置与探测（P1）

- TD-1f27ddb1-52ba-4bfe-aa47-e8400c1513d3 M9d 设置页能力清单与预设页做实

- TD-4d302b03-2204-4d96-bcc9-513c1c19e597 M8h 运行状态与中断

- TD-6b47d2f8-1a95-4c3e-8f20-9d5a7c1e3b64 M8f 权限会话级

- TD-5d19a7c3-8b42-4e6f-a1d8-2c7b9e3f6a05 M8e 权限接入

- TD-2f83c6a9-5e14-4b7d-9c02-8a6d3e1f7b58 M8d 删除步数上限

- TD-7a2e9d48-3b16-4c85-a0f7-6d2b8e15c934 M8c 取消步数上限

- TD-c1f57b93-4d2e-48a6-9b70-3e85a2d4c6f1 M8b 档位声明纠正

- TD-9c4a71e5-2f68-4b03-8d47-5a1e9c3b7f26 M8a 配置入库与思考档位重做

- TD-5b0e8c34-91d7-4f26-a8c5-3e9b7d1f4a82 M7k 模型设置页与会话内切换

- TD-3d7f9a21-6c48-4b05-9e13-8a2b5f7c9d61 M7j 推理等级与模型能力

- TD-8b2f5c47-3e19-4a82-b6d3-0f7c1e5a9d24 M7i 工作过程与思考渲染

- TD-6e1a3f72-5b48-4c90-9e2d-3a7f8b1c4d06 M7h 确认弹窗组件化

- TD-4c8d1f60-2ab7-4e39-8d15-7b9c2e4a6f83 M7g 会话删除与列表清理

- TD-2b7f4c18-9d3a-4e52-b6f1-8c0d5a3e7f24 M7f 会话面修复

- TD-9e3b7d52-1c84-4f6a-8b09-5d2e3c7a1f68 M7e 新建会话凭证修正

- TD-7c41b9e8-6a25-4d03-9f8b-2c5e1d7a9b46 M7d 左栏对齐 dsh

- TD-5b8e2f47-9c31-4a6d-8b07-3f1e6c9d2a84 M7c 左栏接真实会话

- TD-8f21c4a0-1e6b-4c7d-9a31-0b5e2f7d1a04 仓库骨架与规范文件
- TD-3c9d6e12-5a47-4b8f-8e21-6f0d4c9b7a15 M1 Payload 对齐
- TD-7b4e1f83-2d59-4a6c-9f05-8c3a1e6d4b27 M2 最小 agent 循环
- TD-a1f7d3c9-6b28-4e51-8d47-2c9e5a0f7b36 M3 Ledger 与成本引擎
- TD-5e2b8d41-9c36-4f7a-8b12-3d6c9e0a5f48 M4 工具层与审批
- TD-c6a3f9e7-4d18-4b25-9e6a-7f1b2c8d3a59 M5 验收 A/B
- TD-9d1c5a7b-3e42-4a8d-9c63-1b8f5e2d7c60 M6 gains 轨量化
- TD-4f8b2e6a-7c19-4d3b-8a57-9e2c1f6b4d71 M7 桌面应用
- TD-2a6c9f13-8b47-4e59-9d28-5c3b7a1e6f82 M8 定 2.0 目标

### 议题三十一：左栏滚动与工作区折叠

- 现象一：会话列表变长后没有滚动条。根因是列表容器缺 `flex-1` 与 `overflow-y: auto`，`min-h-0` 的父级被压住后子元素直接溢出列边界，滚动条无从出现。修正为自建 `.sidebar-scroll`，`overscroll-behavior: contain` 防止滚动穿透到正文，右侧留 2px 让滚动条不压在行的内边距上（口径同 `ui-sidebar-files/FilesBody.module.css:188`）。搜索头与底部「更多」留在滚动区外，保持固定。
- 现象二：工作区行的文件夹图标没有层级色，且该行不可点击。对照 `ui-workspace/Rows.tsx` 与 `Rows.module.css`：图标槽颜色应为 `label-tertiary`，含当前会话的分组用 `state-business-primary`；行是 `role="treeitem"` + `aria-expanded`，整行点击折叠。
- 修正：整行可点击并支持 Enter/Space；折叠态写进 `oharness.settings.workspaceOpen` 跨刷新保留；前置槽拆两个——文件夹（`folder-open` / `folder-close`，含当前会话时强调色）与三角（`triangle-right-fill`，展开旋转 90°，悬停替换文件夹）。
- 两处刻意偏离 dsh：折叠后三角常显（dsh 只在悬停出现），并显示该分组的会话计数；搜索非空时强制展开，避免「搜到却看不见」。理由是收起后既无展开提示也无条数反馈，属可用性补强，几何未改。
- 实测：420px 视口下列表 `clientHeight 220 / scrollHeight 576`，出现滚动条且可滚到底；折叠后 `aria-expanded=false`、会话行 0 条、计数 17、`localStorage` 记录 `workspaceOpen:false`；悬停 `chevron flex / folder none`、箭头 `matrix(0,1,-1,0,0,0)`；`svelte-check` 0/0、`vite build` 通过。

### 议题三十二：聊天区侧书签栏

- 需求：在聊天区右侧做一条会话书签栏，指针落在刻度上时浮出该轮摘要卡片；卡片材质采用液态玻璃，这一点与 dsh 不同。
- dsh 基线（`packages/client/ui-chat/src/client/chat/TurnNavigator.tsx` 与 `.module.css`）：`slot` 为 `pointer-events: none` 的绝对层，`frame` 28px 宽、`top: calc(band/2)` + `translateY(-50%)`、`max-height: min(band - 64px, 420px)`，溢出在栏内滚动；刻度每枚 10px 高、20×2 短杠，`scaleX(0.6)` → 悬停 `0.9` → 当前轮 `1`，未加载轮 `0.4` + 透明度 0.6，`:focus-visible` 用品牌色加内描边环；两端 24px `mask-image` 渐隐；预览卡 `left: calc(100% + 10px)`、宽 `min(300px, 100cqw - 120px)`、`max-height: 100px`、内边距 10/12、圆角 `radius-lg`，底色为实心 `bg-layer-1` 加 `elevation-panel`，进入 120ms，换行时 `top` 140ms 跟随；窄于 900px 隐藏，少于 2 轮不渲染。
- 我们的差异一：会话全量在内存（无分页 outline 与未加载锚点），因此省掉虚拟滚动、`unloaded` 态与「首次翻页」，刻度按普通 DOM 平铺，溢出仍由栏内滚动承接。
- 我们的差异二（产品意图）：预览卡改用 `.glass-surface` 液态玻璃，材质取值只在 `app.css` 一处定义，组件只负责定位、圆角、内边距与排版。卡片浮在实心正文上，不属于「玻璃叠玻璃」，不违反 `docs/spec/liquid-glass.md` 第五节禁令二。
- 定位与跳转：`Transcript.svelte` 新增 `.transcript` 包装（`position: relative` + `container-type: inline-size`）作为书签栏的定位与容器查询单位；每轮的 `user-row` 与 `assistant` 打 `data-turn` 锚点，滚动事件按 `requestAnimationFrame` 合并重算当前轮（视口上沿往下 8px），点击书签把该轮顶部对齐视口上沿 16px，`prefers-reduced-motion` 时改为瞬时跳转。
- 跟底冲突：跳向历史位置后跟底逻辑会把视图拽回底部，故 `ScrollFollow` 新增 `release()`，在跳转前主动脱离跟底，由后续滚动事件重新判定。
- 实测：`svelte-check` 0/0（含两条 `line-clamp` 标准属性补齐）、`vite build` 通过；真实会话下的悬停、跳转与暗色材质待手测。

### 议题三十三：会话统计条与上下文环的数据来源（TL20261213T013524）

- 参照 dsh：composer 下方 `.dock` 两片读数（`ui-chat/StatsPills.tsx`）+ 上下文环（`ui-conversation/skeleton/ContextMeter.tsx`）。文案与几何照搬，`stats.counts` = `{turns} 轮 {steps} 步`、`stats.cacheHit` = `缓存命中 {percent}%`，`·` 两侧各 6px（`StatsPills.module.css` 的 `.sep`）。
- 差异一（用户要求）：dsh 在没有计时读数的会话里把统计片退成纯文字（`StatsPills.tsx`：`if (stats.llmMs <= 0 && …) return <PlainPill/>`），点击无反应。这里改成常驻按钮，点开固定给出「会话统计」标题行与 `{轮} 轮 {步} 步`，明细四行（模型用时 / 工具调用用时 / 首 token 平均（TTFT）/ 输出速度（TPS））按数据有无渲染；没有明细时不画标题下的分隔线与空列表。
- 差异二（数据来源）：dsh 的环读 `contextPressure` 投影（提供方样本 + 表面增量重估），三段构成读启发式 `contextBreakdown`。我们没有投影层，环的总量取最后一条助手消息的 `usage.input`（提示词总数，含缓存命中），构成取该步日志里的 `composition` 五段字符，按 `ledger::attribute` 同一套规则分摊成 system / tools / messages（history + tool_outputs + user）。
- 迁移口径：`composition` 是本次新加的日志字段，旧会话没有。旧会话仍显示环与百分比（总量可从 `usage.input` 得到），但点开面板只有标题与整条进度条，不列三段，避免出现三条 0。dsh 同样在 `breakdown === undefined` 时省略行。
- 校验：`oh-1797014201018-5e3a`（8 轮 171 步、无 `timing`）第一片现为按钮，点开 `会话统计　8 轮 171 步`，`aria-expanded=true`，点外部收起；同会话环读 `12%`，面板 `上下文已用 12%　~118K / 1M`。`svelte-check` 0/0、`vite build` 通过。
- 补齐（同一议题续）：卡片要显示 dsh 那四行（`模型用时` / `工具调用用时` / `首 token 平均（TTFT）` / `输出速度（TPS）`）。旧日志没有 `timing`，故在 `sessions_api::history` 里按日志顺序回填——该步的 `start` 取上一条消息的时刻（用户消息或上一次工具结果的时刻），`completed` 取助手消息时刻，`firstToken` 留空；工具调用的 `callTime` 缺失时取承载该调用的助手消息时刻（`resultTime` 本就是工具结果条目的时刻）。因此旧会话能给出模型用时与工具用时，TTFT 与 TPS 仍然缺席——首 token 时刻当时没有落库，不拿总耗时倒推冒充。新轮次（`timing` 已入库）四行齐全。

### 议题三十四：弹出菜单「当前选中项」对勾不可见（TL20261213T034629）

- 现象：composer 内的模型 / 思考档 / 权限面板与左栏「视图选项」菜单，选中行只见文案、行尾没有对勾；左栏菜单此前把勾放在行首，同样看不到。
- 排查顺序：先确认节点是否存在（Vite 转译后的模板里 `.mark` 与内联 `CheckMark` 都在，`svelte-check` 干净），再用 CDP 打开真实页面量计算样式，`getComputedStyle(mark).visibility` 为 `hidden`——节点在、尺寸正常（16×16）、`color` 为品牌色、`path` 的 `stroke` 也对，唯独不可见。
- 根因：`lib/ui/checkbox/checkbox.css` 是普通全局样式表，里面两条裸选择器 `.mark { position: absolute; inset: 0; visibility: hidden; … }` 与 `.dash { … }` 供复选框内部标记使用。组件里的 `.mark.svelte-*` 只声明了 `display / width / height / color`，没有声明 `visibility`，于是全局那条 `hidden` 生效，全站所有菜单的勾槽一起被按掉。教训：跨组件复用的类名（`mark`、`dash`、`item`、`name`）不得出现在全局样式表里，必须挂着宿主类（`.checkbox .mark`）。
- 修正一：`checkbox.css` 的两条规则收窄为 `.checkbox .mark` / `.checkbox .dash`，`input:checked + .mark` 的兄弟关系不变。
- 修正二（用户要求的位置）：左栏「视图选项」菜单的勾从行首 16px 槽移到行尾，与三个 composer 面板对齐；未选中行保留同宽占位，文字右端不错位。
- 修正三（用户要求的观感）：选中行整条文案也上品牌色（`font-weight: 500`），左栏菜单与三个 composer 面板统一；`thinking` 档的 `wire` 与权限的 `hint` 不染色。
- 修正四：`ui/select/Select.svelte` 的选中勾原用精灵图 `check-outline`（`CheckMark.svelte` 的记录里已写明该字形经 `<use>` 画不出来），改为同源的内联 `CheckMark`。
- 实测（CDP，127.0.0.1:5173，暗色）：左栏菜单三项选中行文字 `rgb(122,170,255)` / 500 / 行尾勾 `visibility: visible`；模型面板 `DeepSeek V4.1 Flash` 同为蓝字加勾（勾右端 x≈1120，行右 1144）；`/thinking` 面板 `low` 蓝字加勾、其余 `rgb(249,250,251)` / 400 无勾；权限面板 `工作区内修改` 蓝字加勾。`svelte-check` 0/0、`vite build` 通过。

### 议题三十五：左栏默认会话条数、展开按钮对齐与手动拖拽排序（TL20261212T195728）

- 现象一：左栏「展开其余 N 个会话」贴着侧栏左缘，会话标题从 38px 起（3px 漆边 + 15px 内边距 + 14px 图标槽 + 6px 间距），两者不齐。修正为把该行左内边距改成 38px；悬停底色仍铺满整行。
- 现象二：每组默认显示 5 条是写死的常量，用户无法调整。改为通用设置里的「默认会话条数」数字输入框（取值 1–99），存进既有偏好 `oharness.settings`；左栏默认取该值，点一次「展开其余」只多加载一批同样条数，文案里的剩余条数随之递减。
- 需求三：手动拖拽排序。排序状态放后端而非浏览器缓存，理由是跨设备、跨进程要一致。新增会话标记文件 `<id>.order`（与 `.title` / `.archived` / `.pin` 同族），文件内容是 1 起的序号，`0` 或缺失表示未排序；序号只在同组内比较，跨组重复不冲突。
- 接口与索引：`Index::reorder(ids)` 按传入顺序写序号并重扫回填索引；索引不可用时走 `fallback_reorder` 直写标记文件；`POST /api/sessions/order` 接收 `{"ids": [...]}`，路由必须排在通用会话动作之前，否则 `order` 会被当成会话 id。删除会话时一并清掉排序标记。
- 排序口径：`updated` 模式维持置顶在前、同层按最近更新倒序；`manual` 模式完全按序号升序，置顶行同样可拖（用户明确要求），未排序的新会话（序号 0）留在组顶按最近更新排。前端在 drop 时把「当前可见行的新顺序 + 被『展开其余』挡住的旧行」整体写回，避免隐藏行被打乱。
- 交互：拖拽用原生 HTML5 drag 事件，行 `draggable` 仅在手动模式打开；拖起行半透明，落点用 2px 品牌色短线标出插入在上/下半。行菜单、改名态不参与拖拽。
- 校验：`cargo test --workspace` 全绿（core 新增 `reorder_survives_rebuild`，共 151）、`cargo fmt --check` 通过、`svelte-check` 0/0；按新规则本轮不跑 `vite build`，构建留待发版。
- 续（工作区排序与侧栏禁选）：工作区分组同样支持拖动排序，登记顺序即左栏顺序，故 `workspaces_api::normalized` 不再按路径排序（去重保留首次出现的位置，后到的名字覆盖），新增 `POST /api/workspaces/order`（`{"paths": [...]}`，未列到的登记项按原相对顺序附在后）。树模式顺序由目录层级决定，不参与拖动；单列表模式无分组头。侧栏列表区整体 `user-select: none`（输入框单独放开），否则「未分组」与「展开其余」等非行元素仍能被框选，干扰拖拽。`cargo test --workspace` 全绿、`cargo fmt --check` 通过、`svelte-check` 0/0；已重启 debug 版 serve 验证接口返回。

### 议题三十六：composer 输入面的 chip 与 `@` 引用（TL20261213T041555）

- 需求：输入框要变成「胶囊/气泡」形态，让用户一眼看出这一条用到了哪个技能、哪个 MCP、哪个文件。
- 三方对照结论：pi 的 `@` 是纯路径补全（`packages/tui/src/autocomplete.ts` 的 `parsePathPrefix` / `buildCompletionValue`，含空格的路径自动加引号，目录补 `/` 继续下钻）；deepseek-harness 的 `@` 是统一引用菜单（`ui-input-trigger` 负责触发与候选，`ui-reference` 注册文件与会话两类来源），选中后插入原子 chip，文件和目录给绝对路径、会话给 `@[标题](dsh-session:…)` 并在 `agent/pre-step` 抓上下文；FreeHand 最简单，后端 `/api/files?cwd=&q=` 给 git 文件清单、前端插纯文本路径加空格。三家**都不把文件内容内联进 prompt**——模型自己用 read 工具读。
- 决定一（用户）：第一阶段只做文件与目录，不碰会话引用。
- 决定二（用户）：不用 textarea，改用自研富文本面做原子 chip。范围据此收敛为「带原子引用的纯文本」：根下只允许文本节点、chip 与 `<br>`，不做任何格式（加粗/列表/代码块），因此不需要 `document.execCommand`，也不需要 contenteditable 的格式语义；代价是撤销要自建快照栈。
- 决定三（用户）：chip 用马卡龙色做「情绪色卡台」，六类各一色，亮暗两套。
- 关键约束：chip 只是表现层。序列化文本仍是 `@path` / `@"a b.ts"` / `@dir/` / `/name args`，`parseCommand`、技能展开、agent 侧、历史派生都不改。
- 视觉偏差备案：dsh 的 chip 只有彩色文字没有底色（`ReferenceChip.module.css` 的 `.chip` 只写 `color`），马卡龙胶囊是本项目第一次主动偏离 dsh 配色，色值不进 `design-tokens.css` 的 dsh 翻译层，单独落在 `styles/chips.css` 并写进 `docs/spec/ui-diff.md`。
- 色卡台先行：`#kitchen` 新增「Chip 色卡」一节，六色 × 亮暗 × 默认/悬停/失效，另有 24px 行高内的行内节奏示例，供签收后再落进真组件。
- 校验：`svelte-check` 0/0（新增 `styles/chips.css`、`routes/kitchen/ChipPalettePage.svelte`）。
- 实现落点：`web/src/lib/composer/` 新增 `document.ts`（文档模型与序列化：`readNodes` / `serialize` / `replaceRange` / `caretOffset` / `setCaret` / `renderNodes` / `dirtyStructure`）、`DraftEditor.svelte`（contenteditable 面，撤销栈深 50，`beforeinput` 拦格式与段落、`paste` 转纯文本、组字期间不读写 DOM）、`chipMeta.ts`（类别→图标）、`ChipNode.svelte`（气泡展示态）、`mentions.ts`（发送文本切片段）。菜单类型收成 `blocks/menuItem.ts` 的 `MenuItem`，`/` 与 `@` 共用 `CommandMenu`（新增分组头与目录行的下钻钮）。`fuzzy.ts` 从指令表里抽出，新增 `rankPath`（文件名命中优先）。`commands.svelte.ts` 的 `detectTrigger` 增加触发字符参数与 `@"` 引号态。
- 后端：`crates/oharness-serve/src/files_api.rs` 新增 `GET /api/files?cwd=&q=&limit=`，cwd 必须落在已登记工作区内（`/tmp` 实测被拒），枚举优先 `git ls-files -co --exclude-standard -z`、非 git 目录回落有界遍历（深度 8、扫描上限 20000、跳过 `.git`/`node_modules`/`target` 等），目录由文件父级链派生，服务端只做子串过滤与截断（缺省 500），排序交前端。`main.rs` 的 `query_value` 补上完整的百分号解码（原来只认 `%20`，中文路径会坏）。
- 校验：`cargo test --workspace` 全绿（core 151、serve 8+2、contract 7、sessions 1），`cargo fmt --check` 通过，`svelte-check` 0/0。接口实测：`q=chips` → `web/src/styles/chips.css`；`q=docs/spec` → 目录 `docs/spec` 与其下文件；`cwd=/tmp` → 「该路径不在已登记的工作区内」。
- 待跑（需要真实浏览器）：`@`/`/` 在行首、行中、URL 后的触发边界；`@"a b.ts"`（含空白路径）；目录连续下钻三层；中文输入法组字不打断；`Backspace` 跨 chip 整删；`⌘Z`/`⇧⌘Z` 覆盖 chip 增删；Shift+Enter 换行后自增高；粘贴多行富文本不带格式；指令 chip 后接参数仍执行正确；技能 chip 发送后后端展开正常；六色在亮暗两主题与 `#kitchen` 色卡台下的对比度。
- 暂缓：能力徽标（「预设 · N 技能 · M MCP」）未做。MCP 是否作为可插入 chip 需要先定语义（只展示 vs 可点名引用工具），两问已提出但未拍板，故本轮不往输入面加未定义的第四类 chip。

### 议题三十七：输入面的两处交互缺陷与独立小弹窗（TL20261213T054221）

- 现象一：点权限/模型 chip 弹出的面板顶掉了输入框。改为**独立小弹窗**：输入框始终留在原位，弹窗绝对定位在按钮行上方（左侧 chip 靠左、右侧 chip 靠右，宽 340、`.glass-surface` 材质），同一个 chip 再点一次收起。
- 现象二：弹窗开着时用鼠标点其他元素或空白处，弹窗不关。原因是判定用了「点是否落在卡片外」，而卡片里的输入框、按钮都算卡内。改为「点是否落在弹窗内」：命中 `.popover` 交给行自己处理，命中带 `aria-haspopup` 的 chip 交给它的 onclick 翻转（否则会先关再开闪一下），其余一律收起。
- 现象三：面板选完行之后输入框丢焦点，接着打字无效。两个原因叠在一起：一是面板的行在点击后随即被移除，浏览器把焦点退回 body，同一帧里设的焦点会被覆盖；二是空文档时 `setCaret` 找不到落点，光标被放到编辑器之外。修法：`closePanel()` 在下一帧把焦点还给输入框；`setCaret` 增加兜底——`root` 里没有可落点时 `selectNodeContents(root)` 并折叠到开头；`apply()` 里先 `root.focus()` 再摆光标。
- 现象四：`/help` 的指令表一闪就没了。`clearDraft()` 走到 `DraftEditor.clear()`，而 `clear()` 还会回调 `onCaret`，卡片侧的回调为了「打字即清提示」把 `notice` 置空，于是刚弹出的提示被自己抹掉。改为 `clear()` 不回调宿主，卡片自己在 `clearDraft()` 里归零 `draft` 与 `caretAt`。
- 现象五：撤销无效。原实现是「改动前压栈」，但键入类改动走的是 `input` 事件，压进去的是改动**后**的状态，撤销等于原地踏步。改为只记「改动后」快照的单向历史（数组 + 游标，深 50），撤销/重做就是移动游标；`clear()` 重置历史。
- 现象六：Shift+Enter 插换行后选区跑到卡片外，后续输入错位。根因是直接对 DOM Range 做 `insertNode`。改为走文档模型：`insertText()` 用 `replaceRange(nodes, caret, caret, text)`，与 chip 插入同一条路径，`insertTextAtCaret` 因此删除。
- 现象七：`@"含 空白 的路径"` 永远匹配不到。`filesClient` 原来用 `URLSearchParams`，空格被编码成 `+`；服务端只做百分号解码，于是查询串变成字面加号。改为 `encodeURIComponent` 手拼（空格 → `%20`）。
- 附带修正：菜单开着但一行没有时（刚下钻到空目录），回车不再穿透成「发送」。
- 校验（headless Chrome + CDP，端口 9222，页面 5173）：`/help` 提示常驻且随后打字正常；权限弹窗点输入框/正文各一次都收起、焦点回到 `.draft`；chip 再点可开、另一个 chip 可切换；`@docs` 出 21 行、分组「文件/目录」、目录行带下钻钮；`@"probe with` 命中带空格路径并插入 chip，序列化为 `@"web/src/probe with space.ts"`（探针文件用完已删）；`@docs/spec/cost` 插 chip → 两次 Backspace 整删 → `⌘Z` 还原；Shift+Enter 后选区仍在编辑器内（offset 6）；粘贴多行保留换行；`请用 /compact` 插入指令 chip（`.chip-command`，lavender）。
- 待补：技能 chip 未能端到端验证——内置技能 `oharness-help` 在本机是 `disabled: true`（`/api/commands` 返回），故 `/oh` 一行没有。功能本身已就绪，待把该技能重新启用后补测。

### 议题三十八：通用设置里的默认工作区（TL20261213T044318）

- 需求一（用户）：空会话输入区上方那颗「默认工作区」只是写死按钮，不能选也不能新建；希望两件事合到一起——既能选已登记的工作区，也能新建。
- 需求二（用户）：通用设置里要能指定一个默认工作区，进入应用时自动切过去。
- 需求三（用户）：空会话输入区上方那颗「默认工作区」要把「选已有」与「新建」合成一个入口，并接真实数据。
- 语义拆分：`settings.currentWorkspace` 是运行时的「上次使用」，随时被左栏与芯片改写；新增 `settings.defaultWorkspace` 只做启动落点，空串表示沿用上次。两者都在 `oharness.settings`（localStorage），不进后端配置，老用户取值为空串、行为与改动前一致。
- 启动落点收口在 `WorkspacesStore.settle()`：启动读取登记表时优先用默认工作区（须已登记），否则沿用上次，否则第一条。其余时机（新增/改名/排序/移除后刷新）不应用默认值，否则用户手动切换后只要登记一次就会被拽回默认工区。
- 设置行交互：一行「默认工作区」，下拉里是「不指定（沿用上次）」+ 已登记工作区 + 「新建工作区…」。末项复用目录浏览器 `DirectoryDialog`，选完目录后先 `workspaces.add()` 登记、再写成默认；已保存的工区被移除时动态补一条「××（已移除）」，避免控件显示空白。
- 嵌套弹窗缺陷：`SettingsModal` 有自己的 `Escape` 监听、并未走 `Modal` 组件，因此在设置页里开目录浏览器时按 Esc 会把两层一起关掉。新增 `web/src/lib/ui/modal/modalStack.ts`（`pushModal` / `popModal` / `isTopModal`），`Modal.svelte` 与 `SettingsModal.svelte` 都登记，只有栈顶那层响应 `Escape`。
- 实现落点：`settings.svelte.ts` 增 `defaultWorkspace`；`workspaces.svelte.ts` 的 `settle(useDefault)`；`GeneralSection.svelte` 增行与目录浏览器接线；`Modal.svelte`、`SettingsModal.svelte` 接弹窗栈。
- 芯片接线：新增 `blocks/WorkspaceMenu.svelte`（`.glass-surface` 浮层、绝对定位在芯片下方 4px、外点与 `Esc` 收起，点芯片本身不算外点；行高 34、字号 13、行尾 16px 勾槽，选中行整条品牌色；列为「不指定（沿用上次）」+ 已登记工区 + 分隔线 + 「新建工作区…」）。`MainPanel.svelte` 的 `onMount` 补 `workspaces.load()`，芯片文案取 `pending?.workspacePath ?? 当前会话?.workspacePath ?? workspaces.current`（空串显示「默认工作区」），选中后 `workspaces.switchTo()`；空会话再 `sessions.create(path)`（`create()` 内部先 `discardPending()`），有历史的会话不迁移（服务端不支持改 cwd）。
- 校验：`npx svelte-check` 0/0。CDP 实测（headless Chrome 9222 + 5173 + serve 8788）：在设置里点「新建工作区…」→ 目录浏览器 → `/tmp/oh-ws-a` → 下拉立刻显示 `oh-ws-a`、偏好写入 `/private/tmp/oh-ws-a`；刷新后 `currentWorkspace` 落在该目录；从设置页开目录浏览器按一次 Esc 只关目录浏览器、设置仍在，再按一次才关设置；移除该工区登记后刷新回落 `OHarness`、设置行显示 `oh-ws-a（已移除）`；点「新会话」后左栏 pending 行出现在 `oh-ws-a` 组下，服务端会话日志 `cwd` 为该目录。测试用的工区登记、空会话与临时目录已清理，浏览器偏好复原。
- 芯片实测：`新会话` 后芯片显示 `OHarness`；点开菜单出「不指定（沿用上次）/ OHarness（勾）/ 新建工作区…」；`Esc` 与外点都收起且 `aria-expanded` 回 `false`；经菜单新建 `/tmp/oh-ws-b` 后芯片变 `oh-ws-b`、左栏 pending 行移到该组；再选回 `OHarness` 后芯片与分组同步切回。截图确认菜单落在芯片下方、材质与左栏视图菜单一致。
- 附带修正：`workspaces.switchTo()` 补 `saveSettings()`，否则切完工区不刷新页面时偏好文件里仍是上一次的路径（`beforeunload` 才写）。
- 待做：同一行的模式 chip 仍未接数据与弹窗，点击无反应。

### 议题三十九：目录选择器改成资源管理器（TL20261213T050051）

- 现象：`DirectoryDialog` 是一个 520px 的「一条地址栏 + 260px 文件夹列表 + 两粒按钮」，只有目录、没有面包屑/侧栏/键盘导航，面板还是不透明 `bg-layer-2`。产品意见是「太极简，不像资源管理器」。
- 决定一（用户）：列表**显示文件**，不只是文件夹。
- 决定二（用户）：加「在系统资源管理器打开」按钮，接受后端新增接口。
- 决定三（用户）：弹窗玻璃**全站统一**，设置页一起换。
- 决定四（用户）：左栏「位置」**带上已登记工作区**。
- 决定五（用户）：左右双栏、**滚动分离**。
- 后端：`GET /api/fs/list` 除 `dirs` 外返回 `files: [{name, path, size}]`，新增 `hidden=1`（默认仍跳过点开头与符号链接），单层上限 2000 并带 `truncated`；新增 `POST /api/fs/reveal`（`canonicalize` → 必须是目录 → `open` / `xdg-open` / `explorer`，命令与参数分开传，不走 shell）。查询串解码复用 `main.rs` 的 `query_value`，不在 `workspaces_api` 里再抄一份。
- 前端材质：`Modal` 与 `SettingsModal` 共用 `--modal-*` 一组变量（见 `docs/spec/liquid-glass.md` 第八节）；遮罩从 dsh 的 `rgba(0,0,0,.24)` 降到 `.16`（暗 `.34`）+ `blur(10px)`，面板按弹窗栈分「垫底 / 叠层」两档不透明度，`modalStack.ts` 判定，组件不传参。
- 前端结构：`DirectoryDialog` 重写为四段——标题栏（含「在系统资源管理器中打开」）、工具行（面包屑 / ⌘L 切地址栏 + 当前层搜索 + 隐藏项开关）、双栏主体（左栏 148px「位置」：主目录 / 桌面 / 文稿 / 下载 / 已登记工作区，马卡龙圆点；右栏列表：文件夹在前且可选中进入，文件在后、低对比度、带尺寸、`aria-disabled`）、底栏（当前路径可复制 + 新建文件夹内联输入 + 取消 + 选择此文件夹）。键盘 ↑↓ / Enter / Backspace，双击进入目录。
- 双栏定高与滚动：`.browser` 定高 `min(560px, 100vh - 240px)` 且 `grid-template-rows: minmax(0, 1fr)`，`.places` 与 `.list` 各自 `overflow-y: auto` + `overscroll-behavior: contain`，弹窗主体不再滚。**踩坑**：只给 `.browser` 写 `height` 不够——grid 项默认 `min-height: auto` 会按内容撑高，两栏的 `clientHeight` 仍是内容高度、滚动条永不出现；必须再给 `.main` 与行模板都收口。
- 按钮返工（用户两次指出）：主按钮在暗色下是白底（dsh 的 `button-primary-fill` 指向 `neutral-bluish-50`），次按钮用 `inset box-shadow` 假装边框、上边看不见。改为自有令牌 `--btn-primary-*`（亮 `rgb(65,118,230)` / 暗 `rgb(86,134,254)`）与 `--btn-outline-border`，`btn-outline` 改成四边 1px 实描边、无投影；目录选择器的临时 `.ghost/.primary` 样式删除，改用 `Button` 组件。输入框补齐 `--field-border` / `--field-border-focus`。
- 校验：`npx svelte-check` 0/0；`cargo test -p oharness-serve` 全绿（9 + 2 + 7 + 1）、`cargo fmt --check` 通过。CDP 实测：弹窗双栏 `clientHeight` 560 / 列表 `522 vs 2014` 独立滚动、`body.scrollTop = 0`；文件行 `aria-disabled=true` 且带尺寸；隐藏项开关出 `.android` 等；面包屑、键盘 ↑↓/Enter/Backspace、内联新建文件夹、搜索高亮均通过；设置页叠开目录浏览器时内层更透、Esc 一次只关内层；`POST /api/fs/reveal` 返回 200 且 Finder 前台出现该目录。
- 附带修正一：目录选择器底栏主按钮原来引用了不存在的 `--dsw-alias-label-primary-inverted`（拼成了 `-invert`），暗色下白底白字。
- 附带修正二（用户报「地址栏输入 `/` 会被过滤」）：弹窗挂载时用一个 `$effect` 里跑 `open()`，而 `open()` 会读 `pathInput`，于是地址栏每敲一个字符就重读目录、`apply()` 把输入覆写回当前路径，看起来像字符被吃掉。改成 `onMount` 只跑一次。
- 附带修正四（用户报「默认进入页面打 `@` 说没有可引用文件」）：`ComposerCard` 的引用根目录只取当前会话的 `workspacePath`，首启还没建会话时是 `null`，`references.search(null, …)` 直接清空候选。改为「会话工作区优先，没有会话时回退到左栏当前工作区（`workspaces.current`）」，并在挂载时补 `workspaces.load()`。CDP 实测：不建会话、直接打 `@` 即列出 `LICENSE` / `DESIGN.md` / `Cargo.toml` 等工作区文件。
- 附带修正三（用户报「能输入 `/`，但不会自动切换视图」）：地址栏补「自动跟随」——手输态下停手 350ms 后静默读一次输入中的路径，读通就切过去；读不通（打到一半的路径）保持当前层、不弹错，回车仍走会报错的 `open()`。
  - 注意与修正二的边界：跟随逻辑不能放在「读 `pathInput` 的 `$effect` 里直接调 `open()`」——那正是地址栏被覆写的原因；跟随用防抖定时器，且只在 `path === pathInput`（期间没继续打字）时才 `apply()`。
  - CDP 复测：敲 `/` 后值为 `/`；续打 `.../web/src` 停手后视图自动切到该目录（`data`/`lib` 两行），再改 `.../docs` 又自动切到 `reports`/`spec`；打不存在的 `.../zzz` 时保持原视图不报错；回车路径 `/Users/titor/harness` 正常跳转、面包屑为 `Users / titor / harness`。

### 议题四十：`@` 会话引用 v1（TL20261213T063012）

- 背景：`ChipKind` 早有 `session`、`CHIP_GLYPHS.session = queue-outline`、`chips.css` 的两套 `.chip-session` 配色，但 `@` 菜单里没有任何入口，等于预留位空着。
- 范围划分（用户）：v1 只做到「能引、看得见、发得出」，即契约 + 候选行 + 插入 chip；把对方会话内容注入 prompt（服务端展开 `<session>` 段）留 v2。理由是先打通序列化契约，v2 只需在 `run()` 里加一步，前端不改。
- 契约（写进 `docs/spec/composer-input.md` 第 5.1 节）：序列化文本固定 `@session:<id>`（id 无空白，不需要 `@"` 引号态）；chip 的 `label` 是会话标题、DOM `title` 放 id；未知 id 与手打文本一律原样保留，不报错。
- 候选来源：直接读前端已有的 `sessions.active + archived`，**不新增后端接口**——左栏本来就有一份列表，为「列自己」再开一条路由没有收益。排除当前会话（引用自己无意义），标题按 `fuzzy.ts` 的 `rank`，同档按 `updatedAt` 倒序，最多 20 行。
- 排序与分组：会话组固定排在最前，其后才是目录 / 文件。理由：会话名是自然语言、区分度低，放最后会被几十个文件候选压掉。
- 行内容：主文案＝标题（空标题回落「未命名会话」），次文案＝`工作区目录名 · 相对时间`。工作区名取 `workspacePath` 末段——`workspaceKey` 在本机是 `d611911e` 这样的库目录名，用户认不出。
- 实现落点：`menuItem.ts` 的 `kind` 加 `"session"`；`ReferencesStore` 拆出 `sessionRows()` / `fileRows()`，`items()` 合并；`ComposerCard.acceptRow()` 加 `case "session"` 插 chip。
- 校验：`npx svelte-check` 0/0。CDP 实测：不建会话时 `@` 首屏即「会话」组，「文件」组在其后；`@git` 只留一条会话；打开某会话后该会话从候选消失（18 行）；点行插入 `chip-session`，`data-text` 为 `@session:oh-…`、`data-label` 为标题、暗色前景色 `rgb(255,182,201)`。
- 待办（v2）：服务端 `expand_sessions()` 读对方日志、抽 user/assistant 正文、按上限截断包 `<session>` 段；气泡侧与文件引用共用 `confirmed` 规则渲染 chip；需要同时定 token 预算。

### 议题四十一：`@` 菜单的搜索栏与键盘跟随（TL20261213T064500）

- 现象（用户）：上下键走到看不见的行时，视图不跟着滚，等于「导航失明」。
- 现象（用户建议）：把搜索栏融进菜单，并且文件和会话要分组。分组本来就有（会话 / 目录 / 文件），所以这轮补的是搜索栏。
- 滚动：`CommandMenu` 加 `$effect`，读高亮下标与行元素，用 `getBoundingClientRect` 的差算 `scrollTop` 增量。不用 `scrollIntoView`——它会连带滚动页面与其它可滚祖先，弹窗与卡片里容易出现整页位移。
- 搜索栏：位置在 `.viewport` 之外的顶部，不随列表滚动；只改筛选词，不动编辑器里的 `@` 触发片段（接受候选时仍只替换 `@` 那一段）。筛选词在每次重新触发时从编辑器重算、`closePalette()` 清空，避免「上次搜了 docs，下次打 `@` 只剩 docs 结果」。
- 焦点：搜索栏是可选入口，不自动抢焦点（否则句子中间打 `@` 会中断输入）；但一旦点进去，上下键 / 回车 / Esc 必须由同一套 `paletteKey` 接住，且 Esc 后要把焦点交还编辑器——否则后续输入落进已卸载的输入框。
- 命名：类名用 `filter-*`。原本写成 `search-*`，与左栏搜索框的 `.search-input` 撞名，实测里取到的是左栏那个框，白白排查一轮。
- 校验：`svelte-check` 0/0。CDP 实测：30 次下键后 `scrollTop 823`、高亮行始终可见；搜索栏 `docs` 收到 21 行；Esc 关闭且焦点回编辑器；重新触发筛选词回到空、69 行；回车插入 `@docs/Release.md`。

### 议题四十二：输入框占位与换行、玻璃弹窗在 Chromium 里丢模糊（TL20261213T191754）

- 现象一（用户）：空输入框聚焦后光标不在最左，占位文案像真的内容一样把光标推到它后面。
- 现象二（用户）：输入框不支持换行，Shift+Enter 没有反应。
- 现象三（用户）：输入区上方那排 chip（`/`、`@`、模型、工作区、权限）的弹窗在 macOS Safari 上是磨砂玻璃，在 Windows 的 WebView 上磨砂消失、只剩透明（用户怀疑是 webkit 与 Chromium 的差异）。
- 成因一：占位符是 `DraftEditor.svelte` 里 `.draft[data-empty="true"]::before`，它是 contenteditable 根内的行内内容，光标按行内流排在它之后。占位符必须绝对定位、退出编辑流。
- 成因二：Shift+Enter 与 `beforeinput` 的 `insertLineBreak` 都只往文档模型塞一个 `\n` 文本节点，`renderNodes` 又原样写回文本节点。`white-space: pre-wrap` 能渲染行内换行，但块尾的 `\n` 不产生新行，所以在末尾按 Shift+Enter 视觉上没有变化（句中换行其实是生效的）。另 `dirtyStructure` 把 `<br>` 判为脏节点，直接插 `<br>` 会被回写抹掉。
- 成因三之一（确定，代码级）：`ComposerCard.svelte` 的卡片根自己是 `.glass-surface`，`.popover` 与 `CommandMenu` 是它的子元素。Chromium 里带 `backdrop-filter` 的元素会成为后代的 backdrop root，后代只能采样本层；卡片底色是 12% 白，采出来是一块纯色，于是「磨砂变透明」。WebKit 对嵌套 `backdrop-filter` 不做这层裁剪，所以 Safari 正常。
- 成因三之二（待用户确认宿主）：工作区菜单并不在玻璃卡片里，它若同样丢模糊，只能是宿主没有合成 `backdrop-filter`（WebView2 关闭 GPU 合成、透明窗口等）。这条只能靠兜底材质，不能靠修嵌套。
- 决定：占位符改绝对定位；换行改为把 `\n` 渲染成 `<br>` 并给末行一个哨兵 `<br>`；`ComposerCard` 增加一层不涂色的 shell，弹窗与指令菜单与卡片平级（几何不变）；`.glass-surface` 补 `@supports not (backdrop-filter)` 的近实心兜底材质。
- 实现一（占位符）：`.draft` 加 `position: relative`，`[data-empty="true"]::before` 改 `position: absolute; inset: 0` 并补与正文相同的内边距 `4px 8px 0 14px`。绝对定位的包含块是内边距盒，因此 `inset: 0` 之后照抄内边距即与首行文字对齐。
- 实现二（换行）：文档模型仍只用 `\n`，`renderNodes` 把它切成文本 + `<br>`；模型末尾是换行时补一个 `data-eol` 的哨兵 `<br>`，空末行才有行盒放光标。`readNodes` / `dirtyStructure` 跳过哨兵，`setCaret` 把 `<br>` 记作 1 个字符、末偏移落到哨兵之前。`readNodes` 原来的「末尾换行一律裁掉」改为只裁块级元素补出来的那个换行（否则 `a\n` 会被读回 `a`，往返不闭合）。
- 实现三（玻璃）：`ComposerCard.svelte` 卡片外包一层不涂色、不模糊的 `.composer-shell`，`.popover` 与 `CommandMenu` 移到 shell 下与卡片平级；几何仍由 shell 定位（shell 高度即卡片高度），外点判定改绑 shell 根，否则点菜单行会先被当成外部点击。`app.css` 的 `.glass-surface` / `.glass-bar` 补 `@supports not ((backdrop-filter) or (-webkit-backdrop-filter))` 的近实心兜底。
- 校验：`npx svelte-check` 0/0。CDP 实测（Chrome 150 headless 9222 + 5173）：空态聚焦后 `caretNode=DIV`、`caretOffset=0`、`::before` 为 `absolute`；`ab` + Shift+Enter + `c` + Shift+Enter + `d` 得到 `innerText` `ab\nc\nd`、高度 76，末尾再按一次 Shift+Enter 高度 76→100 且 DOM 为 `d<br><br data-eol>`；权限弹窗与 `@` 菜单都是 `.composer-shell` 的直接子元素，祖先链上无 `backdrop-filter` / `filter` / `opacity`，弹窗距卡底 48px、左 8、宽 340，菜单距卡顶 4px 且与卡片同宽，点弹窗内部不再被判定为外部点击。
- 待确认：Windows 上丢磨砂的宿主若是 WebView2（而非浏览器），多半是宿主没有合成 `backdrop-filter`，此时只会命中兜底材质（近实心），拿不到真模糊；需要用户回报宿主与 `CSS.supports('backdrop-filter','blur(2px)')` 的结果再定是否抬高 Windows 侧 alpha。

### 议题四十三：Windows 上路径解析与「没有工作区」的入口（TL20261213T195404）

- 现象（用户）：Windows 上目录选择器什么路径都找不到；`@` 也没有候选。
- 用户定的两条硬约束：默认工作目录就是**空**，不得拼接 `.oharness` 之类的后缀；用户进入应用应**先自己建工作区**，系统不做隐式默认。
- 诊断：上一轮把主目录顺序改成 `HOME` 优先是错的——Windows 原生没有 `HOME`，而从 Git Bash/MSYS 起的进程会把它设成 `/c/Users/x` 这种 POSIX 形态，`std::fs` 解不了，于是缺省层、`places` 全部失效；配置根也因 `home_directory()` 变化而搬家，旧工作区与会话看起来「消失」。另有一处 UI 假设：面包屑与 `leafName` 只按 `/` 切分，`C:\...` 会被当成一整段。
- 决定一：路径解析按平台来——主目录顺序 Windows 是 `USERPROFILE` → `HOMEDRIVE`+`HOMEPATH` → `HOME`，候选必须绝对且存在；缺省层不再用主目录，改成盘符根（Windows `C:\`，非 Windows `/`），并给出盘符枚举 `drives`。
- 决定二：入口路径统一归一化（`C:` → `C:\`、去 `\\?\`），前端补「磁盘」组与双分隔符面包屑。
- 决定三：没有登记工区时芯片显示「新建工作区」，点击直接开目录选择器；发送在落点为空时拦截并打开选择器，不拿服务端进程目录当 cwd。
- 两个不同概念（用户强调，务必分清）：**工作目录**是用户在对话里选的那个目录，干活的地方；**`~/.oharness`** 是程序自己的保留隐藏目录，配置、库、会话、技能、预设全在里面（`OHARNESS_HOME` 仅供测试/多实例隔离）。两者没有任何关联，缺省层不得拼 `.oharness`，工作区逻辑也不得读写程序目录。旧位置 `<cwd>/.oharness/sessions` 的搬运由 `sessions::migrate_legacy` 负责，与工作区无关。
- 校验：`cargo test -p oharness-serve` 16 全绿（新增 `bare_drive_detection` / `normalize_strips_verbatim` / `default_root_is_slash_off_windows`）、`cargo test -p oharness-core` 151 全绿、`cargo fmt --check` 通过、`npx svelte-check` 0/0。实跑：`GET /api/fs/list` 缺省层 `/`、`drives: []`、`places` 四项、子目录路径无 `~`；把 `OHARNESS_HOME` 指向空目录后 CDP 实测芯片为「新建工作区」、点击弹出「选择工作目录」。

### 议题四十四：能力只做全局级、旧会话不搬迁（TL20261213T221704）

- 决定一（用户）：现阶段不做项目级 MCP 与技能，能力只有全局级，全部落在程序保留目录 `~/.oharness/skills`、`~/.oharness/mcp.json`、`~/.oharness/presets`。
- 决定二（用户）：旧版本数据不搬，旧版本直接作废。
- 实现：`capabilities/paths.rs` 删掉四个项目级路径函数；`skills::Source::Project` 删除，`scan` / `find` / `body` 去掉 `cwd` 参数；`presets::load`、`mcp::load` 只读用户目录；`tool::McpTool` 去掉 `cwd` 字段；`capabilities_api`、`commands_api` 删掉不再使用的 `cwd()`；`sessions::migrate_legacy` 与其测试删除，`server.rs` 与 `sessions_api.rs` 不再调用，`sessions.rs` 的模块注释改为「只认 `~/.oharness/sessions`」。
- 文案同步：设置页「内置插件」说明、`capabilitiesClient.ts`、`presets.svelte.ts`、`docs/spec/capabilities.md`、`docs/spec/config.md` 都改成「只有全局级 / 不再搬迁」。
- 校验：`cargo test --workspace` 185 全绿、`cargo fmt --check` 通过、`npx svelte-check` 0/0。实测：`/api/capabilities` 的 `paths.home/skills/presets` 与 `mcp.file` 全在 `/Users/titor/.oharness`；把服务跑在一个自带 `.oharness/skills/demo/SKILL.md` 与 `.oharness/mcp.json` 的工作目录里，`skills` 仍只有 `oharness-help`、`mcp servers` 为空，证明工作目录不再被读取。

### 议题四十五：目录选择器的缺省层回主目录、左栏给盘符（TL20261213T232153）

- 现象（用户，Windows）：内置的文件选择器默认落在 `C:\` 盘符根，不是用户主目录；左栏看不到「位置」与其它盘符；已登记工作区显示成 `\\?\C:\Users\foo…`，并有「目录不存在 ()」。
- 诊断：前端是 vite 开发服务器（代码最新），`GET /api/fs/list` 由本机 Rust 服务执行；截图里的 verbatim 前缀与空「位置」与当前后端代码不一致，属旧二进制特征（M10h 之前的主目录顺序与去前缀逻辑）。重建后端后这两个现象应先消失。
- 决定一（用户）：缺省层在所有系统上都必须是当前用户主目录 `~/`，推翻 M10h「缺省层＝盘符根」的那一半决定；主目录取不到时才回落盘符根 / `/`。
- 决定二（用户）：左栏要有其它盘符；文案为「系统 (C:)」，可移动盘（U 盘）同样要列出，故引入 `windows-sys` 的 `GetDriveTypeW` 区分系统 / 本地 / 可移动 / 网络 / 光驱。
- 决定三（用户）：首次打开按「设置里的默认工作区 → 上次工作区 → 主目录」定位；候选读不通时退回主目录，不让失效路径把对话框停在错误页。
- 实现一（路径）：`paths.rs` 新增 `DriveKind` / `DriveRoot` / `drives()` / `drive_label()`，`default_root()` 改为 `home_directory()` 优先、`backup_root()` 给盘符兜底；`pick_default_root()` 是无环境依赖的纯函数，缺省层优先级单测落在它身上。
- 实现二（接口）：`browse` 的 `drives` 改为 `{name, path, kind}`，文案由后端出；缺省层读不通时重试 `backup_root()`，显式路径仍原样报错（地址栏手输要靠它反馈）；错误文案里的路径改走 `shown()`，不再出现空括号或 `\\?\`。
- 实现三（旧数据）：`workspaces_api::list()` 读到 verbatim 形态的登记项就回写成规范形态并落盘，消掉旧版本写进配置的 `\\?\C:\Users\foo`。
- 实现四（前端）：`DirectoryDialog` 首次定位走 `settings.defaultWorkspace` → `workspaces.current` → 空串（后端缺省层）；空串不再发 `?path=`；「磁盘」组直接用后端文案并按 `kind` 取圆点色；位置 / 磁盘 / 工作区的选中判定改为去尾分隔符比较，`C:` 与 `C:\` 视为同一项。
- 校验：`cargo test --workspace` 187 全绿（serve 18，新增 `default_root_prefers_home` / `drive_labels_name_the_kind` / `default_root_is_home_off_windows`，删掉 `default_root_is_slash_off_windows`）、`cargo fmt --check` 通过、`npx svelte-check` 0/0。macOS 实跑：`GET /api/fs/list` 缺省层 `/Users/titor`、`drives: []`、`places` 四项；`?path=` 空串同样落主目录；`?path=/nope` 报「目录不存在（/nope）」；把 `\\?\C:\Users\x` 写进登记表后 `GET /api/workspaces` 返回 `C:\Users\x`，重启后仍是规范形态。
- 待跑：Windows 本机重建 `oharness-serve` 后复测「缺省层是 `C:\Users\<你>`」「左栏有 `系统 (C:)` 与其它盘」「插 U 盘出现 `可移动 (E:)`」「路径无 `\\?\`」。
- 决定四（用户）：开发期让同一局域网内的 Windows 机器直接测前端与桥——`vite` 与 `oharness-serve` 都监听 `0.0.0.0`。`server.rs` 的 `bind()` 由 `127.0.0.1:{port}` 改为 `0.0.0.0:{port}`，启动文案同步；`vite.config.ts` 的 `server.host` 本就是 `true`，重启时显式带 `--host 0.0.0.0`。
- 已知限制：`bridge.ts` 的默认桥地址仍是 `http://127.0.0.1:8788`，由浏览器解析。Windows 浏览器要连 Mac 上的桥，需把该地址指向 Mac 的局域网 IP（`window.__OHARNESS_BRIDGE__` 注入或改默认值）；要验证 Windows 盘符与路径，仍需在 Windows 上起后端。

### 议题四十六：输入区 `+` 按钮与 `/文件` 指令（TL20261213T163656）

- 问题（用户）：输入框左下角的 `+` 是做什么用的，deepseek-harness（dsh）里又是做什么用的。
- 现状：本项目 `ComposerCard.svelte` 的 `openPalette()` 往草稿里插入一个 `/` 字符来打开指令菜单；`aria-label` 沿用 dsh 的「添加文件或调用指令」，但菜单里没有「文件」这一行，附件只能靠拖拽与粘贴进入。
- 核对 dsh：按钮的 i18n key 为 `input.commands`，点击走 `toggleCommandMenu` → `inputTriggers.toggleSource('command', { trigger: '/', query: '' })`，即只弹出 `/` 指令组合框，不写任何字符；`aria-haspopup="listbox"` 与 `aria-expanded` 随菜单开合；控件先 `focusDraftEditor` 再开菜单，因为菜单是编辑器上的 combobox，方向键由编辑器处理。选文件是菜单里单独的一行：`ui-conversation/client/apply.ts` 往 `commandUi` 注册 `name: 'file'`、`label: input.file`（中文「文件」）、`icon` 为回形针，动作为 `inputHub.pickFiles()`，点的是 `InputBar` 里那个 `hidden` 的 `<input type="file" multiple>`。附件其它入口是拖拽与 `@` 引用。菜单由启动手势打开时，紧随其后的那次「无触发字符的重算」（恢复焦点引起）不关闭菜单，用户真正改草稿才关闭。
- 决定一（用户）：`/文件` 这条目录项放在 Rust 侧（`command.rs`），不只在界面里硬塞一行。
- 决定二（用户）：`+` 按钮与 dsh 对齐——只开菜单、不写字符，再点一次收起，带 `aria-expanded`。
- 实现一（目录）：`CommandKind` 增 `Attach`；`commands()` 增 `name: "file"`、别名「文件」、标题「文件」、说明「选本地文件作为附件」、图标 `paperclip-outline`。别名解析由既有 `resolve` 覆盖，`/help` 速查自动带上。
- 实现二（前端类型）：`CommandRow.kind` 与 `MenuItem.kind` 各加 `attach`；`commandItem()` 只对 `attach` 出 `attach` 行，其余仍是 `command`；`COMMAND_GLYPHS` 增 `file`。
- 实现三（卡片）：新增隐藏 `<input type="file" multiple>` 与 `pickFiles()`（运行中不开）、`onFilesPicked()`（复用拖拽的 `addFiles()`，选完清空 `value` 以便重选同一文件）。`acceptRow()` 加早退分支：`attach` 行删掉触发片段后开选择框，不插 chip；`runCommand()` 加 `case "attach"`，打字的 `/文件` 回车同样开选择框。
- 实现四（合成菜单）：新增 `paletteSynth` / `paletteSynthDraft`。`openPalette()` 不再 `insertText("/")`，而是置合成 hit（`start = 光标`、`query = ""`、`leading` 按光标前是否为空）并拉一次目录；`refreshPalette()` 在无触发时若「合成态且草稿与开菜单时一致」则不关菜单（对应 dsh 那条一次性豁免，真正改草稿即收起）；`acceptRow()` 在合成态用光标作落点，且只有空草稿才走「整段是指令」的执行分支，避免把已有文字一并清掉。
- 缺陷与修复（收尾）：合成菜单收起时原本把那个空的合成 hit 记进 `paletteDismissed`，它的 `start = 0`、`query = ""` 会与任何位置 0、空查询的 `/` 或 `@` 相等，于是点过 `+` 再点外部或按 `Esc` 之后，输入框里再打 `/`、`@` 一律不弹菜单。改为新增 `dismissPalette()`：合成态收起不记 `paletteDismissed`，只有带触发片段的菜单才记。
- 校验：`cargo test --workspace` 全绿（core 150，新增 `file_command_resolves_by_alias`、serve 22、contract 7、sessions 1）、`cargo fmt --check` 通过、`npx svelte-check` 0/0。CDP 实测（headless Chrome 9333 + vite 5173）：`GET /api/commands` 返回 `file`（`kind: attach`、别名「文件」、图标 `paperclip-outline`）；点 `+` 后 `aria-expanded=true`、`aria-haspopup=listbox`、草稿仍为空、菜单出现「文件 选本地文件作为附件 file 文件」行且焦点在编辑器；再点 `+` 收起；打开后直接打字菜单关闭、草稿保留该字符；`Esc` 收起且草稿无残留；点「文件」行触发一次 `input[type=file]` 的 `click`、菜单关闭、焦点回编辑器；打 `/文件` 再回车同样开选择框并清掉草稿；有文字时点「切换模型」只插 `/model` chip，不清空已有文字。

### 议题四十七：附件上传与压缩留痕（TL20261213T164337）

- 存储：`crates/oharness-serve/src/attachments_api.rs`，根目录 `~/.oharness/attachments/v1`；字节按 SHA-256 内容寻址存 `file-objects/<前两位>/<摘要>`，展示名以硬链接挂到 `files/<摘要>/<文件名>`，相同字节只存一份。
- 限制：单文件 50 MiB 硬上限（`MAX_BYTES`），空文件拒收；文件名只留 basename 并把控制字符与 `<>:"/\|?*` 换成 `_`，超过 120 字符截断，空名回落 `file`；MIME 按扩展名猜，未知类型给 `application/octet-stream`。
- 接口：`POST /api/attachments?name=` 收原始字节、返回 `{id, name, bytes, path}`；`GET /api/attachments?id=&name=` 供预览下载，id 必须是 64 位十六进制，否则报「附件 id 非法」。
- 请求体：`/api/turn` 的 `body_text()` 把 `attachments[]` 拼成正文末尾的 `<attachments>` 段（每行「- 名字（N 字节）：路径」，提示模型用 `read` 按路径读）；只接受落在附件根目录下的路径，其余静默丢弃。
- 前端：`api/attachmentsClient.ts` 负责上传与预览 URL；`composer/attachments.svelte.ts` 逐条上传、报进度、失败可重试、可移除，`ready` 给出已就绪句柄；`AttachmentRail` / `FileCard` / `FilePreview` / `DropOverlay` / `dropEvents` 构成拖拽与预览；`ComposerCard.addFiles()` 是唯一入口，拖拽、粘贴与 `/文件` 共用。
- 设置：通用页新增「单次拖入文件数」（1–100，默认 20）与「单个文件大小上限」（1–50 MiB，默认 50），超出的文件在拖入时就跳过并给提示，不上传。
- 压缩留痕：`Transcript` 的分块由「按轮切开」改为块序列（`turn` / `compaction`），压缩不算轮序号；新增 `CompactionRow` 展示压缩前后 token 与缓存温度，运行中显示进度；`conversation.compacting` 参与跟底。
- 压缩单飞：`sessions_api` 新增 `COMPACTING` 与 `CompactingGuard`，重复请求直接回「正在压缩，请稍候」，而不是排队再压一次；守卫在离开作用域时复位。
- 校验：`cargo test --workspace` 全绿（core 150、serve 22、contract 7、sessions 1）、`cargo fmt --check` 通过、`npx svelte-check` 0/0；CDP 实测构造 `File` 触发 `input[type=file]` 的 `change` 后 `AttachmentRail` 出现 `probe-attach.txt TXT 16 B`。

### 议题四十八：预览层被左栏遮挡与改为 dsh 灯箱形态（TL20261213T171500）

- 现象（用户）：拖入文件后点开预览，预览窗口会被左侧会话列表挡住，不是最高层。
- 诊断：预览用的是 `ui/modal/Modal.svelte`，它被渲染在输入区内部；输入区上层的 `.composer-shell`、中栏列容器都带 `backdrop-filter` 与 `overflow: hidden`，固定定位的遮罩因此被关进这些祖先的堆叠上下文与裁剪层，`z-index: 1000` 只在那个上下文里比较，左侧栏、顶栏这类兄弟节点就能压上来。dsh 的 `ImageLightbox` 明确用 `createPortal(..., document.body)` 规避同一个坑。
- 决定（用户）：预览界面改为 dsh 的灯箱效果。
- 实现一（层级）：新增 `web/src/lib/ui/portal.ts` 的 `portal` action，`Modal.svelte` 与 `FilePreview.svelte` 都挂到 `body`，`z-index` 重新在根上下文里比较；CDP 实测预览根节点的父元素就是 `body`。
- 实现二（形态）：`FilePreview` 不再用 `Modal`，改成 dsh `ImageLightbox` 的结构与数值：`.backdrop`（`fixed inset-0 z-1000`）、`.stage`（绝对定位铺满 + `padding: 40px` + 居中）、`.mask`（铺满 + 玻璃模糊）、`.image`（`max-width: min(100%, 1600px)`、`max-height: 100%`、`object-fit: contain`、`--dsw-radius-lg`、输入色底、`elevation-prominent`）、`.close`（右上 20/20、36px 圆、0.5px 描边、输入色底、聚焦环）。文本与不支持的类型用同一舞台上的卡片（标题 + 可滚动正文），保持与图片同一套外壳。
- 实现三（交互）：Esc 走捕获阶段监听并 `stopPropagation`，遮罩 `mousedown` 关闭；打开时记住触发元素并把焦点交给关闭钮，关闭时还回去（拆成三个 `$effect`，避免焦点交接在关闭钮绑定后重跑导致「还给了自己」）。
- 校验：`npx svelte-check` 0/0；CDP 实测预览根节点 `parentElement === document.body`、`.backdrop` 的 `z-index` 为 1000、遮罩铺满视口且带模糊；Esc 与遮罩按下均能关闭；文本附件为居中卡片、图片为裸图居中；设置弹窗（`SettingsModal`，非 `Modal`）Esc 仍可关闭。

### 议题四十九：点 × 直接删服务端附件（TL20261213T173000）

- 决定（用户）：不做延迟回收，点 × 就直接删，理由是实现更简单直接，也不会让本地附件目录无用膨胀。
- 实现一（接口）：`attachments_api::delete(id, name)`，`DELETE /api/attachments?id=&name=`。先摘 `files/<id>/<name>` 这一个文件名；该目录空了才删对象与它的前缀目录。id 仍按 64 位十六进制校验，文件名走同一套 `safe_name`。重复删返回 `removed: false`，不当错误。
- 实现二（共用字节）：同一份字节可以挂多个名字，所以删一个名字不影响其它名字与它们的路径；只有最后一个名字摘掉时对象才消失。原先前端想「同 id 还有别的行就整条跳过」，实测会把被删那一行的名字变成孤儿，已改为一律只删自己那一行。
- 实现三（上传中）：点 × 先中止上传；若请求刚好在点 × 之后才落地，`.then` 里发现该行已不在草稿里，就立刻删掉服务端那份，避免孤儿。
- 已发出去的：`attachments.reset()` 发送成功后清空草稿，不删服务端文件，历史里那句 `<attachments>` 仍然能 read。副作用要说清：X 掉之后，之前发过的同一份文件也会被一起删掉，那之后模型再 read 就会失败——× 的语义是「不留这份文件」，不是「本次不带」。
- 校验：`cargo test -p oharness-serve` 全绿（23，新增 `delete_drops_name_then_object`）、`cargo fmt --check` 通过、`npx svelte-check` 0/0。CDP 实测：上传 `probe-del.txt` 后点 ×，`files/<摘要>` 与 `file-objects/<前两位>/<摘要>` 都消失；同名不同名共用字节时先删 `probe-a.txt`，`probe-b.txt` 仍可预览、对象仍在，删掉 `probe-b.txt` 后对象才消失；测试留下的探针文件已清理，附件目录只剩用户自己的 3 份。

### 议题五十：模型页重做——不内置任何模型，全部由用户添加（TL20261213T182000）

- 决定（用户）：默认不提供任何内置模型，所有模型都要用户自己添加；用户添加的地址必须是 OpenAI 格式，并省略 `/chat/completions` 后缀；支持向厂商索取模型列表（例如 `https://api.siliconflow.cn/v1`）；界面与操作对齐 dsh 的模型页。
- 决定（用户）：旧配置里只有密钥、没有地址与模型的残条一律删除，不再提供「未完成」状态；协议只做 OpenAI 兼容一种；获取模型列表时优先用表单里尚未保存的密钥，为空再用已存的。
- 解析：`model::provider_table` 不再以内置目录播种，只从 `config.providers` 构造；`catalog.rs` 保留但只服务 `import-pi` 的字段补全。空名册是合法配置，此时 `resolve_default` 报「尚未添加任何模型，请先在 设置 → 模型 里添加」。
- 迁移：`Config` 新增 `drop_incomplete()`，读取库文档与旧 `config.json` 时丢掉缺 `baseUrl` 或缺 `models` 的供应商，并清掉指向它们的默认绑定。本机那条只有密钥的 `deepseek` 条目在首次读取时消失。
- 接口：`POST /api/providers`（id 形状、地址去尾斜杠并拒收 `/chat/completions`、至少一个模型、`api` 固定 `openai-completions`、默认绑定为空时指向第一条模型）、`PUT /api/providers/{id}`（整份覆盖，省略 `apiKey` 保留原值，已删模型的多余覆盖一并清掉）、`DELETE /api/providers/{id}`（默认绑定回落到剩下的第一家）、`POST /api/providers/discover`（`GET {baseUrl}/models`，读 `data[].id`，顺带取 `name` 与容量；非 2xx 回「HTTP 状态 + 响应前 200 字」）。
- 前端：模型页重写为「供应商行卡 + 行内表单 + 添加卡」，新增 `ProviderForm` / `ModelList` / `DiscoverDialog` / `LevelsEditor`；表单即时标红地址后缀与 Provider ID，模型列表可增删、可由「获取可用模型」拉候选（搜索、全选、至少留一个）后合并；删除走二次确认。
- 空态：名册为空时输入区 chip 显示「未配置模型」、模型菜单给「去 设置 → 模型 添加」、发送被拦并提示去处；通用页的推理等级行隐藏、上下文窗口显示 `—`。
- 校验：`cargo test --workspace` 全绿（core 154、cost 12、serve 26、contract 7、sessions 1）、`cargo fmt --check` 通过、`npx svelte-check` 0/0；真实服务实测 `GET /api/providers` 与 `/api/models` 均为空数组、`discover` 对 `https://api.siliconflow.cn/v1` 回「HTTP 401 Token is invalid」、带 `/chat/completions` 的地址被拒、创建后名册与默认绑定正确、`PUT` 省略密钥仍为已配置、`DELETE` 后默认清空、镜像里不含明文密钥、旧 `config.json` 的残条导入后被丢弃。

### 议题五十补记：按 dsh 截图对齐模型页细节（TL20261213T190000）

- 候选选择器（`DiscoverDialog`）按 dsh 截图收口：弹窗宽 420、描述 13/20、搜索框与「全选」同行（搜索 flex 1 1 240、全部 32 高）、候选列表 `gap 2` + `max-height 320`、行内 6px/8px 内边距与 13px 等宽 ID、空态居中、页脚两个 outline 按钮（「取消」「更新列表」）。
- 模型行改成 dsh 的折叠行：收起时一行「模型 ID + 显示名 + 展开钮 + 删除钮（垃圾桶）」，展开后出现 ID / 显示名 / 上下文窗口 / 最大输出 token 数与「支持的推理档」列表（勾选档位、填 API 参数值、指定默认档）。
- 推理档从「选中行下方的独立面板」搬进模型行，随整份供应商一次保存：`POST/PUT /api/providers` 的 `models[]` 现在接受 `reasoning` / `levels` / `defaultLevel`，服务端校验档位合法、不重复、`none` 不带参数值、默认档必须在列表里；原先设置页底部的「设为默认 / 推理档」重复列表随之删除。
- Provider ID 在修改态也可编辑：`PUT /api/providers/{id}` 的请求体 `id` 与路径不同时视为改名，旧记录搬到新 id，默认绑定跟着改；默认绑定失效时改为回落到第一家的第一条模型（`Config::repair_default`），不再直接清空。
- 供应商行对齐：删除改成红字文字动作（`删除`，无描边），新增按钮由虚线改 0.5px 实描边 36 高，展开时行首在显示名旁显示 provider id，缺密钥时红点 + 「未配置 API 密钥」，删除确认文案用 dsh 的「删除 {provider}？」「删除 {provider} 会移除其配置和存储的 API 密钥。」。
- 校验：`cargo test --workspace` 全绿（core 154、cost 12、serve 26、contract 7、sessions 1）、`cargo fmt --check` 通过、`npx svelte-check` 0/0；CDP 实测：设置→模型→编辑→展开模型行（ID/显示名/上下文/输出/推理档齐全）、Provider ID 可编辑、候选弹窗宽 420、行高 30、列表 318/318 不裁切、页脚按钮为 outline。

### 议题五十再记：模型行拖动排序、推理等级开关与容量手填（TL20261213T193000）

- 模型行可拖动排序：收起行整行是拖拽源（`draggable`，展开行不拖），悬停出现六点抓手；`dragover` 按行的上 / 下半判定插入点，用 `::before` / `::after` 画 2px 品牌色落点线，`drop` 后按落点重排并收起展开态。
- 推理等级改成 dsh 的开关形态：标题行右侧 `Switch`，打开时默认声明 `low` / `medium` / `high` 三档；每行是「档位下拉 + API 参数值输入（等宽字体）+ 删除」，下方「添加档位」按阶梯补下一档；「关闭思考」档的参数值输入禁用并显示占位。帮助按钮给出取值说明。
- 容量改为可手填的文本：接受 `131072` / `256K` / `1M` / `2.5M`，留空表示用后端默认，非法输入在保存时标红并拒绝；回填时按整千整百万缩写成 `128K` / `1M`。占位提示沿用 dsh 的 `1M` / `128K`。
- 实现位置：`models.ts` 新增 `parseCapacity` / `formatCapacity` / `capacityProblem`；`ModelList` 传 `capacityInvalid` 下标给两个容量框标红；`ProviderForm` 把容量错误纳入可保存判定。
- 校验：`cargo test --workspace` 全绿、`cargo fmt --check` 通过、`npx svelte-check` 0/0；CDP 实测：收起行 `draggable=true`，合成 dragstart→dragover→drop 后两行顺序互换；推理开关可关可开且三档行齐全；上下文窗口输入 `256K` 可生效（文本可编辑）。

### 议题五十补记二：模型 chip 两级菜单与开关动画（TL20261213T200000）

- 现象（用户）：对话框右下角模型 chip 里没有把档位切换关联起来；全局 switch 没有动画；档位下拉看不全模型支持的档位。
- 两级菜单：新增 `blocks/ModelMenu.svelte`，照 dsh 的 `ModelSelect`：根层两行「模型 / 推理等级」（左标签 + 右当前值 + 箭头），分别下钻到 `ModelPanel` 与 `ThinkingPanel`；根层不带标题行（`ComposerPanel` 新增 `headless`），下钻层头部多一个返回钮（`onback`），`Esc` 先回根层、再按才收起整张菜单。
- 档位下拉：`LevelsEditor.choicesFor` 改为给出整条阶梯，选中别人占用的档位时两行对调，不再只列「未占用」的档位。
- 开关动画：根因是 `Switch.svelte` 的按钮漏了 `switch` 类，`switch.css` 里 `[aria-checked="true"] .thumb { translateX(16px) }` 从未生效；补上后滑块 120ms 过渡移动、底色随状态换。
- 顺带：`ThinkingPanel` 的参数值与档位名相同时不再重复显示一遍。
- 校验：`npx svelte-check` 0/0；CDP 实测：chip 点开为「模型 / 推理等级」两行（高 70px），点「推理等级」进入档位列表（low/medium/high/xhigh/max）并可「返回」，点「模型」进入模型列表（含 512K 容量），根层 Esc 直接收起；开关 `transform` 关为 none、开为 `matrix(1,0,0,1,16,0)`。

### 议题五十补记三：/model 与 /think 改为独立的列表弹窗（TL20261213T211500）

- 决定（用户）：模型与档位的选择要用 `/xxx` 那种列表弹窗，是独立的两张列表，不是挂在输入框右下角 chip 下面的浮层。
- 实现：`ComposerCard` 的 palette 增加两种类别 `model` / `effort`，与 `/`、`@` 共用 `CommandMenu`（贴在输入卡片上方、分组、搜索、键盘导航、当前项打勾）。chip 点击打开模型列表；`/model`（无参数）打开模型列表；`/thinking`（新增别名 `think`）无参数打开档位列表。
- 行内容：模型列表按供应商分组，行尾是容量（`512K`），搜索框按名称与 ID 过滤，当前模型打勾；档位列表列出当前模型声明的档位，参数值与档位名不同时在行尾写出，当前档打勾。
- 交互细节：`/model`、`/think` 执行时先清掉指令文本再开列表（不再被 `clearDraft()` 顺手关掉菜单）；`Esc` 收起列表；选择后关闭并落到会话或新会话默认。
- 清理：删除只为 chip 浮层存在的 `ModelMenu`、`ModelPanel`、`ThinkingPanel`，并撤回 `ComposerPanel` 上的 `onback` / `headless` 扩展；权限面板保持原样。
- 校验：`cargo test -p oharness-core` 全绿、`npx svelte-check` 0/0；CDP 实测：chip 打开的是卡片上方列表（分组 SiliconFlow、行尾 512K、可搜索）；`/model` 回车后模型列表出现且草稿被清空；`/think` 回车后档位列表出现（low/medium/high/xhigh/max，当前档带勾），回车选中后菜单收起。

### 议题五十补记四：列表弹窗的键盘滚动与指针抢高亮（TL20261213T214000）

- 现象（用户）：`/xxx` 列表用上下键移动高亮时，滚动条不跟着走；例如在第一行按上键回到最后一行，应自动滚到末尾。
- 根因：指针停在列表上时，键盘把列表滚动，新滚进指针底下的行会触发 `mouseenter`，`onHover` 立刻把高亮抢回指针所在行，滚动被弹回去；另外高亮行贴边时圆角与内边距会削掉一点，看起来像没滚到位。
- 修复：`ComposerCard` 新增 `paletteViaKeys` —— 键盘挪过高亮后忽略 `onHover`，直到 `pointermove` 真的发生才交还指针控制；`CommandMenu` 的自动滚动留 4px 余量（`PAD`），首尾行不再贴边。
- 校验：`npx svelte-check` 0/0；CDP 实测（指针停在 42 行模型列表上）：按上键四次 `act` 2→1→0→41→40、`scrollTop` 到 1197（= 最大值）、高亮行完全可见；`@` 列表同样从第 0 行跳到第 68 行并滚到底。

### 议题五十补记五：列表弹窗的滚动条贴右（TL20261213T220000）

- 需求（用户）：`/xxx` 列表右侧滚动条要贴着菜单右边。
- 实现：`CommandMenu` 的 `.menu` 去掉右侧内边距（`padding: 4px 0 4px 4px`），把 4px 缩进移到 `.viewport` 的 `padding-right` —— 行内容仍与左侧留白对称，滚动条落在菜单最右侧。CDP 实测：菜单右缘 1136.5、滚动容器右缘 1135.5（差值即玻璃描边 1px）、行内容右缘 1131.5（4px 缩进）。

### 议题五十补记六：模型列表打开即聚焦搜索框，Esc 归位（TL20261213T223000）

- 需求（用户）：`/model` 后光标应自动进搜索框；`Esc` 后再回到输入框。
- 实现：`CommandMenu` 新增 `autofocusFilter`（配 `bind:this` 的搜索框，挂载后聚焦），只有模型列表传 `true`——`@` 菜单要靠继续打字筛选，不抢焦点；`openPaletteList` 不再调 `closePanel()`（它会排一帧把焦点交给编辑器，抢走搜索框），改为直接把卡片形态切回 `input`；选中模型 / 档位后把焦点交还编辑器。
- 校验：`npx svelte-check` 0/0；CDP 实测：`/model` 回车后 `activeElement` 是 `.filter-input`（占位「搜索模型」），键入 `deep` 后列表只剩 DeepSeek 一行，`Esc` 后菜单关闭且 `activeElement` 回到 `.draft`。

### 议题五十补记七：chip 弹窗与 /model、/think 列表各自独立（TL20261213T230000）

- 决定（用户）：输入框右下角的「模型 · 思考强度」是独立的一套 UI 与弹窗，不与 `/model`、`/think` 的列表弹窗合并。
- 实现：恢复 chip 的小弹窗 `blocks/ModelMenu.svelte`（`.popover` 贴着 chip 上方，根层「模型 / 推理等级」两行，各下钻到自己的列表，下钻层有返回钮、`Esc` 先回根层再收起、当前项打勾）；`/model`、`/think` 仍走 `CommandMenu` 的列表弹窗（卡片上方、带搜索、`/model` 打开即聚焦搜索框）。`ComposerPanel` 重新提供 `onback` / `headless` 两个可选扩展。
- 校验：`npx svelte-check` 0/0；CDP 实测：点 chip 打开的是 `.popover`（不是 `.menu`），文案「模型 | xing4.1-preview | 推理等级 | low」，下钻档位后有返回钮、返回正常、`Esc` 收起；`/model` 与 `/think` 打开的仍是卡片上方的列表弹窗（含 `512K` 容量与档位清单）。

### 议题五十一：思考与正文的分节顺序、正文区串入小节输出（TL20261214T032630）

- 现象（用户）：思考小节与它那一步的正文顺序对不上；AI 回答的正文显示区里出现了本该留在过程小节里的内容；运行中的行看起来写了两遍。
- 根因一（顺序与串位）：`conversation.svelte.ts` 里正文与思考走 `StreamBuffer` 按动画帧延后写入，而 `toolStart` / `toolEnd` 是同步立刻改结构，且 `endTool()` 会置 `stepClosed`。模型一步的真实顺序是「思考 → 正文 → 工具调用」，但工具事件先到，于是工具块被插到该消息最前（块序变成工具、思考、正文），而帧缓冲里的思考与正文随后 flush 时 `stepClosed` 已被置真，被当成下一步的内容新开一条消息 —— 顺序错位，且那条只有正文的消息会被 `answerOf()` 判成「最终回答」，渲染进分组外的正文区。
- 根因二（重复）：`TextShimmer` 把装饰副本渲染成真实 DOM 节点。两层位置完全重合（实测 `.content` 与 `.decoration` 的矩形一致），屏幕上是一行，但 `innerText`、无障碍快照与任何非选区取文都会得到两份。会话日志里每步只有一条 `toolCall`，可排除服务端重复派发。
- 修复一：`send()` 的回调边界先 flush 再改结构 —— `onDelta` 先写思考、`onReasoning` 先写正文、`onToolStart` / `onToolEnd` / `onDone` 先 `flushAll()`；新增 `finish()` 里的 `dropEmptyTail()`，丢掉没有任何内容块的尾巴（中断时 `stop()` 补的那条保留）。
- 修复二：`TextShimmer` 新增 `text` 属性，装饰副本改由伪元素 `content: attr(data-shimmer-text)` 生成，DOM 里只留一份可读文本；`.sweep` / `.highlight` 补 `display: flex; align-items: center` 以对齐 `.content` 的垂直居中。四处调用点（分组头、工具行、思考行、运行状态、输入区「正在运行」）都传入原文。
- 渲染分家：`Transcript.svelte` 的 `stepRows` 按块类型严格分流 —— 思考只进 `ReasoningRow`、工具只进 `ProcessRow`、正文只进 `Markdown`，空正文不渲染；`answerOf()` 只服务分组外的正文区。
- 新增开关：`settings.showThinking`（默认开）+ 设置 → 通用「显示思考」一行。关闭后思考行整块不渲染，`kindsOf()` 不再把思考算作一类，分组标题不会出现「已完成分析」。
- 校验：`npx svelte-check` 0/0；CDP 实测两轮（读文件 + 被策略拒绝的 bash）：运行中形状为「分组头 → 思考 → 正在读取文件 → 正在运行命令 → 思考 → 正文」，每行只出现一次；`title.innerText` 与 `getSelection().toString()` 均为单份；截图中运行行只显示一行。

### 议题五十一补记：折叠态无正文时的提示（TL20261214T034500）

- 现象：模型把最终回答整段写进思考块时，正文为空；关掉「显示思考」后那一轮只剩「已完成，用时 N秒」，看起来像内容丢了。
- 实现：`Transcript.svelte` 折叠态在 `repliesOf()` 拿不到任何非空正文时补一行灰字「本轮没有正文」（`.no-body`，tertiary 色、与正文同字号行高）；展开态不显示，因为分组里还有思考与工具行。
- 校验：`npx svelte-check` 0/0；CDP 实测（`showThinking=false`）打开 `oh-1797190049680-c955`（该轮正文为空），`.assistant` 文本为「已完成，用时 4秒 / 本轮没有正文」。

### 议题五十二：智能体（原「预设」）与计划模式（TL20261214T043000）

- 认知（用户）：dsh 是三层分开的 —— 技能（按需加载的操作手册）、预设（Cordis 插件组合声明）、计划模式（独立宿主插件：日志状态 + `plan:policy` 段 + `exit_plan_mode` 工具）。我们不走这条路。
- 决定一：把「预设」更名为「智能体」，语义取 pi / opencode 的 personality —— 工具白名单 + 提示词段，一个会话同一时刻只跑一个，但**可在会话内随时更换**（这是与多数 harness 的关键差异：他们一个会话只能选一种模式）。
- 决定二：**计划模式就是第二个内置智能体** `plan`，不引入任何专用插件、状态机或退出工具；沙盒（全局目录权限）照旧独立，智能体改不动它。
- 决定三：**只有用户能切智能体**，模型不能自我切换；模型想退出计划，只能在正文里询问用户，由用户点胶囊或 `/plan off`。（我们没有审批/问询通道，故不做确认卡。）
- 决定四：不再把 plan 做成技能，撤回上一轮做的技能激活内核（`SkillChange` / `ActiveSkill` / `Runtime.skills` / `skills_from`），保留 `SkillEntry.tools` 字段留给将来的「技能收窄」。
- 实现：`assets/builtin/presets/plan.md`（`tools: read, skill`，正文含「计划后询问是否开始执行」）；`command.rs` 增 `CommandKind::Preset` 与 `/plan`（别名「计划」，`/plan off` 退出）；`sessions_api::switch_preset` + `POST /api/sessions/{id}/preset`（写 `PresetChange` 快照）；输入框左下角「计划」胶囊（点击退出）与卡片上方指令活动行；标题栏「智能体 · 名称」跟随会话；新增内置 `todo` 技能（清单协议）；`/技能名` 可直接发送（原先被当成未知指令拦住）。
- 校验：`cargo test --workspace` 全绿（core 154、cost 12、serve 26、contract 7、sessions 1）、`cargo fmt --check`、`npx svelte-check` 0/0；实测 `/api/commands` 出现 `plan(preset)`、`/api/capabilities` 显示 `plan` 与 `standard` 两个智能体、`todo` 技能存在、旧 `skills/plan` 已退役、`POST /api/sessions/{id}/preset` 在 plan 与 standard 之间往返均回读正确。

### 议题五十三：智能体格式对齐 opencode（TL20261214T051000）

- 来源（用户）：指出 opencode 的 agent 配置更标准。抓取 `https://opencode.ai/docs/agents/` 核实：文件在 `agents/<name>.md`，frontmatter 为 `description` / `mode`(`primary|subagent|all`) / `model`(`provider/model#level`) / `system` / `permissions`（`{action, resource, effect}` 规则数组，按序追加、最后命中）/ `steps` / `hidden` / `color` / `disabled` / `name`，正文即 system prompt；也支持 JSONC 内联与 `default_agent`。
- 决定：照抄形状。`permissions` 的三段式正好替代我们上一轮自造的 `allow` / `deny` 逗号串，也正好是权限对照表将来的形状。
- 实现：引 `serde_norway` 并把 frontmatter 读取抽成 `capabilities/frontmatter.rs`（技能与智能体共用，支持标量、列表、对象数组）；智能体目录改为 `~/.oharness/agents/`，旧 `presets/` 只读兼容；`Preset` 增 `mode` / `model` / `system` / `permissions` / `steps` / `hidden` / `color` / `disabled`，`tools` 由规则派生（`read→read`、`edit|write→edit`、`bash→shell`、`skill→skill`），`ask` 按 `deny` 处理；`PresetChange` 事件增 `model` 快照，切会话或切智能体时按 `provider/model[#level]` 覆盖绑定并校验存在性；内置两个智能体改写为新格式（`standard` 五工具、`plan` 只读 + skill）。
- 不做：JSONC 内联配置、`subagent`、`steps` 的实际限制、`ask` 效果、`temperature`。
- 校验：`cargo test --workspace` 全绿（core 154、cost 12、serve 26、contract 7、sessions 1）、`cargo fmt --check`、`npx svelte-check` 0/0。

### 议题五十四：新建工作区不出现在左栏与完全权限点不动（TL20261214T065815）

- 现象（用户）：新建工作区后左栏不出现它那一条；输入框左下角权限 chip 里「完全权限」点了没有任何反应。
- 根因一：`workspaces.groups()` 收尾的 `finish()` 把「没有任何会话的组」过滤掉了，而左栏的「新建工作区」只登记、不建会话，于是新登记的工作区当场被判为空组丢弃。
- 根因二：完全权限走二次确认弹窗，弹窗用 `portal` 挂在 `body` 上（不在卡片内）；`ComposerCard` 那条「点卡片以外收起面板」的 `pointerdown` 监听把弹窗的按下判成外点，先收起权限面板，`click` 就落不到「启用」按钮上。
- 修复一：`finish()` 不再过滤空组，已登记的工作区一律保留（「未分组」仍只在有散落会话时追加）。
- 修复二：该 `pointerdown` 监听跳过 `[role="dialog"]` 内的按下。
- 校验：`npx svelte-check` 0/0。
