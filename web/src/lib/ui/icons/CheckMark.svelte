<script lang="ts">
  /**
   * 选中对勾。
   *
   * 不走图标精灵（`<use href="#symbol">`）：`check-outline` 那个字形走精灵时
   * 在浏览器里画不出来，而勾是「当前选中项」唯一的视觉锚点，不能赌。
   * 这里直接内联路径，`currentColor` 交给调用方的 `color` 决定。
   */
  interface Props {
    /** 边长，默认 14。 */
    size?: number;
  }

  let { size = 14 }: Props = $props();
</script>

<svg viewBox="0 0 16 16" width={size} height={size} fill="none" aria-hidden="true">
  <path
    d="M3 8.4L6.2 11.6L13 4.6"
    stroke="currentColor"
    stroke-width="1.7"
    stroke-linecap="round"
    stroke-linejoin="round"
  />
</svg>
