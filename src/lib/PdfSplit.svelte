<script lang="ts">
  import { t } from "./i18n.svelte";
  import { api, baseName, capitalize, type PdfInfo } from "./api";
  import { withPassword } from "./ask.svelte";
  import FilePick from "./FilePick.svelte";
  import Thumb from "./Thumb.svelte";
  import Icon from "./Icon.svelte";
  import Done from "./Done.svelte";

  let path = $state<string | null>(null);
  let info = $state<PdfInfo | null>(null);
  let password = $state<string | null>(null);
  let mode = $state<"each" | "ranges" | "pick">("each");
  let ranges = $state("");
  let picked = $state<Set<number>>(new Set());
  let busy = $state(false);
  let error = $state<string | null>(null);
  let done = $state<string[] | null>(null);

  async function open(paths: string[]) {
    error = null;
    done = null;
    try {
      const r = await withPassword(paths[0], (pw) => api.pdfInfo(paths[0], pw));
      if (!r) return;
      path = paths[0];
      info = r.value;
      password = r.password;
      const n = info.pages.length;
      ranges = n > 1 ? `1-${Math.ceil(n / 2)}, ${Math.ceil(n / 2) + 1}-${n}` : "1";
      picked = new Set();
    } catch (e) {
      error = capitalize(String(e));
    }
  }

  /** "1-3, 5, 8-10" → [[0,1,2],[4],[7,8,9]]; erro em texto quando não dá para entender. */
  function parse(txt: string, n: number): number[][] | string {
    const out: number[][] = [];
    for (const raw of txt.split(/[,;]/)) {
      const s = raw.trim();
      if (!s) continue;
      const m = /^(\d+)\s*(?:[-–a]\s*(\d+))?$/.exec(s);
      if (!m) return t("Não entendi “{s}”. Use números e traço, como 1-3, 5.", { s });
      const a = Number(m[1]);
      const b = m[2] ? Number(m[2]) : a;
      if (a < 1 || b < 1 || a > n || b > n) return t("O PDF só tem {n} páginas.", { n });
      if (b < a) return t("Em “{s}” o fim vem antes do começo.", { s });
      out.push(Array.from({ length: b - a + 1 }, (_, i) => a - 1 + i));
    }
    return out.length ? out : t("Escreva quais páginas vão em cada arquivo.");
  }

  const groups = $derived.by((): number[][] | string => {
    if (!info) return [];
    const n = info.pages.length;
    if (mode === "each") return Array.from({ length: n }, (_, i) => [i]);
    if (mode === "ranges") return parse(ranges, n);
    return picked.size ? [[...picked].sort((a, b) => a - b)] : t("Clique nas páginas que vão para o arquivo novo.");
  });

  function toggle(i: number) {
    const s = new Set(picked);
    if (s.has(i)) s.delete(i);
    else s.add(i);
    picked = s;
  }

  async function run() {
    if (!path || typeof groups === "string") return;
    busy = true;
    error = null;
    try {
      done = await api.pdfSplit(path, groups, password);
    } catch (e) {
      error = capitalize(String(e));
    } finally {
      busy = false;
    }
  }
</script>

{#if !path || !info}
  <div class="space"><FilePick kind="pdf" onfiles={open} /></div>
{:else}
  <div class="file layer">
    <Icon name="pdf" size={20} />
    <span class="nm">{baseName(path)}</span>
    <span class="muted">{t("{n} páginas", { n: info.pages.length })}</span>
    <button class="btn small subtle" onclick={() => { path = null; info = null; done = null; }}>{t("Trocar")}</button>
  </div>

  <div class="seg" role="radiogroup" aria-label={t("Como dividir")}>
    <button role="radio" aria-checked={mode === "each"} onclick={() => (mode = "each")}>{t("Cada página")}</button>
    <button role="radio" aria-checked={mode === "ranges"} onclick={() => (mode = "ranges")}>{t("Por trechos")}</button>
    <button role="radio" aria-checked={mode === "pick"} onclick={() => (mode = "pick")}>{t("Escolher páginas")}</button>
  </div>

  {#if mode === "ranges"}
    <label class="ranges">
      <span>{t("Páginas de cada arquivo, separadas por vírgula")}</span>
      <input class="field" bind:value={ranges} placeholder="1-3, 4-6, 7" />
    </label>
  {/if}

  {#if mode === "pick"}
    <div class="grid">
      {#each info.pages as p, i}
        <button class="pg" class:on={picked.has(i)} aria-pressed={picked.has(i)} aria-label={t("Página {n}", { n: i + 1 })} onclick={() => toggle(i)}>
          <Thumb ratio={p.h / p.w} load={() => api.pdfThumb(path!, i, 180, password)} />
          <span class="num">
            <span class="tick">{#if picked.has(i)}<Icon name="check" size={12} stroke={2.2} />{/if}</span>
            {i + 1}
          </span>
        </button>
      {/each}
    </div>
  {/if}

  <div class="foot">
    {#if typeof groups === "string"}
      <span class="muted">{groups}</span>
    {:else}
      <span class="muted">{groups.length === 1 ? t("Vai criar 1 arquivo na mesma pasta do original.") : t("Vai criar {n} arquivos na mesma pasta do original.", { n: groups.length })}</span>
    {/if}
    <button class="btn primary large" disabled={busy || typeof groups === "string"} onclick={run}>{busy ? t("Dividindo…") : t("Dividir")}</button>
  </div>
{/if}

{#if error}<p class="notice error"><Icon name="info" size={18} />{error}</p>{/if}
{#if done}<Done paths={done} onagain={() => { path = null; info = null; done = null; }} />{/if}

<style>
  .space { max-width: 760px; }
  .file { display: flex; align-items: center; gap: 12px; padding: 10px 12px; max-width: 760px; margin-bottom: 18px; }
  .file > :global(svg) { color: var(--c-pdf); }
  .nm { font-weight: 500; flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ranges { display: flex; flex-direction: column; gap: 6px; margin-top: 18px; max-width: 420px; }
  .ranges span { font-size: 13px; color: var(--text-2); }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(120px, 1fr)); gap: 16px; margin-top: 18px; }
  .pg { display: flex; flex-direction: column; align-items: center; gap: 8px; padding: 8px; border-radius: 6px; border: 2px solid transparent; }
  .pg:hover { background: var(--layer-hover); }
  .pg.on { border-color: var(--acc); background: var(--acc-soft); }
  .num { display: flex; align-items: center; gap: 6px; font-size: 12.5px; color: var(--text-2); }
  .tick { width: 16px; height: 16px; border-radius: 4px; border: 1px solid var(--stroke-strong); display: grid; place-items: center; }
  .pg.on .tick { background: var(--acc); border-color: var(--acc); color: var(--acc-text); }
  .foot { display: flex; align-items: center; justify-content: space-between; gap: 16px; margin-top: 22px; max-width: 760px; }
  .notice { margin-top: 14px; }
</style>
