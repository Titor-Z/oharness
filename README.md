# OHarness

自研的编码 agent harness。底层运行时用 Rust 编写，桌面外壳用 Tauri，界面用 Svelte。

## 目标

- 与现有 harness 相比，内存不随会话增长而失控。
- 每轮请求的成本可见、可控、可复现。
- 成本基线对齐 Pi：同一份会话事件记录，构造出的请求体与 Pi 一致。

## 形态

| 形态 | 状态 | 说明 |
|---|---|---|
| CLI | 开发中 | 第一个形态。成本证据只能从这里获得。 |
| 桌面 | 计划中 | Tauri + Svelte。成本基线达标后开始。 |

## 里程碑

| 编号 | 名称 | 状态 |
|---|---|---|
| M1 | 请求体对齐 | 已完成 |
| M2 | 最小 agent 循环 | 已完成 |
| M3 | 账本与成本引擎 | 已完成 |
| M4 | 工具层与审批 | 已完成 |
| M5 | 验收 A/B 对照 | 已完成（提高重复次数后待重跑） |
| M6 | 增益项量化 | 已完成 |
| M7 | 桌面应用 | 进行中（前端预览阶段） |
| M8 | 定 2.0 目标 | 计划中 |

## 目录结构

```
crates/             Rust 运行时
  oharness-core/    事件模型、派生历史、循环、流式解析
  oharness-cli/     CLI 入口
web/                前端工程（Bun + Vite + Svelte 5 + Tailwind）
docs/               讨论记录、认知修正、版本记录、报告
```

## 开发

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## 许可

MIT。详见 [LICENSE](LICENSE) 与 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。
