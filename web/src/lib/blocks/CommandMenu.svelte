<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import type { IconGlyph } from "@/lib/ui/icons/artwork.ts";
  import type { MenuRow } from "@/lib/conversation/commands.svelte.ts";
  import { settings } from "@/lib/settings/settings.svelte.ts";

  /**
   * 输入框上方的 `/` 指令菜单。
   *
   * 几何照 dsh `ui-input-trigger/src/client/MenuView.module.css` 与
   * `ui-commands/src/client/PopupSelectView.module.css`：贴住卡片上沿外 4px、
   * 左右与卡片同宽、4px 内边距、最高 320px 内部滚动、行高 34px、字号 13px、
   * 分组标题 11px。材质换成自家的 `.glass-surface`。
   *
   * 组件本身不持状态：高亮下标记由输入框持有，键盘与指针共用同一处高亮。
   */
  interface Props {
    /** 候选行。 */
    rows: MenuRow[];
    /** 当前高亮的行下标。 */
    active: number;
    /** 是否在等目录加载。 */
    loading?: boolean;
    /** 目录加载失败的中文文案。 */
    error?: string | null;
    /** 选中一行。 */
    onAccept: (row: MenuRow) => void;
    /** 指针移到某一行。 */
    onHover: (index: number) => void;
  }

  let { rows, active, loading = false, error = null, onAccept, onHover }: Props = $props();

  /** 每一类的图标：指令按名字取，技能统一用技能图标。 */
  const GLYPHS: Record<string, IconGlyph> = {
    model: "sparkle",
    permission: "shield-outline",
    compact: "archive-outline",
    new: "plus-outline",
    help: "question-outline",
    skill: "skill-outline",
  };

  /**
   * 取一行的图标。
   * @param row 菜单行。
   */
  function glyphOf(row: MenuRow): IconGlyph {
    return GLYPHS[row.kind === "skill" ? "skill" : row.name] ?? "sparkle";
  }

  /**
   * 行尾的命令名；按「指令显示」偏好出英文、中文或两者。
   * 技能行的中文名与命令名相同，不重复渲染。
   * @param row 菜单行。
   */
  function labelsOf(row: MenuRow): { name: string | null; alias: string | null } {
    switch (settings.commandLabels) {
      case "en":
        return { name: row.name, alias: null };
      case "zh":
        return { name: null, alias: row.hint };
      default:
        return { name: row.name, alias: row.hint === row.name ? null : row.hint };
    }
  }

  /** 分组标题：与前一行类别不同才显示。 */
  function sectionOf(index: number): string | null {
    const current = rows[index];
    if (current === undefined) return null;
    const previous = rows[index - 1];
    if (previous !== undefined && previous.kind === current.kind) return null;
    return current.kind === "command" ? "指令" : "技能";
  }
</script>

<div class="menu glass-surface" role="listbox" aria-label="指令">
  <div class="viewport">
    {#if rows.length === 0}
      <p class="empty">
        {#if error !== null}
          指令目录加载失败：{error}
        {:else if loading}
          正在加载指令
        {:else}
          没有匹配的指令
        {/if}
      </p>
    {/if}
    {#each rows as row, index (row.kind + "/" + row.name)}
      {@const title = sectionOf(index)}
      {@const labels = labelsOf(row)}
      {#if title !== null}
        <p class="section">{title}</p>
      {/if}
      <button
        type="button"
        class="row"
        class:active={index === active}
        role="option"
        aria-selected={index === active}
        onmouseenter={() => onHover(index)}
        onclick={() => onAccept(row)}
      >
        <Icon glyph={glyphOf(row)} size={14} />
        <span class="row-title">{row.title}</span>
        <span class="row-detail">{row.description}</span>
        <span class="row-alias">
          {#if labels.name !== null}<span class="alias-name">/{labels.name}</span>{/if}
          {#if labels.alias !== null}<span class="alias-cn">{labels.alias}</span>{/if}
        </span>
      </button>
    {/each}
  </div>
</div>

<style>
  .menu {
    position: absolute;
    bottom: calc(100% + 4px);
    left: 0;
    right: 0;
    z-index: 30;
    box-sizing: border-box;
    max-height: 320px;
    overflow: hidden;
    padding: 4px;
    display: flex;
    flex-direction: column;
    border-radius: var(--dsw-radius-lg);
  }

  .viewport {
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow-y: auto;
  }

  .section {
    flex: none;
    min-height: 23px;
    padding: 5px 8px 2px;
    color: var(--dsw-alias-label-tertiary);
    font-size: 11px;
    line-height: 16px;
    font-weight: 500;
  }

  .section:not(:first-child) {
    margin-top: 3px;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    min-height: 34px;
    padding: 6px 8px;
    border: 0;
    border-radius: var(--dsw-radius-md);
    background: transparent;
    cursor: pointer;
    color: var(--dsw-alias-label-primary);
    text-align: left;
  }

  /* 指针与键盘共用同一处高亮：指针移动只是把高亮停到这一行。 */
  .row.active {
    background: var(--dsw-alias-interactive-bg-hover);
  }

  .row-title {
    flex: none;
    font-size: 13px;
    line-height: 20px;
  }

  .row-detail {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 11px;
    line-height: 16px;
    color: var(--dsw-alias-label-tertiary);
  }

  /* 行尾命令名：英文主名在左、中文别名在右，说明文字先被省略。 */
  .row-alias {
    display: inline-flex;
    flex: none;
    align-items: baseline;
    gap: 4px;
    margin-left: auto;
    white-space: nowrap;
  }

  .alias-name {
    font-size: 13px;
    line-height: 20px;
    font-weight: 500;
    color: var(--dsw-alias-label-caption);
  }

  .alias-cn {
    font-size: 11px;
    line-height: 16px;
    color: var(--dsw-alias-label-tertiary);
  }

  .empty {
    padding: 8px;
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-label-tertiary);
  }
</style>
