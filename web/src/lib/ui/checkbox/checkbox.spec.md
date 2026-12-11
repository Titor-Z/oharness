# Checkbox

来源：`packages/client/ui-primitives/src/client/Checkbox.tsx` + `Checkbox.module.css`

## 结构

```
<label class="checkbox">
  <span class="control 相对定位">
    <input type="checkbox">
    <span class="mark"><Icon check-outline 12/></span>
    <span class="dash"></span>
  </span>
  <span>标签文本</span>
</label>
```

## 规格表

| 项 | 值 |
|---|---|
| 布局 | inline-flex、居中、gap 8px |
| 文本 | 14px / 20px，`label-primary` |
| 方框 | 16 × 16px，圆角 `--dsw-radius-xs`（4px） |
| 方框描边 | 0.5px `border-l4` |
| 方框底色 | `bg-layer-1` |
| 选中 / 半选 | 底色与描边改为 `button-primary-fill` |
| 勾 | 12 × 12px，字色 `label-primary-foreground` |
| 半选横线 | 8 × 2px，圆角 1px，同勾色 |
| 禁用 | `cursor: default`，`opacity: .5`（由 `:has()` 判定） |
| focus-visible | 外描边 `--dsw-focus-ring-width`，偏移 2px |

## 实现取舍

- `appearance: none`、`:checked + .mark`、`:has(input:disabled)` 这些原生状态联动
  Tailwind 无法表达，整段落在 `checkbox.css`（例外条款）；布局与文本用 Tailwind。
- 强制颜色模式（`forced-colors`）下回退为原生外观，与 dsh 一致。
