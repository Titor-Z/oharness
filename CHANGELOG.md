# Changelog

## 0.1.2-beta

这一版只修两处交互缺陷。

### 修复

- 新建工作区后左栏不出现：分组收尾时把「没有会话的组」过滤掉了，而左栏的「新建工作区」只登记、不建会话。现已改为保留所有已登记的工作区（「未分组」仍只在有散落会话时追加）。
- 「完全权限」点不动：二次确认弹窗挂在 `body` 上，输入区「点卡片以外收起面板」的监听把弹窗里的按下判成外点，先收起权限面板，`click` 落不到「启用」按钮。现该监听跳过 `[role="dialog"]` 内的按下。

## 0.1.1-beta

这一版把「模式」从写死的枚举改成真正可配置的智能体，并把权限拆成「全局沙盒」与「智能体能力」两条轴。

### 智能体（原「预设」）

- 「预设」更名为「智能体」：人格设定 = 工具集 + 提示词段 + 可选模型，可在会话内随时切换，不再绑定会话创建时的一次选择。
- 文件格式对齐 opencode 的 agent：`~/.oharness/agents/<id>.md`，frontmatter 为 `name` / `description` / `mode` / `model` / `system` / `permissions` / `steps` / `hidden` / `color` / `disabled`，正文即提示词段。
- `permissions` 采用 `{action, resource, effect}` 规则数组，按书写顺序取最后命中；`ask` 按 `deny` 处理（无审批通道）。工具集由规则派生（`read→read`、`edit|write→edit`、`bash→shell`、`skill→skill`）。
- `model` 支持 `provider/model` 与 `provider/model#level`，`default` 跟随会话；未知供应商或模型直接报错。
- 切换入口：`/plan`、`/plan off`、输入框左下角「计划」胶囊（悬停出 ×，点 × 退出）、空态智能体 chip，以及 `POST /api/sessions/{id}/preset`；有会话改会话，无会话改新任务默认。
- 内置两个智能体：`standard`（五个工具全允许）与 `plan`（只允许 `read` 与 `skill`，正文要求先出计划并询问用户是否开始执行）。计划模式不再需要独立插件或状态机。
- 切换写 `PresetChange` 快照（工具、提示词段、模型），之后改文件不影响已开会话。

### 权限

- 目录权限（沙盒）改为**全局设置**，输入框左下角 chip 只读写它；会话不再单独保存策略。
- 移除会话级策略事件与接口，`POST /api/policy` 写全局配置后立即推送给所有已打开的会话。
- 新增 `standard` 的 `skill` 工具，模型可自行按需加载技能；技能声明中的 `tools` 字段保留，供将来做技能收窄。

### 技能

- 技能 frontmatter 增 `endpoint` / `auth` / `allow` / `scripts`，接入点与 `$ENV` 鉴权交给用户填。
- 新增内置技能 `todo`（清单协议：3–7 项、逐项 ✅ 带验证、阻塞标 ⚠、收尾汇总）、`web-search` 与 `web-fetch`（联网模板，接入点留空）。
- `/技能名` 可直接发送触发技能展开；此前会被当成未知指令拦下。

### 前端

- 新增 `AgentMenu`（空态智能体下拉）与「计划」胶囊；标题栏显示「智能体 · 名称」，计划态用计划图标。
- 「内置插件」设置页不再展示智能体，智能体只在「智能体」页维护。
- 转录区跟底修正：内容变高不再被误判成用户上滚，一轮结束时补一次贴底，滚动条停在最后一句。
- 修 `TextShimmer` 重复文本、过程行顺序错位、思考块串入正文等问题（上一轮遗留）。

### 其它

- frontmatter 读取抽成 `capabilities/frontmatter.rs`（技能与智能体共用），引 `serde_norway` 支持列表与对象数组。
- 已知边界：`mode: subagent` / `ask` 效果 / `steps` 限制 / JSONC 内联配置均未实现，读到会给诊断。
