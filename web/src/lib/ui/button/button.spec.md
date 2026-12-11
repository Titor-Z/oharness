# Button

来源：`packages/client/ui-primitives/src/client/Button.tsx` + `Button.module.css`

## 结构

```
<button type="button" class="…">
  <span class="icon">…</span>   <!-- 可选，16×16 -->
  文本
</button>
```

## 规格表

| 项 | md（默认） | sm |
|---|---|---|
| 高度 | 36px | 28px |
| 字号 / 行高 | 14px / 22px | 12px / 18px |
| 左右内边距 | 14px | 10px |
| 圆角 | `--dsw-radius-md`（12px） | `--dsw-radius-sm`（8px） |
| 布局 | inline-flex、居中、gap 4px | 同 |
| 底色 | 透明 | 同 |
| 字色 | `--dsw-alias-label-primary` | 同 |
| 禁用 | `cursor: not-allowed` + `opacity: .4` | 同 |
| 图标槽 | 16×16，inline-flex 居中 | 同 |

## 变体

| 变体 | 底色 | hover | active |
|---|---|---|---|
| `ghost`（默认） | 透明 | `interactive-bg-hover` | `interactive-bg-active` |
| `primary` | `button-primary-fill`，字色 `label-primary-foreground` | `button-primary-hover` | — |
| `outline` | 透明 + 0.5px 透明边框 + inset 发丝描边（`border-l3`） | `interactive-bg-hover` | — |
| `toolbar` | `button-tool-bar-fill` | `button-tool-bar-hover` | — |

hover 规则只在 `@media (hover: hover)` 下生效，与 Tailwind 的 `hover:` 变体一致。

## 实现取舍

- 除 `outline` 的内描边外，全部用 Tailwind 类表达；该条落在 `button.css`（例外条款）。
- 不使用 dsh 的 `clsx`，改由 Svelte 的类名数组拼接，拼接顺序与源文件一致。
