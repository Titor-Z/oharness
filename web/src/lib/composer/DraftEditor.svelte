<script lang="ts">
  import type { Chip } from "@/lib/composer/chipMeta";
  import {
    caretOffset,
    dirtyStructure,
    readNodes,
    renderNodes,
    replaceRange,
    serialize,
    setCaret,
    type DocNode,
  } from "@/lib/composer/document";

  /**
   * 自研输入面：带原子 chip 的纯文本编辑区。
   *
   * 边界（见 `docs/spec/composer-input.md`）：根下只允许文本、chip 与浏览器原生换行；
   * 不实现任何格式。键入交给浏览器（中文输入法不受干扰），
   * 只在结构跑偏（粘贴富文本、自动插段落）时按文档模型重画。
   */
  interface Props {
    /** 占位文案。 */
    placeholder?: string;
    /** 草稿变化。 */
    onDraft?: (text: string) => void;
    /** 草稿与光标变化，菜单据此计算触发。 */
    onCaret?: (info: { text: string; caret: number }) => void;
    /** 键盘事件转发给宿主的菜单与发送逻辑。 */
    onKey?: (event: KeyboardEvent) => void;
  }

  let { placeholder = "", onDraft, onCaret, onKey }: Props = $props();

  /** 编辑器根元素。 */
  let root = $state<HTMLDivElement | null>(null);
  /** 输入法是否正在组字。 */
  let composing = false;
  /**
   * 历史：每发生一次改动追加一份「改动后」快照，撤销就是回退一格。
   * 只记改动后状态，撤销落到的正是上一次改动后的样子。
   */
  let history: Array<{ nodes: DocNode[]; caret: number }> = [{ nodes: [], caret: 0 }];
  /** 当前所处的历史位置。 */
  let historyIndex = 0;
  /** 是否为空，供占位符样式用。 */
  let empty = $state(true);

  /** 当前文档模型。 */
  function nodes(): DocNode[] {
    return root === null ? [] : readNodes(root);
  }

  /**
   * 读当前草稿文本。
   * @returns 序列化文本。
   */
  export function readText(): string {
    return serialize(nodes());
  }

  /**
   * 读草稿的结构化形态，供发送与气泡渲染。
   */
  export function readDocument(): { text: string; chips: Chip[] } {
    const list = nodes();
    return {
      text: serialize(list),
      chips: list.flatMap((node) => (node.type === "chip" ? [node.chip] : [])),
    };
  }

  /**
   * 记录一次改动后的状态，并丢掉重做分支。
   * @param list 改动后的文档模型。
   * @param caret 改动后的光标偏移。
   */
  function record(list: DocNode[], caret: number): void {
    history = history.slice(0, historyIndex + 1);
    history.push({ nodes: list, caret });
    if (history.length > 50) history.shift();
    historyIndex = history.length - 1;
  }

  /**
   * 写回文档模型并放好光标。
   * @param next 新文档模型。
   * @param caret 目标光标偏移。
   */
  /**
   * 写回文档模型、放好光标并记一笔历史。
   * @param next 新文档模型。
   * @param caret 目标光标偏移。
   * @param remember 是否记入历史（撤销/重做时不再记）。
   */
  function apply(next: DocNode[], caret: number, remember = true): void {
    if (root === null) return;
    renderNodes(root, next);
    root.focus();
    setCaret(root, caret);
    if (remember) record(next, caret);
    publish();
  }

  /**
   * 同步状态给宿主。
   *
   * 空态按「去掉空白」判：删光内容后浏览器会留下一个 `<br>` 撑高（它读回来是一个换行），
   * 按字面判断就会把占位符永久藏掉。
   */
  function publish(): void {
    if (root === null) return;
    const text = serialize(readNodes(root));
    empty = text.trim() === "";
    onDraft?.(text);
    onCaret?.({ text, caret: caretOffset(root) });
  }

  /**
   * 用文本替换一段区间（`/` 补全、普通文本插入都用它）。
   * @param start 起点偏移。
   * @param end 终点偏移。
   * @param text 替换文本。
   */
  export function replaceText(start: number, end: number, text: string): void {
    const next = replaceRange(nodes(), start, end, [{ type: "text", value: text }]);
    apply(next, start + text.length);
  }

  /**
   * 用 chip 替换一段区间，并在后面补一个空格。
   * @param chip chip 数据。
   * @param start 起点偏移。
   * @param end 终点偏移。
   */
  export function insertChip(chip: Chip, start: number, end: number): void {
    const next = replaceRange(nodes(), start, end, [
      { type: "chip", chip },
      { type: "text", value: " " },
    ]);
    apply(next, start + chip.text.length + 1);
  }

  /**
   * 在光标处插入纯文本（Shift+Enter 的换行）。
   * @param text 文本。
   */
  export function insertText(text: string): void {
    if (root === null) return;
    const start = caretOffset(root);
    const next = replaceRange(nodes(), start, start, [{ type: "text", value: text }]);
    apply(next, start + text.length);
  }

  /**
   * 把光标放到偏移处。
   * @param offset 偏移。
   */
  export function focusAt(offset: number): void {
    if (root === null) return;
    root.focus();
    setCaret(root, offset);
  }

  /** 聚焦并把光标放到末尾。 */
  export function focus(): void {
    if (root === null) return;
    root.focus();
    setCaret(root, serialize(nodes()).length);
  }

  /**
   * 清空草稿。
   *
   * 不回调宿主：调用方（执行完指令、发送完消息）自己已经把状态归零，
   * 若这里再回调一次会把刚弹出来的提示（如 `/help` 的指令表）当场抹掉。
   */
  export function clear(): void {
    if (root === null) return;
    history = [{ nodes: [], caret: 0 }];
    historyIndex = 0;
    root.replaceChildren();
    empty = true;
  }

  /** 撤销一格。 */
  export function undo(): void {
    if (historyIndex <= 0) return;
    historyIndex -= 1;
    const snapshot = history[historyIndex];
    if (snapshot !== undefined) apply(snapshot.nodes, snapshot.caret, false);
  }

  /** 重做一格。 */
  export function redo(): void {
    if (historyIndex >= history.length - 1) return;
    historyIndex += 1;
    const snapshot = history[historyIndex];
    if (snapshot !== undefined) apply(snapshot.nodes, snapshot.caret, false);
  }

  /** 拦掉段落与格式类输入：换行统一成文本里的 `\n`。 */
  function onBeforeInput(event: InputEvent): void {
    const type = event.inputType;
    if (type.startsWith("format")) {
      event.preventDefault();
      return;
    }
    if (type === "insertParagraph" || type === "insertLineBreak") {
      event.preventDefault();
      insertText("\n");
    }
  }

  /** 粘贴一律转纯文本。 */
  function onPaste(event: ClipboardEvent): void {
    event.preventDefault();
    const text = event.clipboardData?.getData("text/plain") ?? "";
    if (text !== "") insertText(text);
  }

  /** 键入后同步：结构跑偏时按文档模型重画，否则原样保留浏览器的编辑结果。 */
  function onInput(): void {
    if (composing || root === null) return;
    if (dirtyStructure(root)) {
      const caret = caretOffset(root);
      renderNodes(root, readNodes(root));
      root.focus();
      setCaret(root, caret);
    }
    record(readNodes(root), caretOffset(root));
    publish();
  }

  /** 组字开始：期间不读不写 DOM。 */
  function onCompositionStart(): void {
    composing = true;
  }

  /** 组字结束：一次性同步。 */
  function onCompositionEnd(): void {
    composing = false;
    onInput();
  }
