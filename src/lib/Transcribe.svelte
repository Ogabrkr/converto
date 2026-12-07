<script lang="ts">
  import { t } from "./i18n.svelte";
  import { onMount } from "svelte";
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import { api, baseName, capitalize, formatSize, type ModulesInfo, type Settings } from "./api";
  import { jobs } from "./jobs.svelte";
  import { drop } from "./drop.svelte";
  import { toast } from "./toast.svelte";
  import FileIcon from "./FileIcon.svelte";
  import Icon from "./Icon.svelte";

  let { settings = $bindable() }: { settings: Settings } = $props();

  const MEDIA = ["mp3", "wav", "flac", "m4a", "aac", "ogg", "oga", "opus", "wma", "aiff", "aif", "amr", "mp4", "mkv", "webm", "mov", "avi", "wmv", "flv", "m4v", "3gp", "mpg", "mpeg", "ts", "mts"];
  const SPOKEN = $derived<[string, string][]>([["pt", t("Português")], ["en", t("Inglês")], ["es", t("Espanhol")], ["fr", t("Francês")], ["de", t("Alemão")], ["it", t("Italiano")], ["auto", t("Descobrir sozinho")]]);

  let output = $state<"txt" | "srt">("txt");
  let mods = $state<ModulesInfo | null>(null);

  const mine = $derived(jobs.list.filter((j) => (j.category === "audio" || j.category === "video") && (j.target === "txt" || j.target === "srt") && j.status !== "pending"));
  const model = $derived(mods?.modules.find((m) => m.key === (settings.whisper_model === "accurate" ? "model_accurate" : "model_fast")));
  const engine = $derived(mods?.modules.find((m) => m.key === "whisper"));
  const missing = $derived([engine, model].filter((m) => m && !m.installed).reduce((a, m) => a + (m?.size ?? 0), 0));

  function save(patch: Partial<Settings>) {
    settings = { ...settings, ...patch };
    api.saveSettings(settings);
  }

  async function add(paths: string[]) {
    const ok = paths.filter((p) => MEDIA.includes(p.split(".").pop()?.toLowerCase() ?? ""));
    if (!ok.length) {
      toast.show(t("Aqui só entram arquivos de áudio ou vídeo."));
      return;
    }
    await api.addPaths(ok, output, true);
  }

  async function pick() {
    const r = await openDialog({ multiple: true, title: t("Escolher áudio ou vídeo"), filters: [{ name: t("Áudio e vídeo"), extensions: MEDIA }] });
    if (r) add(Array.isArray(r) ? r : [r]);
  }

  onMount(() => {
    api.modules().then((m) => (mods = m));
    const off = drop.use(add);
    return off;
  });
  const doneCount = $derived(mine.filter((j) => j.status === "done").length);
  $effect(() => {
    // depois da primeira transcrição, o motor e o modelo já estão baixados
    if (doneCount) api.modules().then((m) => (mods = m));
  });
</script>

