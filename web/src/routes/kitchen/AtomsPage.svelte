<script lang="ts">
  import Button from "@/lib/ui/button/Button.svelte";
  import Tag from "@/lib/ui/tag/Tag.svelte";
  import Pill from "@/lib/ui/pill/Pill.svelte";
  import Switch from "@/lib/ui/switch/Switch.svelte";
  import Checkbox from "@/lib/ui/checkbox/Checkbox.svelte";
  import Input from "@/lib/ui/input/Input.svelte";
  import SearchField from "@/lib/ui/search-field/SearchField.svelte";
  import SegmentedTabs from "@/lib/ui/segmented-tabs/SegmentedTabs.svelte";
  import InlineEditor from "@/lib/ui/inline-editor/InlineEditor.svelte";
  import StateDot from "@/lib/ui/state-dot/StateDot.svelte";
  import Icon from "@/lib/ui/icons/Icon.svelte";

  /** 原子层陈列：每个组件的全部变体与状态。 */

  const variants = ["primary", "ghost", "outline", "toolbar"] as const;
  const sizes = ["md", "sm"] as const;
  const tones = ["outline", "solid", "neutral", "quiet", "success", "info", "warning", "danger"] as const;
  const dotStates = ["done", "warning", "ongoing", "error", "idle"] as const;

  let switchOn = $state(true);
  let checkA = $state(true);
  let checkB = $state(false);
  let checkIndeterminate = $state(false);
  let text = $state("");
  let query = $state("会话");
  let tab = $state("a");
  let draft = $state("排队中的消息");

  const tabs = [
    { value: "a", label: "会话", id: "tab-a", panelId: "panel-a" },
    { value: "b", label: "轨迹", id: "tab-b", panelId: "panel-b" },
    { value: "c", label: "文件", id: "tab-c", panelId: "panel-c" },
  ];

  /** 区块标题。 */
  const section = "mb-12";
</script>

