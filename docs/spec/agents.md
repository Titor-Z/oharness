# 智能体（Agent）

一句话：**智能体 = 人格设定**（用哪些工具、按什么方式工作、用哪个模型），一个会话同一时刻只跑一个，
但**可以在会话内随时更换**。文件格式对齐 opencode 的 agent 文件。

## 文件

`~/.oharness/agents/<id>.md`（`name` 字段可覆盖文件名派生的 id）。旧 `presets/` 目录保留只读兼容，
读到会提示迁移；更早的 `.toml` 也能读，`tools` 列表会译成 allow 规则。

```markdown
---
name: plan
description: 只读探索，先给出可审阅的计划。
mode: primary
model: deepseek/deepseek-flash#high
permissions:
  - action: read
    resource: "*"
    effect: allow
  - action: edit
    resource: "*"
    effect: deny
---
正文即追加的系统提示词段。
```

## 字段

| 字段 | 含义 | 现状 |
|---|---|---|
| `name` | 覆盖文件名派生的 id | 可用 |
| `description` | 一句话说明 | 可用 |
| `mode` | `primary` / `subagent` / `all` | 只接受 `primary`，其余记「暂不支持」 |
| `model` | `provider/model` 或 `provider/model#level`；`default` 跟随会话 | 可用，未知 vendor/model 直接报错 |
| `system` | 追加提示词段（与正文一起，正文在前） | 可用 |
| `permissions` | 规则数组 `{action, resource, effect}`，按书写顺序取最后命中 | 解析可用；`resource` 尚未参与判定 |
| `steps` | 单轮步数上限 | 只解析，未接入 |
| `hidden` / `disabled` / `color` | 界面展示控制 | 解析保存 |

`action` 取我们真实有的 `read` / `edit` / `shell` / `skill`（`mcp` 预留）；工具名到动作的映射为
`read→read`、`edit|write→edit`、`bash→shell`、`skill→skill`。工具集由规则派生：某动作最后一条命中为
`allow` 时，对应工具进装配列表。`effect: ask` 一律按 `deny` 处理（我们没有审批通道）。

## 与沙盒的关系

**全局沙盒（目录权限）是硬边界，智能体改不动它。** 顺序是：沙盒判「能碰哪儿」→ 智能体规则判
「允许用哪些手段」→ 落到本轮工具列表。智能体只能收窄，不能放宽。

## 与会话

- 切换入口：`/plan` 进入、`/plan off` 退出、输入框左下角「计划」胶囊（悬停出 ×，点 × 退出）、
  空态上的智能体 chip、`POST /api/sessions/{id}/preset`。
- 有会话改会话，没会话改「新任务默认」。
- 切换写 `PresetChange` 事件（含工具、提示词段与 `model` 快照），之后改文件不影响已开会话。
- **只有用户能切**，模型不能自己换人格。模型想退出计划，只能在正文里询问用户。
- 代价：切智能体会改工具数组与系统提示词段，那一次请求的缓存必然失效。

## 与 dsh 的区别

dsh 把「技能 / 预设（插件组合声明）/ 计划模式（宿主插件 + 日志状态 + 退出工具）」分成三层；
我们把计划模式收成第二个智能体，没有专用插件、没有状态机、没有退出工具——沙盒与提示词就是全部机制。

## 不做

JSONC 内联配置、`subagent` 与 `subagent` 工具、`steps` 的实际限制、`ask` 效果、`temperature`。
