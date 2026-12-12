<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import { CHIP_GLYPHS, type Chip } from "@/lib/composer/chipMeta";

  /**
   * chip 的展示态（气泡里的引用、技能等）。
   *
   * 编辑器里的 chip 由 `document.ts` 直接造 DOM（contenteditable 需要真实节点），
   * 结构与类名与本组件一致，样式统一来自 `styles/chips.css`。
   */
  interface Props {
    /** chip 数据。 */
    chip: Chip;
    /** 失效态：路径已不存在时红字删除线。 */
    invalid?: boolean;
  }

  let { chip, invalid = false }: Props = $props();
</script>

<span class="chip chip-{chip.kind}" class:chip-invalid={invalid} title={chip.label}>
  <Icon glyph={CHIP_GLYPHS[chip.kind]} size={12} />
  <span class="chip-label">{chip.label}</span>
</span>
