---
version: alpha
name: OHarness
description: 桌面级 agent 客户端界面。静、密、克制：白纸底、发丝线、墨色文字，只有一个深色主按钮和一档蓝色强调。
colors:
  ink: "#0F1115"
  ink-secondary: "#61666B"
  ink-tertiary: "#81858C"
  ink-strong: "#353638"
  ink-inverse: "#FFFFFF"
  surface: "#FFFFFF"
  surface-sidebar: "#F9FAFB"
  surface-platform: "#F5F6F7"
  surface-overlay: "#E9ECF2"
  surface-sunken: "#FAFAFA"
  line-hairline: "rgba(0, 0, 0, 0.04)"
  line-subtle: "rgba(0, 0, 0, 0.10)"
  line: "rgba(0, 0, 0, 0.12)"
  line-strong: "rgba(0, 0, 0, 0.16)"
  accent: "#4176E6"
  success: "#22C55E"
  warning: "#F59E0B"
  danger: "#EC1313"
  idle: "#D4D4D4"
  hover: "rgba(38, 49, 72, 0.06)"
  pressed: "rgba(38, 49, 72, 0.10)"
  scrim: "rgba(0, 0, 0, 0.24)"
  tooltip-surface: "#2C2C2E"
  dark-surface: "#151517"
  dark-sidebar: "#1B1B1C"
  dark-layer-1: "#232324"
  dark-layer-2: "#2C2C2E"
  dark-layer-3: "#353638"
  dark-line: "rgba(255, 255, 255, 0.16)"
  dark-line-strong: "rgba(255, 255, 255, 0.20)"
  dark-ink: "#F9FAFB"
  dark-ink-secondary: "#CFD3D6"
  dark-ink-tertiary: "#ADB2B8"
  dark-ink-strong: "#EBEEF2"
  dark-accent: "#7AAAFF"
  dark-danger: "#F25A5A"
  dark-idle: "#545557"
  dark-hover: "rgba(255, 255, 255, 0.08)"
  dark-pressed: "rgba(255, 255, 255, 0.14)"
  dark-scrim: "rgba(0, 0, 0, 0.50)"
motion:
  fast: 120ms
  panel: 180ms
  track: 300ms
  easing: "cubic-bezier(0.4, 0, 0.2, 1)"
typography:
  caption:
    fontFamily: Text
    fontSize: 11px
    fontWeight: 500
    lineHeight: 17px
  label-sm:
    fontFamily: Text
    fontSize: 12px
    fontWeight: 400
    lineHeight: 18px
  label-md:
    fontFamily: Text
    fontSize: 13px
    fontWeight: 400
    lineHeight: 20px
  body:
    fontFamily: Text
    fontSize: 14px
    fontWeight: 400
    lineHeight: 22px
  body-medium:
    fontFamily: Text
    fontSize: 14px
    fontWeight: 500
    lineHeight: 22px
  title-sm:
    fontFamily: Text
    fontSize: 15px
    fontWeight: 500
    lineHeight: 22px
  title:
    fontFamily: Text
    fontSize: 18px
    fontWeight: 600
    lineHeight: 26px
  display:
    fontFamily: Text
    fontSize: 22px
    fontWeight: 600
    lineHeight: 30px
  code:
    fontFamily: Mono
    fontSize: 13px
    fontWeight: 400
    lineHeight: 20px
  brand:
    fontFamily: Brand
    fontSize: 14px
    fontWeight: 500
    lineHeight: 20px
rounded:
  xs: 4px
  sm: 8px
  md: 12px
  lg: 16px
  xl: 20px
  panel: 28px
  full: 999px
spacing:
  hairline: 1px
  "2xs": 2px
  xs: 4px
  sm: 6px
  md: 8px
  lg: 12px
  xl: 14px
  "2xl": 16px
  "3xl": 24px
  "4xl": 32px
