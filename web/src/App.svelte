<script lang="ts">
  import Shell from "./lib/pages/Shell.svelte";
  import TokensPage from "./routes/kitchen/TokensPage.svelte";
  import AtomsPage from "./routes/kitchen/AtomsPage.svelte";
  import ChipPalettePage from "./routes/kitchen/ChipPalettePage.svelte";

  /**
   * 入口：默认渲染主界面；`#kitchen` 打开组件陈列页（验收用）。
   */
  let hash = $state(window.location.hash);

  $effect(() => {
    const onHash = (): void => {
      hash = window.location.hash;
    };
    window.addEventListener("hashchange", onHash);
    return () => window.removeEventListener("hashchange", onHash);
  });
</script>

{#if hash === "#kitchen"}
  <div class="min-h-full bg-surface">
    <TokensPage />
    <div class="mx-auto max-w-[1100px] px-8">
      <ChipPalettePage />
      <AtomsPage />
    </div>
  </div>
{:else}
  <Shell />
{/if}
