import { CHIP_GLYPHS, type Chip } from "@/lib/composer/chipMeta";
import { iconSymbolId } from "@/lib/ui/icons/artwork.ts";

/**
 * 编辑器文档模型：一串「文本」与「原子 chip」。
 *
 * DOM 只是这份模型的渲染结果，发送态由 `serialize()` 单向给出，
 * 因此 `parseCommand`、技能展开等下游逻辑完全不必知道 chip 的存在。
 */

/** 文档里的一段。 */
export type DocNode =
  | { type: "text"; value: string }
  | { type: "chip"; chip: Chip };

/** chip 元素上的标记属性：`data-chip` 为空值，序列化文本放 `data-text`。 */
export const CHIP_SELECTOR = "[data-chip]";

/**
 * 从 DOM 读出文档模型。
 *
 * 容忍浏览器塞进来的 `<div>` / `<p>` / `<b>`：只有文本、chip 与 `<br>` 被保留，
 * 段落边界折成换行。因此粘贴富文本后重新渲染即得到受控结构。
 * @param root 编辑器根元素。
 */
export function readNodes(root: HTMLElement): DocNode[] {
  const nodes: DocNode[] = [];
  // 删光内容后浏览器会留下一个裸 `<br>` 撑高，它不是换行，是空文档标记。
  const content = [...root.childNodes].filter((node) => {
    if (node.nodeType !== Node.ELEMENT_NODE) return true;
    return !(node as HTMLElement).hasAttribute("data-eol");
  });
  const only = content[0];
  if (content.length === 1 && only !== undefined && only.nodeName === "BR") return [];
  /** 末尾那个换行是否由块级元素（浏览器自插的 `<div>`）补出来。 */
  let blockBreak = false;
  const pushText = (value: string): void => {
    if (value === "") return;
    blockBreak = false;
    const last = nodes[nodes.length - 1];
    if (last?.type === "text") last.value += value;
    else nodes.push({ type: "text", value });
  };
  const pushBreak = (fromBlock: boolean): void => {
    pushText("\n");
    blockBreak = fromBlock;
  };
  const visit = (node: Node): void => {
    if (node.nodeType === Node.TEXT_NODE) {
      pushText((node as Text).data.replace(/\u00a0/g, " "));
      return;
    }
    if (node.nodeType !== Node.ELEMENT_NODE) return;
    const element = node as HTMLElement;
    const text = element.getAttribute("data-text");
    if (text !== null) {
      nodes.push({
        type: "chip",
        chip: {
          kind: (element.getAttribute("data-chip") ?? "file") as Chip["kind"],
          text,
          label: element.getAttribute("data-label") ?? text,
        },
      });
      return;
    }
    if (element.tagName === "BR") {
      // 末行哨兵只给光标一个落点，不属于文档模型。
      if (element.hasAttribute("data-eol")) return;
      pushBreak(false);
      return;
    }
    const block = element.tagName === "DIV" || element.tagName === "P";
    for (const child of element.childNodes) visit(child);
    if (block) pushBreak(true);
  };
  for (const child of root.childNodes) visit(child);
  // 块级元素会在末尾补一个换行（它的内容本来就不以换行结束），收尾时去掉。
  while (blockBreak && nodes.length > 0) {
    const last = nodes[nodes.length - 1];
    if (last === undefined || last.type !== "text") break;
    const value = last.value.endsWith("\n") ? last.value.slice(0, -1) : null;
    if (value === null) break;
    if (value === "") nodes.pop();
    else last.value = value;
    break;
  }
  return nodes;
}

/**
 * 序列化成发送态文本。
 * @param nodes 文档模型。
 */
export function serialize(nodes: DocNode[]): string {
  return nodes
    .map((node) => (node.type === "text" ? node.value : node.chip.text))
    .join("");
}

/**
 * 取文档里所有 chip，按出现顺序。
 * @param nodes 文档模型。
 */
