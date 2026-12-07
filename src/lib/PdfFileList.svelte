<script lang="ts">
  import { t } from "./i18n.svelte";
  import { save } from "@tauri-apps/plugin-dialog";
  import { api, baseName, capitalize, type PageRef } from "./api";
  import { withPassword } from "./ask.svelte";
  import FilePick from "./FilePick.svelte";
  import FileIcon from "./FileIcon.svelte";
  import Thumb from "./Thumb.svelte";
  import Icon from "./Icon.svelte";
  import Done from "./Done.svelte";

  /** Juntar PDFs ou montar um PDF com imagens: lista de arquivos em ordem. */
  let { kind }: { kind: "pdf" | "image" } = $props();

  interface Item { key: number; path: string; pages: number; ratio: number; password: string | null }
  let items = $state<Item[]>([]);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let done = $state<string | null>(null);
  let n = 0;

  async function add(paths: string[]) {
    error = null;
    done = null;
    for (const path of paths) {
      if (kind === "image") {
        items.push({ key: n++, path, pages: 1, ratio: 1, password: null });
        continue;
      }
      try {
        const r = await withPassword(path, (pw) => api.pdfInfo(path, pw));
        if (!r) continue;
        const p0 = r.value.pages[0];
        items.push({ key: n++, path, pages: r.value.pages.length, ratio: p0 ? p0.h / p0.w : 1.414, password: r.password });
      } catch (e) {
        error = `${baseName(path)}: ${capitalize(String(e))}`;
      }
    }
  }

  function move(i: number, d: number) {
    const j = i + d;
    if (j < 0 || j >= items.length) return;
    [items[i], items[j]] = [items[j], items[i]];
  }

  async function run() {
    const first = items[0].path;
    const def = await api.suggestOutput(first, kind === "pdf" ? t("juntado") : "", "pdf");
    const out = await save({ title: t("Salvar PDF"), defaultPath: def, filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (!out) return;
    busy = true;
    error = null;
    try {
      if (kind === "pdf") {
        const refs: PageRef[] = items.flatMap((it) => Array.from({ length: it.pages }, (_, p) => ({ path: it.path, page: p, rotate: 0 })));
        const pw: Record<string, string> = {};
        for (const it of items) if (it.password) pw[it.path] = it.password;
        done = await api.pdfCompose(refs, out, pw);
      } else {
        done = await api.pdfFromImages(items.map((i) => i.path), out);
      }
    } catch (e) {
      error = capitalize(String(e));
    } finally {
      busy = false;
    }
  }

  const total = $derived(items.reduce((a, i) => a + i.pages, 0));
</script>

{#if kind === "image"}<p class="lead">{t("Cada imagem vira uma página A4.")}</p>{/if}

{#if !items.length}
  <div class="space"><FilePick {kind} multiple onfiles={add} /></div>
{:else}
  <ul class="files layer">
    {#each items as it, i (it.key)}
      <li>
        <span class="pos">{i + 1}</span>
        <div class="mini">
          {#if kind === "pdf"}
            <Thumb ratio={it.ratio} load={() => api.pdfThumb(it.path, 0, 80, it.password)} />
          {:else}
            <FileIcon category="image" ext={it.path.split(".").pop() ?? ""} size={26} />
          {/if}
        </div>
        <div class="name">
          <span title={it.path}>{baseName(it.path)}</span>
          {#if kind === "pdf"}<small>{it.pages === 1 ? t("1 página") : t("{n} páginas", { n: it.pages })}</small>{/if}
        </div>
        <div class="act">
          <button class="icon-btn small" aria-label={t("Subir")} title={t("Subir")} disabled={i === 0} onclick={() => move(i, -1)}><Icon name="up" size={16} /></button>
          <button class="icon-btn small" aria-label={t("Descer")} title={t("Descer")} disabled={i === items.length - 1} onclick={() => move(i, 1)}><Icon name="down" size={16} /></button>
          <button class="icon-btn small" aria-label={t("Tirar {name} da lista", { name: baseName(it.path) })} title={t("Tirar da lista")} onclick={() => items.splice(i, 1)}><Icon name="close" size={14} /></button>
        </div>
      </li>
    {/each}
  </ul>
  <div class="bar-row">
    <FilePick {kind} multiple compact onfiles={add} />
    <span class="muted">{items.length === 1 ? t("1 arquivo") : t("{n} arquivos", { n: items.length })}{kind === "pdf" ? ", " + t("{n} páginas", { n: total }) : ""}</span>
    <button class="btn primary large go" disabled={busy || (kind === "pdf" && items.length < 2)} onclick={run}>
      {busy ? t("Montando…") : kind === "pdf" ? t("Juntar e salvar") : t("Criar PDF")}
    </button>
  </div>
  {#if kind === "pdf" && items.length < 2}<p class="faint hint">{t("Adicione pelo menos mais um PDF.")}</p>{/if}
{/if}

{#if error}<p class="notice error"><Icon name="info" size={18} />{error}</p>{/if}
{#if done}<Done paths={[done]} onagain={() => { items = []; done = null; }} />{/if}

<style>
  .lead { margin-bottom: 16px; }
  .space { max-width: 760px; }
  .files { list-style: none; padding: 4px; max-width: 760px; }
  li { display: flex; align-items: center; gap: 12px; padding: 6px 8px; border-radius: 6px; }
  li:hover { background: var(--layer-hover); }
  li + li { border-top: 1px solid var(--stroke); border-top-left-radius: 0; border-top-right-radius: 0; }
  .pos { width: 20px; text-align: right; color: var(--text-3); font-size: 12.5px; }
  .mini { width: 32px; display: grid; place-items: center; }
  .name { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .name span { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-weight: 500; }
  .name small { color: var(--text-3); font-size: 12px; }
  .act { display: flex; gap: 2px; }
  .bar-row { display: flex; align-items: center; gap: 14px; margin-top: 14px; max-width: 760px; }
  .go { margin-left: auto; }
  .hint { font-size: 12.5px; margin-top: 8px; }
  .notice { margin-top: 14px; max-width: 760px; }
</style>
