# Switch

来源：`packages/client/ui-primitives/src/client/Switch.tsx` + `Switch.module.css`

## 结构

```
<button role="switch" aria-checked="true|false">
  <span class="thumb"></span>
</button>
```

## 规格表

| 项 | 值 |
|---|---|
| 轨道尺寸 | 36 × 20px |
| 内边距 | 2px（决定滑块行程） |
| 轨道圆角 | 999px 胶囊（`corner-shape: round`） |
| 轨道底色（关） | `border-l3` |
| 轨道底色（开） | `brand-primary` |
| 滑块尺寸 | 16 × 16px 圆形 |
| 滑块底色（开） | `label-primary-foreground` |
| 滑块底色（关） | `switch-thumb` |
| 滑块位移 | `translateX(16px)`，`120ms ease` |
| 禁用 | `cursor: default`，`opacity: .5` |
| focus-visible | 外描边 `--dsw-focus-ring-width`，偏移 2px |

## 实现取舍

- 滑块颜色与位移依赖祖先 `aria-checked`，focus 圈需要令牌回退值，落在 `switch.css`（例外条款）。
- 轨道与滑块的开关底色用 Tailwind 的 `aria-checked:` 变体表达。
