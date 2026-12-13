
# 版本更新记录

> 倒序排列。更新记录以书记员身份书写，剔除情感语句与语气词，使用陈述句与重点提炼。
> 每条记录末尾聚合本次发布涉及的 TodoID 列表。

---

## 0.1.1-beta

发布日期：2026-12-14。自 `v0.1.0-beta` 起的全部改动在此发布。

### 更新记录

- 智能体取代「预设」：人格设定 = 工具集 + 提示词段 + 可选模型，可在会话内随时切换；文件迁至 `~/.oharness/agents/<id>.md`，frontmatter 对齐 opencode 的 agent 格式（`description` / `mode` / `model` / `system` / `permissions` / `steps` / `hidden` / `color` / `disabled`）。
- 权限规则改为 opencode 的 `{action, resource, effect}` 三段式数组，按书写顺序取最后命中；`ask` 按 `deny` 处理；工具集由规则派生。
- 智能体可用 `provider/model[#level]` 指定模型，`default` 跟随会话；未知供应商或模型直接报错。切换事件带模型快照，重启后按当时声明恢复。
- 目录权限（沙盒）改为全局设置，左下角 chip 只读写它；会话级策略事件与接口移除，写入全局后立即推送给所有已打开的会话。
- 内置两个智能体：`standard`（五工具全允许）与 `plan`（只允许 `read` 与 `skill`，正文要求先出计划并询问用户是否开始执行）。计划模式不再需要独立插件、状态机或退出工具。
- 技能 frontmatter 增 `endpoint` / `auth` / `allow` / `scripts`；新增内置技能 `todo`（清单协议）、`web-search` 与 `web-fetch`（联网模板，接入点与 `$ENV` 鉴权由用户填）。`/技能名` 可直接发送触发技能展开。
- frontmatter 读取抽成 `capabilities/frontmatter.rs` 并引 `serde_norway`，技能与智能体共用，支持列表与对象数组；旧 `presets/` 与 `.toml` 只读兼容，退役内置项在物化时清理。
- 前端新增智能体下拉菜单与「计划」胶囊（悬停出 ×、点 × 退出），标题栏显示「智能体 · 名称」；「内置插件」页不再展示智能体。
- 转录区跟底修正：内容变高不再被误判成用户上滚，一轮结束时补一次贴底。
- 已知边界：`mode: subagent`、`ask` 效果、`steps` 的实际限制、JSONC 内联配置均未实现，读到会给诊断。

### TodoLists

- TD-8f21c4a0-1e6b-4c7d-9a31-0b5e2f7d1a04 仓库骨架与规范文件
- TD-4c8a1f60-2b7d-4e39-8d15-7b9c2e4a6f83 智能体格式对齐 opencode
- TD-9f4a2c71-8d15-4b6e-a3c2-7e5d1b0f8a63 智能体（原「预设」）与会话内切换
- TD-b0396c83-c8cf-484b-84af-0896f361be46 M10k 目录选择器缺省主目录与盘符
- TD-d020e460-fd53-4738-986f-b7fe29afe506 M10e 占位符退出编辑流
- TD-91e982c2-3f34-4fae-91cb-2f8c3a10f4cc M10f 输入框换行
- TD-b5a24e45-26dd-4741-997e-59e10b02428a M10g 玻璃弹窗去嵌套与兜底材质
- TD-42aada06-6c3c-41e5-905f-7ed246055066 M10c 资源管理器式目录选择器与弹窗玻璃
- TD-788849d7-1143-49f3-8499-a5aa740e5a6c M10a 输入框工区芯片与默认工作区
- TD-3b71c9e5-40d8-4a26-8f13-5c2e9d7a6b48 M10l 输入区 /文件 与 + 按钮对齐
- TD-d02ea49d-5c97-470d-a93d-c5063c1fcb60 M10m 附件上传与压缩留痕
- TD-6f4a2c81-9b3d-4e57-a2c8-1d9e7b3f5a20 M10n 预览灯箱与弹窗挂 body
- TD-8c5e1f30-6b92-4d47-9a15-0f3d2e7c9b84 M10o 删除附件即删文件
- TD-4b7c9e12-8f3a-4d61-9c05-2e7b1a6f8d34 M11a 模型页重做：不内置任何模型
- TD-c2d1e8a4-7b35-4f62-9d14-3a6b0c5e8f27 M11b chip 菜单与 /model、/think 列表弹窗对齐 dsh
- TD-97bcfcc5-c8d2-4757-ba1a-16424d4cb537 转录区按有序内容块重做小节与最终回答
- TD-e595ef29-ea72-404e-80ba-85ecfee592db 转录区分节顺序与正文串位

## 待发布

### 更新记录

（下一版改动写在这里。）

### TodoLists

（下一版涉及的 TodoID 写在这里。）
