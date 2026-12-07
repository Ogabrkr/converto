<script lang="ts">
  import { t } from "./i18n.svelte";
  import { onMount } from "svelte";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { api, formatTime, parseTime } from "./api";
  import { jobs } from "./jobs.svelte";
  import Icon from "./Icon.svelte";

  let { id, onclose }: { id: number; onclose: () => void } = $props();

  const job = $derived(jobs.list.find((j) => j.id === id));
  let duration = $state<number | null>(null);
  let hasVideo = $state(false);
  let error = $state<string | null>(null);
  let start = $state(0);
  let end = $state(0);
  let startText = $state("0:00,0");
  let endText = $state("0:00,0");
  let media = $state<HTMLMediaElement | null>(null);
  let playable = $state(true);
  let playing = $state(false);
  let now = $state(0);

  onMount(async () => {
    const j = jobs.list.find((x) => x.id === id);
    if (!j) return onclose();
    try {
      const info = await api.mediaInfo(j.input);
      duration = info.duration ?? 0;
      hasVideo = info.video && j.category === "video";
      start = j.trim?.[0] ?? 0;
      end = j.trim?.[1] ?? duration;
      sync();
    } catch (e) {
      error = String(e);
    }
  });

  function sync() {
    startText = formatTime(start);
    endText = formatTime(end);
  }

  function commitText(which: "start" | "end") {
    const v = parseTime(which === "start" ? startText : endText);
    if (v != null && duration != null) {
      if (which === "start") start = Math.min(Math.max(0, v), end - 0.1);
      else end = Math.max(Math.min(duration, v), start + 0.1);
    }
    sync();
  }

  function setFromPlayhead(which: "start" | "end") {
    if (!media) return;
    const t = media.currentTime;
    if (which === "start") start = Math.min(t, end - 0.1);
    else end = Math.max(t, start + 0.1);
    sync();
  }

  function playSegment() {
    if (!media) return;
    if (playing) return media.pause();
    media.currentTime = start;
    media.play().catch(() => (playable = false));
  }

  function ontime() {
    if (!media) return;
    now = media.currentTime;
    if (now >= end) media.pause();
  }

  async function save() {
    if (duration == null) return;
    await api.setTrim(id, start, end);
    onclose();
  }

  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape") onclose(); // i18n-ignore
  }

  const pct = (t: number) => (duration ? (t / duration) * 100 : 0);
</script>

<svelte:window onkeydown={onkey} />

