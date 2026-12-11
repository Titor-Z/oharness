# InlineEditor

来源：`packages/client/ui-primitives/src/client/InlineEditor.tsx` + `InlineEditor.module.css`

## 结构

```
<textarea rows="1">
```

## 规格表

| 项 | 值 |
|---|---|
| 最小高度 | 28px |
| 最大高度 | 127px（六行 20px 文本 + 内外边距），超出滚动 |
| 内边距 | 上下 3px，左右 8px |
| 描边 | 0.5px `border-l4`；聚焦时 `state-business-primary` |
| 圆角 | `--dsw-radius-sm`（8px） |
| 底色 | `bg-base` |
| 字色 | `label-primary` |
| 字号族 | `font: var(--dsw-font-xs-13)`，字体族 `Inter, var(--dsw-font-family)` |
| 行为 | 随内容增高；Enter 保存、Shift+Enter 换行、IME 组合期不提交、Esc 取消；挂载即聚焦 |

## 实现取舍

- 布局与颜色用 Tailwind；`font:` 简写与字体族顺序落在 `inline-editor.css`（例外条款）。
