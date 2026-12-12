<script lang="ts">
  import Icon from "@/lib/ui/icons/Icon.svelte";
  import type { IconGlyph } from "@/lib/ui/icons/artwork.ts";

  /**
   * Chip 色卡台：验收「情绪胶囊」的取值与四态。
   *
   * 亮暗两套并列展示，靠 `data-chip-theme` 在局部切换 `--chip-*` 变量，
   * 因此同一个页面里能同时看到两套色（色值唯一来源是 `styles/chips.css`）。
   */

  /** 一种 chip 的类型、情绪名与展示文案。 */
  interface ChipSpec {
    /** 对应的类后缀，与 `chips.css` 的 `.chip-*` 对齐。 */
    kind: "file" | "dir" | "command" | "skill" | "mcp" | "session";
    /** 情绪色的中文名。 */
    mood: string;
    /** 图标字形。 */
    glyph: IconGlyph;
    /** 示例标签。 */
    label: string;
  }

  const SPECS: ChipSpec[] = [
    { kind: "file", mood: "冷静蓝", glyph: "code-outline", label: "src/lib/app.ts" },
    { kind: "dir", mood: "薄荷", glyph: "folder-close", label: "docs/spec/" },
    { kind: "command", mood: "薰衣草", glyph: "plan-outline", label: "/compact" },
    { kind: "skill", mood: "蜜桃", glyph: "skill-outline", label: "/oharness-help" },
    { kind: "mcp", mood: "柠檬", glyph: "plugin-pinwheel-outline", label: "mcp__fs__read" },
    { kind: "session", mood: "樱花", glyph: "queue-outline", label: "左栏会话条数" },
  ];

  /** 两套主题的展示面。 */
  const THEMES = [
    { id: "light", title: "亮色", fill: "#ffffff" },
    { id: "dark", title: "暗色", fill: "#1b1b1d" },
  ];
</script>

<div class="mb-12">
  <h2 class="mb-2 text-[15px] font-medium">Chip 色卡</h2>
  <p class="mb-5 text-[12px] text-label-tertiary">
    styles/chips.css · 六种情绪色 × 亮/暗 × 默认 / 悬停 / 失效 / 选中 · 20px 高胶囊
  </p>

  <div class="grid grid-cols-2 gap-5">
    {#each THEMES as theme}
      <div>
        <div class="mb-2 text-[12px] text-label-tertiary">{theme.title}</div>
        <div
          class="rounded-md border border-border-l2 p-4"
          style={`background: ${theme.fill}`}
          data-chip-theme={theme.id}
        >
          <div class="flex flex-col gap-3">
            {#each SPECS as spec}
              <div class="flex items-center gap-2">
                <span class="w-[52px] shrink-0 text-[11px] text-label-tertiary">{spec.mood}</span>
                <span class="chip chip-{spec.kind}">
                  <Icon glyph={spec.glyph} size={12} />
                  <span class="chip-label">{spec.label}</span>
                </span>
                <span class="chip chip-{spec.kind} chip-invalid">
                  <Icon glyph={spec.glyph} size={12} />
                  <span class="chip-label">{spec.label}</span>
                </span>
              </div>
            {/each}
          </div>
          <div class="mt-4 text-[11px] text-label-tertiary">悬停任一枚胶囊看反馈</div>
        </div>
      </div>
    {/each}
  </div>

  <div class="mt-5">
    <div class="mb-2 text-[12px] text-label-tertiary">行内节奏（24px 行高内不顶开行距）</div>
    <div data-chip-theme="light" class="rounded-md border border-border-l2 bg-white p-4">
      <p class="m-0 text-[14px]/[24px] text-label-primary">
        看下
        <span class="chip chip-file">
          <Icon glyph="code-outline" size={12} />
          <span class="chip-label">src/lib/app.ts</span>
        </span>
        里
        <span class="chip chip-skill">
          <Icon glyph="skill-outline" size={12} />
          <span class="chip-label">/oharness-help</span>
        </span>
        和
        <span class="chip chip-dir">
          <Icon glyph="folder-close" size={12} />
          <span class="chip-label">docs/spec/</span>
        </span>
        这两处为什么不一致，顺便
        <span class="chip chip-command">
          <Icon glyph="plan-outline" size={12} />
          <span class="chip-label">/compact</span>
        </span>
        一下。
      </p>
    </div>
  </div>
</div>