components:
  button-md:
    background: "{colors.surface}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    height: 36px
    padding: 14px
  button-sm:
    background: "{colors.surface}"
    textColor: "{colors.ink}"
    typography: "{typography.label-sm}"
    rounded: "{rounded.sm}"
    height: 28px
    padding: 10px
  button-primary:
    background: "{colors.ink}"
    textColor: "{colors.ink-inverse}"
  tag:
    textColor: "{colors.ink-tertiary}"
    typography: "{typography.caption}"
    rounded: "{rounded.full}"
    padding: 8px
  pill:
    background: "{colors.surface}"
    textColor: "{colors.ink-secondary}"
    typography: "{typography.label-sm}"
    rounded: "{rounded.full}"
    height: 24px
    padding: 8px
  switch:
    background: "{colors.line}"
    rounded: "{rounded.full}"
    height: 20px
  checkbox:
    background: "{colors.surface}"
    borderColor: "{colors.line-strong}"
    rounded: "{rounded.xs}"
    height: 16px
  input:
    background: "{colors.surface}"
    borderColor: "{colors.line-strong}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    height: 32px
  segmented-tabs:
    background: "{colors.surface-platform}"
    textColor: "{colors.ink-secondary}"
    typography: "{typography.body}"
    rounded: "{rounded.lg}"
  sidebar:
    background: "{colors.surface-sidebar}"
    typography: "{typography.body}"
    width: 280px
  composer-card:
    background: "{colors.surface}"
    borderColor: "{colors.line}"
    rounded: "{rounded.panel}"
---

# OHarness 设计系统

## Overview

OHarness 是一个常驻桌面的 agent 客户端。界面要传递的情绪是**安静**：它不抢注意力，像一张干净的纸，只在需要的地方出现一行深色按钮或一档蓝色状态。

界面的密度是「工具密度」而不是「消费产品密度」：信息排得紧，行高克制，一屏能放下足够多的会话与工具输出；但留白靠结构（栏与栏、块与块），不靠大号字体。

三条贯穿全界面的判断：

- **白纸优先**。浅色主题下页面、卡片、面板全是纯白，层级靠 0.5px 发丝线与极淡的投影区分，而不是靠灰底叠灰底。
- **墨色承担主要动作**。最重要的按钮是墨色（`ink`），不是蓝色。蓝色只用于状态、焦点与链接，绝不用于大面积填充。
- **一半像素的发丝线**。分隔线一律 0.5px（`--dsh-hairline-width`），在高 DPR 屏上呈现为一条不会压过内容的细线。

深色主题不是「反色」，而是把白纸换成 `#151517` 的墨底，层次改为「越靠前越亮」：底 `#151517` → 一级 `#232324` → 二级 `#2C2C2E` → 三级 `#353638`。

## Colors

调色板来自 DeepSeek 设计平台的中性偏蓝灰（neutral-bluish）与一组静态语义色，全部以 CSS 变量提供，禁止在组件里写死色值。

**取值规则（踩过坑，必须遵守）**：手写 CSS 里只能引用 `--dsw-alias-*` / `--dsw-specific-*` / `--dsw-static-*` / `--ds-*` 这些 dsh 原生令牌。`design-tokens.css` 的 `--color-*` 写在 `@theme inline` 里，Tailwind 只把它们内联进 utility，**运行时不产出这些变量**；手写 CSS 引用会解析失败并静默落回 `currentColor`（表现：边框变成近白色、文字变成继承色）。

深色主题不是「反色」：令牌自动换绑，不要写 `prefers-color-scheme` 分支，也不要另起一套 `dark-*` 变量名到组件里用。

