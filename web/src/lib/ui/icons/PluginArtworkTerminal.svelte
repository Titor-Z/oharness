<script lang="ts">
  /** dsh 的 plugin-artwork.tsx `PluginArtworkTerminal`：固定配色的终端提示符，原样复制。 */
  interface Props {
    size?: number;
  }

  let { size = 36 }: Props = $props();
</script>

<svg width={size} height={size} viewBox="0 0 36 36" fill="none">
  <path d="M10 11L16.606 17.606C16.6841 17.6841 16.6841 17.8107 16.606 17.8888L10 24.4948" stroke="#679EFE" stroke-width="3.5" />
  <path d="M20.1211 24.4946H26.8685" stroke="#679EFE" stroke-width="3.5" />
</svg>
