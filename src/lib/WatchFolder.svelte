<script lang="ts">
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import { api, baseName, CATEGORY_LABEL, isAction, targetLabel, type Category, type Settings, type WatchRule } from "./api";
  import Icon from "./Icon.svelte";

  let { settings = $bindable() }: { settings: Settings } = $props();

  /** O que dá para fazer sozinho em cada tipo (igual ao backend, sem “cortar trecho”, que pede escolha). */
  const TARGETS: Record<Category, string[]> = {
    audio: ["mp3", "wav", "flac", "m4a", "ogg", "opus", "txt", "srt", "clean"],
    video: ["mp4", "mkv", "webm", "mov", "gif", "mp3", "m4a", "fit16", "fit10", "fit25", "txt", "srt", "clean"],
    image: ["png", "jpg", "webp", "bmp", "tiff", "ico", "pdf", "clean", "fit1", "fit5"],
    document: ["pdf", "docx", "odt"],
    sheet: ["pdf", "xlsx", "ods", "csv"],
    slides: ["pdf", "pptx", "odp"],
    pdf: ["png", "jpg", "txt", "compress", "ocr", "clean"],
  };
  const KINDS = Object.keys(TARGETS) as Category[];

  function save(patch: Partial<Settings>) {
    settings = { ...settings, ...patch };
    api.saveSettings(settings);
  }

  function update(id: number, patch: Partial<WatchRule>) {
    save({ watch: settings.watch.map((r) => (r.id === id ? { ...r, ...patch } : r)) });
  }

  function setKind(r: WatchRule, kind: Category) {
    const t = TARGETS[kind];
    update(r.id, { kind, target: t.includes(r.target) ? r.target : t[0] });
  }

  async function addFolder() {
    const d = await openDialog({ directory: true, title: "Escolher a pasta mágica" });
    if (typeof d !== "string") return;
    if (settings.watch.some((r) => r.folder.toLowerCase() === d.toLowerCase())) return;
    const id = settings.watch.reduce((m, r) => Math.max(m, r.id), 0) + 1;
    save({ watch: [...settings.watch, { id, folder: d, kind: "image", target: "jpg", move_originals: false, enabled: true }] });
  }

  const active = $derived(settings.watch.some((r) => r.enabled) && !settings.watch_paused);
</script>