- **Ink（#0F1115）**：文字与主按钮。一种略偏蓝的墨黑，比纯黑柔和，长文阅读不刺眼。所有正文、标题、主按钮填充都用它。
- **Ink Secondary（#61666B）/ Ink Tertiary（#81858C）**：次级与三级文字。前者用于说明、列表副标题；后者用于占位符、标签、图标与非关键元信息。
- **Surface（#FFFFFF）**：页面、卡片、输入面的底。浅色下不引入第二层灰面，卡片的边界由发丝线表达。
- **Surface Sidebar（#F9FAFB）**：左栏唯一的浅灰面，让导航列与正文区分开。
- **Surface Platform（#F5F6F7）**：分段控件底、模块平台底（`bg-module-platform`），用于「凹槽」形态。
- **Surface Overlay（#E9ECF2）**：悬浮层的底，比平台底再深半档。
- **Line（rgba(0,0,0,.12)）**：默认分隔线；`line-subtle`(.10) 用于更轻的分隔，`line-strong`(.16) 用于输入框与复选框描边，`line-hairline`(.04) 用于几乎不可见的内部边界。
- **Accent（#4176E6）**：DeepSeek 蓝。只用于 focus 圈、链接、进行中状态与选中高亮，覆盖面积极小。
- **Success / Warning / Danger（#22C55E / #F59E0B / #EC1313）**：状态点与状态标签。标签底色用同色 10%（warning 12%）的混色，永远不出现大面积实色。
- **Idle（#D4D4D4）**：无活动的状态点。
- **Hover / Pressed（rgba(38,49,72,.06) / .10）**：所有可点击行、图标按钮、胶囊的交互底色。它是一层蓝灰而不是纯灰，避免在白色上显脏。
- **Scrim（rgba(0,0,0,.24)）**：抽屉与弹窗的遮罩。深色主题下提到 .5。

## Typography

界面字体是系统栈（`-apple-system, "PingFang SC", "Microsoft YaHei", …`），中文与西文混排时不会出现两套骨架；品牌字 **Montserrat** 只用于品牌区与数字强调；代码用 SF Mono / JetBrains Mono 栈。

字号刻度是 11 / 12 / 13 / 14 / 15 / 18 / 22，行高固定在 17 / 18 / 20 / 22 / 22 / 26 / 30（入口卡的说明用 11 字号配 1.4 倍行高）。**14/22 是正文与控件的主刻度**，11/17 只用于标签（Tag），13/18 用于搜索框输入，13/20 用于代码与紧凑行。

字重只有 400、500、600 三档。500 用于强调（选中态、按钮、区块标题），600 用于页面标题；不使用 700 以上的粗体，避免在密集界面里造成黑块。

文字层级只有四档，按语义选，不按「看着淡一点」选：

| 层级 | 令牌 | 用途 |
|---|---|---|
| 正文 | `label-primary` | 标题、列表主文本、按钮文字、输入值 |
| 说明 | `label-secondary` | 正文旁的补充说明、次级按钮文字 |
| 占位符 | `label-caption` | 输入框占位文字、折叠箭头 |
| 极弱信息 | `label-tertiary` | 图标默认色、禁用态文字、远端元信息、分组标题（如「工作区」） |

分组标题（「工作区」）按 dsh 仓库 CSS 是**继承左栏根的 14px / 行高 20**（`.sectionLabel` 只写了 `line-height: 20px`，没有 `font-size`），字色 `label-tertiary`；线上截图看着更小一号，属版本漂移，以真机截图量为准。

## Layout

主界面是固定的三栏网格：左栏（导航）｜中栏（会话）｜右栏（文件/预览，可关）。

| 项 | 值 |
|---|---|
| 左栏默认宽 | 280px（拖拽范围 264–420px） |
| 左栏收起 | 统一保留 56px 图标轨道 |
| 中栏最小宽 | 400px |
| 右栏默认宽 | 左栏之外剩余区域的一半，最小 300px，最大视口 70% |
| 右栏收起 | 整列消失（0px），开关在中栏头部右侧（镜像的 panel 图标） |
| 抽屉断点 | 视口 <768px 时左栏改为覆盖式抽屉 |
| 自动收起 | 视口 <1024px 时左栏自动收起 |

列宽解算顺序：先压缩右栏、再让右栏让出轨道、最后才允许中栏低于最小宽度。左栏在这些步骤里不让步，它的收缩只发生在断点与手动收起。

栏与栏之间是 0.5px 的分隔线（`line`），没有阴影、没有圆角、没有间距——三栏是贴着窗口的一种结构，不是三张卡片。

