# SearchField

来源：`packages/client/ui-primitives/src/client/SearchField.tsx` + `SearchField.module.css`

## 结构

```
<div data-search-field>
  <span class="leading"><Icon search-outline 14/></span>
  <input type="text">
  <button class="clear" aria-label="…">   <!-- 仅当传入 clearLabel -->
</div>
```

## 规格表

| 项 | 值 |
|---|---|
| 布局 | flex、居中、gap 6px、宽度撑满 |
| 高度 | `var(--dsh-search-field-height, 32px) + 3.5px`（含 3px 下内边距与 0.5px 线） |
| 内边距 | 左右 8px，下 3px，上 0 |
| 分隔线 | 底部 0.5px `border-l2` |
| 底色 | 透明，`cursor: text` |
| 放大镜 | 14px 宽，色 `menu-icon` |
| 清除按钮 | 24 × 24px，圆角 `radius-sm`，色 `label-secondary` |
| 输入文字 | 13px / 20px，`label-primary`，占位 `label-tertiary` |
| hover（清除） | 底色 `interactive-bg-hover` |
| focus-visible（清除） | 内描边 `--dsw-focus-ring-width`，偏移 −2px |
| 粗指针设备 | 输入字号 16px |

## 实现取舍

- 布局与颜色用 Tailwind；粗指针字号、清除按钮 hover、focus 圈落在 `search-field.css`。
