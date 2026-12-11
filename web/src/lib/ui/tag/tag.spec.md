# Tag

来源：`packages/client/ui-primitives/src/client/Tag.tsx` + `Tag.module.css`

## 结构

```
<span data-tone="<tone>">文本</span>
```

## 规格表

| 项 | 值 |
|---|---|
| 布局 | inline-flex、居中、nowrap |
| 圆角 | 999px 胶囊（`corner-shape: round`） |
| 内边距 | 上下 1px、左右 8px |
| 字号 / 行高 / 字重 | 11px / 17px / 500 |
| 尺寸 | 高度由 11/17 + 2px 内边距 + 描边决定，不另设高度 |

## 色调

| tone | 底色 | 字色 | 描边 |
|---|---|---|---|
| `outline`（默认） | — | `label-tertiary` | 0.5px `border-l4` |
| `solid` | `label-primary` | `bg-layer-3` | — |
| `neutral` | `bg-module-platform` | `label-secondary` | — |
| `quiet` | — | `label-tertiary` | — |
| `success` | success 10% 混色 | `state-success-primary` | — |
| `info` | business 10% 混色 | `state-business-primary` | — |
| `warning` | warn 12% 混色 | `state-warn-primary` | — |
| `danger` | error 10% 混色 | `state-error-primary` | — |

## 实现取舍

- 4 档状态色需要 `color-mix(in srgb, …)`，Tailwind 无法表达，落在 `tag.css`（例外条款）。
- 无交互状态：不提供 hover / active / disabled。
