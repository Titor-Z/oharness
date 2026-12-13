<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import Modal from "@/lib/ui/modal/Modal.svelte";
  import Button from "@/lib/ui/button/Button.svelte";
  import {
    WorkspacesClient,
    type BrowseResult,
    type WorkspaceEntry,
  } from "@/lib/api/workspacesClient";
  import { workspaces } from "@/lib/conversation/workspaces.svelte.ts";
  import { settings } from "@/lib/settings/settings.svelte.ts";

  /**
   * 目录浏览器（文件资源管理器形态）。
   *
   * 枚举走后端 `GET /api/fs/list`：看到的是运行 `oharness-serve` 那台机器的文件系统。
   * 语义仍是「选一个工作目录」：文件夹可选可进入，文件只作展示（不可选）。
   *
   * 左栏是常用位置与已登记工作区，右栏是当前层；键盘 ↑↓ / Enter / Backspace 全覆盖。
   */
  interface Props {
    /** 取消并关闭。 */
    onCancel: () => void;
    /** 选定目录；带上显示名（默认目录名）。 */
    onPick: (path: string, name: string) => void;
  }

  let { onCancel, onPick }: Props = $props();

  const client = new WorkspacesClient();

  /** 一层的结果。 */
  let listing = $state<BrowseResult | null>(null);
  /** 地址栏里的路径（手输态与只读面包屑共用这份字符串）。 */
  let pathInput = $state("");
  /** 地址栏是否处于手输态（⌘L 或点击面包屑尾部）。 */
  let addressEditing = $state(false);
  /** 当前选中（可确认）的目录。 */
  let selected = $state<string | null>(null);
  /** 键盘高亮行下标；`-1` 表示没有。 */
  let active = $state(-1);
  /** 当前层的搜索词。 */
  let query = $state("");
  /** 是否显示点开头的隐藏项。 */
  let showHidden = $state(false);
  /** 是否正在读目录。 */
  let busy = $state(false);
  /** 错误文案。 */
  let error = $state<string | null>(null);
  /** 新建文件夹输入是否展开。 */
  let creating = $state(false);
  /** 新文件夹名。 */
  let newName = $state("");
  /** 已读过的层；切走再回来不再请求。 */
  const cache = new Map<string, BrowseResult>();

  /** 地址栏输入框元素。 */
  let addressInput = $state<HTMLInputElement | null>(null);
  /** 列表容器；键盘事件挂在它上面。 */
  let listRoot = $state<HTMLDivElement | null>(null);
  /** 已登记的常用位置。 */
  const savedWorkspaces = $derived<WorkspaceEntry[]>(workspaces.items);

  /** 左栏的快捷位：由后端按当前用户主目录给出，Windows 上是 `%USERPROFILE%\Desktop` 这类路径。 */
  let places = $state<{ name: string; path: string }[]>([]);

  /** 本机盘符根；非 Windows 为空。`name` 由后端给（如「系统 (C:)」）。 */
  let drives = $state<{ name: string; path: string; kind: string }[]>([]);

  /** 盘符类型对应的圆点色；未列出的类型共用默认色。 */
  const DRIVE_COLORS: Readonly<Record<string, string>> = {
    system: "var(--chip-command-fg)",
    removable: "var(--chip-skill-fg)",
  };

  /** 快捷位圆点的情绪色，按顺序取。 */
  const PLACE_COLORS: readonly string[] = [
    "var(--chip-file-fg)",
    "var(--chip-command-fg)",
    "var(--chip-skill-fg)",
    "var(--chip-dir-fg)",
  ];

  /** 目录名：取路径最后一段（Windows 的反斜杠同样切）。 */
  function leafName(path: string): string {
    const parts = path.split(/[\\/]+/).filter((item) => item !== "");
    return parts.at(-1) ?? path;
  }

  /** 两处路径是否同一位置：尾部斜杠忽略，`C:` 与 `C:\` 视为一致。 */
  function samePath(left: string, right: string): boolean {
    return left.replace(/[\\/]+$/, "") === right.replace(/[\\/]+$/, "");
  }

  /**
   * 过滤后的行：文件夹在前、文件在后，组内按名称排序。
   * @param result 当前层。
   * @param keyword 搜索词。
   */
  function rowsOf(result: BrowseResult | null, keyword: string): Row[] {
    if (result === null) return [];
    const hit = (name: string): boolean =>
      keyword === "" || name.toLowerCase().includes(keyword.toLowerCase());
    const collator = new Intl.Collator("zh", { numeric: true, sensitivity: "base" });
    const dirs = result.dirs
      .filter((dir) => hit(dir.name))
      .map<Row>((dir) => ({ kind: "dir", name: dir.name, path: dir.path, size: null }))
      .sort((left, right) => collator.compare(left.name, right.name));
    const files = result.files
      .filter((file) => hit(file.name))
      .map<Row>((file) => ({
        kind: "file",
        name: file.name,
        path: file.path,
        size: file.size,
      }))
      .sort((left, right) => collator.compare(left.name, right.name));
    return [...dirs, ...files];
  }

  /** 列表行。 */
  interface Row {
    /** 行类型：目录可选可进入，文件只展示。 */
    kind: "dir" | "file";
    /** 显示名。 */
    name: string;
    /** 绝对路径。 */
    path: string;
    /** 文件字节数；目录为 null。 */
    size: number | null;
  }

  /** 当前可见行。 */
  const rows = $derived(rowsOf(listing, query));

  /** 面包屑：只显示末三段，前面用省略号收口；分隔符与盘符按实际路径走。 */
  const crumbs = $derived.by(() => {
    const text = pathInput;
    const separator = text.includes("\\") ? "\\" : "/";
    const drive = /^[A-Za-z]:[\\/]/.test(text) ? text.slice(0, 3) : null;
    const head = drive ?? separator;
    const body = drive === null ? text.replace(/^[\\/]+/, "") : text.slice(3);
    const parts = body.split(/[\\/]+/).filter((item) => item !== "");
    const segments = parts.map((name, index) => ({
      name,
      path: `${head}${parts.slice(0, index + 1).join(separator)}`,
    }));
    return { segments: segments.slice(-3), clipped: segments.length > 3, separator };
  });

  /**
   * 进入某一层。命中缓存时不发请求；失败只更新错误，不丢当前层。
   * @param path 目标目录；省略时用地址栏里的值。
   */
  async function open(path?: string): Promise<void> {
    const target = path ?? pathInput;
    const key = `${target === "" ? "~" : target}|${showHidden ? 1 : 0}`;
    const cached = cache.get(key);
    if (cached !== undefined) {
      apply(cached);
      return;
    }
    busy = true;
    try {
      // 空串交给后端取缺省层（主目录），不再发 `?path=`。
      const result = await client.browse(target === "" ? undefined : target, {
        hidden: showHidden,
      });
      cache.set(key, result);
      apply(result);
    } catch (caught) {
      error = caught instanceof Error ? caught.message : String(caught);
    } finally {
      busy = false;
    }
  }

  /**
   * 地址栏自动跟随：手输态下暂停一小会儿，若能读通就切过去。
   * 失败静默——正在打的路径本来就可能只写了一半，回车时才报错。
   * @param path 地址栏里的值。
   */
  async function follow(path: string): Promise<void> {
    if (path === "" || path === listing?.path) return;
    try {
      const result = await client.browse(path, { hidden: showHidden });
      cache.set(`${path}|${showHidden ? 1 : 0}`, result);
      // 打了一半又敲了别的字就不再覆盖，交给下一次跟随。
      if (path === pathInput) apply(result);
    } catch {
      // 路径不完整：保持当前层，等下一次输入或回车。
    }
  }

  /**
   * 把一层结果落到界面：换路径、清选择与高亮。
   * @param result 一层结果。
   */
  function apply(result: BrowseResult): void {
    listing = result;
    pathInput = result.path;
    places = result.places ?? [];
    drives = result.drives ?? [];
    selected = null;
    active = -1;
    error = null;
  }

  /** 建一个子目录，然后进到里面。 */
  async function create(): Promise<void> {
    const name = newName.trim();
    if (listing === null || name === "") return;
    try {
      const created = await client.mkdir(listing.path, name);
      creating = false;
      newName = "";
      cache.clear();
      await open(created.path);
    } catch (caught) {
      error = caught instanceof Error ? caught.message : String(caught);
    }
  }

  /** 在系统资源管理器里打开当前目录。 */
  async function reveal(): Promise<void> {
    const path = listing?.path;
    if (path === undefined) return;
    try {
      await client.reveal(path);
      error = null;
    } catch (caught) {
      error = caught instanceof Error ? caught.message : String(caught);
    }
  }

  /** 复制当前路径。 */
  function copyPath(): void {
    const writing = navigator.clipboard?.writeText(listing?.path ?? pathInput);
    void writing?.catch(() => undefined);
  }

  /** 确认：「选中目录」优先，否则用当前目录。 */
  function confirm(): void {
    const path = selected ?? listing?.path;
    if (path === undefined) return;
    onPick(path, leafName(path));
  }

  /**
   * 键盘导航：↑↓ 移动、Enter 进入目录、Backspace 返回上级。
   * @param event 键盘事件。
   */
  function onKeydown(event: KeyboardEvent): void {
    const row = rows[active];
    switch (event.key) {
      case "ArrowDown":
        event.preventDefault();
        active = Math.min(rows.length - 1, active + 1);
        return;
      case "ArrowUp":
        event.preventDefault();
        active = Math.max(-1, active - 1);
        return;
      case "Enter":
        if (row === undefined) return;
        event.preventDefault();
        if (row.kind === "dir") {
          selected = row.path;
          void open(row.path);
        }
        return;
      case "Backspace":
        event.preventDefault();
        void open(listing?.parent ?? undefined);
        return;
      default:
        return;
    }
  }

  /** 字节数缩成 `1.2 MB` 这种形式。 */
  function formatSize(bytes: number | null): string {
    if (bytes === null) return "";
    const units = ["B", "KB", "MB", "GB", "TB"];
    let value = bytes;
    let unit = 0;
    while (value >= 1024 && unit < units.length - 1) {
      value /= 1024;
      unit += 1;
    }
    return `${value < 10 && unit > 0 ? value.toFixed(1) : Math.round(value)} ${units[unit]}`;
  }

  /**
   * 搜索词在名字里的位置，用于高亮命中片段。
   * @param name 名字。
   * @param keyword 搜索词。
   */
  function matchAt(name: string, keyword: string): number {
    return keyword === "" ? -1 : name.toLowerCase().indexOf(keyword.toLowerCase());
  }

  // 手输态下自动跟随：停手 350ms 后读一次输入中的路径。
  $effect(() => {
    if (!addressEditing) return;
    const path = pathInput;
    const timer = setTimeout(() => void follow(path), 350);
    return () => clearTimeout(timer);
  });

  // ⌘L 切地址栏手输态；面包屑在手输态外不可编辑。
  $effect(() => {
    const onKey = (event: KeyboardEvent): void => {
      if (event.metaKey && event.key.toLowerCase() === "l") {
        event.preventDefault();
        addressEditing = true;
        void addressInput?.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  // 地址栏展开后取一次焦点。
  $effect(() => {
    if (addressEditing) void addressInput?.select();
  });

  // 只在挂载时读一次：放进 `$effect` 会让 `open()` 依赖 `pathInput`，
  // 地址栏每敲一个字符就重读目录、把输入内容覆写回当前路径。
  onMount(() => {
    void workspaces.load();
    void start();
  });

  /**
   * 首次定位：默认工作区 → 上次工作区 → 后端缺省层（主目录）。
   * 候选读不通时退回缺省层，不让一个失效路径把整个对话框停在错误页。
   */
  async function start(): Promise<void> {
    const target = [settings.defaultWorkspace, workspaces.current].find((item) => item !== "");
    if (target !== undefined) {
      await open(target);
      if (listing !== null) return;
    }
    await open("");
  }
</script>

<Modal width="min(760px, 100%)" labelledBy="directory-dialog-title" onClose={onCancel}>
  {#snippet title()}
    选择工作目录
  {/snippet}

  {#snippet actions()}
    <button
      type="button"
      class="tool"
      aria-label="在 Finder 中打开"
      title="在系统资源管理器中打开"
      disabled={listing === null}
      onclick={() => void reveal()}
    >
      <Icon glyph="share-outline" size={14} />
    </button>
  {/snippet}

  <div class="browser">
    <!-- 左栏：常用位置与已登记工作区。 -->
    <aside class="places" aria-label="常用位置">
      {#if places.length > 0}
        <p class="places-title">位置</p>
      {/if}
      {#each places as place, index (place.path)}
        <button
          type="button"
          class="place"
          class:active={samePath(pathInput, place.path)}
          title={place.path}
          onclick={() => {
            addressEditing = false;
            void open(place.path);
          }}
        >
          <span
            class="dot"
            style={`background:${PLACE_COLORS[index % PLACE_COLORS.length]}`}
          ></span>
          <span class="place-name">{place.name}</span>
        </button>
      {/each}
      {#if drives.length > 0}
        <p class="places-title">磁盘</p>
        {#each drives as drive (drive.path)}
          <button
            type="button"
            class="place"
            class:active={samePath(pathInput, drive.path)}
            title={drive.path}
            onclick={() => {
              addressEditing = false;
              void open(drive.path);
            }}
          >
            <span
              class="dot"
              style={`background:${DRIVE_COLORS[drive.kind] ?? "var(--chip-file-fg)"}`}
            ></span>
            <span class="place-name">{drive.name}</span>
          </button>
        {/each}
      {/if}
      {#if savedWorkspaces.length > 0}
        <p class="places-title">工作区</p>
        {#each savedWorkspaces as workspace (workspace.path)}
          <button
            type="button"
            class="place"
            class:active={samePath(pathInput, workspace.path)}
            title={workspace.path}
            onclick={() => {
              addressEditing = false;
              void open(workspace.path);
            }}
          >
            <span class="dot" style="background:var(--chip-dir-fg)"></span>
            <span class="place-name">{workspace.name}</span>
          </button>
        {/each}
      {/if}
    </aside>

    <div class="main">
      <!-- 工具行：面包屑 / 地址栏切换 + 搜索 + 隐藏项开关。 -->
      <div class="toolbar">
        {#if addressEditing}
          <input
            bind:this={addressInput}
            class="address"
            aria-label="目录路径"
            bind:value={pathInput}
            onkeydown={(event) => {
              if (event.key === "Enter") {
                addressEditing = false;
                void open(pathInput);
              }
              if (event.key === "Escape") addressEditing = false;
            }}
            onblur={() => (addressEditing = false)}
          />
        {:else}
          <nav class="crumbs" aria-label="路径">
            {#if crumbs.clipped}
              <span class="crumb-more">…</span>
            {/if}
            {#each crumbs.segments as segment, index (segment.path)}
              <button
                type="button"
                class="crumb"
                class:current={index === crumbs.segments.length - 1}
                onclick={() => void open(segment.path)}
              >
                {segment.name}
              </button>
              {#if index < crumbs.segments.length - 1}
                <span class="sep">{crumbs.separator}</span>
              {/if}
            {/each}
            <button
              type="button"
              class="tool"
              aria-label="编辑路径"
              title="编辑路径（⌘L）"
              onclick={() => (addressEditing = true)}
            >
              <Icon glyph="edit-outline" size={13} />
            </button>
          </nav>
        {/if}

        <div class="search">
          <Icon glyph="search-outline" size={13} />
          <input
            class="search-input"
            aria-label="搜索当前文件夹"
            placeholder="搜索"
            bind:value={query}
          />
          {#if query !== ""}
            <button type="button" class="clear" aria-label="清除搜索" onclick={() => (query = "")}>
              <Icon glyph="close-fill" size={11} />
            </button>
          {/if}
        </div>
        <button
          type="button"
          class="tool"
          class:on={showHidden}
          aria-label="显示隐藏项"
          aria-pressed={showHidden}
          title="显示隐藏项"
          onclick={() => {
            showHidden = !showHidden;
            void open();
          }}
        >
          <Icon glyph="eye-off-outline" size={14} />
        </button>
      </div>

      <!-- 列表：文件夹在前，文件在后（只展示不可选）。 -->
      <div
        class="list"
        role="listbox"
        aria-label="目录内容"
        tabindex="0"
        bind:this={listRoot}
        onkeydown={onKeydown}
        onclick={() => listRoot?.focus()}
      >
        {#if listing === null}
          <p class="hint">{busy ? "正在读取…" : "目录未加载"}</p>
        {:else if rows.length === 0}
          <p class="hint">{query === "" ? "这个文件夹是空的" : `没有匹配「${query}」的项目`}</p>
        {:else}
          {#each rows as row, index (row.path)}
            {@const at = matchAt(row.name, query)}
            <button
              type="button"
              class="row"
              class:active={index === active}
              class:selected={row.kind === "dir" && selected === row.path}
              class:file={row.kind === "file"}
              role="option"
              aria-selected={row.kind === "dir" && selected === row.path}
              aria-disabled={row.kind === "file"}
              title={row.path}
              onmouseenter={() => (active = index)}
              onclick={() => {
                if (row.kind !== "dir") return;
                selected = row.path;
                active = index;
              }}
              ondblclick={() => {
                if (row.kind === "dir") void open(row.path);
              }}
            >
              <span class="glyph" class:dir={row.kind === "dir"}>
                <Icon glyph={row.kind === "dir" ? "folder-close" : "files-diff-outline"} size={15} />
              </span>
              <span class="name">
                {#if at >= 0}
                  {row.name.slice(0, at)}<mark>{row.name.slice(at, at + query.length)}</mark>{row
                    .name
                    .slice(at + query.length)}
                {:else}
                  {row.name}
                {/if}
              </span>
              {#if row.kind === "file"}
                <span class="size">{formatSize(row.size)}</span>
              {/if}
            </button>
          {/each}
          {#if listing.truncated}
            <p class="hint">条目过多，只显示前一部分</p>
          {/if}
        {/if}
      </div>

      {#if creating}
        <div class="create">
          <Icon glyph="folder-close" size={14} />
          <input
            class="address"
            aria-label="新文件夹名"
            placeholder="新文件夹名"
            bind:value={newName}
            onkeydown={(event) => {
              if (event.key === "Enter") void create();
              if (event.key === "Escape") creating = false;
            }}
          />
          <Button size="sm" variant="outline" onclick={() => void create()}>创建</Button>
        </div>
      {/if}

      {#if error !== null}
        <p class="error" role="status">{error}</p>
      {/if}
    </div>
  </div>

  {#snippet footer()}
    <button
      type="button"
      class="path-chip"
      title="点击复制当前路径"
      onclick={copyPath}
    >
      {listing?.path ?? ""}
    </button>
    <span class="spacer"></span>
    <Button variant="outline" onclick={() => (creating = !creating)}>新建文件夹</Button>
    <Button variant="outline" onclick={onCancel}>取消</Button>
    <Button variant="primary" disabled={listing === null} onclick={confirm}>选择此文件夹</Button>
  {/snippet}
</Modal>

<style>
  /*
   * 双栏定高：左右各自滚动，弹窗主体本身不滚。
   * 高度跟着视口收，窗口矮的时候两栏一起变矮，不会把页脚顶出屏。
   */
  .browser {
    display: grid;
    grid-template-columns: 148px minmax(0, 1fr);
    /* 行也要显式收口：否则两个 grid 项按内容长高，各自滚动条永远不出现。 */
    grid-template-rows: minmax(0, 1fr);
    gap: 14px;
    height: min(560px, calc(100vh - 240px));
    min-height: 360px;
    min-width: 560px;
  }

  .places {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-height: 0;
    padding-right: 10px;
    border-right: 0.5px solid var(--dsw-alias-border-l2);
    overflow-y: auto;
    overscroll-behavior: contain;
  }

  .places-title {
    margin: 8px 0 4px;
    padding: 0 8px;
    font-size: 11px;
    line-height: 16px;
    color: var(--dsw-alias-label-tertiary);
  }

  .place {
    display: flex;
    align-items: center;
    gap: 7px;
    width: 100%;
    height: 28px;
    padding: 0 8px;
    border: 0;
    border-radius: var(--dsw-radius-md);
    background: transparent;
    color: var(--dsw-alias-label-primary);
    font: inherit;
    font-size: 13px;
    line-height: 20px;
    text-align: left;
    cursor: pointer;
  }

  .place.active {
    background: var(--dsw-alias-interactive-bg-hover);
  }

  @media (hover: hover) {
    .place:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  /* 马卡龙圆点：位置之间靠颜色区分，不额外加图标。 */
  .dot {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 999px;
  }

  .place-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .main {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
    min-height: 0;
  }

  .toolbar {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 30px;
  }

  .crumbs {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 4px;
    min-width: 0;
    overflow: hidden;
  }

  .crumb {
    min-width: 0;
    overflow: hidden;
    padding: 2px 4px;
    border: 0;
    border-radius: var(--dsw-radius-sm);
    background: transparent;
    color: var(--dsw-alias-label-secondary);
    font: inherit;
    font-size: 12px;
    line-height: 18px;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
  }

  .crumb.current {
    color: var(--dsw-alias-state-business-primary);
    font-weight: 500;
  }

  @media (hover: hover) {
    .crumb:hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  .crumb-more,
  .sep {
    flex: none;
    color: var(--dsw-alias-label-tertiary);
    font-size: 12px;
  }

  .tool {
    display: grid;
    flex: none;
    place-items: center;
    width: 26px;
    height: 26px;
    border: 0;
    border-radius: var(--dsw-radius-sm);
    background: transparent;
    color: var(--dsw-alias-label-secondary);
    cursor: pointer;
  }

  .tool.on {
    color: var(--dsw-alias-state-business-primary);
  }

  .tool:disabled {
    opacity: 0.4;
    cursor: default;
  }

  @media (hover: hover) {
    .tool:not(:disabled):hover {
      background: var(--dsw-alias-interactive-bg-hover);
    }
  }

  .search {
    display: flex;
    flex: none;
    align-items: center;
    gap: 4px;
    width: 150px;
    height: 26px;
    padding: 0 8px;
    border: 1px solid var(--field-border);
    border-radius: var(--dsw-radius-md);
    color: var(--dsw-alias-label-tertiary);
  }

  .search:focus-within {
    border-color: var(--field-border-focus);
  }

  .search-input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: transparent;
    color: var(--dsw-alias-label-primary);
    font: inherit;
    font-size: 12px;
    line-height: 18px;
    outline: none;
  }

  .clear {
    display: grid;
    flex: none;
    place-items: center;
    width: 16px;
    height: 16px;
    border: 0;
    border-radius: 999px;
    background: transparent;
    color: var(--dsw-alias-label-tertiary);
    cursor: pointer;
  }

  .address {
    flex: 1;
    min-width: 0;
    height: 26px;
    padding: 0 8px;
    border: 1px solid var(--field-border);
    border-radius: var(--dsw-radius-md);
    background: transparent;
    color: var(--dsw-alias-label-primary);
    font: inherit;
    font-size: 12px;
    line-height: 18px;
    outline: none;
  }

  .address:focus {
    border-color: var(--field-border-focus);
  }

  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 4px;
    border-radius: var(--dsw-radius-md);
    outline: none;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-height: 34px;
    padding: 6px 9px;
    border: 0;
    border-radius: var(--dsw-radius-md);
    background: transparent;
    color: var(--dsw-alias-label-primary);
    font: inherit;
    font-size: 13px;
    line-height: 20px;
    text-align: left;
    cursor: pointer;
  }

  .row.file {
    color: var(--dsw-alias-label-secondary);
    cursor: default;
  }

  .row.active {
    background: var(--dsw-alias-interactive-bg-hover);
  }

  /* 选中态：品牌色浅底 + 品牌色文字，与勾选菜单同一套语言。 */
  .row.selected {
    background: var(--dsw-alias-bg-business-tertiary);
    color: var(--dsw-alias-state-business-primary);
  }

  .glyph {
    display: inline-flex;
    flex: none;
    color: var(--chip-file-fg);
  }

  .glyph.dir {
    color: var(--chip-dir-fg);
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name mark {
    background: var(--chip-mcp-bg);
    color: var(--chip-mcp-fg);
    border-radius: 3px;
  }

  .size {
    flex: none;
    font-size: 11px;
    color: var(--dsw-alias-label-tertiary);
    font-variant-numeric: tabular-nums;
  }

  .hint {
    margin: 0;
    padding: 10px 8px;
    font-size: 12px;
    line-height: 18px;
    color: var(--dsw-alias-label-tertiary);
  }

  .create {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--chip-dir-fg);
  }

  .error {
    margin: 0;
    color: var(--dsw-alias-label-danger);
    font-size: 12px;
    line-height: 18px;
  }

  /* 底栏路径：等宽、可复制，过长省略。 */
  .path-chip {
    flex: 0 1 auto;
    min-width: 0;
    max-width: 320px;
    overflow: hidden;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--dsw-alias-label-tertiary);
    font-family: var(--ds-font-family-code);
    font-size: 11px;
    line-height: 18px;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: copy;
  }

  .spacer {
    flex: 1;
  }

</style>
