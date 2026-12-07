<script lang="ts">
  import { t } from "./i18n.svelte";
  import { onMount } from "svelte";

  /** Desenhar a assinatura com o mouse, caneta ou dedo. Devolve um PNG com fundo transparente. */
  let { onuse, onclose }: { onuse: (png: Uint8Array, url: string, ratio: number) => void; onclose: () => void } = $props();

  let canvas: HTMLCanvasElement;
  let ctx: CanvasRenderingContext2D;
  let drawing = false;
  let empty = $state(true);
  let last: [number, number] = [0, 0];
  let color = $state("#1c308c");
  // limites do que foi desenhado, para recortar
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;

  onMount(() => {
    const dpr = devicePixelRatio || 1;
    canvas.width = canvas.clientWidth * dpr;
    canvas.height = canvas.clientHeight * dpr;
    ctx = canvas.getContext("2d")!;
    ctx.scale(dpr, dpr);
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
  });

  function p(e: PointerEvent): [number, number] {
    const r = canvas.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  }
  function down(e: PointerEvent) {
    canvas.setPointerCapture(e.pointerId);
    drawing = true;
    last = p(e);
    dot(last, e.pressure);
  }
  function dot(q: [number, number], pressure: number) {
    ctx.strokeStyle = color;
    ctx.lineWidth = 1.6 + 2.2 * (pressure && pressure !== 0.5 ? pressure : 0.5);
    ctx.beginPath();
    ctx.moveTo(last[0], last[1]);
    ctx.lineTo(q[0], q[1]);
    ctx.stroke();
    minX = Math.min(minX, q[0]); maxX = Math.max(maxX, q[0]);
    minY = Math.min(minY, q[1]); maxY = Math.max(maxY, q[1]);
    last = q;
    empty = false;
  }
  function move(e: PointerEvent) {
    if (drawing) dot(p(e), e.pressure);
  }
  function clear() {
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    empty = true;
    minX = minY = Infinity;
    maxX = maxY = -Infinity;
  }

  async function use() {
    const dpr = devicePixelRatio || 1;
    const pad = 6;
    const x = Math.max(0, (minX - pad) * dpr), y = Math.max(0, (minY - pad) * dpr);
    const w = Math.min(canvas.width - x, (maxX - minX + pad * 2) * dpr), h = Math.min(canvas.height - y, (maxY - minY + pad * 2) * dpr);
    const out = document.createElement("canvas");
    out.width = Math.max(1, Math.round(w));
    out.height = Math.max(1, Math.round(h));
    out.getContext("2d")!.drawImage(canvas, x, y, w, h, 0, 0, out.width, out.height);
    const blob: Blob = await new Promise((r) => out.toBlob((b) => r(b!), "image/png"));
    const bytes = new Uint8Array(await blob.arrayBuffer());
    onuse(bytes, URL.createObjectURL(blob), out.height / out.width);
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} /> <!-- i18n-ignore -->

<div class="scrim" role="presentation" onclick={onclose}></div>
<div class="dialog sig" role="dialog" aria-modal="true" aria-labelledby="sig-title">
  <div class="d-body">
    <h2 id="sig-title">{t("Assinatura")}</h2>
    <p class="d-sub">{t("Desenhe com o mouse, a caneta ou o dedo. Depois clique na página onde ela vai ficar.")}</p>
    <div class="pad">
      <canvas bind:this={canvas} onpointerdown={down} onpointermove={move} onpointerup={() => (drawing = false)} aria-label={t("Área para desenhar a assinatura")}></canvas>
      <span class="base" aria-hidden="true"></span>
    </div>
    <div class="row">
      <div class="inks" role="radiogroup" aria-label={t("Cor da tinta")}>
        {#each [["#1c308c", t("Azul")], ["#16181d", t("Preto")]] as [c, n]}
          <button role="radio" aria-checked={color === c} aria-label={n} title={n} style="--c:{c}" onclick={() => (color = c)}></button>
        {/each}
      </div>
      <button class="btn small subtle" disabled={empty} onclick={clear}>{t("Limpar")}</button>
    </div>
  </div>
  <div class="d-foot">
    <button class="btn" onclick={onclose}>{t("Cancelar")}</button>
    <button class="btn primary" disabled={empty} onclick={use}>{t("Usar assinatura")}</button>
  </div>
</div>

<style>
  .sig { width: min(600px, calc(100vw - 48px)); }
  .pad { position: relative; margin-top: 16px; border-radius: 6px; background: #fff; box-shadow: 0 0 0 1px var(--stroke-strong); }
  canvas { display: block; width: 100%; height: 200px; touch-action: none; cursor: crosshair; position: relative; z-index: 1; }
  .base { position: absolute; left: 32px; right: 32px; bottom: 48px; height: 1px; background: #c9cfdc; }
  .row { display: flex; align-items: center; justify-content: space-between; margin-top: 10px; }
  .inks { display: flex; gap: 8px; }
  .inks button { width: 24px; height: 24px; border-radius: 50%; background: var(--c); box-shadow: 0 0 0 1px var(--stroke-strong); }
  .inks button[aria-checked="true"] { box-shadow: 0 0 0 2px var(--layer), 0 0 0 4px var(--acc); }
</style>
