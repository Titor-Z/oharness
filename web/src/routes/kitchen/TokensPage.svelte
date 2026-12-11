<script lang="ts">
  import { COLOR_TOKENS, RADIUS_TOKENS, SHADOW_TOKENS } from "@/styles/tokens.generated.ts";

  /**
   * 令牌陈列页：颜色、圆角、阴影、字体、动效曲线。
   * 这是验收地基的页面——任何一项与 dsh 不一致，后面的组件都不可能对。
   */

  /** 按前缀把颜色令牌分组，便于逐组比对。 */
  function group(name: string): string {
    return name.split("-")[0] ?? "其他";
  }

  const colorGroups = COLORS_BY_PREFIX();

  /** 把颜色令牌按前缀聚合成组。 */
  function COLORS_BY_PREFIX(): Array<{ prefix: string; names: string[] }> {
    const map = new Map<string, string[]>();
    for (const name of COLOR_TOKENS) {
      const key = group(name);
      const bucket = map.get(key);
      if (bucket === undefined) map.set(key, [name]);
      else bucket.push(name);
    }
    return [...map.entries()].map(([prefix, names]) => ({ prefix, names }));
  }
</script>

<main class="mx-auto max-w-[1100px] px-8 py-10 font-sans text-label-primary">
  <h1 class="mb-2 text-[22px] font-semibold">令牌</h1>
  <p class="mb-8 text-[13px] text-label-secondary">
    全部取自 dsh 的 design-platform.css / base.css，值未做任何修改。
  </p>

  <section class="mb-10">
    <h2 class="mb-4 text-[15px] font-medium">颜色（{COLOR_TOKENS.length}）</h2>
    {#each colorGroups as group}
      <div class="mb-5">
        <div class="mb-2 text-[12px] text-label-tertiary">{group.prefix}</div>
        <div class="flex flex-wrap gap-2">
          {#each group.names as name}
            <div class="w-[150px]">
              <div
                class="h-10 rounded-sm border border-border-l2"
                style={`background: var(--dsw-alias-${name})`}
              ></div>
              <div class="mt-1 truncate text-[11px] text-label-tertiary" title={name}>{name}</div>
            </div>
          {/each}
        </div>
      </div>
    {/each}
  </section>

  <section class="mb-10">
    <h2 class="mb-4 text-[15px] font-medium">圆角（{RADIUS_TOKENS.length}）</h2>
    <div class="flex flex-wrap gap-4">
      {#each RADIUS_TOKENS as name}
        <div class="text-center">
          <div
            class="h-16 w-24 border border-border-l2 bg-bg-layer-2"
            style={`border-radius: var(--dsw-radius-${name})`}
          ></div>
          <div class="mt-1 text-[11px] text-label-tertiary">{name}</div>
        </div>
      {/each}
    </div>
  </section>

  <section class="mb-10">
    <h2 class="mb-4 text-[15px] font-medium">阴影（{SHADOW_TOKENS.length}）</h2>
    <div class="flex flex-wrap gap-6">
      {#each SHADOW_TOKENS as name}
        <div class="text-center">
          <div
            class="h-16 w-28 rounded-md bg-bg-layer-2"
            style={`box-shadow: var(--${name})`}
          ></div>
          <div class="mt-2 text-[11px] text-label-tertiary">{name}</div>
        </div>
      {/each}
    </div>
  </section>

  <section class="mb-10">
    <h2 class="mb-4 text-[15px] font-medium">字体与动效</h2>
    <div class="space-y-3">
      <div class="font-sans text-[18px]">正文 sans · OHarness 界面字体</div>
      <div class="font-brand text-[18px]">Brand · Montserrat</div>
      <div class="font-mono text-[14px]">mono · const value = 1;</div>
      <div class="flex items-center gap-3 text-[12px] text-label-secondary">
        <span>ease-ds</span>
        <div class="h-2 w-24 rounded-xs bg-bg-layer-3 transition-[width] duration-200 ease-ds hover:w-48"></div>
      </div>
    </div>
  </section>
</main>
