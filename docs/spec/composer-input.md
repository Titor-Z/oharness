# composer 输入面：chip、引用与自研编辑器

> 状态：草案（色卡待签收）。范围：输入框的原子 chip、`@` 文件引用、`/` 指令与技能 chip、
> 承载它们的自研富文本面。
> 相关：`docs/spec/ui-scope.md`（范围与状态）、`docs/spec/ui-diff.md`（偏差台账）、
> `docs/spec/liquid-glass.md`（浮层材质）。

## 一、定位：chip 只是输入面的表现层

发送给模型的原文一个字都不变：

| chip 类型 | 序列化文本（`readDocument().text`） |
|---|---|
| 文件引用 | `@src/lib/app.ts` |
| 含空白的路径 | `@"docs/spec/ui diff.md"` |
| 目录引用 | `@src/lib/` |
| 指令 | `/compact args` |
| 技能 | `/oharness-help` |
| 选文件 | 无（`/文件` 只是动作，不序列化） |

因此 `parseCommand`、技能展开（`run()` 里 `/技能名` → 原文 + `<skill>` 正文）、agent 侧、
历史派生全部不动。编辑器唯一新增的职责是「文本 + 原子节点」的双向投影。

## 二、自研编辑器的边界（重要）

不做富文本。只做「带原子引用的纯文本面」，因此不依赖 `document.execCommand`，也不需要
contenteditable 的格式语义。

1. **结构受控**：根节点下只允许「文本节点 + chip + `<br>`」。每次变更后跑一次
   `normalize()`：合并相邻文本、剥掉浏览器塞进来的 `div` / `p` / `span` / `style`。
2. **输入入口唯一**：`beforeinput` 里 `insertParagraph` / `insertLineBreak` / 所有 `format*`
   一律 `preventDefault`；`paste` 一律转纯文本插入；`composition*` 期间不检测触发。
3. **两个真相**：DOM 是编辑态真相；发送态由 `readDocument()` 单向序列化得出，
   `{ text, chips[] }`。`text` 供 `parseCommand` 与发送，`chips` 供气泡渲染与测试。
4. **光标换算**：`caretOffset(root)` / `setCaretOffset(root, n)` 按「文本 + chip 视其序列化
   长度 + `<br>` 视作 1」计算偏移；`/` 与 `@` 的触发检测继续用 `detectTrigger`，入参是这对值。
5. **chip 语义**：`<span data-chip data-text="@path" contenteditable="false">`。
   不可编辑 → 天然整体选中、`Backspace` 整删、方向键一步跨过。
6. **换行**：模型里仍然只用 `\n`，但渲染成 `<br>`——文本里的 `\n` 在块尾不产生新行，
   光标会没有地方停。Enter 发送、Shift+Enter 插 `\n`；末尾是换行时补一个哨兵 `<br data-eol>`
   让空末行有行盒，`readNodes` 与 `dirtyStructure` 跳过它。
7. **撤销**：自建快照栈（序列化 doc + 光标，深 50）。原生 undo 对手工 DOM 增删不可靠。
8. **尺寸**：沿用 dsh `InputBar.module.css` 的 `.input`（`padding: 4px 8px 0 14px`、
   `min-height` hero 52）、`.scroll`（`max-height` 14 行、唯一滚动盒）与 `.grow`。
9. **占位符**：`contenteditable` 没有 `placeholder` 属性，用 `[data-empty="true"]::before` 挂文案，
   必须 `position: absolute` 并补齐与正文相同的内边距。留在行内流里的话光标会被它推到后面。

## 三、chip 类型与入场

| 类型 | 产生入口 | 视觉 |
|---|---|---|
| 文件 | `@` 菜单「文件」组 | 马卡龙·蓝，文件图标 + 路径名 |
| 目录 | `@` 菜单「目录」组；Tab 或行尾 `›` 下钻 | 马卡龙·薄荷，文件夹图标 + `dir/` |
| 指令 | `/` 菜单「指令」组 | 马卡龙·薰衣草，`/name`，后接参数区可继续打字 |
| 技能 | `/` 菜单「技能」组 | 马卡龙·蜜桃，技能图标 + `/name` |
| MCP / 工具 | v1 不插入（见下） | 马卡龙·柠檬（预留） |
| 会话 | `@` 菜单「会话」组（v1 只插 chip，见第五节后半） | 马卡龙·樱花，队列图标 + 会话标题 |

MCP 与工具能力 v1 只做**只读徽标**（按钮行左侧「预设 · N 技能 · M MCP」，点击进设置页
能力清单），不写进 prompt。把工具当可引用对象需要后端在 pre-step 注入工具说明，另立任务。

## 四、情绪色卡（马卡龙）

亮色定义在 `:root`，暗色在 `body[data-ds-dark-theme]`，两者都由 `web/src/styles/chips.css`
单点给出；色卡台为验收页面（`#kitchen` 的「Chip 色卡」一节）。

