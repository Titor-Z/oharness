# 设置页：模型 / Agent 预设（规格）

数值与文案全部来自 dsh 源码，不取自截图推测：

- 模型页：`packages/client/ui-settings-models/src/client/{ModelsSection.tsx,ModelsSection.module.css,locales.ts}`
- 预设页：`packages/client/ui-agent-preset/src/client/{AgentPresetSection.tsx,AgentPresetSection.module.css,locales.ts,PresetGuideDialog.tsx}`
- 外壳：`packages/client/ui-settings-general/src/client/SettingsRoot.module.css`

## 两页共用

| 项 | 值 |
|---|---|
| 内容列 | `display:flex; flex-direction:column; gap:24px; max-width:720px` |
| 标题 | 16 / 24 / 500，`label-primary` |
| 说明（intro） | 14 / 22 / 400，`label-tertiary` |
| 分组标题 | 12 / 500，`label-tertiary`（模型页无分组标题） |
| 面板 | 800×`min(800px, 100vh−48)`，圆角 `--dsw-radius-panel`(28)，底 `bg-layer-2`，`--dsw-elevation-prominent` |
| 分区列 | 190 宽，格 40 高、圆角 12、内边距 `9 12`、gap 4，选中底 `--dsw-specific-sidebar-nav-item-active` |

## 模型页

| 项 | 值 |
|---|---|
| 供应商行卡 | 0.5px `settings-card-stroke`、`radius-xl`、`padding 12 14`、`gap 16`、底 `settings-card-fill` |
| 行卡（展开态） | 描边透明、底 `bg-module-platform`、`padding 14 16` |
| 行头 | `min-height 28`、`gap 10`；名称 14 / 22 / 500 |
| 行内标签 | 11 / 16、`padding 1 6`、0.5px `border-l3`、`radius-xs`、`label-secondary` |
| 凭证点 | 8×8 圆；已配置 `state-success-primary`，未配置 `state-error-primary` |
| 行内小按钮 | 28 高、`padding 0 10`、`radius-sm`、12 / 18 |
| 主/次按钮 | 36 高、`padding 0 14`、`radius-md`、14 / 22；次级 = 0.5px `border-l3` + 透明底 |
| 编辑器面 | `bg-module-platform`、`radius-lg`、`padding 14 16`、`gap 14` |
| 字段标签 | 12 / 18 / 500、`label-secondary`；字段纵向 `gap 6` |
| 行列表 | `gap 12` |

## Agent 预设页

| 项 | 值 |
|---|---|
| 分组 | `gap 10`；两组之间额外 `margin-top 8`（连同 24 的 section gap 合计 32） |
| 卡片网格 | `repeat(auto-fill, minmax(268px, 1fr))`、`gap 12` |
| 卡片 | 0.5px `settings-card-stroke`、`radius-xl`、底 `settings-card-fill`，过渡 `border-color/background .16s` |
| 选中卡 | 底 `bg-module-platform`、描边 `border-selected` |
| 卡体 | `padding 14 16 12`、`gap 12`；名称 15 / 600 / 1.4；代码 id 11 等宽 `label-tertiary`、`max-width 35%`；描述 13 / 1.55 `label-secondary`、4 行截断 |
| 卡脚 | `padding 6 10`、`border-top 0.5px border-l2`、`gap 2`、右对齐 |
| 帮助按钮 | 12 / 400、`padding 5 6`、最小高 28、`label-tertiary`（hover 转 primary） |
| 查看按钮 | `padding 6`、`radius-sm`，hover 底 `bg-layer-1` |
| 查看弹窗 | `width: min(720px, 100%)` |

## 中文文案（dsh 原文）

- 模型：`模型` / `填入各提供商的 API 密钥即可使用其模型。` / `添加模型提供商` / `API 密钥` / `显示密钥` / `隐藏密钥` / `输入 API 密钥` / `更换 API 密钥` / `清除 API 密钥` / `模型` / `模型 ID` / `显示名` / `高级设置` / `API 地址` / `重试策略` / `最大重试次数` / `保存` / `取消` / `内置`
- 预设：`Agent 预设` / `选择 Agent 的工具和工作方式。日常任务用「标准模式」，扩展 DSH 的能力用「创造模式」。` / `内置` / `自定义` / `标准模式` / `PTC 模式` / `极简模式` / `创造模式` / `新任务默认` / `设为新任务默认` / `查看配置` / `模式说明` / `如何使用` / `暂无描述。` / `让 Agent 帮我创建预设模式` / `关闭`
