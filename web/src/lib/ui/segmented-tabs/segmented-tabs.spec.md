# SegmentedTabs

来源：`packages/client/ui-primitives/src/client/SegmentedTabs.tsx` + `SegmentedTabs.module.css`

## 结构

```
<div role="tablist" data-size="md|sm">
  <span class="indicator"/>            <!-- 选中指示条 -->
  <button role="tab" aria-selected>…</button>  <!-- 每项一个 -->
</div>
```

## 规格表

| 项 | md（默认） | sm |
|---|---|---|
| 容器内缩 | 4px | 2px |
| 容器圆角 | `radius-lg`（16px） | `radius-md` + 内缩（14px） |
| 页签高度 | 34px | 30px |
| 页签内边距 | 左右 12px | 同 |
| 页签圆角 | `radius-md`（12px） | 同 |
| 字号 / 行高 | 14px / 20px | 同 |
| 容器底色 | `bg-module-platform` | 同 |
| 页签字色 | `label-secondary`；选中与 hover 为 `label-primary` | 同 |
| 选中字重 | 500 | 同 |
| 指示条 | 0.5px `border-l3` 描边 + `bg-layer-3` 底，`180ms ease` 位移 | 同 |

## 状态与交互

- hover（`:hover:not(:disabled)`）：字色 `label-primary`，底色保持透明。
- focus-visible：内描边 `--dsw-focus-ring-width`，偏移 −2px。
- 键盘：← / → 循环切换，Home / End 跳到首尾，切换同时移动焦点；只有选中页签可 Tab 进入。
- `prefers-reduced-motion`：关闭指示条与字色过渡。

## 实现取舍

- 指示条宽高与位移依赖内缩像素，用内联样式计算；内缩变量、焦点圈与减弱动效落在
  `segmented-tabs.css`（例外条款）。其余用 Tailwind。