| chip | 情绪 | 亮 底 / 字 / 描边 | 暗 底 / 字 |
|---|---|---|---|
| 文件 | 冷静蓝 | `#E8F1FE` / `#2B5B9E` / `#C7DDFB` | `rgba(122,170,255,.16)` / `#A9C8FF` |
| 目录 | 薄荷 | `#E4F5EC` / `#1F6B4A` / `#C4E7D5` | `rgba(94,201,150,.16)` / `#96DDB6` |
| 指令 | 薰衣草 | `#EEEAFB` / `#4B3E8F` / `#DCD5F5` | `rgba(165,148,255,.16)` / `#C3B7FF` |
| 技能 | 蜜桃 | `#FDECE3` / `#8A4A22` / `#F8D8C6` | `rgba(255,164,110,.16)` / `#FFC09A` |
| MCP | 柠檬 | `#FBF4DA` / `#6E5A12` / `#F2E5B4` | `rgba(226,196,86,.16)` / `#F0DC9C` |
| 会话 | 樱花 | `#FCE9EF` / `#8A3350` / `#F7D3DF` | `rgba(255,138,171,.16)` / `#FFB6C9` |

这是第一处**主动偏离 dsh** 的颜色：dsh 的 chip 是「彩色文字 + 图标」，无实心底
（`ui-conversation/input/editor/ReferenceChip.module.css` 的 `.chip` 只写 `color`）。
因此色值不进 `design-tokens.css` 的 dsh 翻译层（该文件的规矩是只翻译不发明），
单独落在 `chips.css`，并在 `ui-diff.md` 备案。

几何（与 dsh 一致的部分）：`inline-flex`、高 20、圆角 999、`padding: 0 6px`、`gap 3px`、
图标 12、`margin: -1px 0` 保持行高节奏、`max-width: 240px`（同 dsh `.chip`）省略号截断、
`user-select: none`。

四态：默认 / 悬停（描边加深一档 + 底提亮 4%）/ 选中（2px 焦点环，`focus-visible` 才出）/
失效（`#charge`：路径不存在时红字删除线，对应 dsh `chip-node` 的 `invalid`）。

## 五、`@` 菜单

- 触发：光标前 `@`（边界规则同 `/`），支持 `@"` 引号态只搜文件。
- 分组：文件在前、目录在后；目录行尾 `›` 下钻（Tab 同义），下钻后 token 变 `@dir/` 继续筛。
- 匹配：子序列模糊（`fuzzy.ts` 的 `rank`），路径含 `/` 时按全路径匹配。
- 数据：`GET /api/files?cwd=&q=&limit=`，服务端只做大小写不敏感子串过滤并截 500，
  排序与截断由前端做（`references.svelte.ts`）。
- 失败：候选组静默为空，不打断输入。
- 搜索栏：`@` 菜单顶部固定一条筛选栏（`.filter-input`，`search-outline` 图标 + 占位「筛选文件与会话」），
  它只改筛选词、不动编辑器里的 `@` 触发片段；`/` 菜单不显示（指令太少）。
  筛选词默认跟着触发器后面的输入走，重新触发时从编辑器重算，不继承上次内容。
- 键盘跟随：上下键移动高亮时把该行滚进 `.viewport`（用矩形差算偏移，分组标题与搜索栏高度不参与）；
  搜索栏聚焦时上下键 / 回车 / Esc 由同一套 `paletteKey` 处理，Esc 关菜单后焦点交还编辑器。

### 5.1 会话引用（v1）

**v1 只解决「能引、看得见、发得出」，上下文注入（服务端展开 `<session>` 段）留给 v2。**
因此本节的契约只覆盖到「序列化文本」为止，后续展开只需在 `run()` 里加一步，不必改前端。

| 项 | 契约 |
|---|---|
| 序列化 | `@session:<id>`，id 形如 `oh-1797109776640-4087`，无空白、不需要 `@"` 引号态 |
| 候选来源 | `sessions` store 的 `active` + `archived`，**排除当前会话** |
| 匹配 | 标题模糊（`fuzzy.ts` 的 `rank`，档位 < 2），档位相同按 `updatedAt` 倒序 |
| 条数 | 最多 20 行 |
| 分组 | 固定排在最前（「会话」组），其后才是「目录」「文件」 |
| 行内容 | 主文案＝会话标题（空标题回落「未命名会话」），次文案＝`工作区目录名 · 相对时间` |
| 插入 | chip `kind: "session"`，`label` 是标题，DOM 的 `title` 属性放 id 便于核对 |
| 气泡渲染 | v1 不做：发出去的 `@session:<id>` 保持原文（v2 与文件引用共用 `confirmed` 规则） |
| 未知 id | 保持原文，不报错（与手打 `@foo` 同策略） |

不发新接口：候选直接取前端已有的会话列表，避免为「列自己」再开一条路由。

### 5.2 `/` 菜单与左下 `+` 按钮

