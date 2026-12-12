<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import Modal from "@/lib/ui/modal/Modal.svelte";
  import { WorkspacesClient, type BrowseResult } from "@/lib/api/workspacesClient";

  /**
   * 目录浏览器，仿系统文件选择器。
   *
   * 浏览器里拿不到 `file://` 路径列表，所以目录枚举走后端 `GET /api/fs/list`：
   * 看到的是运行 `oharness-serve` 那台机器的文件系统（本机即本机）。
   */
  interface Props {
    /** 取消并关闭。 */
    onCancel: () => void;
    /** 选定目录；带上显示名（默认目录名）。 */
    onPick: (path: string, name: string) => void;
  }

  let { onCancel, onPick }: Props = $props();

  const client = new WorkspacesClient();

  /** 当前一层。 */
  let listing = $state<BrowseResult | null>(null);
  /** 地址栏里的路径（可手输）。 */
  let pathInput = $state("");
  /** 选中的子目录。 */
  let selected = $state<string | null>(null);
  /** 错误文案。 */
  let error = $state<string | null>(null);
  /** 新目录输入框是否展开。 */
  let creating = $state(false);
  /** 新目录名。 */
  let newName = $state("");

  /** 目录名：取路径最后一段。 */
  function leafName(path: string): string {
    const parts = path.split("/").filter((item) => item !== "");
    return parts.at(-1) ?? "/";
  }

  /**
   * 进入某一层。
   * @param path 目标目录；省略时用地址栏里的值。
   */
  async function open(path?: string): Promise<void> {
    try {
      const result = await client.browse(path ?? pathInput);
      listing = result;
      pathInput = result.path;
      selected = null;
      error = null;
    } catch (caught) {
      error = caught instanceof Error ? caught.message : String(caught);
    }
  }

  /** 建一个子目录，然后进到里面。 */
  async function create(): Promise<void> {
    if (listing === null || newName.trim() === "") return;
    try {
      const created = await client.mkdir(listing.path, newName.trim());
      creating = false;
      newName = "";
      await open(created.path);
    } catch (caught) {
      error = caught instanceof Error ? caught.message : String(caught);
    }
  }

  /** 确认：「选中子目录」优先，否则用当前目录。 */
  function confirm(): void {
    const path = selected ?? listing?.path;
    if (path === undefined) return;
    onPick(path, leafName(path));
  }

  $effect(() => {
    void open();
  });
</script>

<Modal width="min(520px, 100%)" labelledBy="directory-dialog-title" onClose={onCancel}>
  {#snippet title()}
    选择工作目录
  {/snippet}

  <div class="picker">
    <div class="bar">
      <button type="button" class="icon" aria-label="主目录" onclick={() => void open("~")}>
        <Icon glyph="folder-open-outline" size={14} />
      </button>
      <button
        type="button"
        class="icon"
        aria-label="上一级"
        disabled={listing?.parent === null || listing === null}
        onclick={() => void open(listing?.parent ?? undefined)}
      >
        <Icon glyph="chevron-up-outline" size={14} />
      </button>
      <input
        class="path"
        aria-label="目录路径"
        bind:value={pathInput}
        onkeydown={(event) => {
          if (event.key === "Enter") void open();
        }}
      />
    </div>

    <div class="list" role="listbox" aria-label="子目录">
      {#each listing?.dirs ?? [] as dir (dir.path)}
        <button
          type="button"
          class="dir"
          class:active={selected === dir.path}
          role="option"
          aria-selected={selected === dir.path}
          ondblclick={() => void open(dir.path)}
          onclick={() => (selected = dir.path)}
        >
          <Icon glyph="folder-close" size={14} />
          <span class="dir-name">{dir.name}</span>
        </button>
      {/each}
      {#if listing !== null && listing.dirs.length === 0}
        <p class="empty">这个目录下没有子文件夹</p>
      {/if}
    </div>

    {#if creating}
      <div class="bar">
        <input
          class="path"
          aria-label="新文件夹名"
          placeholder="新文件夹名"
          bind:value={newName}
          onkeydown={(event) => {
            if (event.key === "Enter") void create();
          }}
        />
        <button type="button" class="ghost" onclick={() => void create()}>创建</button>
      </div>
    {/if}

    {#if error !== null}
      <p class="error" role="status">{error}</p>
    {/if}
  </div>

  {#snippet footer()}
    <button type="button" class="ghost" onclick={() => (creating = !creating)}>新建文件夹</button>
    <span class="spacer"></span>
    <button type="button" class="ghost" onclick={onCancel}>取消</button>
    <button type="button" class="primary" onclick={confirm}>选择此文件夹</button>
  {/snippet}
</Modal>

<style>
  .picker {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 460px;
  }

  .bar {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .path {
    flex: 1;
    min-width: 0;
    height: 30px;
    padding: 0 8px;
    border: 0.5px solid var(--dsw-alias-line-l1);
    border-radius: var(--dsw-radius-md);
    background: transparent;
    color: var(--dsw-alias-label-primary);
    font-size: 12px;
    line-height: 18px;
    font-family: inherit;
  }

  .icon {
    display: grid;
    place-items: center;
    flex: none;
    width: 30px;
    height: 30px;
    border: 0;
    border-radius: var(--dsw-radius-md);
    background: transparent;
    color: var(--dsw-alias-label-secondary);
    cursor: pointer;
  }

  .icon:hover:not(:disabled) {
    background: var(--dsw-alias-interactive-bg-hover);
  }

  .icon:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .list {
    height: 260px;
    overflow-y: auto;
    padding: 2px;
    border-radius: var(--dsw-radius-md);
  }

  .dir {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    min-height: 30px;
    padding: 5px 8px;
    border: 0;
    border-radius: var(--dsw-radius-md);
    background: transparent;
    color: var(--dsw-alias-label-primary);
    font-size: 13px;
    line-height: 20px;
    text-align: left;
    cursor: pointer;
  }

  .dir.active {
    background: var(--dsw-alias-interactive-bg-hover);
  }

  .dir-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .empty {
    padding: 8px;
    color: var(--dsw-alias-label-tertiary);
    font-size: 12px;
    line-height: 18px;
  }

  .error {
    color: var(--dsw-alias-label-danger);
    font-size: 12px;
    line-height: 18px;
  }

  .spacer {
    flex: 1;
  }

  .ghost,
  .primary {
    height: 30px;
    padding: 0 12px;
    border-radius: var(--dsw-radius-md);
    font-size: 13px;
    line-height: 20px;
    cursor: pointer;
  }

  .ghost {
    border: 0.5px solid var(--dsw-alias-line-l1);
    background: transparent;
    color: var(--dsw-alias-label-primary);
  }

  .primary {
    border: 0;
    background: var(--dsw-alias-button-primary-fill);
    color: var(--dsw-alias-label-primary-invert);
  }
</style>
