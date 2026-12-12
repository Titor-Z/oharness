# 界面偏差台账

> 用途：记录「我们的实现」与 `deepseek-harness` 原版之间的每一处偏差。
> 规则：数值只从 dsh 的 `*.module.css` 与组件常量里取，截图只用于复核，不用于取数。
> 修完一行才改状态；不允许「凭感觉调到看起来差不多」。

## 一、量化方法

1. 取数：读该组件在 dsh 仓库的同名 `*.module.css`，抄出具体值，并在台账里写出来源文件与行号。
   截图只作为「是否生效」的旁证，不作为取值依据。
2. 实现：把值写进 `ui-kit.md` 的规格表，再落到组件（优先 Tailwind，Tailwind 表达不了才落到例外 CSS）。
3. 复核：构建后截图，与本台账逐项对照；截图只用来确认「值确实生效」。
4. 状态：`待修` → `已修待验` → `已签收`。`已签收` 必须由人确认。

### 截图比对方法（修正版）

旧方法有两处错误，已作废：

- **错误一**：用 Chrome 的 `--force-dark-mode` 取深色截图。该开关会启用浏览器的自动深色改写，
  拿到的颜色不是页面真实渲染结果。改为页面自身主题参数：`?theme=dark` / `?theme=light`
  （`src/main.ts` 支持），截图不带任何浏览器改写开关。
- **错误二**：按「填充色」找元素的包围盒。dsh 的卡片填充与页面底同色时（该版本如此），
  这种找法会把相邻元素也算进去，得出错误的卡片高度。改为在元素横向中心取一条竖线，
  按颜色游程（run）读边界。

坐标对齐：dsh 截图是桌面窗口，顶部多 60px 标题条；比对时 dsh 的 y 减 60 与我们对齐。

**取错参照的教训**：曾把 `截屏 05.41.31` 当作 dsh 参照，那张其实是**我们自己的页面**，
于是得出「会话行不应缩进」的错误结论。参照图必须确认是 dsh 窗口（标题栏有红绿灯与
DeepSeek 标签页），并且每次只与**最新**的一张比。

## 二、偏差台账

