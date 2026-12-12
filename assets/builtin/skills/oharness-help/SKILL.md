---
name: oharness-help
description: 介绍 OHarness 仓库的目录结构与常用命令，回答「这个项目怎么跑」「代码在哪」这类问题前先加载。
---

# OHarness 项目速查

## 目录

- `crates/oharness-core`：会话事件模型、派生历史、agent 循环、流式解析、计费与能力层。
- `crates/oharness-serve`：本地 HTTP 桥（默认端口 8788），前端只与它说话。
- `crates/oharness-cli`：命令行入口。
- `crates/oharness-cost`：成本核算与账本。
- `web/`：Svelte 5 前端，样式数值与结构与 deepseek-harness 逐项对齐。
- `docs/`：`spec/` 规格、`reports/` 报告、`Taolun.md` 讨论记录、`Cognition.md` 认知修正。

## 常用命令

```bash
cargo test --workspace          # 全部测试
cargo run -p oharness-serve     # 起本地桥
cd web && npx svelte-check --tsconfig ./tsconfig.json
cd web && npx vite build
```

## 约定

- 历史只追加：模型可见的历史一律由事件日志派生。
- 请求前缀必须确定：system 分段与工具数组顺序固定，不掺时间戳与随机数。
- 能力（技能、MCP、预设）都是文件，放在 `~/.oharness/` 下，数据库只装配置与会话索引。