| 项 | 契约 |
|---|---|
| 行来源 | `GET /api/commands` 的 `commands` + `/api/capabilities` 的技能，指令在前、技能在后 |
| 文件行 | 目录里的一条 `file`（别名「文件」，图标回形针，`kind: "attach"`），选中后删触发片段并开系统选择框，不插 chip、不序列化 |
| 按钮 | 左下 `+` 只开关菜单，不往草稿写字符；`aria-haspopup="listbox"`，`aria-expanded` 只在按钮开出的菜单上为真 |
| 合成菜单 | 按钮开的菜单没有触发片段，落点收在光标处；仅当草稿为空时点指令行才按「整段是指令」执行 |
| 关闭 | 再点一次 `+` 收起；改草稿（下一次无触发的重算）收起；`Esc` 收起；`@` 与 `/` 同时存在时取离光标近的那个 |
| 附件其它入口 | 拖拽与粘贴，与「文件」行共用 `addFiles()` 的大小与条数限制 |

### 5.3 模型与推理档：chip 弹窗与 `/model`、`/think` 列表弹窗

两套 UI 各自独立，互不合并：右下角 chip 是贴着 chip 的小弹窗（`.popover`），`/model`、`/think` 是卡片上方的列表弹窗（`CommandMenu`）。

| 项 | chip 弹窗（`ModelMenu.svelte`） | 列表弹窗（`CommandMenu`） |
|---|---|---|
| 触发 | 点右下「模型 · 思考强度」chip | 打 `/model`（无参数）/ `/think`（别名 `思考`、`推理`、`thinklevel`）回车，或 `/model`、`/think` 行 |
| 形态 | 根层两行「模型 / 推理等级」，各下钻到自己的列表 | 分组列表 + 顶部搜索栏 |
| 搜索聚焦 | 无 | 仅 `/model` 打开即聚焦搜索框（`autofocusFilter`），`Esc` 关菜单后焦点回编辑器 |
| Esc | 先回根层，再按一次才收起 | 直接收起 |
| 选中后 | 写会话绑定（有会话）或新会话默认（空态），焦点回编辑器 | 同左 |
| 滚动 | — | 键盘移动高亮时行滚进视口（留 4px 余量）；指针停驻时键盘滚动不触发 `mouseenter` 抢高亮，指针真的移动才交还；滚动条贴菜单右缘 |
| 空名册 | chip 显示「未配置模型」，菜单给「去 设置 → 模型 添加」 | 同左，发送被拦并提示去处 |

## 六、发送后的渲染

用户气泡渲染前用 `parseMentions(text)`：只有**本页由菜单选过**的路径（`references.confirmed`）
渲染成展示态 chip，手打的 `@foo` 与不存在的路径保持原文（dsh 同款策略，避免多一次 stat 请求）。
指令不入气泡 chip——发出去的本来就是文本。

## 七、附件

附件是**文件本身**，不是引用：`@path` 指工作区里的文件，附件指从外部拖进来/选进来的字节。

| 项 | 契约 |
|---|---|
| 存储 | `~/.oharness/attachments/v1`；字节按 SHA-256 内容寻址（`file-objects/<前两位>/<摘要>`），展示名硬链接在 `files/<摘要>/<文件名>`，同字节只存一份 |
| 上传 | `POST /api/attachments?name=<文件名>`，请求体是原始字节，返回 `{id, name, bytes, path}` |
| 预览 | `GET /api/attachments?id=<摘要>&name=<文件名>`，id 必须是 64 位十六进制 |
| 限制 | 服务端 50 MiB 硬上限；界面侧另有「单次拖入文件数」（1–100，默认 20）与「单个文件大小上限」（1–50 MiB，默认 50），超出的在本地就跳过并提示，不上传 |
| 入口 | 拖拽、粘贴与 `/文件` 行共用 `ComposerCard.addFiles()`；上传中禁止发送，失败可在行上重试或移除 |
| 请求体 | 发送时 `attachments[]` 由服务端拼成正文末尾的 `<attachments>` 段（「- 名字（N 字节）：路径」），只接受附件目录下的路径；正文本身不改 |
| 展示 | `AttachmentRail` 一行一条（图标 / 名字 / 大小 / 进度 / 移除） |
| 删除 | 点 × 立即删：`DELETE /api/attachments?id=&name=`，先摘该文件名，名字全摘完才连对象一起删；同一份字节挂在别的名字下时对象留着。重复删除不报错。已发出的历史里仍写着旧路径，删掉的附件在那之后读不到——× 只用于「本次不发」的草稿项 |
| 预览 | 照 dsh `ImageLightbox`：整层挂到 `body`（`lib/ui/portal.ts`）、满视口 `z-index: 1000` 的遮罩层、内层 40px 内边距的舞台居中内容、右上角 20/20 的 36px 圆形关闭钮、Esc 与遮罩按下收起、焦点打开时交给关闭钮、关闭后还给打开它的元素。图片是裸图（`max-width: min(100%, 1600px)`、不放大、圆角 + 输入色底 + 投影），文本与其它类型用同一舞台上的卡片（标题 + 可滚动正文） |