| 项 | dsh 值（来源） | 我们的值 | 状态 |
|---|---|---|---|
| 侧栏根内边距 | `6px 8px`（SidebarRoot.module.css `.root`） | 无根内边距，各段自带 12/8 | 已修待验 |
| 品牌图形尺寸 | 24px（SidebarRoot.tsx `sidebar.brand.mark` size 24） | 18px | 已修待验 |
| 品牌行高 | 60px，`padding 8px 0 8px 8px`（`.logoRow`） | 48px，`px-3` | 已修待验 |
| 新会话按钮外边距 | `0 4px 6px`（`.newSessionRow`） | `0 9px 6px` | 已修待验 |
| 面板列表间距 | `gap 2px; margin-bottom 8px`（`.panelList`） | `gap 1px`，无下边距 | 已修待验 |
| 面板行几何 | `min-height 32px; padding 5px 9px; border-inline 3px transparent; radius md(12)`（`.panelRow`） | `h-8 px-2 rounded-sm(8)` | 已修待验 |
| 搜索线宽度 | 满宽（`.field` 无横向外缩） | 左右内缩 4px | 已修待验 |
| 分组标题字色 | `label-caption`（`#ADB2B8`） | `label-tertiary`（`#81858C`） | 已修待验 |
| hero 横向内边距 | `--dsh-composer-side-clearance: 16px`（ConversationRoot.module.css） | 24px | 已修待验 |
| hero 标题与徽标间距 | 7px（HeroShell.module.css `.titleGroup` column-gap） | 10px | 已修待验 |
| hero 图形尺寸 | 26px（HeroShell `.headline` 字号档） | 24px | 已修待验 |
| composer 文本区 | `padding 4px 8px 0 14px; min-height 52px(hero)`（InputBar.module.css `.input`、`.hero .input`） | 同 | 已签收 |
| composer 按钮行 | `padding 4px 8px 8px; gap 12px`（`.row`） | 同 | 已签收 |
| `+` 按钮 | 32px 圆、`--dsw-specific-selector`（`.add`） | 同 | 已签收 |
| 模型/模式 chip | 高 28、13/20、500、右内边距 20、圆角 sm（`.select`） | 高 28、13/20、500，右内边距 8 | 已修待验 |
| 发送按钮 | 32px 圆、`--dsw-alias-button-info-fill`、`label-on-color`、禁用 `opacity .4`、`100ms`（`.primary`） | 同 | 已签收 |
| 占位文字色 | `label-caption`（`.placeholder`） | 同 | 已签收 |
| 新会话图标 | `IconNewChatOutlineMedium` size 14（SidebarRoot.tsx） | 无图标 | 已修待验 |
| 新会话内容间距 | `.newSessionContent` gap 6px | gap 6px | 已修待验 |
| 图标按钮几何 | 28×28、圆角 sm、字色 `label-secondary`（`.iconButton`） | 24×24、`label-tertiary` | 已修待验 |
| 工作区分组图标钮 | 28×28、`label-secondary` | 24×24、`label-tertiary` | 已修待验 |
| composer `+` 图标 | `IconPlusOutlineMedium` size 14（InputBar.tsx:522） | size 16 | 已修待验 |
| 搜索框位置 | 在工作区分组头部内，展开时替换标题与图标（ui-workspace `.searchSlot/.searchExpanded`） | 曾挂在品牌下方、常驻显示 | 已修待验 |
| 搜索框样式 | 展开态：高 32、0.5px `border-l4`、圆角 md(12)、透明底、右侧内边距 4（`.searchExpanded`） | 底部线式（SearchField） | 已修待验 |
| 搜索框文案 | `search.placeholder` = 「搜索会话名称」 | 「搜索会话」 | 已修待验 |
| 会话行缩进 | 会话文字起点 x=47–48，与工作区行文字对齐；行内另有 14px 前缀位（x≈25）（dsh 截图量取） | 先无缩进（x=20），后改 15px 内边距 + 14px 前缀位 + 6px 间距，文字落在 x=47 | 已修待验 |
| 会话行选中底色 | `--dsw-alias-interactive-bg-hover`，不加粗（`ui-workspace/.../rows/Rows.module.css:36` `.sessionRow.selected`） | 曾为 `bg-layer-2` + 500 字重，已改 | 已修待验 |
| 会话行尾时间 | 10/16、`label-tertiary`、`margin-inline-end:-1px`（`Rows.module.css` `.time`）；阈值与文案同 `ui-primitives/src/client/relative-time.ts:25-36` 与 `locales.ts` 的 `time.*` | 无，已补 `web/src/lib/conversation/relativeTime.ts` | 已修待验 |
| 会话行悬停动作条 | `.rowActions` gap 12、`margin-left:1px`；静息态 `.rowResting` 与动作条二选一（`Rows.module.css`） | 二选一已实现；dsh 三钮（更多 / 归档 / 置顶），我们两钮，置顶无后端能力故删除 | 已修待验 |
| 空会话行 | `row.blank` 不渲染时间与动作条（`rows/Rows.tsx:661`） | 同（`messageCount === 0`） | 已修待验 |
| 已归档行 | 标题降为 `label-caption`（`Rows.module.css` `.sessionRow.archived .title`） | 同；但 dsh 是「原地置灰 + 视图选项筛选」，我们仍用折叠分组，属已知偏差 | 已修待验 |
| 会话菜单 | 图标在左、快捷键右对齐；项为置顶 / 重命名 ⌥⌘G / 分叉 / 复制 Session ID / 在应用中打开 / 归档 ⌥⌘A（`locales.ts:78-83`、`shortcuts.ts:83,92,113`） | 三项：重命名 ⌥⌘G / 复制 Session ID / 归档 ⌥⌘A；置顶、分叉、在应用中打开按 2.6「未实现入口删除」不渲染 | 已修待验 |
| 左栏快捷键 | `session.new` KeyN primary、`session.rename` KeyG primary+alt、`session.archive` KeyA primary+shift（别名 primary+alt）（`ui-workspace/src/client/shortcuts.ts`） | ⌘N / ⌥⌘G / ⌥⌘A，输入框聚焦时不拦截 | 已修待验 |
| composer 清空 | 发送后输入框立即清空（dsh 的 composer 也是受控输入） | 原为非受控 `textarea`，`draft` 清空不影响 DOM；已改 `bind:value={draft}` 并在发送后复位高度 | 已修待验 |
| 流式渲染节拍 | dsh 用增量解析逐字渲染 | 原来每个增量都整段重渲染（500/2000/5000/10000/20000 字符为 9.3/16.9/34.0/54.2/69.6ms），文字成批跳出；已加 `StreamBuffer` 按动画帧合并，每帧最多重算一次。跳过 shiki 收益不足 10%，故不做流式退化 | 已修待验 |
| 滚动跟随 | 跟底阈值 25px（`ui-chat/.../use-chat-reading.ts:7` `FOLLOW_THRESHOLD = 24`，实际 24+1）；上滚即脱离 | 原先无任何跟底逻辑，新内容长在视口外；已加 `ScrollFollow`，切会话强制跳底，`ResizeObserver` 覆盖 container 高度变化 | 已修待验 |
| 模型菜单 | `ui-model-selection/src/client/ModelSelect.tsx`：根面板两行「模型」「推理等级」，二级列表；模型行显示上下文窗口 | 照搬两级结构；模型不支持思考时不渲染推理等级行；设置页另有「新会话推理等级」与只读「上下文窗口」 | 已实现待验 |
| 思考折叠行 | `ui-chat/.../ReasoningRow.tsx` + `.module.css`：折叠高 `24px + delta`、摘要 13/24 单行省略、展开体 `padding: 4px 0 4px calc(22px + delta)` | 逐条照搬；摘要规则取「流式取最近完成段落首行、结束取首行」并去 `**`，`<signature>` 段裁掉；正文用 `.md-compact` | 已实现待验 |
| 过程行（工具） | `ui-chat/.../CommandStatusRow.tsx` + `.module.css`：标题「正在…/已…」+ 摘要 + `max-height: 260px` 等宽正文块 | 逐条照搬；bash 摘要取命令原文，read/write/edit 取路径，未知工具回落「正在/已调用工具」；未做 dsh 的 per-tool 专用卡（diff 卡、终端采样、图片卡） | 部分实现 |
| 过程壳 | `TurnProcessNodeView.tsx/.module.css`：高 33 + 下内边距 8 + 底边 0.5px，时长钳到 1 秒，无可折叠内容时 `disabled` 不出 chevron | 照搬；耗时取末步记录的墙钟差，回放时用时间戳差并钳 1 秒 | 已实现待验 |
| 分组头 | `step-process.ts`：取前三个类别拼标题（两类别用「并」、三个以上用「，」、超过三个加「等」），运行中用「正在分析请求 / {title}，正在思考下一步」 | 照搬文案与拼法；分组头可展开，最后一轮默认展开、历史轮收起 | 已实现待验 |
| 过程行动画 | `flow-motion.ts` 的 `reveal`：新行从高度 0、外边距 0、透明度 0 长到自然尺寸，`110ms cubic-bezier(0.4, 0, 0.2, 1)`、延迟 50ms；行 hover 换色 100ms；运行中标题用 `TextShimmer` 的 1.5s/48 步扫描 | 逐条照搬成 Svelte action `ui/motion/reveal.ts`，挂在思考行、工具行与分组头上；`prefers-reduced-motion` 下跳过 | 已实现待验 |
| 工作步骤策略 | `presentation-policy.ts:27-58` 四档 + `chat-settings.ts` 的收起时机与保留回复 | 四档照抄；设置页三项接上渲染，旧的中文偏好读入时迁移成 id | 已实现待验 |
| 系统提示词/工具增删行 | dsh 的 `ContextInjectionRow`「已添加工具：{name}」 | 未实现：我方系统提示词与工具集每轮固定，日志里没有提示词变更事件 | 未实现 |
| 会话删除 | dsh 无「删除会话」菜单项（只有工作区删除），本项为产品需求新增 | 行菜单危险项「删除会话」；二次确认走自有 `ConfirmDialog`（`Modal` + 两个 outline 按钮，结构照 `ui-workspace/.../WorkspaceDialogs.tsx` 的删除分支），不使用浏览器原生 `confirm`；后端 `DELETE /api/sessions/{id}` 删日志与标记文件 | 已修待验 |
| 幽灵会话行 | — | 后端 `list` 每次校验日志存在性，缺文件的索引记录直接摘除；实测外部删日志后列表不再返回该行 | 已修待验 |
| 空会话丢弃 | — | 新建未发消息即切走时，`discardPending()` 删除本地行与服务端空日志 | 已修待验 |
| 工作区行动作 | 悬停出 `…` 菜单触发器 + 新建会话钮（`IconNewChatOutlineRegular` 14、gap 12；`ui-workspace/.../rows/Rows.tsx` 的 `ProjectRow.rowActions`） | 已补两项：`…` 菜单（仅「归档所有会话」）与新建会话（`create({cwd})`，cwd 取工作区路径）；dsh 的菜单项重命名工作区 / 在 Finder 中显示 / 删除工作区因后端无对应接口，按 2.6 删除 | 已修待验 |
| 会话行横向尺寸 | `padding-inline-start: calc(12px - 3px + var(--dsh-workspace-indent))`、slot 16×20、title `margin: 0 12px 0 6px`（`Rows.module.css:1-16`、`SidebarRoot.module.css:11-13`） | 仍用实测值 15 / slot 14 / gap 6，净文字 x=47 与截图一致；`--dsh-workspace-indent` 的实际取值未找到，故本轮不改，待复核 | 待修 |
| chip 视觉 | `ui-conversation/input/editor/ReferenceChip.module.css` 的 `.chip`：无底色，只声明 `color`、`gap 3`、`max-width 240`、`user-select none`；`CommandChip` 同样只有文字 | 马卡龙情绪胶囊：高 20、圆角 999、左右内边距 6、`0.5px` 同色描边，六类各一色（`styles/chips.css` 单点定义，亮暗两套）；`inline-flex`、`gap 3`、`max-width 240`、负 1px 上下外边距保行高节奏沿用 dsh | 主动偏离：产品要求「情绪色卡台」，dsh 的纯文字 chip 无法一眼读出「用了什么」 | TL20261213T041555 |
| 权限/模型 chip 的展开方式 | dsh/pi 的 chip 展开为卡片内嵌面板，顶掉输入框（`ComposerPanel` 那一套） | 改为**独立小弹窗**：输入框常驻，弹窗绝对定位在按钮行上方（340px 宽、`.glass-surface`），同一个 chip 再点收起，点弹窗以外收起并把焦点还给输入框 | 用户明确要求「chip 用小弹窗，只有 `/` 与输入框共用一个输入面」；键入不再被面板打断 | TL20261213T054221 |
| chip 承载面 | dsh 用 Lexical（`input/editor/ComposerContentEditable.tsx` 绑定 shell 自有编辑器） | 自研 `contenteditable`：根下只允许文本 / chip / `<br>`，`normalize()` 收口，`beforeinput` 拦段落与格式类，`paste` 转纯文本，快照撤销栈 | 不引入 Lexical；依赖零增，行为面收敛到「带原子引用的纯文本」 | TL20261213T041555 |
| `@` 候选数据源 | dsh 走 Host `fileReferences/list` + `sessionReferenceResolver`，文件在前、会话在后，会话引用要在 `agent/pre-step` 抓上下文 | 第一阶段只做文件与目录：`GET /api/files?cwd=&q=&limit=`，`git ls-files -co --exclude-standard` 为主、非 git 目录有界遍历回落；会话引用另立任务 | 行为差异：没有 Host 侧文件服务，候选由本地 Rust 侧给出 | TL20261213T041555 |

