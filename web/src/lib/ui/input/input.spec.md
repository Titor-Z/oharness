# Input

来源：`packages/client/ui-primitives/src/client/Input.tsx` + `Input.module.css`

## 结构

```
<span 外层>
  <span 图标槽>…</span>   <!-- 可选 -->
  <input>
</span>
```

## 规格表

| 项 | 值 |
|---|---|
| 外层布局 | inline-flex、居中、gap 6px |
| 外层高度 | 32px |
| 外层内边距 | 左右 8px |
| 外层描边 | 0.5px `border-l4`（focus-within 时改为 `state-business-primary`） |
| 外层圆角 | `--dsw-radius-md`（12px） |
| 外层底色 | `bg-layer-1` |
| 图标槽 | 16 × 16px，色 `label-tertiary` |
| 输入文字 | 14px / 22px，`label-primary` |
| 占位文字 | `label-tertiary` |
| 粗指针设备 | 输入字号提到 16px |

## 实现取舍

- 图片与状态全部用 Tailwind；粗指针字号改用例外样式 `input.css`。
- 未提供 `ref` 转出：需要时由调用方用 `bind:` 或包裹元素获取。
