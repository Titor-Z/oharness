# UI 组件与页面制作规范

> 本文件是本项目的界面工作手册。凡与本文冲突的临时想法，以本文为准。
> 唯一视觉标准是 `../deepseek-harness/packages/client/` 里的实现。

## 零、设计系统

界面与原版之间的**逐项偏差**记在 `docs/spec/ui-diff.md`（含取数方法与平台差异）。

界面的规范文本是项目根目录的 `DESIGN.md`（令牌 + 版式 + 版块说明）。它规定了「长什么样」；
本文件的规格表规定「每个组件具体多少像素」。两者冲突时，先改 `DESIGN.md`，再改组件。

`DESIGN.md` 的语义 token 通过 `src/styles/design-tokens.css` 映射到 dsh 的 CSS 变量；
生成层 `src/styles/theme.css` 提供 dsh 原生命名。组件里两种命名都能用，但**不得出现字面色值**。

浮层（菜单、下拉、弹出卡）的材质是例外条款，单独见 `docs/spec/liquid-glass.md`：
那一条不走 dsh 的 `--dsw-specific-menu`，而是我们自建的玻璃层 `.glass-surface`。

## 一、技术栈与样式分层

- 框架：Svelte 5 + TypeScript + Vite。
- 样式：Tailwind v4，但**只允许使用映射自 dsh 设计令牌的 utility**。
- 三层结构，职责不重叠：

| 层 | 文件 | 内容 | 约束 |
|---|---|---|---|
| 1 令牌 | `src/styles/dsh/*.css` | dsh 的全局样式表，逐字节复制 | 不改一个字符，不追加覆盖 |
| 2 映射 | `src/styles/theme.css` | 由脚本从令牌表生成 Tailwind `@theme` 映射 | 只能由脚本生成，不手改 |
| 3 组件 | `src/lib/ui/**` | 组件内的 Tailwind 类 | 只表达布局、间距、状态；颜色/圆角/阴影/字体必须来自第 2 层 |

Tailwind 的默认调色板必须关闭（`--color-*: initial`），避免用出 dsh 不存在的颜色。
默认间距刻度（`p-1`、`gap-2` 等）保留，用于布局；组件内部的具体像素值以规格表为准。

Tailwind 表达不了的 dsh 样式（`corner-shape`、渐变阴影文字、多层阴影、`:has()` 状态、
关键帧）允许以组件旁的 `<name>.css` 片段存在，写法与 dsh 原样式一致。这是唯一例外。

## 二、禁止项（违反即返工）

1. 禁止自己发明视觉：颜色、圆角、阴影、字号、动效时长一律取自规格表。
2. 禁止一次性重写整页或批量搬运组件；一次只做一个组件、一屏页面。
3. 禁止绕过规格表「凭感觉调到看起来差不多」。
4. 禁止在页面里打样式补丁；不一致就回去改对应组件。
5. 禁止引入 dsh 的宿主框架（cordis、slot 运行时、它的 store、插件体系）。

## 三、组件的五个步骤

每个组件都必须走完这五步，缺一步不算完成：

1. **读源**：读 dsh 同名组件的 `.tsx` 与 `.module.css`，抄出规格表。
2. **写规格表**：`src/lib/ui/<name>/<name>.spec.md`，字段见第四节。
3. **实现**：`src/lib/ui/<name>/<Name>.svelte`，结构与类名语义照源文件。
4. **陈列**：把组件全部状态加进 `/kitchen` 陈列页。
5. **签收**：与 dsh 同屏比对后，在本文件第九节的台账里打勾，并记录允许的差异。

## 四、规格表字段（每个组件必备）

- 尺寸：整体宽高、最小高度、图标尺寸
- 内边距与外边距（px，逐方向）
- 圆角（px）与阴影（令牌名）
- 字体：字号 / 行高 / 字重 / 字色（令牌名或色值）
- 状态：默认 / hover / active / focus-visible / disabled / selected，各自的取值与过渡时长
- 深色模式差异
- 来源：`packages/client/<包>/src/client/<文件>.module.css:<行号>`