## 三、平台差异（不算缺陷，不修）

| 项 | 说明 |
|---|---|
| 顶部 52px 标题条 | dsh 是桌面窗口，`topStrip` 高 52 承载红绿灯；我们是浏览器页签内的网页，没有这段。界面内容因此整体上移 52px，横向不变。 |
| 侧栏玻璃底 | macOS 桌面用 `--dsw-specific-sidebar-glass-fill` 透出窗口 vibrancy；Web 页面无此背景，改用 `--dsw-specific-sidebar-fill` 实色。 |
| 窗口圆角与投影 | 属窗口装饰，页面内不实现。 |
| 新会话按钮的玻璃填充 | dsh 在 macOS 用 `--dsw-specific-sidebar-glass-fill`（白色 15% / 55%）透出窗口 vibrancy；Web 页面没有 vibrancy，改用 `interactive-bg-hover` 的淡洗色表达同一「轻微凸起」的语义。 |

## 四、版本漂移（不作修改依据）

以修正后的方法量取（我们 1300×768；dsh 截图 1294×828，减 60 对齐）：

| 项 | dsh 截图 | 我们 | 仓库 CSS 的值 | 结论 |
|---|---|---|---|---|
| composer 卡片宽 | 683px | 710px | `clamp(680px, 64%, 880px) + 32px` → 本视口下 712px | 与仓库一致；截图来自不同版本 |
| composer 卡片高 | 约 143px | 118px | 8 + 52(输入面) + 12 + 40(按钮行) ≈ 112–118 | 与仓库一致；截图那版另有内嵌区 |
| 卡片填充 | 与页面底同色（16,16,16） | `#2C2C2E`（44,44,46） | `--dsw-specific-input-major` 深色 = bluish-850 | 与仓库一致；截图版本 token 不同 |