<section class="page">
  <h1 class="page-title">Pasta mágica</h1>
  <p class="lead">O que cair na pasta é convertido sozinho e vai para a subpasta <b>Convertidos</b>.</p>

  {#if settings.watch.length}
    <label class="setting status">
      <div class="what">
        <span class="dot" class:on={active} aria-hidden="true"></span>
        <div class="label">
          <span>{active ? "Vigiando as pastas" : "Pasta mágica pausada"}</span>
          {#if active}<small>Funciona com a janela fechada</small>{/if}
        </div>
      </div>
      <input type="checkbox" class="toggle" checked={!settings.watch_paused} onchange={(e) => save({ watch_paused: !e.currentTarget.checked })} aria-label="Pasta mágica ligada" />
    </label>
    <label class="setting">
      <div class="what">
        <Icon name="play" size={20} />
        <div class="label"><span>Abrir com o Windows</span><small>Para funcionar desde que você liga o PC</small></div>
      </div>
      <input type="checkbox" class="toggle" checked={settings.autostart} onchange={(e) => save({ autostart: e.currentTarget.checked })} />
    </label>
  {/if}

  <div class="rules-head">
    <h2 class="section">Pastas</h2>
    {#if settings.watch.length}<button class="btn" onclick={addFolder}><Icon name="plus" size={16} />Adicionar pasta</button>{/if}
  </div>

  {#if !settings.watch.length}
    <div class="empty">
      <Icon name="watch" size={34} stroke={1.25} />
      <p class="t">Nenhuma pasta ainda</p>
      <p class="muted">Por exemplo: tudo que chegar em Downloads\Fotos do celular vira JPG.</p>
      <button class="btn primary" onclick={addFolder}>Escolher uma pasta</button>
    </div>
  {:else}
    {#each settings.watch as r (r.id)}
      {@const kind = (KINDS.includes(r.kind as Category) ? r.kind : "image") as Category}
      <div class="rule layer" class:off={!r.enabled}>
        <div class="top">
          <Icon name="folder" size={20} />
          <div class="label">
            <span>{baseName(r.folder) || r.folder}</span>
            <small title={r.folder}>{r.folder}</small>
          </div>
          <button class="btn small subtle" onclick={() => api.open(r.folder)}>Abrir</button>
          <button class="icon-btn small" title="Tirar esta pasta" aria-label="Tirar a pasta {baseName(r.folder)}"
            onclick={() => save({ watch: settings.watch.filter((x) => x.id !== r.id) })}><Icon name="trash" size={16} /></button>
          <input type="checkbox" class="toggle" checked={r.enabled} onchange={(e) => update(r.id, { enabled: e.currentTarget.checked })} aria-label="Pasta ligada" />
        </div>
        <div class="sentence">
          <span>Quando chegar</span>
          <select class="pick" value={kind} onchange={(e) => setKind(r, e.currentTarget.value as Category)} aria-label="Tipo de arquivo">
            {#each KINDS as k}<option value={k}>{CATEGORY_LABEL[k].toLowerCase()}</option>{/each}
          </select>
          <Icon name="chevronRight" size={14} />
          <select class="pick" value={r.target} onchange={(e) => update(r.id, { target: e.currentTarget.value })} aria-label="O que fazer">
            <optgroup label="Converter para">
              {#each TARGETS[kind].filter((t) => !isAction(t, kind)) as t}<option value={t}>{targetLabel(t, kind)}</option>{/each}
            </optgroup>
            {#if TARGETS[kind].some((t) => isAction(t, kind))}
              <optgroup label="Outras ações">
                {#each TARGETS[kind].filter((t) => isAction(t, kind)) as t}<option value={t}>{targetLabel(t, kind)}</option>{/each}
              </optgroup>
            {/if}
          </select>
        </div>
        <label class="move">
          <input type="checkbox" checked={r.move_originals} onchange={(e) => update(r.id, { move_originals: e.currentTarget.checked })} />
          Depois de converter, guardar o original na subpasta Originais
        </label>
      </div>
    {/each}
  {/if}
</section>

<style>
  .page { height: 100%; overflow-y: auto; padding: 24px 28px 40px; }
  .page > :global(*) { max-width: 860px; }
  .lead { margin: 4px 0 18px; }
  .status { margin-bottom: 4px; }
  .dot { width: 10px; height: 10px; border-radius: 50%; background: var(--text-3); margin: 0 5px; flex: none; }
  .dot.on { background: var(--ok); box-shadow: 0 0 0 4px var(--ok-soft); }
  .rules-head { display: flex; align-items: flex-end; justify-content: space-between; }
  .rules-head .btn { margin-bottom: 10px; }

  .empty { display: flex; flex-direction: column; align-items: center; gap: 8px; padding: 36px 24px; text-align: center; border-radius: var(--r-layer); border: 1.5px dashed var(--stroke-strong); color: var(--text-2); }
  .empty .t { font-weight: 600; color: var(--text); font-size: 15px; }
  .empty .btn { margin-top: 8px; }

  .rule { padding: 12px 16px 14px; transition: opacity 0.15s; }
  .rule + .rule { margin-top: 8px; }
  .rule.off .sentence, .rule.off .move { opacity: 0.5; }
  .top { display: flex; align-items: center; gap: 12px; }
  .top > :global(svg) { color: var(--acc); flex: none; }
  .top .label { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .top .label span { font-weight: 600; }
  .top .label small { color: var(--text-3); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .top .toggle { margin-left: 8px; }
  .sentence { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin: 12px 0 10px 32px; color: var(--text-2); }
  .sentence .pick { min-width: 150px; }
  .move { display: flex; align-items: center; gap: 8px; margin-left: 32px; font-size: 13px; color: var(--text-2); cursor: pointer; }
</style>
