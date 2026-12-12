# 界面范围：dsh 的形，OHarness 的骨

参考仓库 `../deepseek-harness/packages/client/` 下的包是 React 实现，跑在它自己的插件运行时上。
我们**只取它们的视觉与结构规格**：`*.module.css` 的数值、tsx 的 DOM 层级与条件分支、
`locales.ts` 的文案、`ui-primitives/icons` 的字形，在 Svelte 5 组件里逐项复现。
宿主能力（插件市场、远端连接、脚本沙箱、产品分析）不进入仓库。

分类依据是该包在 dsh 里的真实职责，不是名字。

实现语言为 Svelte 5 + TypeScript + Vite（Tailwind 只用于表达设计令牌）；dsh 是唯一的视觉标准，
除「不做的功能」外一律 1:1 复刻。

## 零、1:1 判据（完成与否只看这五条）

每个组件的移植必须同时满足下列五条，缺一条即视为未完成，不接受「功能等价」作为替代：

1. **DOM 同源**：元素层级、顺序、条件分支与源 tsx 一致；`data-*` 属性钩子（如
   `data-composer-card`、`data-model-compact`、`data-sending`）全部保留，因为 CSS 与
   dsh 的测试断言都依赖它们。
2. **类名与数值同源**：几何、字号、字重、色值一律从原版 `*.module.css` 抄出具体数字，
   再落到 Svelte 组件的 Tailwind 类或局部样式；不新造数值，不「凭感觉调到看起来差不多」。
3. **样式不改语义**：dsh 的 CSS 变量与主题层原样复制（`web/src/styles/dsh/`），不移除、
   不覆盖语义；不引入与 dsh 冲突的全局样式。
4. **文案同源**：界面字符串逐字取自 dsh 同包 `locales.ts`；只允许做中英取舍，不允许改写
   措辞、标点与全半角。
5. **图标同源**：一律使用 dsh `ui-primitives/icons` 的字形（名称与线重同 dsh），不新增
   图标、不用字符画或 emoji 顶替。

允许的差异只有两类，且必须写进 `docs/Cognition.md` 与 `docs/spec/ui-diff.md` 备案：

- **行为差异**：数据来源由 dsh 的远端连接换成本地 Rust 侧（HTTP 桥或 Tauri 命令）；
  不引入 cordis 插件运行时，界面状态用 Svelte store 表达。
- **功能差异**：见本文第三、四节，未列入保留表的入口不渲染、不留占位。

每一步完成后必须能通过 `npm run check` 与 `npm run build`（零错误零警告），并把跑起来的
界面与 dsh 同屏比对：间距、字号、字重、色值、圆角、阴影、图标尺寸、hover 与 transition
时长逐项一致。差异只允许是「该功能不做」，不允许是「主观上更好看」。

## 一、保留（按规格逐项复刻）

状态标记：`已搬` = 组件已入仓且能渲染；`未做` = 尚未开始；`部分` = 骨架已在、能力未接。

| 包 | 用途 | 状态 |
|---|---|---|
| `ui-theme` | 设计令牌与主题样式表 | 已搬 |
| `ui-primitives` | 原子组件（Button/Tooltip/Modal/Tag…） | 部分（button/checkbox/input/modal/pill/search-field/segmented-tabs/select/switch/tag/state-dot/icons 已搬，Tooltip 未做） |
| `ui-layout` | 三栏骨架、列宽解算、拖拽手柄 | 已搬 |
| `ui-sidebar` | 左栏外壳（品牌行、新建、滚动区、页脚） | 已搬 |
| `ui-session-panel` | 会话列表（分组、头、动作） | 部分（几何已搬，数据仍为固定值） |
| `ui-session` / `ui-session-status` | 会话条目与状态徽标 | 部分（条目已搬，状态徽标未做） |
| `ui-chat` | 视图环（会话/轨迹切换）、头部 | 部分（头部已搬，视图环未接） |
| `ui-conversation` | 会话正文与 composer | 已搬 |
| `ui-trajectory` | 轨迹面板 | 未做 |
| `ui-tool` | 工具行渲染 | 未做 |
| `ui-renderer` | Markdown 的结构与 CSS 类名 | 已搬（结构 + 类名；渲染暂用 shiki，WASM 后置） |
| `ui-model-selection` | 模型选择 chip 与面板 | 未做（chip 为静态） |
| `ui-permission-presets` | 权限模式 chip | 未做 |
| `ui-agent-preset` | 模式选择卡片与说明页 | 已搬（设置页内） |
| `ui-attachment` / `ui-file-drag` / `ui-input-trigger` / `ui-reference` | composer 的附件、拖拽、`/`、`@` | 进行中（`/` 与 `@` 菜单、chip 输入面、马卡龙色卡台；附件与拖拽未做） |
| `ui-context-menu` / `ui-commands` / `ui-shortcuts` | 右键菜单、命令面板、快捷键 | 未做 |
| `ui-sidebar-right` / `ui-sidebar-files` / `ui-sidebar-documentpreview` | 右栏容器、文件树、预览 | 部分（引导页已搬，文件树与预览未做） |
| `ui-approval` | 审批弹窗 | 未做 |
| `ui-user-questions` | 反问卡片 | 未做 |

