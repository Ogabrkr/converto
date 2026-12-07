<script lang="ts">
  /** Marca do Converto: uma folha atravessada pela linha que converte. */
  let { size = 16 }: { size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 32 32" aria-hidden="true">
  <path d="M8 3h11l7 7v17a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z" fill="var(--acc)" />
  <path d="M19 3v5a2 2 0 0 0 2 2h5" fill="color-mix(in srgb, var(--acc) 55%, white)" />
  <rect x="2" y="17" width="28" height="2.6" rx="1.3" fill="var(--acc-text)" />
  <rect x="2" y="17" width="28" height="2.6" rx="1.3" fill="none" stroke="var(--acc)" stroke-width="1" />
</svg>
