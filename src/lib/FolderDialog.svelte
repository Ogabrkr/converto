<script lang="ts">
  import { t } from "./i18n.svelte";
  import { api, CATEGORY_LABEL, type Category, type ScanResult } from "./api";
  import FileIcon from "./FileIcon.svelte";
  import Icon from "./Icon.svelte";

  let { folders, onclose }: { folders: string[]; onclose: () => void } = $props();

  let recursive = $state(false);
  let scanning = $state(true);
  let results = $state<ScanResult[]>([]);
  let off = $state<Set<string>>(new Set());

  const types = $derived.by(() => {
    const m = new Map<string, { ext: string; count: number; category: Category | null }>();
    for (const r of results)
      for (const t of r.types) {
        const cur = m.get(t.ext);
        if (cur) cur.count += t.count;
        else m.set(t.ext, { ...t });
      }
    return [...m.values()].sort((a, b) => b.count - a.count);
  });
  const chosen = $derived(
    results.flatMap((r) => r.files).filter((f) => !off.has(f.slice(f.lastIndexOf(".") + 1).toLowerCase())),
  );
  const truncated = $derived(results.some((r) => r.truncated));
  const title = $derived(folders.length === 1 ? folders[0].split(/[\\/]/).pop() : t("{n} pastas", { n: folders.length }));

  $effect(() => {
    const rec = recursive;
    scanning = true;
    Promise.all(folders.map((f) => api.scanFolder(f, rec))).then((r) => {
      results = r;
      scanning = false;
    });
  });

  function toggle(ext: string) {
    const s = new Set(off);
    if (s.has(ext)) s.delete(ext);
    else s.add(ext);
    off = s;
  }

  async function add() {
    await api.addPaths(chosen);
    onclose();
  }

  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape") onclose(); // i18n-ignore
  }
</script>

<svelte:window onkeydown={onkey} />

<div class="scrim" role="presentation" onclick={onclose}></div>
<div class="dialog" role="dialog" aria-modal="true" aria-labelledby="fd-title">
  <div class="d-body">
    <h2 id="fd-title">{title}</h2>
    <p class="d-sub">{t("Escolha quais tipos de arquivo desta pasta entram na lista.")}</p>

    <label class="check">
      <input type="checkbox" class="toggle" bind:checked={recursive} />
      {t("Incluir subpastas")}
    </label>

    <div class="types">
      {#if scanning}
        <p class="muted">{t("Procurando arquivos…")}</p>
      {:else if types.length === 0}
        <p class="muted">{recursive ? t("Nenhum arquivo que dê para converter.") : t("Nenhum arquivo que dê para converter nesta pasta. Tente incluir as subpastas.")}</p>
      {:else}
        {#each types as ty (ty.ext)}
          <button class="type" class:off={off.has(ty.ext)} onclick={() => toggle(ty.ext)} aria-pressed={!off.has(ty.ext)}>
            <FileIcon category={ty.category} ext={ty.ext} size={22} />
            <span class="txt">
              <span class="k">{ty.count} .{ty.ext}</span>
              <span class="cat">{ty.category ? CATEGORY_LABEL[ty.category] : ""}</span>
            </span>
            <span class="tick" aria-hidden="true">{#if !off.has(ty.ext)}<Icon name="check" size={12} stroke={2.2} />{/if}</span>
          </button>
        {/each}
      {/if}
    </div>
    {#if truncated}<p class="warn">{t("Parei de procurar em 20 mil arquivos.")}</p>{/if}
  </div>

  <div class="d-foot">
    <button class="btn" onclick={onclose}>{t("Cancelar")}</button>
    <button class="btn primary" disabled={scanning || chosen.length === 0} onclick={add}>
      {chosen.length === 1 ? t("Adicionar 1 arquivo") : t("Adicionar {n} arquivos", { n: chosen.length })}
    </button>
  </div>
</div>

<style>
  .check { display: inline-flex; gap: 10px; align-items: center; cursor: pointer; margin: 16px 0 14px; }
  .types { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 6px; min-height: 60px; }
  .type {
    display: flex;
    align-items: center;
    gap: 10px;
    text-align: left;
    padding: 8px 10px;
    border-radius: 6px;
    border: 1px solid var(--stroke);
    background: var(--layer);
    transition: background 0.12s, border-color 0.12s;
  }
  .type:hover { background: var(--layer-hover); }
  .type[aria-pressed="true"] { border-color: color-mix(in srgb, var(--acc) 55%, var(--stroke)); background: var(--acc-soft); }
  .txt { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .k { font-weight: 600; }
  .cat { color: var(--text-2); font-size: 12px; }
  .tick { width: 18px; height: 18px; border-radius: 4px; display: grid; place-items: center; border: 1px solid var(--stroke-strong); flex: none; }
  .type[aria-pressed="true"] .tick { background: var(--acc); border-color: var(--acc); color: var(--acc-text); }
  .muted { grid-column: 1 / -1; }
  .warn { color: var(--warn); font-size: 12.5px; margin-top: 10px; }
</style>