## 二、简化

| 包 | 简化方式 |
|---|---|
| `ui-settings-*` | 只保留通用设置：主题、模型、计价表。其余设置项来自 dsh 的插件体系，不做 |
| `ui-dockkit` | 只保留单底部 dock，不做多停靠位 |
| `ui-responsive` | 只保留左栏抽屉与断点，裁剪平板/移动端特化 |
| `ui-brand-official` | 换 OHarness 品牌资产 |
| `ui-message-feedback` | 只保留复制/重试，不做反馈上报 |
| `ui-entry-customization` / `ui-creation-recommendations` | 只保留空态与最近会话，不做推荐算法 |

## 三、删除（不渲染任何入口）

`remote-connection`、`script-realm`、`script-realm-iframe`、`product-analytics`、
`ui-plugin-manager`、`ui-plugin-market`、`ui-plugin-recommendations`、`ui-account-notifications`、
`ui-connector-account`、`ui-settings-account`、`ui-agent-team`、`ui-subagent`、`ui-secret-mask`、
`ui-schedule`*、`ui-jobs`*、`ui-goal`*、`ui-workflow-run`*、`ui-plan`*、`ui-workspace`。

`ui-plugin-manager` / `ui-skill` 原先整体删除，现改为自研的「能力页」：技能、MCP 服务器与预设都写在
文件里（见 `docs/spec/capabilities.md`），设置页只做清单、开关与探测，不加载 npm 包、不做运行时插件树、
不做市场。

`cordis`、`store`、`ui-slots`、`ui-react` 这类宿主骨架**不入仓**：它们绑定 React 与 dsh 的插件树，
Svelte 侧用 store + props 表达同一份状态流。`locale`、`shortcuts` 的取值与定义照抄，实现换成本地模块。

\* 见「未来态」。

## 四、未来态（现在不做，但方向写死）

### 4.1 自动化任务

对应 dsh 的 `ui-schedule`（定时）、`ui-jobs`（后台任务）、`ui-goal`（目标驱动）、
`ui-workflow-run`（工作流执行）、`ui-plan`（计划面板）。

本期**不渲染入口**，但要保留三样东西，避免以后推倒重来：

- 数据模型：会话日志里预留 `task` 与 `run` 两类事件，字段现在定好
- 路由：`/tasks`、`/runs` 的路径与视图容器在各处只留注释，不留空壳 UI
- 触发点：`agent.rs` 的 turn 循环入口保持无状态，以便外部调度器起一轮

**以后要做成的形态**：本地的常驻调度器（Rust，非 Tauri 前端），按 cron 或事件触发完整 agent 轮次，
产出写入会话库；前端只在左栏多一个「任务」面板，用 dsh 的列表样式展示运行历史与结果，
不做 dsh 那种「让 agent 写插件来实现定时」的路径。

### 4.2 创造模式

dsh 的创造模式 = 让 agent 写插件，插件在运行时装进 cordis 插件树，可加工具、加 UI。
我们没有运行时插件树（决策见 AGENTS.md：装配在编译期），所以本期降级为**预设生成器**：

- agent 产出 preset 的结构化描述（工具集、提示词追加层、限额、默认模型）
- 描述落盘 → 校验 → 重新装配，不执行任意代码
- 前端只多一个「创建模式」卡片，走正常对话流程

**以后要做成的形态**：真正的插件生态。前置条件是三件事都到位——
插件 ABI（WASM 或进程外 stdio，二选一）、沙箱（文件/网络/进程能力声明 + 用户授权）、
UI 扩展点（前端固定的 slot 契约，插件只能往 slot 里放已注册组件，不能塞任意 DOM）。
在那之前不做「agent 现场写 UI」的路径，因为它无法保证成本与安全边界。

### 4.3 PTC 模式

dsh 的 PTC = programmatic tool calling：agent 写脚本批量调工具，再对结果做筛选、去重、统计、汇总。

本期只保留模式选择器里的说明卡片（不可用态），不实现执行模型。以后要做成的形态：
工具以结构化能力暴露给一段受限脚本运行时（WASM 内，无网络无文件系统，只有工具调用与纯计算），
脚本一次运行多次调工具，只把最终结果回填上下文——省的是轮次，不是 token 裁剪。
