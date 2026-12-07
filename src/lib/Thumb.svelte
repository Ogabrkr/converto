<script lang="ts">
  import { t } from "./i18n.svelte";
  import { onMount } from "svelte";
  import { blobUrl } from "./api";

  /** Miniatura que só é gerada quando aparece na tela. */
  let { load, ratio = 1.414, rotate = 0, alt = "" }: { load: () => Promise<ArrayBuffer>; ratio?: number; rotate?: number; alt?: string } = $props();

  let el: HTMLDivElement;
  let url = $state<string | null>(null);
  let failed = $state(false);

  onMount(() => {
    const io = new IntersectionObserver((es) => {
      if (es.some((e) => e.isIntersecting)) {
        io.disconnect();
        load().then((b) => (url = blobUrl(b))).catch(() => (failed = true));
      }
    }, { rootMargin: "200px" });
    io.observe(el);
    return () => {
      io.disconnect();
      if (url) URL.revokeObjectURL(url);
    };
  });

  const turned = $derived(((rotate % 360) + 360) % 360);
  const sideways = $derived(turned === 90 || turned === 270);
</script>

<div class="thumb" bind:this={el} style="aspect-ratio: {sideways ? ratio : 1 / ratio}">
  {#if url}
    <img src={url} {alt} draggable="false" style="transform: rotate({turned}deg); {sideways ? `width:${100 / ratio}%; max-width:none; max-height:none;` : ''}" />
  {:else if failed}
    <span class="faint">{t("sem prévia")}</span>
  {/if}
</div>

<style>
  .thumb { width: 100%; display: grid; place-items: center; background: #fff; border-radius: 2px; overflow: hidden; box-shadow: 0 0 0 1px var(--stroke), var(--shadow); }
  img { max-width: 100%; max-height: 100%; display: block; transition: transform 0.2s var(--ease-out); }
  .faint { font-size: 11px; }
</style>
