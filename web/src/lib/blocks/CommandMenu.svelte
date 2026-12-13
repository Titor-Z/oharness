<script lang="ts">
  import CheckMark from "@/lib/ui/icons/CheckMark.svelte";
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
    /** 搜索栏占位文案。 */
    placeholder?: string;
    /** 打开时把焦点放进搜索框（模型列表用；`@` 菜单靠继续打字筛选，不抢焦点）。 */
    autofocusFilter?: boolean;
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
    placeholder = "搜索",
    autofocusFilter = false,
    onQuery,
    onSearchKey,
  }: Props = $props();

  /** 高亮行与视口边缘之间留的余量。 */
  const PAD = 4;

  /** 滚动容器。 */
  let viewportEl: HTMLDivElement | undefined = $state();
  /** 搜索框；`autofocusFilter` 为真时把焦点挪进来。 */
  let filterEl: HTMLInputElement | undefined = $state();

  // 列表一挂上就把焦点交给搜索框，`Esc` 再由宿主把焦点还给编辑器。
  $effect(() => {
    if (!autofocusFilter || !searchable) return;
    filterEl?.focus();
  });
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
    // 留 4px 余量：贴着边缘时圆角与内边距会把这一行削掉一点，看起来像没滚到位。
    if (rowRect.top < boxRect.top + PAD) box.scrollTop += rowRect.top - boxRect.top - PAD;
    else if (rowRect.bottom > boxRect.bottom - PAD) box.scrollTop += rowRect.bottom - boxRect.bottom + PAD;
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
        bind:this={filterEl}
        class="filter-input"
        type="text"
        aria-label={placeholder}
        placeholder={placeholder}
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
          {#if row.checked === true}
            <span class="check" aria-hidden="true"><CheckMark /></span>
          {/if}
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
    /* 右侧不留内边距：滚动条要贴着菜单右边缘走。 */
    padding: 4px 0 4px 4px;
    display: flex;
    flex-direction: column;
    border-radius: var(--dsw-radius-lg);
  }

  .viewport {
    display: flex;
    flex-direction: column;
    min-height: 0;
    /* 行内容自己缩进 4px，滚动条仍贴在最右侧。 */
    padding-right: 4px;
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
  /* 当前项的对勾：与 chip 同色，行尾靠右。 */
  .check {
    display: inline-flex;
    flex: none;
    color: var(--dsw-alias-state-business-primary);
  }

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
