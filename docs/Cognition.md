
# 认知修正记录

> 记录开发过程中的踩坑与认知纠正，供后续开发参考。
> 记录方式：会议秘书口吻、陈述句、知识点形式、剔除情感词。
> 字段：技术方向 / 版本号 / 认知纠正 / TaolunID

| 技术方向 | 版本号 | 认知纠正 | TaolunID |
|---|---|---|---|
| Rust / rustfmt | rustc 1.97.1（stable） | rustfmt 的 `hex_literal_case` 属 nightly 特性，写入 `rustfmt.toml` 会在 stable 下产生告警且不生效。该规范改由代码审查约束，配置文件中不声明。 | TL20261211T034519 |
| Rust / serde_json | 1.0.157 | `serde_json` 默认按字母序排列对象键。请求体对齐的判据不能是字节相等，必须是对规范化 JSON（递归排序键）的深度比较，否则会产生无意义的差异。 | TL20261211T034519 |
| Provider / DeepSeek | API v1 | 实录请求体显示：可选参数在工具 schema 中以 `anyOf:[<类型>,{"type":"null"}]` 表达并列入 `required`，工具带 `strict:true`，对象带 `additionalProperties:false`；顶层含 `stream_options.include_usage`、`thinking`、`reasoning_effort`、`max_tokens`。按常规 OpenAI 形状手写 schema 会全部不对齐。 | TL20261211T034519 |
| Pi / 会话重放 | Pi 1.9.0 | 会话内的 `system` 角色消息是系统提示词更新事件，不进入 provider 的 `messages`；assistant 的 `thinking` 块不回放，`reasoning_content` 恒为空串。 | TL20261211T034519 |
| 计价表 | model-pricing v5 | 计价表允许存在未被规则覆盖的时间窗（例如仅定义工作日高峰与法定假日）。解析必须提供兜底规则并标记，否则账本会静默记为 0 元。 | TL20261211T034519 |
| bash / macOS | bash 3.2 | `bash -lc` 会加载用户 profile，把 `/Users/titor/.profile` 的报错混入工具输出。工具执行应使用 `bash -c`，避免登录态副作用。 | TL20261211T034519 |
| 计费 / Pi | Pi 1.9.0 | Pi 的 `usage.cost` 按其内置模型目录计算，`deepseek-flash` 实测单价为 0.3 / 0.006 / 1.2（元/百万 token），与 `~/.pi/model-pricing.json` 的谷价 1 / 0.02 / 4 恰好差 3.33 倍。任何与 Pi 的费用对比必须先统一计价源或按同价重算，否则差额全部来自价格表。 | TL20261211T034519 |
| 成本对照 | — | 单次运行的 turn 数受采样影响明显（同一任务 2 步与 5 步两种结果）。判定 ±1% 需要每任务 5 次以上重复，并用中位数抵抗离群；`--repeat 2` 只能看方向不能定结论。 | TL20261211T034519 |
| 计费 / 决策 | — | 计费唯一真相定为自有计价表 `~/.pi/model-pricing.json`。与 Pi 对比时把 Pi 的 token 用本表重算，不得直接采用 Pi 的 `usage.cost`。 | TL20261211T034519 |
| 成本 / 缓存经济学 | — | 命中 token 单价仅为未命中价的 1/50。实测删除 `<docs>` 段使提示词少 56% 字符、命中 token 少 20–29%，但费用变化落在噪声内。结论：裁剪每轮常数 token 不是成本杠杆，真正的杠杆只有步数与输出长度。 | TL20261211T034519 |
| 工程 / Rust | rustc 1.97.1 | `cargo clippy --fix` 会把手工改写的 `Vec::new() + push` 折叠成 `vec![]`，并在折叠时丢弃后续手工插入的条件分支，导致功能开关静默失效。修复自动提示后必须重新核对被改写文件的业务逻辑。 | TL20261211T034519 |
| Pi / 会话存档 | Pi 0.2.x | Pi 会话 JSONL 的消息角色为 `user`、`assistant`、`toolResult`、`system`；工具结果不是独立的 `tool` 角色。assistant 的 `usage` 含 `cacheRead` 与 `cost`，账本提取可直接基于会话存档，无需重新计费。 | TL20261211T034519 |
| 前端 / 样式方案 | Svelte 5 | 立项时记录的「Svelte + Tailwind」作废。界面 1:1 复刻 dsh，样式一律使用 dsh 的 CSS Modules 原样复制；引入 Tailwind 会使类名与 dsh 不同源，无法逐项比对，故不引入。 | TL20261211T051108 |
| 前端 / 框架 | Svelte 5 | 上一行的 Svelte 方案也已作废。跨框架移植（tsx → Svelte）是逐组件语义重写，每个组件都要人肉等价，结果永远与原版有可见差距。改为 React 19.3.1 + TypeScript：源 tsx 与 CSS Modules 直接入仓，只改 import 路径，1:1 由构造保证。 | TL20261211T051609 |
| 前端 / 完成判据 | — | 「功能等价」不能作为界面完成判据。完成只看五条：DOM 同源、类名同源、CSS 不改、文案同源、图标同源（见 `docs/spec/ui-scope.md` 第零节）。 | TL20261211T051108 |
| 前端 / composer 编辑器 | Lexical | 上一轮写的「用 contenteditable 代替 Lexical」作废。React 路线下 Lexical 属 dsh 原版依赖，直接沿用，不自造编辑器。 | TL20261211T051609 |
| 前端 / 宿主分层 | — | dsh 的 UI 组件全靠 `cordis` + `client-store` + `ui-slots` 三层注入才能渲染（`useSession`、`useInput`、`renderSlot` 均出自这三层）。自建等价层需重写约 2500 行框架。因此这三层原件入仓，不做裁剪与重写。 | TL20261211T051609 |
| 前端 / 框架（最终） | Svelte 5 | 上一轮改 React 的方案亦作废。现存 `web/` 已按 dsh 的 CSS 数值与 DOM 结构搬完外壳、左栏、composer、设置页，切 React 等于重做且无新增收益。基线维持 Svelte 5 + Tailwind；1:1 判据改为「DOM 结构 + CSS 数值 + 文案 + 图标」逐项核对，不再要求 tsx 逐字入仓。 | TL20261211T072509 |
| 配置 / 格式 | JSON | 配置唯一来源定为 `~/.oharness/config.json`，字段用 camelCase，与 pi 的 `~/.pi/agent/models.json` 同名同义，便于直接导入。放弃 TOML：TOML 无法与 pi 的模型定义逐字段对应，且导入导出需额外转换。 | TL20261211T072509 |
| 配置 / 凭证 | — | 凭证不再只认环境变量。`apiKey` 与 `headers` 的值统一支持字面量、`$NAME`、`${NAME}`、`!command` 四种写法（对齐 pi 的 `resolve-config-value`），解析结果只在进程内缓存，不回写、不入日志、接口返回一律掩码。配置文件以 0600 写盘。 | TL20261211T072509 |
| 会话 / 存储 | — | 会话正文以 append-only JSONL 为权威、`~/.oharness/oharness.nodb` 只做索引。原因：`nodblite` 单文件进程独占，CLI 与 serve 并存时多进程写会失败；JSONL 同时是 Pi 的存档格式，`emit`/`align` 与人工排查都依赖它。索引可整库删除后由日志重建，归档状态落 `<id>.archived` 空文件，不藏在索引里。 | TL20261211T034519 |
| 会话 / 模型绑定 | Pi 1.9.0 | 「模型只在会话边界切换」作废。模型与思考档改为会话内可变状态：绑定存 `Arc<RwLock<..>>`，agent 每步读一次，切换从下一次请求生效，本轮中途也能换；恢复顺序为最后一个 `model_change`/`thinking_level_change` > 会话头 > 配置默认。仍不做按轮自动路由。代价是前缀缓存失效，界面提示但不阻止。 | TL20261211T034519 |
| 会话 / 凭证 | — | 「创建会话或切换模型时校验凭证」作废。`ProviderConfig::from_resolved` 曾对空 `apiKey` 直接报错，导致未配 key 时连新建会话都失败，与 `docs/spec/session.md` 第五节「未配 key 也可切换，错误在下一步请求时返回」相冲突。改为空凭证放行，错误延后到 `stream_completion` 首次请求时报出并带供应商 id。 | TL20261212T012303 |
| 存储 / 配置 | 配置留在 `config.json`、数据库只装索引 | 更正：`nodblite` 是嵌入式库（SQLite 同类，进程内零配置），配置应入库。`~/.oharness/oharness.nodb` 为唯一真相（集合 `config` + `sessions`），访问走惰性开关与退避重试，写入后导出脱敏镜像 `config.export.json` 供 git/排查 | TL20261212T023225 |
| 思考档位 | 自造中文档位名、固定 6 档全列出 | 更正：档位属于模型声明，阶梯为 `none/low/medium/high/xhigh/max`；`none` 是一等档位（省钱），自动夹取不落到 `none`；界面只翻译 `none`，其余显示 id | TL20261212T023225 |
| agent / 步数上限 | — | `maxSteps` 类上限不是产品功能，是无人值守批处理才需要的。dsh 全仓无上限，FreeHand 默认 1000 但交互式会话显式设 `None`。oharness 先改默认 `0`＝不限，后整体删除字段、循环上限与设置项；同时撤回自造的「同参数连续三次判原地打转」保护——那是替模型做判断，没有依据。旧配置文档里的 `agent.maxSteps` 在 `load_document` 读取时删除，避免 `deny_unknown_fields` 拒绝已存在的库 | TL20261212T024423 |
| 能力层 / 存放 | — | 技能、MCP 服务器与预设**不进数据库**，全部是文件：`~/.oharness/skills/<name>/SKILL.md`、`~/.oharness/mcp.json`、`~/.oharness/presets/<id>.toml`。数据库只留 `config` 与 `sessions` 索引。理由：技能是文件树（模型要用 `read` 读同伴文件）、配置要能 git/diff/粘贴、`.nodb` 独占锁会被高频读抢锁、密钥放文件配 `$ENV` 与 0600 更干净 | TL20261212T041756 |
| 能力层 / 内置项 | — | 内置能力随程序发布在仓内 `assets/builtin/`，首次启动物化到用户目录并写 `.builtin.json` 记录 `seedVersion` 与 `digest`。`digest` 相等视为未改动、升级可覆盖；不等视为 `userEdited`、升级绝不覆盖，只提示「有更新」并允许恢复默认。这样「内置也能改」与「升级不吞改动」同时成立 | TL20261212T041756 |
| 能力层 / 装配 | — | `CapabilitySet` 在建会话时快照并在会话内不变；MCP 的 `tools/list` schema 冻结进会话。原因：`tools` 数组在 system 之后、history 之前，一变整段前缀缓存作废。服务不可用改为调用时返回 `is_error`，不从数组里抽走工具 | TL20261212T041756 |
| 能力层 / 插件化 | — | 「不做运行时插件」作废：MCP 本质就是运行时装配外部工具，与那条禁令自相矛盾。改为不做市场、不加载 npm 包、不做插件树，但做技能与 MCP 的发现、装配与降级 | TL20261212T041756 |
| 实验 / parity | — | parity 判据从「请求体与 Pi 逐字一致」收窄为「**默认装配**（standard 预设、无技能加载、无 MCP）下逐字一致」。启用扩展即退出 parity 覆盖，报告必须写明当时的装配 | TL20261212T041756 |
| Provider / 内置目录 | — | 「内置目录 + 用户覆盖」两层解析作废。默认不提供任何内置供应商或模型：运行时名册完全来自 `config.providers`，没添加时为空表，创建会话明确提示去处。`catalog.rs` 只服务 `import-pi` 补字段。旧版本残留的「只有密钥、没有地址与模型」条目在读取时由 `drop_incomplete()` 丢弃，默认绑定由 `repair_default()` 回落到剩下的第一家。理由：内置目录在密钥轮换、厂商调价、自建网关面前维护成本高于收益，用户添加地址必须是 OpenAI 格式且省略 `/chat/completions` | TL20261213T182000 |
| 前端 / 弹窗体系 | Svelte 5 | 模型与推理档有**两套并存的 UI**：右下 chip 的独立小弹窗（`.popover`，两级下钻）与 `/model`、`/think` 的列表弹窗（`CommandMenu`，带搜索与键盘导航）。曾尝试合并成一套，用户明确否决：两者交互密度与场景不同（快速切换 vs 带搜索的长列表），拆开各自演进更清晰。删除组件前先确认无引用（`ModelPanel`/`ThinkingPanel` 随第二次拆分移除） | TL20261213T230000 |