**左栏是两套形态，不是一套缩放的布局**：展开态是 280px 的面板（品牌行、新会话、工作区分组、会话列表、底部更多），收起态是 56px 的图标轨道（品牌图形、新建、工作区、搜索，底部省略号）。两套形态**必须互斥渲染**（`{#if collapsed} … {:else} … {/if}`），不能靠 `hidden` 属性或共享同一列宽：两段都是 `h-full` 时，未隐藏的那段会占满整列高度、把另一段顶出可视区，表现就是「展开态变成 280px 宽的一列居中图标」。轨道宽度就是内容宽度：左右 10px 内边距 + 36px 按钮 = 56px。

品牌行右侧那个图标钮控制的是**左栏自己**的收起，不是右栏；右栏的开关在中栏头部右侧。

## Elevation & Depth

只有三档投影，且都很淡；层级主要靠描边与背景区分。

| 层级 | 值 | 用途 |
|---|---|---|
| `shadow-lv1` | `0 2px 4px rgba(0,0,0,.05)` | 悬浮按钮、轻浮层 |
| `shadow-lv2` | `0 4px 12px rgba(0,0,0,.02), 0 2px 8px rgba(0,0,0,.04)` | 卡片、下拉面板 |
| `shadow-lv3` | `0 0 1px rgba(0,0,0,.2), 0 0 4px rgba(0,0,0,.02), 0 12px 32px rgba(0,0,0,.08)` | 菜单、弹窗、Toast |

浮层的边框用「内嵌 0.5px 描边」而非 `border`，这样不占布局、也不会在小数宽度下断线。深色主题下投影几乎不可见，分离完全由描边承担。

## Motion

只三档时长，曲线统一 `cubic-bezier(0.4, 0, 0.2, 1)`（`--ds-ease-in-out`）。以下数值均实测自 dsh，不凭手感：

| 位置 | 做法 |
|---|---|
| 三栏列宽 | `grid-template-columns` 300ms；拖拽中、视口变化时 `transition: none`；`prefers-reduced-motion` 下不挂过渡 |
| 侧栏搜索展开 | 标题 / 搜索槽 / 动作簇三块**常驻**，靠类名过渡：标题 `max-width 45%→0`、`opacity 120ms`、`translateX(-4px)`、`visibility` 延迟 180ms；动作簇 `max-width→0` 同理；搜索槽 `max-width 28px→100%`、搜索框 `height 28→32` 与 `padding/border-color/background` 均 180ms；输入框 `opacity 120ms`；媒体查询 `prefers-reduced-motion` 下全关 |
| Hero 鲸鱼 | hover 游动 1.6s infinite（`rotate(-4deg)`/`rotate(1.6deg)` 微摆，`transform-origin 50% 60%`），仅 `(hover:hover) and (prefers-reduced-motion:no-preference)` |
| 按钮 / chip | 底色与透明度 100ms |

**反面教材**：搜索框的展开/收起曾经用 `{#if open}` 整块替换，结果是硬跳、没有任何动画；dsh 的做法是三块并存、只切类名。凡是「展开 / 收起」类控件，一律按这个模式做。

## Icons

图标**只能**取自 dsh 的设计资产，不得自画、不得拿不相干的字形凑数：

| 用途 | 来源 |
|---|---|
| 产品字形（16 画布、随 `currentColor`） | `ui-primitives` 的 artwork，已镜像到 `web/src/lib/ui/icons/artwork.ts` |
| 右栏引导页的罗盘 | `CompassGlyph`（环 + 指针菱形），标题小罗盘 16、水印 56 |
| 工作区文件入口 | `GuideArtworkFiles`（固定配色 `#FFBC4D` / `#FFCD78`） |
| 新建终端入口 | `PluginArtworkTerminal`（固定配色 `#679EFE`） |
| 更多工具入口 | `GuideMoreIcon`（22 画布，描边 `#A6B2C7`，宽 1.38181） |