</script>

<div
  class="draft"
  bind:this={root}
  contenteditable="true"
  role="textbox"
  tabindex="0"
  aria-multiline="true"
  aria-label="消息输入"
  data-empty={empty}
  data-placeholder={placeholder}
  onbeforeinput={onBeforeInput}
  onpaste={onPaste}
  oninput={onInput}
  oncompositionstart={onCompositionStart}
  oncompositionend={onCompositionEnd}
  onkeydown={(event) => onKey?.(event)}
  onblur={() => {
    composing = false;
  }}
></div>

<style>
  /* 尺寸照 dsh `InputBar.module.css` 的 `.input`：4px 上内边距、左 14、右 8。 */
  .draft {
    position: relative;
    box-sizing: border-box;
    min-height: 52px;
    padding: 4px 8px 0 14px;
    outline: none;
    color: var(--dsw-alias-label-primary);
    caret-color: var(--dsw-alias-state-business-primary);
    font-size: var(--dsh-content-font-size, 14px);
    line-height: 24px;
    white-space: pre-wrap;
    word-break: break-word;
    overflow-wrap: anywhere;
  }

  /*
   * 占位符：contenteditable 没有 placeholder 属性，用空态标记挂伪元素。
   * 必须绝对定位：留在行内流里的话，光标会被它推到它后面（空框聚焦时光标不在最左）。
   * 绝对定位的包含块是内边距盒，因此用与正文相同的内边距对齐首行。
   */
  .draft[data-empty="true"]::before {
    content: attr(data-placeholder);
    position: absolute;
    inset: 0;
    padding: 4px 8px 0 14px;
    color: var(--dsw-alias-label-caption);
    pointer-events: none;
    white-space: pre-wrap;
  }
</style>
