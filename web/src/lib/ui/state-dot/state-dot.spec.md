# StateDot

来源：`packages/client/ui-primitives/src/client/StateDot.tsx` + `StateDot.module.css`

## 结构

实心点（`done` / `warning` / `error` / `idle`）：

```
<span data-state="…" style="width/height">（step 形态且 done 时内含对勾图标）</span>
```

加载环（`ongoing`）：

```
<span class="spinner" data-state="ongoing" style="--dsh-state-dot-stroke/inset">
  <span class="spinnerTrack"/>
  <span class="spinnerRotor">
    <span class="spinnerClip" data-side="left"><span class="spinnerArc"/></span>
    <span class="spinnerClip" data-side="right"><span class="spinnerArc"/></span>
  </span>
</span>
```

## 规格表

| 项 | 值 |
|---|---|
| 实心点外径 | 10px（默认），中心实心圆为外径的 60% |
| 加载环外径 | 14px（默认），描边 = 外径 / 12，内缩 = 外径 / 16 |
| 颜色 | done → `state-success-primary`；warning → `state-warn-primary`；error → `state-error-primary`；idle → `state-idle-primary`；ongoing → `label-tertiary` |
| 动画 | 三个关键帧共 1.5s 周期：整环旋转 + 两段弧呼吸；`prefers-reduced-motion` 下停止 |
| step 形态 | 1.5px 描边圆，done 为实心 + 对勾，error 实心，warning 只换描边色 |

## 实现取舍

- `state-dot.css` 为 dsh 原样式表逐字节复制：伪元素、`:has()`、关键帧与 `forced-colors`
  分支都无法用 Tailwind 表达，按例外条款整段沿用。
- 相位对齐不再依赖独立时钟 hook：在挂载时写入一次负的 `--dsh-state-dot-phase`，
  效果与 dsh 的 `useOngoingLoaderClock` 相同（同一屏多环同相）。