<div class="scrim" role="presentation" onclick={onclose}></div>
<div class="dialog trim" role="dialog" aria-modal="true" aria-labelledby="trim-title">
  <div class="d-body">
    <h2 id="trim-title">{t("Cortar trecho")}</h2>
    <p class="d-sub">{job?.name}</p>

    {#if error}
      <p class="notice error"><Icon name="info" size={18} />{error}</p>
    {:else if duration == null}
      <p class="muted loading">{t("Lendo o arquivo…")}</p>
    {:else}
      {#if job && playable}
        <div class="preview" class:audio={!hasVideo}>
          {#if hasVideo}
            <!-- svelte-ignore a11y_media_has_caption -->
            <video bind:this={media} src={convertFileSrc(job.input)} preload="metadata"
              onerror={() => (playable = false)} ontimeupdate={ontime}
              onplay={() => (playing = true)} onpause={() => (playing = false)}></video>
          {:else}
            <audio bind:this={media} src={convertFileSrc(job.input)} preload="metadata"
              onerror={() => (playable = false)} ontimeupdate={ontime}
              onplay={() => (playing = true)} onpause={() => (playing = false)}></audio>
          {/if}
        </div>
      {/if}

      <div class="track" style="--a:{pct(start)}%; --b:{pct(end)}%">
        <div class="sel"></div>
        {#if playing}<div class="head" style="left:{pct(now)}%"></div>{/if}
        <input type="range" class="r r-start" min="0" max={duration} step="0.1" bind:value={start} aria-label={t("Início")}
          oninput={() => { if (start > end - 0.1) start = end - 0.1; sync(); if (media) media.currentTime = start; }} />
        <input type="range" class="r r-end" min="0" max={duration} step="0.1" bind:value={end} aria-label={t("Fim")}
          oninput={() => { if (end < start + 0.1) end = start + 0.1; sync(); if (media) media.currentTime = end; }} />
      </div>
      <div class="scale"><span>0:00</span><span>{formatTime(duration)}</span></div>

      <div class="times">
        <label>
          <span>{t("Início")}</span>
          <input class="field" bind:value={startText} onchange={() => commitText("start")} />
          {#if media && playable}<button class="btn small subtle" onclick={() => setFromPlayhead("start")}>{t("Usar posição atual")}</button>{/if}
        </label>
        <label>
          <span>{t("Fim")}</span>
          <input class="field" bind:value={endText} onchange={() => commitText("end")} />
          {#if media && playable}<button class="btn small subtle" onclick={() => setFromPlayhead("end")}>{t("Usar posição atual")}</button>{/if}
        </label>
        <div class="len">
          <span>{t("Duração")}</span>
          <b>{formatTime(end - start)}</b>
        </div>
      </div>

      {#if media && playable}
        <button class="btn play" onclick={playSegment}>
          <Icon name={playing ? "pause" : "play"} size={16} />{playing ? t("Pausar") : t("Ouvir o trecho")}
        </button>
      {:else if !playable}
        <p class="faint small">{t("Este formato não tem prévia aqui, mas o corte funciona normalmente.")}</p>
      {/if}
    {/if}
  </div>
  <div class="d-foot">
    <button class="btn" onclick={onclose}>{t("Cancelar")}</button>
    <button class="btn primary" disabled={duration == null || !!error} onclick={save}>{t("Usar este trecho")}</button>
  </div>
</div>

<style>
  .trim { width: min(620px, calc(100vw - 48px)); }
  .loading { margin: 24px 0; }
  .preview { margin-top: 16px; border-radius: 6px; overflow: hidden; background: #000; display: grid; place-items: center; }
  .preview.audio { display: none; }
  video { width: 100%; max-height: 260px; display: block; }

  .track { position: relative; height: 36px; margin-top: 18px; }
  .track::before { content: ""; position: absolute; left: 0; right: 0; top: 15px; height: 6px; border-radius: 3px; background: var(--stroke); }
  .sel { position: absolute; top: 15px; height: 6px; left: var(--a); width: calc(var(--b) - var(--a)); background: var(--acc); border-radius: 3px; }
  .head { position: absolute; top: 8px; width: 2px; height: 20px; background: var(--text); border-radius: 1px; pointer-events: none; }
  .r { position: absolute; inset: 0; width: 100%; appearance: none; background: transparent; pointer-events: none; margin: 0; }
  .r::-webkit-slider-thumb {
    appearance: none; pointer-events: auto; width: 20px; height: 20px; border-radius: 50%;
    background: var(--layer); border: 1px solid var(--stroke-strong); box-shadow: var(--shadow), inset 0 0 0 5px var(--acc); cursor: grab;
  }
  .r::-webkit-slider-thumb:active { cursor: grabbing; box-shadow: var(--shadow), inset 0 0 0 4px var(--acc); }
  .scale { display: flex; justify-content: space-between; color: var(--text-3); font-size: 12px; margin-top: 2px; }

  .times { display: grid; grid-template-columns: 1fr 1fr auto; gap: 16px; margin-top: 16px; align-items: start; }
  .times label, .len { display: flex; flex-direction: column; gap: 6px; }
  .times label > span, .len > span { font-size: 12.5px; color: var(--text-2); }
  .times .btn { align-self: flex-start; padding: 0 6px; margin-left: -6px; }
  .len b { font: 600 18px/32px var(--font-display); }
  .play { margin-top: 14px; }
  .small { font-size: 12.5px; margin-top: 12px; }
</style>