<div class="{section}">
  <h2 class="mb-2 text-[15px] font-medium">Button</h2>
  <p class="mb-5 text-[12px] text-label-tertiary">
    ui-primitives/Button · 4 变体 × 2 尺寸 × 默认 / 禁用
  </p>
  {#each sizes as size}
    <div class="mb-6">
      <div class="mb-2 text-[12px] text-label-tertiary">size = {size}</div>
      <div class="flex flex-wrap items-center gap-3">
        {#each variants as variant}
          <Button {variant} {size}>{variant}</Button>
          <Button {variant} {size} disabled>{variant} · 禁用</Button>
        {/each}
      </div>
    </div>
  {/each}
  <div class="flex flex-wrap items-center gap-3">
    <Button variant="primary">
      {#snippet icon()}
        <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
          <path d="M8 2v12M2 8h12" stroke="currentColor" stroke-width="1.5" fill="none" />
        </svg>
      {/snippet}
      带图标
    </Button>
    <Button variant="outline" size="sm">小号描边</Button>
  </div>
</div>

<div class="{section}">
  <h2 class="mb-2 text-[15px] font-medium">Tag</h2>
  <p class="mb-5 text-[12px] text-label-tertiary">ui-primitives/Tag · 8 档色调</p>
  <div class="flex flex-wrap items-center gap-2">
    {#each tones as tone}
      <Tag {tone}>{tone}</Tag>
    {/each}
  </div>
</div>

<div class="{section}">
  <h2 class="mb-2 text-[15px] font-medium">Pill</h2>
  <p class="mb-5 text-[12px] text-label-tertiary">ui-primitives/Pill · 静态 / 交互 / 选中 / 禁用</p>
  <div class="flex flex-wrap items-center gap-2">
    <Pill>静态</Pill>
    <Pill onclick={() => {}}>可点击</Pill>
    <Pill active onclick={() => {}}>选中</Pill>
    <Pill onclick={() => {}} disabled>禁用</Pill>
    <Pill onclick={() => {}}><Icon glyph="plus-outline" size={12} />带图标</Pill>
  </div>
</div>

<div class="{section}">
  <h2 class="mb-2 text-[15px] font-medium">Switch</h2>
  <p class="mb-5 text-[12px] text-label-tertiary">ui-primitives/Switch · 关 / 开 / 禁用</p>
  <div class="flex flex-wrap items-center gap-6">
    <Switch checked={false} label="关" onChange={() => {}} />
    <Switch checked={switchOn} label="开" onChange={(next) => (switchOn = next)} />
    <Switch checked={true} label="禁用" disabled onChange={() => {}} />
  </div>
</div>

<div class="{section}">
  <h2 class="mb-2 text-[15px] font-medium">Checkbox</h2>
  <p class="mb-5 text-[12px] text-label-tertiary">
    ui-primitives/Checkbox · 未选 / 选中 / 半选 / 禁用
  </p>
  <div class="flex flex-wrap items-center gap-6">
    <Checkbox checked={checkB} label="未选中" onChange={(next) => (checkB = next)} />
    <Checkbox checked={checkA} label="已选中" onChange={(next) => (checkA = next)} />
    <Checkbox checked={false} indeterminate label="半选" onChange={() => (checkIndeterminate = !checkIndeterminate)} />
    <Checkbox checked={true} label="禁用" disabled onChange={() => {}} />
  </div>
</div>

<div class="{section}">
  <h2 class="mb-2 text-[15px] font-medium">Input</h2>
  <p class="mb-5 text-[12px] text-label-tertiary">ui-primitives/Input · 空 / 有值 / 带图标</p>
  <div class="flex flex-wrap items-start gap-4">
    <Input placeholder="占位文案" bind:value={text} />
    <Input placeholder="带图标" bind:value={text}>
      {#snippet icon()}<Icon glyph="search-outline" size={16} />{/snippet}
    </Input>
  </div>
</div>

<div class="{section}">
  <h2 class="mb-2 text-[15px] font-medium">SearchField</h2>
  <p class="mb-5 text-[12px] text-label-tertiary">ui-primitives/SearchField · 有清除按钮</p>
  <div class="w-[320px]">
    <SearchField value={query} onChange={(next) => (query = next)} placeholder="搜索会话" clearLabel="清除" onClear={() => (query = "")} aria-label="搜索会话" />
  </div>
</div>

<div class="{section}">
  <h2 class="mb-2 text-[15px] font-medium">SegmentedTabs</h2>
  <p class="mb-5 text-[12px] text-label-tertiary">ui-primitives/SegmentedTabs · md / sm</p>
  <div class="flex flex-col gap-4">
    <div class="w-[420px]">
      <SegmentedTabs items={tabs} value={tab} onChange={(next) => (tab = next)} label="视图" />
    </div>
    <div class="w-[320px]">
      <SegmentedTabs items={tabs} value={tab} onChange={(next) => (tab = next)} label="视图" size="sm" />
    </div>
  </div>
</div>

<div class="{section}">
  <h2 class="mb-2 text-[15px] font-medium">InlineEditor</h2>
  <p class="mb-5 text-[12px] text-label-tertiary">ui-primitives/InlineEditor · 自适应高度</p>
  <div class="w-[420px]">
    <InlineEditor value={draft} label="草稿" onChange={(next) => (draft = next)} onSave={() => {}} onCancel={() => {}} />
  </div>
</div>

<div class="{section}">
  <h2 class="mb-2 text-[15px] font-medium">StateDot</h2>
  <p class="mb-5 text-[12px] text-label-tertiary">ui-primitives/StateDot · 5 状态 × dot / step 形态</p>
  <div class="flex flex-wrap items-center gap-8">
    {#each dotStates as state}
      <div class="flex items-center gap-2 text-[12px] text-label-secondary">
        <StateDot {state} />
        {state}
      </div>
    {/each}
  </div>
  <div class="mt-4 flex flex-wrap items-center gap-8">
    {#each dotStates as state}
      <div class="flex items-center gap-2 text-[12px] text-label-secondary">
        <StateDot {state} appearance="step" size={16} />
        {state} · step
      </div>
    {/each}
  </div>
</div>
