<script lang="ts">
  import { t } from "./i18n.svelte";
  import { onMount } from "svelte";
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import { api, CATEGORY_LABEL, capitalize, formatSize, formatTime, isAction, targetLabel, type Category, type Job } from "./api";
  import { jobs } from "./jobs.svelte";
  import { drop } from "./drop.svelte";
  import FileIcon from "./FileIcon.svelte";
  import Icon from "./Icon.svelte";

  let { onfolders, ontrim }: { onfolders: (dirs: string[]) => void; ontrim: (id: number) => void } = $props();

  let officeBusy = $state(false);
  const compact = $derived(jobs.list.length > 0);

  /** Para cada tipo entre os pendentes: destinos que servem para todos. */
  const groups = $derived.by(() => {
    const m = new Map<Category, Job[]>();
    for (const j of jobs.pending) if (j.category) m.set(j.category, [...(m.get(j.category) ?? []), j]);
    return [...m.entries()].map(([category, list]) => {
      const common = list[0].targets.filter((t) => list.every((j) => j.targets.includes(t)));
      const current = list.every((j) => j.target === list[0].target) ? (list[0].target ?? "") : "";
      return { category, list, common, current };
    });
  });
  const ready = $derived(jobs.pending.filter((j) => j.target !== "trim" || j.trim));
  const needTrim = $derived(jobs.pending.filter((j) => j.target === "trim" && !j.trim));

  async function handlePaths(paths: string[]) {
    if (!paths.length) return;
    const { files, dirs } = await api.classify(paths);
    if (files.length) await api.addPaths(files);
    if (dirs.length) onfolders(dirs);
  }

  async function pickFiles() {
    const r = await openDialog({ multiple: true, title: t("Escolher arquivos para converter") });
    if (r) handlePaths(Array.isArray(r) ? r : [r]);
  }

  async function pickFolder() {
    const r = await openDialog({ directory: true, multiple: true, title: "Escolher pasta" });
    if (r) onfolders(Array.isArray(r) ? r : [r]);
  }

  function setGroup(category: Category, target: string) {
    for (const j of jobs.pending) if (j.category === category && j.targets.includes(target)) api.setTarget(j.id, target);
  }

  function setOne(j: Job, target: string) {
    api.setTarget(j.id, target);
    if (target === "trim") ontrim(j.id);
  }

  async function installOffice() {
    officeBusy = true;
    try {
      await api.installOffice();
      const ids = jobs.list.filter((j) => j.error_code === "needs_office").map((j) => j.id);
      if (ids.length) api.start(ids);
    } catch {
      /* a mensagem chega pelo evento "module" */
    } finally {
      officeBusy = false;
    }
  }

  function statusText(j: Job): string {
    switch (j.status) {
      case "pending":
        if (j.target === "trim") return j.trim ? t("{a} até {b}", { a: formatTime(j.trim[0]), b: formatTime(j.trim[1]) }) : t("Escolha o trecho");
        return "";
      case "queued": return t("Na fila");
      case "running": return j.note ? capitalize(j.note) : j.progress >= 0 ? `${Math.round(j.progress * 100)}%` : t("Convertendo…");
      case "done": return t("Pronto");
      case "error": return capitalize(j.error ?? t("falhou"));
      case "canceled": return t("Cancelado");
    }
  }

  const split = (targets: string[], cat: Category | null) => ({
    formats: targets.filter((t) => !isAction(t, cat)),
    actions: targets.filter((t) => isAction(t, cat)),
  });

  onMount(() => drop.use(handlePaths));
</script>

