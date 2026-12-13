<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import type { IconGlyph } from "@/lib/ui/icons/artwork.ts";
  import TextShimmer from "@/lib/ui/text-shimmer/TextShimmer.svelte";
  import "./disclosure-row.css";

  /**
   * 过程行通用头：左侧 16px 图标位 + 6px 间距 + 13/24 标题 + 可选折叠摘要。
   *
   * 结构与数值照 dsh `ui-primitives/src/client/DisclosureRow.tsx` 与其 module.css：
   * 行高 `24px + --dsh-content-font-delta`、tertiary 文字、hover 升到 secondary（100ms）、
   * 折叠态图标 hover 时换成 chevron、展开态 chevron 朝上。思考行、命令行、分组头共用它。
   */
  interface Props {
    /** 左侧图标。 */
    icon: IconGlyph;
    /** 标题文案。 */
    title: string;
    /** 是否展开；没有可展开内容时恒为 false。 */
    open: boolean;
    /** 是否有可展开内容。 */
    expandable: boolean;
    /** 点击整行或图标时切换。 */
    onToggle: () => void;
    /** 是否正在运行；决定标题是否走渐变。 */
    running?: boolean;
    /** 折叠态在标题右侧给出的摘要（思考首行、命令文本等）。 */
    summary?: string;
    /** 摘要是否属于错误行；错误行整体走错误色。 */
    error?: boolean;
    /** 展开后的内容。 */
    children?: Snippet;
  }

  let {
    icon,
    title,
    open,
    expandable,
    onToggle,
    running = false,
    summary,
    error = false,
    children,
  }: Props = $props();

  /** 整行可点：展开由点击行触发，键盘 Enter / 空格同样生效。 */
  function activate(): void {
    if (expandable) onToggle();
  }

  /** 键盘等同点击。 */
  function onKeyDown(event: KeyboardEvent): void {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    activate();
  }
</script>

<div class="disclosure" data-open={open || undefined}>
  <div class="header">
    <div
      class="row"
      class:expandable
      class:error
      role="button"
      tabindex={expandable ? 0 : -1}
      aria-expanded={expandable ? open : undefined}
      aria-disabled={expandable ? undefined : "true"}
      onclick={activate}
      onkeydown={onKeyDown}
    >
      <span class="leading">
        {#if open && expandable}
          <Icon glyph="chevron-up-outline" size={14} />
        {:else if expandable}
          <span class="disclosure-idle"><Icon glyph={icon} size={14} /></span>
          <span class="disclosure-chevron"><Icon glyph="chevron-down-outline" size={14} /></span>
        {:else}
          <Icon glyph={icon} size={14} />
        {/if}
      </span>
      <span class="title"><TextShimmer active={running} text={title}>{title}</TextShimmer></span>
      {#if summary !== undefined && summary !== "" && !open}
        <span class="separator" aria-hidden="true"></span>
        <span class="summary"><TextShimmer active={running} text={summary}>{summary}</TextShimmer></span>
      {/if}
    </div>
  </div>
  {#if open && children}
    {@render children()}
  {/if}
</div>