export function chipsOf(nodes: DocNode[]): Chip[] {
  return nodes.flatMap((node) => (node.type === "chip" ? [node.chip] : []));
}

/**
 * 造一枚 chip 的 DOM。结构与 `ChipNode.svelte` 一致，样式来自 `styles/chips.css`。
 * @param chip chip 数据。
 */
export function createChipElement(chip: Chip): HTMLSpanElement {
  const element = document.createElement("span");
  element.className = `chip chip-${chip.kind}`;
  element.setAttribute("contenteditable", "false");
  element.setAttribute("data-chip", chip.kind);
  element.setAttribute("data-text", chip.text);
  element.setAttribute("data-label", chip.label);
  element.setAttribute("title", chip.label);

  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("width", "12");
  svg.setAttribute("height", "12");
  svg.setAttribute("aria-hidden", "true");
  const use = document.createElementNS("http://www.w3.org/2000/svg", "use");
  use.setAttribute("href", `#${iconSymbolId(CHIP_GLYPHS[chip.kind], "regular")}`);
  svg.append(use);

  const label = document.createElement("span");
  label.className = "chip-label";
  label.textContent = chip.label;
  element.append(svg, label);
  return element;
}

/**
 * 按文档模型重画编辑器内容。
 * @param root 编辑器根元素。
 * @param nodes 文档模型。
 */
export function renderNodes(root: HTMLElement, nodes: DocNode[]): void {
  const fragment = document.createDocumentFragment();
  let tailBreak = false;
  for (const node of nodes) {
    if (node.type === "chip") {
      fragment.append(createChipElement(node.chip));
      tailBreak = false;
      continue;
    }
    // 换行渲染成 `<br>`：文本里的 `\n` 在块尾不产生新行，光标会没有地方停。
    node.value.split("\n").forEach((part, index) => {
      if (index > 0) fragment.append(document.createElement("br"));
      if (part !== "") fragment.append(document.createTextNode(part));
    });
    tailBreak = node.value.endsWith("\n");
  }
  // 末尾是换行时补一个哨兵 `<br>`，空的末行才有行盒可以放光标。
  if (tailBreak) {
    const sentinel = document.createElement("br");
    sentinel.setAttribute("data-eol", "");
    fragment.append(sentinel);
  }
  root.replaceChildren(fragment);
}

/**
 * 在文档模型里把 `[start, end)` 换成新内容（文本或 chip）。
 * @param nodes 原文档模型。
 * @param start 起点（序列化文本偏移）。
 * @param end 终点。
 * @param insert 替换内容。
 * @returns 新文档模型。
 */
export function replaceRange(
  nodes: DocNode[],
  start: number,
  end: number,
  insert: Array<{ type: "text"; value: string } | { type: "chip"; chip: Chip }>,
): DocNode[] {
  const result: DocNode[] = [];
  let cursor = 0;
  let placed = false;
  const pushText = (value: string): void => {
    if (value === "") return;
    const last = result[result.length - 1];
    if (last?.type === "text") last.value += value;
    else result.push({ type: "text", value });
  };
  const place = (): void => {
    if (placed) return;
    placed = true;
    for (const item of insert) {
      if (item.type === "text") pushText(item.value);
      else result.push(item);
    }
  };
  for (const node of nodes) {
    const length = node.type === "text" ? node.value.length : node.chip.text.length;
    const from = cursor;
    const to = cursor + length;
    cursor = to;
    // 到达起点就先插入，保证 chip 或文本落在原位置。
    if (start <= from) place();
    if (node.type === "chip") {
      const hit = to > start && from < end;
      if (!hit) result.push(node);
      continue;
    }
    const head = node.value.slice(0, Math.max(0, Math.min(length, start - from)));
    const tail = node.value.slice(Math.max(0, Math.min(length, end - from)));
    pushText(head);
    if (from <= start && start < to) place();
    pushText(tail);
  }
  place();
  return result;
}

/**
 * 插入内容时若起点落在 chip 内部，向外吸附到 chip 边界，避免切碎 chip。
 * @param nodes 文档模型。
 * @param offset 目标偏移。
 * @param mode 吸附方向：`before` 往前、`after` 往后。
 */
