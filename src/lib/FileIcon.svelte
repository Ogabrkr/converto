<script lang="ts">
  import type { Category } from "./api";
  let { category, ext, size = 30 }: { category: Category | null; ext: string; size?: number } = $props();
  const label = $derived(ext.slice(0, 4).toUpperCase());
</script>

<!-- Página com canto dobrado e etiqueta na cor do tipo (como os ícones de arquivo do Windows). -->
<svg
  class="icon"
  width={size}
  height={Math.round(size * 1.2)}
  viewBox="0 0 30 36"
  style="--c: var(--c-{category ?? 'unknown'})"
  aria-hidden="true"
>
  <path class="page" d="M3.5 1.5h15.5l9.5 9.5v21.5a2 2 0 0 1-2 2h-23a2 2 0 0 1-2-2v-29a2 2 0 0 1 2-2Z" />
  <path class="fold" d="M19 1.5v7.5a2 2 0 0 0 2 2h7.5" />
  <rect class="tag" x="0" y="18" width={label.length > 3 ? 27 : 23} height="11" rx="2" />
  <text x={label.length > 3 ? 13.5 : 11.5} y="26.3" text-anchor="middle">{label}</text>
</svg>

<style>
  .icon { flex: none; overflow: visible; }
  .page { fill: var(--layer); stroke: color-mix(in srgb, var(--c) 45%, var(--stroke-strong)); stroke-width: 1.2; }
  .fold { fill: color-mix(in srgb, var(--c) 14%, var(--layer)); stroke: color-mix(in srgb, var(--c) 45%, var(--stroke-strong)); stroke-width: 1.2; stroke-linejoin: round; }
  .tag { fill: var(--c); }
  text { fill: #fff; font: 700 7.4px/1 var(--font); letter-spacing: 0.02em; }
  :global([data-theme="dark"]) text { fill: #15171d; }
</style>