## 五、陈列页 `/kitchen`

- 只用于验收，不承载业务。
- 分区：令牌（色板、字号、圆角、阴影、动效曲线）→ 原子 → 浮层 → 内容块 → 组合 → 页面片段。
- 每个组件展示全部状态，深浅色可切换。

## 六、页面制作顺序

1. 三栏外壳（列宽、拖拽手柄、收起与抽屉、遮罩）
2. 左栏（品牌行、新建、搜索、分组列表、页脚、会话右键菜单）
3. 会话视图（头、视图环、消息流：用户/助手/思考/工具/用量）
4. Composer（卡片、输入面、`+` 菜单、模型 chip、权限 chip、发送与停止三态、dock）
5. 轨迹面板（账本、时间轴、搜索、折叠）
6. 右栏（tab 条、文件树、文本预览）
7. 全局面板（命令面板、快捷键表、审批卡、反问卡、设置页）

每屏做完即停，验收后再进下一屏。

## 七、验收方式

同窗口、同字号、同深浅色下与 dsh 并排比对，逐项量：外边距、内边距、高度、圆角、
字号 / 行高 / 字重、色值、图标尺寸、hover 与 transition 时长。任何一项不一致，
回到组件层修改，不在页面层打补丁。

命令：`bun run check`（svelte-check）与 `bun run build` 必须零错误。

## 八、目录约定

```
src/
  lib/ui/<name>/<Name>.svelte      组件
  lib/ui/<name>/<name>.spec.md     规格表
  lib/ui/<name>/<name>.css         例外样式片段（仅 Tailwind 表达不了的部分）
  lib/blocks/                      组合层（卡片、列表行、面板容器）
  lib/pages/                       页面层
  styles/dsh/*.css                 令牌与全局样式（原件复制）
  styles/theme.css                 Tailwind 令牌映射（脚本生成）
  routes/kitchen/                  /kitchen 陈列页
  data/mock/                       死数据，接 IPC 前使用
```

## 九、台账

组件与页面的签收状态记在这里，一行一个，未做的保持空白。

| 组件 / 页面 | 来源 | 状态 | 允许的差异 |
|---|---|---|---|
| Button | ui-primitives/Button | 已做待验 | 无（outline 内描边落在 button.css） |
| Tag | ui-primitives/Tag | 已做待验 | 无（状态色 color-mix 落在 tag.css） |
| Pill | ui-primitives/Pill | 已做待验 | 无（hover 排除 active、focus 圈落在 pill.css） |
| Switch | ui-primitives/Switch | 已做待验 | 无（滑块颜色/位移落在 switch.css） |
| Checkbox | ui-primitives/Checkbox | 已做待验 | 无（原生 input 状态联动落在 checkbox.css） |
| Input | ui-primitives/Input | 已做待验 | 无（粗指针字号落在 input.css） |
| SearchField | ui-primitives/SearchField | 已做待验 | 无（粗指针字号、清除按钮态落在 search-field.css） |
| SegmentedTabs | ui-primitives/SegmentedTabs | 已做待验 | 无（内缩变量与减弱动效落在 segmented-tabs.css） |
| InlineEditor | ui-primitives/InlineEditor | 已做待验 | 无（font 简写落在 inline-editor.css） |
| StateDot | ui-primitives/StateDot | 已做待验 | 相位改为挂载时写一次负延迟 |
| Icon / 图标精灵 | ui-primitives/icons | 已做待验 | artwork 为原件复制 |
| 主界面外壳 | ui-layout/AppFrame + columns | 已做待验 | 首版只立结构与列宽，抽屉/轨道形态未做 |
| 主界面对齐 | ui-sidebar + ui-conversation(hero/InputBar) | 已做待验 | 几何按 ui-diff.md 修正；插件与自动化行不渲染 |
