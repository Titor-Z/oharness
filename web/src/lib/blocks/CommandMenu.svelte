<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import type { MenuItem } from "@/lib/blocks/menuItem.ts";

  /**
   * 输入框上方的触发菜单：`/` 指令与 `@` 引用共用。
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
    rows: MenuItem[];
    /** 当前高亮的行下标。 */
    active: number;
    /** 菜单标题（`/` 给「指令」，`@` 给「引用文件」）。 */
    title?: string;
    /** 是否在等目录加载。 */
    loading?: boolean;
    /** 目录加载失败的中文文案。 */
    error?: string | null;
    /** 选中一行。 */
    onAccept: (row: MenuItem) => void;
    /** 下钻一行（目录的第二种动作）。 */
    onDrill?: (row: MenuItem) => void;
    /** 指针移到某一行。 */
    onHover: (index: number) => void;
    /** 是否显示顶部搜索栏（`@` 菜单用，`/` 指令太少不需要）。 */
    searchable?: boolean;
    /** 搜索栏的值；不传则不显示。 */
    query?: string;
    /** 搜索栏输入。 */
    onQuery?: (value: string) => void;
    /** 搜索栏里的按键：上下移动与回车由输入框自己接住。 */
    onSearchKey?: (event: KeyboardEvent) => void;
  }

  let {
    rows,
    active,
    title = "指令",
    loading = false,
    error = null,
    onAccept,
    onDrill,
    onHover,
    searchable = false,
    query = "",
    onQuery,
    onSearchKey,
  }: Props = $props();

  /** 滚动容器。 */
  let viewportEl: HTMLDivElement | undefined = $state();
  /** 每行的外层元素，用于把高亮滚进视野。 */
  let wrapEls: HTMLDivElement[] = $state([]);

  /**
   * 把高亮行滚进视野：上下键走到看不见的位置时不再「导航失明」。
   * 用矩形差算偏移，避免 offsetTop 受分组标题与搜索栏高度影响。
   */
  $effect(() => {
    void active;
    void rows.length;
    const wrap = wrapEls[active];
    const box = viewportEl;
    if (wrap === undefined || box === undefined) return;
    const boxRect = box.getBoundingClientRect();
    const rowRect = wrap.getBoundingClientRect();
    if (rowRect.top < boxRect.top) box.scrollTop += rowRect.top - boxRect.top;
    else if (rowRect.bottom > boxRect.bottom) box.scrollTop += rowRect.bottom - boxRect.bottom;
  });

  /**
   * 分组标题：与前一行同组时不重复渲染。
   * @param index 行下标。
   */
  function sectionOf(index: number): string | null {
    const current = rows[index];
    if (current === undefined) return null;
    const previous = rows[index - 1];
    return previous !== undefined && previous.group === current.group ? null : current.group;
  }
</script>

<div class="menu glass-surface" role="listbox" aria-label={title}>
  {#if searchable}
    <div class="filter">
      <Icon glyph="search-outline" size={13} />
      <input
        class="filter-input"
        type="text"
        aria-label="筛选文件与会话"
        placeholder="筛选文件与会话"
        value={query}
        oninput={(event) => onQuery?.(event.currentTarget.value)}
        onkeydown={(event) => onSearchKey?.(event)}
      />
    </div>
  {/if}
  <div class="viewport" bind:this={viewportEl}>
    {#if rows.length === 0}
      <p class="empty">
        {#if error !== null}
          {title}目录加载失败：{error}
        {:else if loading}
          正在加载{title}
        {:else}
          没有匹配的{title}
        {/if}
      </p>
    {/if}
    {#each rows as row, index (row.key)}
      {@const section = sectionOf(index)}
      {#if section !== null}
        <p class="section">{section}</p>
      {/if}
      <div class="row-wrap" bind:this={wrapEls[index]}>
        <button
          type="button"
          class="row"
          class:active={index === active}
          role="option"
          aria-selected={index === active}
          onmouseenter={() => onHover(index)}
          onclick={() => onAccept(row)}
        >
          <Icon glyph={row.icon} size={14} />
          <span class="row-title">{row.title}</span>
          <span class="row-detail">{row.detail}</span>
          <span class="row-alias">
            {#if row.nameLabel !== null}<span class="alias-name">{row.nameLabel}</span>{/if}
            {#if row.aliasLabel !== null}<span class="alias-cn">{row.aliasLabel}</span>{/if}
          </span>
        </button>
        {#if row.drill === true}
          <button
            type="button"
            class="drill"
            aria-label={`进入 ${row.title}`}
            onclick={() => onDrill?.(row)}
          >
            <Icon glyph="chevron-right-outline" size={12} />
          </button>
        {/if}
      </div>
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

  /* 搜索栏固定在列表上方，不随列表滚动。 */
  .filter {
    display: flex;
    flex: none;
    align-items: center;
    gap: 6px;
    padding: 0 8px;
    border-bottom: 0.5px solid var(--dsw-alias-divider);
    color: var(--dsw-alias-label-tertiary);
  }

  .filter-input {
    flex: 1;
    min-width: 0;
    height: 30px;
    border: 0;
    background: transparent;
    color: var(--dsw-alias-label-primary);
    font-family: inherit;
    font-size: 13px;
    line-height: 20px;
    outline: none;
  }

  .filter-input::placeholder {
    color: var(--dsw-alias-label-tertiary);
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

  .row-wrap {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  /* 目录行的第二种动作：下钻一层。键盘用 Tab，指针点这里。 */
  .drill {
    display: grid;
    flex: none;
    place-items: center;
    width: 24px;
    height: 24px;
    border: 0;
    border-radius: var(--dsw-radius-md);
    background: transparent;
    color: var(--dsw-alias-menu-icon);
    cursor: pointer;
  }

  .drill:hover {
    background: var(--dsw-alias-interactive-bg-hover);
  }

  .row {
    display: flex;
    flex: 1;
    min-width: 0;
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