{#snippet options(targets: string[], cat: Category | null)}
  {@const s = split(targets, cat)}
  {#if s.formats.length}
    <optgroup label={t("Converter para")}>
      {#each s.formats as tg}<option value={tg}>{targetLabel(tg, cat)}</option>{/each}
    </optgroup>
  {/if}
  {#if s.actions.length}
    <optgroup label={t("Outras ações")}>
      {#each s.actions as tg}<option value={tg}>{targetLabel(tg, cat)}</option>{/each}
    </optgroup>
  {/if}
{/snippet}

<section class="conv">
  <header class="head">
    <h1 class="page-title">{t("Converter")}</h1>
    {#if compact}
      <div class="head-actions">
        <button class="btn" onclick={pickFiles}><Icon name="plus" size={16} />{t("Adicionar arquivos")}</button>
        <button class="btn subtle" onclick={pickFolder}><Icon name="folder" size={16} />{t("Pasta")}</button>
      </div>
    {/if}
  </header>

  {#if !compact}
    <div class="drop" class:dragging={drop.dragging}>
      <div class="art" aria-hidden="true">
        <svg width="92" height="112" viewBox="0 0 92 112">
          <path class="sheet" d="M10 4h46l28 28v70a6 6 0 0 1-6 6H10a6 6 0 0 1-6-6V10a6 6 0 0 1 6-6Z" />
          <path class="corner" d="M56 4v22a6 6 0 0 0 6 6h22" />
          <rect class="ln" x="18" y="48" width="48" height="5" rx="2.5" />
          <rect class="ln" x="18" y="60" width="56" height="5" rx="2.5" />
          <rect class="ln" x="18" y="72" width="38" height="5" rx="2.5" />
          <rect class="ln" x="18" y="84" width="50" height="5" rx="2.5" />
        </svg>
        <span class="scanline"></span>
      </div>
      <h2>{drop.dragging ? t("Pode soltar") : t("Arraste arquivos ou pastas para cá")}</h2>
      <p class="hint">{t("Áudio, vídeo, imagem, PDF e documentos do Office. Tudo é convertido neste computador, nada vai para a internet.")}</p>
      <div class="pick">
        <button class="btn primary large" onclick={pickFiles}>{t("Escolher arquivos")}</button>
        <button class="btn large" onclick={pickFolder}>{t("Escolher pasta")}</button>
      </div>
      <p class="paste">{t("Dá para colar com")} <kbd>Ctrl</kbd> + <kbd>V</kbd></p> <!-- i18n-ignore -->
    </div>
  {:else}
    <div class="strip" class:dragging={drop.dragging}>
      <span class="scanline" aria-hidden="true"></span>
      <Icon name="download" size={18} />
      <span>{drop.dragging ? t("Pode soltar") : t("Arraste mais arquivos para cá ou cole com Ctrl + V")}</span>
    </div>
  {/if}

  {#each jobs.downloading as m (m.module)}
    <div class="notice info" role="status">
      <Icon name="download" size={18} />
      <span class="grow">{capitalize(m.status)}</span>
      <div class="bar mbar"><i style="width:{Math.round(m.progress * 100)}%"></i></div>
    </div>
  {/each}

  {#if jobs.pending.length}
    <div class="batch layer">
      <div class="groups">
        {#each groups as g (g.category)}
          <label class="group">
            <span>{CATEGORY_LABEL[g.category]} <b>{g.list.length}</b></span>
            <Icon name="chevronRight" size={14} />
            <select class="pick" value={g.current} onchange={(e) => setGroup(g.category, e.currentTarget.value)}>
              {#if !g.current}<option value="" disabled>{t("Vários formatos")}</option>{/if}
              {@render options(g.common, g.category)}
            </select>
          </label>
        {/each}
      </div>
      <button class="btn primary large go" disabled={!ready.length} onclick={() => api.start()}>
        {ready.length === 1 ? t("Converter 1 arquivo") : ready.length ? t("Converter {n} arquivos", { n: ready.length }) : t("Converter arquivos")}
      </button>
    </div>
    {#if needTrim.length}
      <p class="trim-note">
        <Icon name="scissors" size={16} />
        {needTrim.length === 1 ? t("Falta escolher o trecho de 1 arquivo.") : t("Falta escolher o trecho de {n} arquivos.", { n: needTrim.length })}
        <button class="btn small" onclick={() => ontrim(needTrim[0].id)}>{t("Escolher trecho")}</button>
      </p>
    {/if}
  {/if}

  {#if compact}
    <ul class="queue layer" aria-label={t("Arquivos")}>
      {#each jobs.list as j (j.id)}
        <li class="row s-{j.status}">
          <FileIcon category={j.category} ext={j.ext} size={26} />
          <div class="name">
            <span class="file" title={j.input}>{j.name}</span>
            <span class="meta">
              {j.inputs.length > 1 ? t("{n} arquivos", { n: j.inputs.length }) + " · " : ""}{formatSize(j.size)}
              {#if j.status === "done" && j.size_out}
                <span class="delta"> → {formatSize(j.size_out)}</span>
              {/if}
            </span>
          </div>

          <div class="to">
            {#if j.status === "pending" && j.targets.length}
              <select class="pick" value={j.target} aria-label={t("O que fazer com {name}", { name: j.name })} onchange={(e) => setOne(j, e.currentTarget.value)}>
                {@render options(j.targets, j.category)}
              </select>
            {:else if j.target}
              <span class="fmt">{targetLabel(j.target, j.category)}</span>
            {/if}
          </div>

          <div class="prog">
            {#if j.status === "running" || j.status === "queued"}
              <div class="bar" class:indet={j.progress < 0 || j.status === "queued"}>
                <i style="width:{j.progress > 0 ? Math.round(j.progress * 100) : 0}%"></i>
              </div>
            {/if}
            <span class="st">
              {#if j.status === "done"}<Icon name="check" size={14} stroke={2} />{/if}
              {statusText(j)}
            </span>
          </div>

          <div class="act">
            {#if j.status === "pending" && j.target === "trim"}
              <button class="btn small" onclick={() => ontrim(j.id)}>{j.trim ? t("Mudar trecho") : t("Escolher trecho")}</button>
            {:else if j.status === "done" && j.output}
              <button class="btn small" onclick={() => api.open(j.output!)}>{t("Abrir")}</button>
              <button class="btn small subtle" onclick={() => api.reveal(j.output!)}>{t("Mostrar na pasta")}</button>
            {:else if j.error_code === "needs_office"}
              <button class="btn small" disabled={officeBusy} onclick={installOffice}>{officeBusy ? t("Instalando…") : t("Instalar LibreOffice")}</button>
            {:else if j.status === "error" || j.status === "canceled"}
              {#if j.targets.length}<button class="btn small" onclick={() => api.start([j.id])}>{t("Tentar de novo")}</button>{/if}
            {:else if j.status === "running" || j.status === "queued"}
              <button class="btn small subtle" onclick={() => api.cancel(j.id)}>{t("Cancelar")}</button>
            {/if}
            {#if j.status !== "running" && j.status !== "queued"}
              <button class="icon-btn small" aria-label={t("Tirar {name} da lista", { name: j.name })} title={t("Tirar da lista")} onclick={() => api.remove(j.id)}>
                <Icon name="close" size={14} />
              </button>
            {/if}
          </div>
        </li>
      {/each}
    </ul>
    {#if jobs.finished.length}
      <div class="foot">
        <button class="btn subtle small" onclick={() => api.clearFinished()}>{t("Limpar concluídos")}</button>
      </div>
    {/if}
  {/if}
</section>

<style>
  .conv { height: 100%; display: flex; flex-direction: column; gap: 14px; padding: 24px 28px 18px; min-width: 0; }
  .head { display: flex; align-items: center; gap: 12px; min-height: 34px; }
  .head-actions { margin-left: auto; display: flex; gap: 6px; }

  /* ---------- área de soltar ---------- */
  .drop {
    flex: 1;
    min-height: 300px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 28px;
    text-align: center;
    border-radius: var(--r-layer);
    border: 1.5px dashed var(--stroke-strong);
    background: var(--layer-2);
    transition: background 0.15s, border-color 0.15s;
  }
  .drop.dragging { border-color: var(--acc); background: var(--acc-soft); }
  .art { position: relative; width: 92px; height: 112px; margin-bottom: 14px; overflow: hidden; }
  .sheet { fill: var(--layer); stroke: var(--stroke-strong); stroke-width: 1.5; }
  .corner { fill: var(--layer-2); stroke: var(--stroke-strong); stroke-width: 1.5; stroke-linejoin: round; }
  .ln { fill: var(--stroke); }
  .drop.dragging .ln { fill: var(--acc-soft-2); }
  h2 { font: 600 20px/1.3 var(--font-display); }
  .hint { color: var(--text-2); max-width: 48ch; }
  .pick { display: flex; gap: 8px; margin-top: 14px; }
  .paste { color: var(--text-3); font-size: 12.5px; margin-top: 8px; }
  kbd { font: 600 11px/1 var(--font); padding: 2px 6px; border-radius: 3px; border: 1px solid var(--stroke-strong); border-bottom-width: 2px; background: var(--layer); color: var(--text-2); }

  /* a linha que converte: atravessa a folha enquanto o arquivo está sobre a janela */
  .scanline { position: absolute; left: -4px; right: -4px; height: 2px; top: 0; border-radius: 1px; background: var(--acc); opacity: 0; pointer-events: none; }
  .dragging .scanline { animation: scan 1.4s cubic-bezier(0.45, 0, 0.55, 1) infinite; }
  @keyframes scan {
    0% { top: 4%; opacity: 0; }
    15%, 85% { opacity: 1; }
    100% { top: 94%; opacity: 0; }
  }

  .strip {
    position: relative;
    overflow: hidden;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 16px;
    border-radius: var(--r-layer);
    border: 1.5px dashed var(--stroke-strong);
    color: var(--text-2);
    transition: background 0.15s, border-color 0.15s;
  }
  .strip.dragging { border-color: var(--acc); background: var(--acc-soft); color: var(--text); }

  .grow { flex: 1; min-width: 0; }
  .mbar { width: 220px; flex: none; }

  /* ---------- barra do lote ---------- */
  .batch { display: flex; align-items: center; gap: 18px; padding: 12px 14px 12px 16px; }
  .groups { display: flex; flex-wrap: wrap; align-items: center; gap: 10px 24px; flex: 1; min-width: 0; }
  .group { display: flex; align-items: center; gap: 8px; color: var(--text-2); }
  .group b { color: var(--text); font-weight: 600; margin-left: 2px; }
  .group .pick { min-width: 190px; }
  .go { flex: none; }
  .trim-note { display: flex; align-items: center; gap: 10px; color: var(--text-2); font-size: 13px; }
  .trim-note :global(svg) { color: var(--acc); }

  /* ---------- lista ---------- */
  .queue { list-style: none; overflow-y: auto; flex: 1; min-height: 0; padding: 4px; }
  .row {
    display: grid;
    grid-template-columns: 26px minmax(0, 1fr) 240px minmax(120px, 200px) 236px;
    align-items: center;
    gap: 14px;
    padding: 8px 10px;
    border-radius: 6px;
    min-height: 54px;
  }
  .row:hover { background: var(--layer-hover); }
  .row + .row { border-top: 1px solid var(--stroke); border-top-left-radius: 0; border-top-right-radius: 0; }
  .name { display: flex; flex-direction: column; min-width: 0; }
  .file { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-weight: 500; user-select: text; }
  .meta { color: var(--text-3); font-size: 12px; }
  .delta { color: var(--text-2); }
  .fmt { font-weight: 500; color: var(--text-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; display: block; }
  .to .pick { width: 100%; }
  .prog { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  .st { display: flex; align-items: center; gap: 4px; font-size: 12.5px; color: var(--text-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .s-done .st { color: var(--ok); font-weight: 500; }
  .s-error .st { color: var(--err); white-space: normal; }
  .act { display: flex; align-items: center; gap: 4px; justify-content: flex-end; min-width: 120px; }

  .foot { display: flex; justify-content: flex-end; margin-top: -6px; }
</style>