<section class="page">
  <h1 class="page-title">{t("Transcrever")}</h1>
  <p class="lead">{t("Nada é enviado para a internet.")}</p>

  <div class="drop" class:dragging={drop.dragging}>
    <Icon name="mic" size={30} stroke={1.25} />
    <p>{drop.dragging ? t("Pode soltar") : t("Arraste áudios ou vídeos para cá")}</p>
    <div class="row">
      <div class="seg" role="radiogroup" aria-label={t("Resultado")}>
        <button role="radio" aria-checked={output === "txt"} onclick={() => (output = "txt")}>{t("Texto (.txt)")}</button>
        <button role="radio" aria-checked={output === "srt"} onclick={() => (output = "srt")}>{t("Legenda (.srt)")}</button>
      </div>
      <button class="btn primary" onclick={pick}>{t("Escolher arquivos")}</button>
    </div>
  </div>

  {#if mine.length}
    <ul class="list layer" aria-label={t("Transcrições")}>
      {#each mine as j (j.id)}
        <li class="s-{j.status}">
          <FileIcon category={j.category} ext={j.ext} size={24} />
          <div class="name">
            <span title={j.input}>{j.name}</span>
            <small>{j.target === "srt" ? t("Legenda") : t("Texto")}{j.status === "done" && j.output ? ` · ${baseName(j.output)}` : ""}</small>
          </div>
          <div class="prog">
            {#if j.status === "running" || j.status === "queued"}
              <div class="bar" class:indet={j.progress < 0 || j.status === "queued"}><i style="width:{Math.max(0, j.progress) * 100}%"></i></div>
              <span class="st">{j.note ? capitalize(j.note) : j.status === "queued" ? t("Na fila") : `${Math.round(Math.max(0, j.progress) * 100)}%`}</span>
            {:else if j.status === "error"}
              <span class="st err-text">{capitalize(j.error ?? t("falhou"))}</span>
            {:else if j.status === "canceled"}
              <span class="st">{t("Cancelado")}</span>
            {/if}
          </div>
          <div class="act">
            {#if j.status === "done" && j.output}
              <button class="btn small" onclick={() => api.open(j.output!)}>{t("Abrir")}</button>
              <button class="btn small subtle" onclick={() => api.reveal(j.output!)}>{t("Mostrar na pasta")}</button>
            {:else if j.status === "running" || j.status === "queued"}
              <button class="btn small subtle" onclick={() => api.cancel(j.id)}>{t("Cancelar")}</button>
            {:else if j.status === "error" || j.status === "canceled"}
              <button class="btn small" onclick={() => api.start([j.id])}>{t("Tentar de novo")}</button>
            {/if}
          </div>
        </li>
      {/each}
    </ul>
  {/if}

  <h2 class="section">{t("Ajustes da transcrição")}</h2>
  <div class="setting">
    <div class="what">
      <Icon name="sparkle" size={20} />
      <div class="label">
        <span>{t("Qualidade")}</span>
        <small>{settings.whisper_model === "accurate" ? t("Erra menos, mas demora mais. Bom para gravações com barulho.") : t("Rápido e bom para a maioria dos áudios.")}</small>
      </div>
    </div>
    <div class="seg" role="radiogroup" aria-label={t("Qualidade")}>
      <button role="radio" aria-checked={settings.whisper_model !== "accurate"} onclick={() => save({ whisper_model: "fast" })}>{t("Rápida")}</button>
      <button role="radio" aria-checked={settings.whisper_model === "accurate"} onclick={() => save({ whisper_model: "accurate" })}>{t("Precisa")}</button>
    </div>
  </div>
  <div class="setting">
    <div class="what">
      <Icon name="text" size={20} />
      <div class="label"><span>{t("Idioma falado")}</span></div>
    </div>
    <select class="pick" value={settings.whisper_lang || "auto"} onchange={(e) => save({ whisper_lang: e.currentTarget.value })}>
      {#each SPOKEN as [v, n]}<option value={v}>{n}</option>{/each}
    </select>
  </div>
  {#if mods && missing > 0}
    <p class="note faint">{t("Na primeira transcrição o app baixa o motor e o modelo de voz ({size}). Depois funciona sem internet.", { size: formatSize(missing) })}</p>
  {/if}
</section>

<style>
  .page { height: 100%; overflow-y: auto; padding: 24px 28px 40px; }
  .page > :global(*) { max-width: 860px; }
  .lead { margin: 4px 0 18px; }
  .drop {
    display: flex; flex-direction: column; align-items: center; gap: 10px; padding: 28px 24px;
    border-radius: var(--r-layer); border: 1.5px dashed var(--stroke-strong); background: var(--layer-2); color: var(--text-2);
    transition: background 0.15s, border-color 0.15s;
  }
  .drop.dragging { border-color: var(--acc); background: var(--acc-soft); }
  .drop p { color: var(--text); font-weight: 500; }
  .row { display: flex; align-items: center; gap: 12px; margin-top: 6px; }

  .list { list-style: none; padding: 4px; margin-top: 14px; }
  li { display: grid; grid-template-columns: 24px minmax(0, 1fr) minmax(140px, 220px) auto; gap: 14px; align-items: center; padding: 8px 10px; border-radius: 6px; }
  li + li { border-top: 1px solid var(--stroke); border-top-left-radius: 0; border-top-right-radius: 0; }
  .name { display: flex; flex-direction: column; min-width: 0; }
  .name span { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-weight: 500; }
  .name small { color: var(--text-3); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .prog { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  .st { font-size: 12.5px; color: var(--text-2); }
  .act { display: flex; gap: 4px; justify-content: flex-end; }
  .note { font-size: 12.5px; margin-top: 10px; }
</style>