export function snapOffset(nodes: DocNode[], offset: number, mode: "before" | "after"): number {
  let cursor = 0;
  for (const node of nodes) {
    const length = node.type === "text" ? node.value.length : node.chip.text.length;
    const to = cursor + length;
    if (offset > cursor && offset < to) return mode === "before" ? cursor : to;
    cursor = to;
  }
  return offset;
}

/**
 * 光标在序列化文本里的偏移。
 * @param root 编辑器根元素。
 */
export function caretOffset(root: HTMLElement): number {
  const selection = window.getSelection();
  if (selection === null || selection.rangeCount === 0) return serialize(readNodes(root)).length;
  const range = selection.getRangeAt(0);
  if (!root.contains(range.startContainer)) return serialize(readNodes(root)).length;
  const probe = document.createRange();
  probe.selectNodeContents(root);
  probe.setEnd(range.startContainer, range.startOffset);
  const holder = document.createElement("div");
  holder.append(probe.cloneContents());
  return serialize(readNodes(holder)).length;
}

/**
 * 把光标放到序列化文本的某个偏移；落在 chip 内部时吸到 chip 之前。
 * @param root 编辑器根元素。
 * @param offset 目标偏移。
 */
export function setCaret(root: HTMLElement, offset: number): void {
  const selection = window.getSelection();
  if (selection === null) return;
  const range = document.createRange();
  let cursor = 0;
  const walk = (node: Node): boolean => {
    if (node.nodeType === Node.TEXT_NODE) {
      const text = node as Text;
      if (cursor + text.data.length >= offset) {
        range.setStart(text, Math.max(0, offset - cursor));
        range.collapse(true);
        return true;
      }
      cursor += text.data.length;
      return false;
    }
    if (node.nodeType !== Node.ELEMENT_NODE) return false;
    const element = node as HTMLElement;
    if (element.tagName === "BR") {
      // 换行也是一个字符，占偏移 1；落在它之前就把光标放在它前面。
      if (offset <= cursor) {
        range.setStartBefore(element);
        range.collapse(true);
        return true;
      }
      cursor += 1;
      return false;
    }
    if (element.hasAttribute("data-chip")) {
      const length = (element.getAttribute("data-text") ?? "").length;
      if (cursor + length >= offset) {
        range.setStartAfter(element);
        range.collapse(true);
        return true;
      }
      cursor += length;
      return false;
    }
    for (const child of element.childNodes) if (walk(child)) return true;
    return false;
  };
  let placed = false;
  for (const child of root.childNodes) if (walk(child)) { placed = true; break; }
  if (!placed) {
    const tail = root.lastChild;
    if (tail !== null && tail.nodeType === Node.ELEMENT_NODE) {
      const element = tail as HTMLElement;
      // 末尾哨兵：光标停在它前面（也就是空末行的行首），而不是跑到哨兵后面。
      if (element.hasAttribute("data-eol")) {
        range.setStartBefore(element);
        range.collapse(true);
        selection.removeAllRanges();
        selection.addRange(range);
        return;
      }
    }
    // 空文档落到开头，其余落到末尾。
    range.selectNodeContents(root);
    range.collapse(tail === null);
  }
  selection.removeAllRanges();
  selection.addRange(range);
}

/**
 * DOM 是否已经出现受控结构之外的节点（浏览器插的段落、格式标签等）。
 * @param root 编辑器根元素。
 */
export function dirtyStructure(root: HTMLElement): boolean {
  for (const node of root.childNodes) {
    if (node.nodeType === Node.TEXT_NODE) continue;
    if (node.nodeType !== Node.ELEMENT_NODE) return true;
    const element = node as HTMLElement;
    if (element.hasAttribute("data-chip")) continue;
    // 换行（含末行哨兵）是受控结构。
    if (element.tagName === "BR") continue;
    return true;
  }
  return false;
}