结论：这三项差异来自**截图与仓库版本不一致**，不是实现偏差。像素级对齐要求用同一版本的
dsh 现场截图；在此之前以仓库 CSS 为准。

## 五、已决定不做

- 「插件 / 自动化任务」两行：属 `ui-scope.md` 删除项，**不渲染**（已确认）。
| 权限 chip | dsh 把「沙箱模式 × 审批策略」捆成预设，切换写会话事件 | oharness 取会话级 + 事件溯源（`PolicyChange`），但不拆分沙箱与审批两个旋钮 | 无沙箱执行器，拆开没有可执行语义 | TL20261212T025329 |
| 弹出卡关闭时机 | dsh 的菜单点外部或 Esc 即关 | 模型 chip 与权限 chip 的菜单原先只能再点一次触发器关闭（漏了外部点击监听）；已按 `Select.svelte` 的既有模式补 `pointerdown` + `Escape`，判定用各自根元素的 `contains`，因此点自己的触发器仍交给 `onclick` 翻转 | 已修待验 | TL20261212T030104 |
| 弹出卡材质 | dsh 的 `--dsw-specific-menu` 在 macOS 是 `rgba(...,0.94)`，因为原生 vibrancy 负责模糊 | WebView 无原生 vibrancy，实色底下 `backdrop-filter` 看不出效果。`app.css` 单点定义 `--glass-surface`（亮 0.52 / 暗 0.48）、`--glass-border`、`--glass-blur`（40px，亮 saturate 180% / 暗 165%），经 `--color-glass-surface` 语义名消费；覆盖左栏工作区菜单、会话菜单、模型菜单、权限菜单、`Select` 菜单 | 已修待验 | TL20261212T030104 |
| 对话框材质 | `bg-layer-2` 不透明实色 | **玻璃不适用于对话框**，曾误改过一次：面板下压着 `rgba(0,0,0,0.24)` 遮罩而非白底，白色 0.68 混上去实测算出 `rgb(233,234,234)` 亮灰，`backdrop-filter` 还把遮罩的黑模糊成雾。已回退为不透明 `bg-layer-2` + `border-l1` 描边，实测 `rgb(255,255,255)`。玻璃质感只留给浮在内容上的小卡片 | 已修待验 | TL20261212T031248 |
| 左栏列表滚动 | `ui-sidebar` 把会话区放在 `useSectionScroller` 的分区滚动器里，滚动条由 `styles/dsh/scrollbar.css` 统一样式 | 自建 `.sidebar-scroll`（`min-h-0 flex-1 overflow-y-auto overscroll-contain`，右留 2px），搜索头与底部「更多」留在滚动区外 | dsh 的分区滚动器与面板导航绑定，我们只有一个分组，不需要分节接管；2px 偏移沿用 `ui-sidebar-files/FilesBody.module.css:188` 的口径 | TL20261212T045300 |
| 工作区行折叠 | `ui-workspace` 的 `ProjectRow` 是 `role="treeitem"` + `aria-expanded`，整行 click 折叠；前置槽两个：文件夹（`label-tertiary`，含当前会话时 `state-business-primary`）与三角（`triangle-right-fill`，展开旋转 90°），三角仅悬停时替换文件夹 | 同结构，差异是**折叠后三角常显**并显示会话计数（`rows.length`）；搜索时强制展开 | dsh 折叠态只靠悬停提示，收起后既看不到三角也不知道有多少条；两处补强以可用性换一致性，视觉几何未改 | TL20261212T045300 |
| composer 下方统计条 | `ui-chat/StatsPills.tsx` + `StatsPills.module.css`，两片读数（活动 / 用量）+ 上下文环，`·` 两侧 6px，`gap 12`，行高 20 + 内边距 1 | 同结构同文案；差异见下两行 | 文案与几何照搬，未改数值 | TL20261213T013524 |
| 统计条「轮次/步数」片的可点性 | dsh 在没有任何计时读数时退成纯文字（`PlainPill`），点击无反应 | 常驻按钮；点开固定给出标题行 `会话统计` + `{轮} 轮 {步} 步`，明细四行按数据有无渲染，无明细时不画分隔线与空列表 | 用户明确要求点击必须能开卡片；dsh 的退化路径会让旧会话完全失去入口 | TL20261213T013524 |
| 上下文环的数据 | `ContextMeter.tsx` 读 `contextPressure`（提供方样本 + 表面增量重估），三段读启发式 `contextBreakdown` | 总量取最后一条助手消息的 `usage.input`（提示词总数），三段取该步日志 `composition` 按 `ledger::attribute` 分摊；旧日志没有 `composition` 时只画整条、不列三段 | 无投影层，日志即真相；`composition` 为新加字段，旧会话无此数据 | TL20261213T013524 |
| 统计卡片明细的数据 | `session-stats` 投影由 `turn/start`、`firstToken`、`tool/call` 等事件折叠 | 新日志直接读 `timing` / `callTime` / `composition`；旧日志在 `history()` 里按条目时刻回填 `start`（上一条消息时刻）与 `completed`，`firstToken` 留空 | 旧日志没有首 token 时刻，TTFT / TPS 两行只能缺席，不倒推；新轮次四行齐全 | TL20261213T013524 |