固定配色的 artwork 不跟主题色走，这是它自己的语义；不要把它们改成 `currentColor`。面板类图标（收起 / 全屏）用 `panel-left-outline` 镜像（`transform: scaleX(-1)`，分隔线到右侧）+ dsh 的全屏四角括号路径。

## Shapes

- **圆角刻度**：4 / 8 / 12 / 16 / 20 / 28 / 999。控件默认 12（md），紧凑控件 8（sm），标签与胶囊用 999。
- **超级椭圆**：界面整体启用 `corner-shape: round` 的关闭式圆角（`corner-round`），胶囊、圆形状态点显式回到正圆。
- **发丝线**：所有分隔与描边 0.5px；输入框、复选框描边也用 0.5px，但颜色加深到 `line-strong`，否则在高 DPR 下会被白吃掉。
- **无渐变、无玻璃**：界面里唯一的模糊是菜单背后的 `backdrop-filter`；除此之外不用渐变做装饰（消息渐隐除外）。

## Components

组件规格一律以 `ui-kit.md` 的规格表为准，本节只约定「长什么样」：

- **Button**：md 高 36、圆角 12、左右 14；sm 高 28、圆角 8、左右 10。四个变体：`ghost`（透明）、`primary`（墨色填充 + 白字）、`outline`（发丝内描边）、`toolbar`（平台底）。禁用统一 `opacity .4`。
- **Tag**：11/17、500 字重、胶囊、1px/8px 内边距。八档色调里只有 `outline` 带描边，状态色用 10% 混色底。
- **Pill**：高 24、12/18、胶囊、平台浅底；选中态换成「ghost-active 底 + 1px 内描边」。
- **Switch**：36×20 轨道、16px 圆形滑块、120ms 位移；开为墨色（`brand-primary`），关为 `line` 色。
- **Checkbox**：16×16 方框、4px 圆角、0.5px 描边；选中直接跳成墨色填充 + 白色对勾；半选为 8×2 横线。
- **Input**：高 32、12 圆角、0.5px 描边、左右 8；聚焦时描边转 Accent。
- **SearchField**：常驻在分组头部。收起态是 28×28 图标钮、无边框；展开态 32 高、圆角 12、0.5px `line-strong` 四边描边，左侧放大镜 14、右侧清除钮。
- **SegmentedTabs**：凹槽式分段，平台底 + 滑动指示条（180ms）；md 34 高、sm 30 高。
- **Sidebar**：`surface-sidebar` 底，右缘 0.5px 线；行高以 14/22 为主，选中行用 `bg-layer-2` + 500 字重。展开 280 / 收起 56 两套形态互斥渲染。
- **设置模态**：遮罩 `bg-mask-1` + 面板 824×`min(800, 100vh-48)`、圆角 `panel`(28)、底 `bg-layer-2`、`elevation-prominent`；网格 `212px | 1fr`，左上标题行与右上关闭行共高 54；导航格 40 高 / 圆角 12 / 选中底 `specific-sidebar-nav-item-active`；内容列 `padding 0 24 24` 且自己滚。页内标题 18/28，分组标题 13/22，整卡 = 0.5px `settings-card-stroke` + 圆角 20 + `settings-card-fill`，行间 0.5px `border-l2`（最后一行无）。`⌘,` 打开、Esc/遮罩/关闭钮 退出。
- **右栏引导页**：头部一行 44 高，左「罗盘 16 + 开始 13/20 中等字重」，右**只有两个**图标钮——全屏（dsh 的四角括号路径）与收起（`panel-left-outline` 镜像）；没有第三个关闭钮。主体居中一列、`gap 14`、`padding 14 24`，尾部 `flex: 0 1 10%` 把整列上提；水印罗盘 56、`--dsw-specific-guide-hero`。入口卡：宽 380 / `min-height 56` / `padding 14 20` / `gap 14` / 圆角 20 / 底 `bg-layer-1` / 0.5px `border-l3`；图标位 26×26，标题 14、说明 11（`label-tertiary`）；右侧是快捷键（`⌥⌘P`、`⌃\``）或标题后的小下拉（终端选 shell）；「更多工具」卡没有尾箭头。
- **Composer 卡片**：28px 大圆角、白底、0.5px 描边 + `shadow-lv1`，输入面 14/22，底部一行放工具、模式 chip 与发送按钮。

