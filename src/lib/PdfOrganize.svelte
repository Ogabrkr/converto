<script lang="ts">
  import { t } from "./i18n.svelte";
  import { save } from "@tauri-apps/plugin-dialog";
  import { api, baseName, capitalize } from "./api";
  import { withPassword } from "./ask.svelte";
  import FilePick from "./FilePick.svelte";
  import Thumb from "./Thumb.svelte";
  import Icon from "./Icon.svelte";
  import Done from "./Done.svelte";

  interface Pg { key: number; path: string; page: number; rotate: number; ratio: number }
  let pages = $state<Pg[]>([]);
  let passwords = $state<Record<string, string>>({});
  let sources = $state<string[]>([]);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let done = $state<string | null>(null);
  let n = 0;

  // arrastar para reordenar (o arrastar nativo do navegador fica com o Windows)
  let dragKey = $state<number | null>(null);
  let overIndex = $state<number | null>(null);
  let startPt: { x: number; y: number } | null = null;
  let pendingKey: number | null = null;

  async function add(paths: string[]) {
    error = null;
    done = null;
    for (const path of paths) {
      try {
        const r = await withPassword(path, (pw) => api.pdfInfo(path, pw), passwords[path] ?? null);
        if (!r) continue;
        if (r.password) passwords[path] = r.password;
        if (!sources.includes(path)) sources.push(path);
        r.value.pages.forEach((p, i) => pages.push({ key: n++, path, page: i, rotate: 0, ratio: p.h / p.w }));
      } catch (e) {
        error = `${baseName(path)}: ${capitalize(String(e))}`;
      }
    }
  }

  function turn(i: number, d: number) {
    pages[i].rotate = (pages[i].rotate + d + 360) % 360;
  }

  function move(i: number, j: number) {
    if (j < 0 || j >= pages.length || i === j) return;
    const [p] = pages.splice(i, 1);
    pages.splice(j, 0, p);
  }

  function down(e: PointerEvent, key: number) {
    if ((e.target as HTMLElement).closest("button")) return;
    startPt = { x: e.clientX, y: e.clientY };
    pendingKey = key;
  }
  function moveP(e: PointerEvent) {
    if (pendingKey != null && startPt && Math.hypot(e.clientX - startPt.x, e.clientY - startPt.y) > 6) {
      dragKey = pendingKey;
      pendingKey = null;
    }
    if (dragKey == null) return;
    const el = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>("[data-idx]");
    if (el) {
      const r = el.getBoundingClientRect();
      const idx = Number(el.dataset.idx);
      overIndex = e.clientX > r.left + r.width / 2 ? idx + 1 : idx;
    }
  }
  function up() {
    if (dragKey != null && overIndex != null) {
      const from = pages.findIndex((p) => p.key === dragKey);
      move(from, overIndex > from ? overIndex - 1 : overIndex);
    }
    dragKey = null;
    overIndex = null;
    pendingKey = null;
    startPt = null;
  }

  async function run() {
    const def = await api.suggestOutput(sources[0], sources.length > 1 ? t("juntado") : t("organizado"), "pdf");
    const out = await save({ title: t("Salvar PDF"), defaultPath: def, filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (!out) return;
    busy = true;
    error = null;
    try {
      done = await api.pdfCompose(pages.map((p) => ({ path: p.path, page: p.page, rotate: p.rotate })), out, passwords);
    } catch (e) {
      error = capitalize(String(e));
    } finally {
      busy = false;
    }
  }

  const changed = $derived(pages.some((p, i) => p.rotate || p.page !== i) || sources.length > 1);
</script>

<svelte:window onpointermove={moveP} onpointerup={up} />

{#if !pages.length}
  <p class="lead">{t("Arraste as páginas para mudar a ordem.")}</p>
  <div class="space"><FilePick kind="pdf" onfiles={add} /></div>
{:else}
  <div class="toolbar">
    <span class="muted">{pages.length === 1 ? t("1 página") : t("{n} páginas", { n: pages.length })}{sources.length > 1 ? " " + t("de {n} PDFs", { n: sources.length }) : ` · ${baseName(sources[0])}`}</span>
    <FilePick kind="pdf" multiple compact label={t("Juntar outro PDF")} onfiles={add} />
    <button class="btn primary go" disabled={busy || !pages.length || !changed} onclick={run}>{busy ? t("Salvando…") : t("Salvar cópia")}</button>
  </div>

  <div class="grid" class:dragging={dragKey != null}>
    {#each pages as p, i (p.key)}
      <div class="pg" class:lifted={dragKey === p.key} class:before={overIndex === i} class:after={overIndex === pages.length && i === pages.length - 1}
        data-idx={i} role="listitem" onpointerdown={(e) => down(e, p.key)}>
        <div class="paper">
          <Thumb ratio={p.ratio} rotate={p.rotate} alt={t("Página {n}", { n: i + 1 })} load={() => api.pdfThumb(p.path, p.page, 200, passwords[p.path] ?? null)} />
          <div class="tools">
            <button class="icon-btn small" title={t("Girar para a esquerda")} aria-label={t("Girar a página {n} para a esquerda", { n: i + 1 })} onclick={() => turn(i, -90)}><Icon name="rotateLeft" size={16} /></button>
            <button class="icon-btn small" title={t("Girar para a direita")} aria-label={t("Girar a página {n} para a direita", { n: i + 1 })} onclick={() => turn(i, 90)}><Icon name="rotate" size={16} /></button>
            <button class="icon-btn small" title={t("Apagar página")} aria-label={t("Apagar a página {n}", { n: i + 1 })} onclick={() => pages.splice(i, 1)}><Icon name="trash" size={16} /></button>
          </div>
        </div>
        <span class="num">{i + 1}{sources.length > 1 ? ` · ${baseName(p.path)}` : ""}</span>
        <span class="sr-only">
          <button onclick={() => move(i, i - 1)}>{t("Mover a página {n} para trás", { n: i + 1 })}</button>
          <button onclick={() => move(i, i + 1)}>{t("Mover a página {n} para frente", { n: i + 1 })}</button>
        </span>
      </div>
    {/each}
  </div>
{/if}

{#if error}<p class="notice error"><Icon name="info" size={18} />{error}</p>{/if}
{#if done}<Done paths={[done]} onagain={() => { pages = []; sources = []; done = null; }} />{/if}

<style>
  .lead { margin-bottom: 16px; }
  .space { max-width: 760px; }
  .toolbar { display: flex; align-items: center; gap: 12px; margin-bottom: 16px; position: sticky; top: -24px; z-index: 2; padding: 8px 0; background: var(--ground); }
  .toolbar .muted { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(140px, 1fr)); gap: 22px 18px; padding: 4px; }
  .grid.dragging { cursor: grabbing; }
  .pg { position: relative; display: flex; flex-direction: column; align-items: center; gap: 8px; cursor: grab; touch-action: none; }
  .paper { position: relative; width: 100%; padding: 8px; border-radius: 6px; transition: background 0.12s; }
  .pg:hover .paper { background: var(--layer-hover); }
  .pg.lifted { opacity: 0.4; }
  .pg.before::before, .pg.after::after { content: ""; position: absolute; top: 0; bottom: 24px; width: 3px; border-radius: 2px; background: var(--acc); }
  .pg.before::before { left: -11px; }
  .pg.after::after { right: -11px; }
  .tools { position: absolute; left: 50%; bottom: 14px; transform: translateX(-50%); display: flex; gap: 2px; padding: 2px; border-radius: 6px; background: var(--layer); box-shadow: var(--shadow-pop); opacity: 0; transition: opacity 0.12s; }
  .pg:hover .tools, .pg:focus-within .tools { opacity: 1; }
  .grid.dragging .tools { opacity: 0; }
  .num { font-size: 12.5px; color: var(--text-2); max-width: 100%; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .notice { margin-top: 14px; }
  .go { flex: none; }
</style>
