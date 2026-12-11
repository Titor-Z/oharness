<script lang="ts">
  import "./inline-editor.css";

  /**
   * 多行行内编辑器。规格见 ./inline-editor.spec.md（来源 ui-primitives/InlineEditor）。
   * 随内容增高到六行后滚动；Enter 保存、Shift+Enter 换行、IME 组合期不提交、Esc 取消。
   */
  interface Props {
    /** 当前草稿。 */
    value: string;
    /** 无障碍名称。 */
    label: string;
    /** 文本变化。 */
    onChange: (value: string) => void;
    /** 回车保存。 */
    onSave: () => void;
    /** Esc 取消。 */
    onCancel: () => void;
    /** 附加类名。 */
    class?: string;
  }

  let { value, label, onChange, onSave, onCancel, class: className }: Props = $props();

  let editor = $state<HTMLTextAreaElement | null>(null);

  // 高度跟随内容：先置 auto 再取 scrollHeight；宽度变化会重排，用 ResizeObserver 复算。
  $effect(() => {
    void value;
    const node = editor;
    if (node === null) return;
    const fit = (): void => {
      node.style.height = "auto";
      node.style.height = `${node.scrollHeight + node.offsetHeight - node.clientHeight}px`;
    };
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(node);
    node.focus();
    return () => observer.disconnect();
  });

  /** 回车保存、Esc 取消，IME 组合期不动。 */
  function onKeyDown(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      onCancel();
      return;
    }
    // keyCode 229 是部分引擎在组合期不发 isComposing 时的旧信号。
    const composing = event.isComposing || Reflect.get(event, "keyCode") === 229;
    if (event.key !== "Enter" || event.shiftKey || composing) return;
    event.preventDefault();
    onSave();
  }
</script>

<textarea
  bind:this={editor}
  rows="1"
  class={[
    "editor box-border flex-auto min-w-0 min-h-7 max-h-[127px] m-0 py-[3px] px-2",
    "border-[0.5px] border-border-l4 rounded-sm outline-none bg-bg-base text-label-primary",
    "overflow-y-auto resize-none focus:border-state-business-primary",
    className,
  ]
    .filter(Boolean)
    .join(" ")}
  aria-label={label}
  {value}
  oninput={(event) => onChange(event.currentTarget.value)}
  onkeydown={onKeyDown}
></textarea>