## 已知坑（施工记录）

以下都是真实趟过的坑，改 UI 时对照自查：

1. **`--color-*` 在手写 CSS 里不存在**（`@theme inline`）。表现：右栏搜索框出现一圈白边、文字色不对。修法：用 `--dsw-alias-*`。
2. **左栏两形态共用一个容器**。表现：展开态渲染成 280px 宽的一列居中图标，面板被顶出可视区。修法：`{#if}/{:else}` 互斥。
3. **品牌行的收起钮写成了右栏开关**。左栏的钮管左栏。
4. **搜索框用 `{#if}` 整块替换**。表现：展开/收起硬跳、无动画。修法：三块常驻 + 类名过渡 180ms。
5. **栏宽过渡用 200ms**。应为 300ms（`--ds-transition-duration-slow`）。
6. **右栏默认宽按视口算**。应按「左栏之外剩余区域的一半」。
7. **右栏头部多了一个关闭 ✕**。原件只有全屏 + 收起两个钮。
8. **入口卡图标自造**（拿产品字形凑）。表现：终端图标变成 `#`、更多工具变成九宫格、罗盘变成方框。修法：只用 dsh 的固定 artwork。
9. **中栏头部右侧用了 tree 图标**。应为镜像的 panel 图标（dsh 的 `ExpandButton`）。
10. **深色令牌凭印象写**。实际是 `line .16`、`line-strong .20`、`ink #F9FAFB`、`ink-secondary #CFD3D6`（不是 `.12`/`.16`/`#FFFFFF`/`#979DA6`）。
11. **输入卡的 `--dsw-elevation-soft` 没重绑描边色**。该变量是「0.5px 描边 + 柔光」，描边色默认 `border-l4`（深色 .20 白），因此卡片外圈出现明显高光。dsh 的输入卡把它重绑为 `border-l2`（浅色 `rgba(0,0,0,.10)`、深色 `rgba(255,255,255,.12)`）。凡是消费 `--dsw-elevation-*` 的面，都要先想清楚该不该重绑描边色。

## Do's and Don'ts

**Do**

- 颜色的价值只从令牌里取：组件里出现的每个颜色都能追溯到 `--dsw-alias-*`。
- 用 0.5px 线与极淡投影做层级；需要更强的层级时先加留白，再加阴影。
- 交互反馈只改底色（hover / pressed）或描边（focus），不改尺寸、不加位移。
- 动效时长固定三档：120ms（微交互）、180ms（面板/指示条）、300ms（栏宽过渡）。
- 图标与文字同一颜色层级：正文旁的图标用次级色，标题旁的图标与标题同色。
- 改任何尺寸前先量真图：把 dsh 截图裁切放大到像素级再定值，不靠「看着差不多」。

**Don't**

- 不用纯黑 `#000` 做文字或按钮，墨色是 `#0F1115`。
- 不用蓝色做填充块（主按钮是墨色）；蓝色只做焦点、链接与进行中状态。
- 不堆叠灰底：白纸上不要再套一层浅灰卡片，改用描边。
- 不用 700 以上字重，不用 16px 以上的正文字号。
- 不用大圆角做容器（容器最大 28px），不给栏与栏之间加圆角。
- 不用位移动画做「弹出」，浮层出现用淡入 + 轻微缩放，时长不超过 180ms。
- 不自画图标、不用不相干的字形凑数；dsh 的固定配色 artwork 不改主题色。
- 不在手写 CSS 里用 `--color-*`（运行时不存在）。
- 不用 `hidden` / 共享容器做两种形态的切换；两形态必须互斥渲染。
- 不把只在 dsh 桌面端存在的装饰（标题条、vibrancy、窗口圆角）搬进网页。
