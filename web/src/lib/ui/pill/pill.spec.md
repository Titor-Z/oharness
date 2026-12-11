# Pill

来源：`packages/client/ui-primitives/src/client/Pill.tsx` + `Pill.module.css`

## 结构

```
有 onclick： <button type="button">内容</button>
无 onclick： <span>内容</span>
```

## 规格表

| 项 | 值 |
|---|---|
| 布局 | inline-flex、居中、gap 4px |
| 高度 | 24px |
| 内边距 | 左右 8px |
| 圆角 | 999px 胶囊（`corner-shape: round`） |
| 字号 / 行高 | 12px / 18px |
| 默认底色 / 字色 | `bg-layer-2` / `label-secondary` |

## 状态

| 状态 | 取值 |
|---|---|
| hover（仅交互态，且非 active） | 底色 `interactive-bg-hover` |
| active | 字色 `label-primary`，底色 `button-ghost-active-fill`，内描边 1px `button-ghost-active-border` |
| disabled | `cursor: default`，`opacity: .4` |
| focus-visible | 外描边 `--dsw-focus-ring-width`，色 `--dsw-focus-ring-color` → 回退 `state-business-primary`，偏移 2px |

## 实现取舍

- hover 需要排除 active 态、focus 圈需要令牌回退值，两条落在 `pill.css`（例外条款）。
