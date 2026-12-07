<script lang="ts">
  import { langTag, t } from "./i18n.svelte";
  import { onMount } from "svelte";
  import { api, baseName, categoryOfExt, extOf, formatSize, type HistoryItem } from "./api";
  import FileIcon from "./FileIcon.svelte";
  import Icon from "./Icon.svelte";

  let items = $state<HistoryItem[]>([]);
  let loaded = $state(false);
  let confirm = $state(false);
  onMount(async () => {
    items = await api.history();
    loaded = true;
  });

  const day = (s: number) => {
    const d = new Date(s * 1000);
    const today = new Date();
    const y = new Date(today.getTime() - 86400000);
    if (d.toDateString() === today.toDateString()) return t("Hoje");
    if (d.toDateString() === y.toDateString()) return t("Ontem");
    return d.toLocaleDateString(langTag(), { day: "numeric", month: "long", year: d.getFullYear() === today.getFullYear() ? undefined : "numeric" });
  };
  const hour = (s: number) => new Date(s * 1000).toLocaleTimeString(langTag(), { hour: "2-digit", minute: "2-digit" });

  const groups = $derived.by(() => {
    const out: { day: string; items: HistoryItem[] }[] = [];
    for (const it of items) {
      const d = day(it.time);
      if (out.at(-1)?.day === d) out.at(-1)!.items.push(it);
      else out.push({ day: d, items: [it] });
    }
    return out;
  });
  const saved = $derived(items.reduce((acc, i) => acc + Math.max(0, i.size_in - i.size_out), 0));

  async function clear() {
    await api.clearHistory();
    items = [];
    confirm = false;
  }
</script>

<section class="page">
  <header>
    <h1 class="page-title">{t("Histórico")}</h1>
    {#if items.length}
      <p class="sum muted">{items.length === 1 ? t("1 conversão") : t("{n} conversões", { n: items.length })}{saved > 0 ? " · " + t("{size} economizados", { size: formatSize(saved) }) : ""}</p>
      {#if confirm}
        <span class="ask">{t("Apagar a lista? Os arquivos continuam onde estão.")}</span>
        <button class="btn small" onclick={() => (confirm = false)}>{t("Não")}</button>
        <button class="btn small danger" onclick={clear}>{t("Apagar")}</button>
      {:else}
        <button class="btn subtle small" onclick={() => (confirm = true)}>{t("Limpar histórico")}</button>
      {/if}
    {/if}
  </header>

  {#if loaded && !items.length}
    <div class="empty">
      <Icon name="history" size={34} stroke={1.25} />
      <p class="t">{t("Nada por aqui ainda")}</p>
      <p class="muted">{t("As conversões que você fizer aparecem aqui, com atalho para abrir o arquivo.")}</p>
    </div>
  {:else}
    <div class="scroll">
      {#each groups as g (g.day)}
        <h2 class="section">{g.day}</h2>
        <ul class="layer">
          {#each g.items as it, i (it.time + it.output + i)}
            <li>
              <FileIcon category={categoryOfExt(extOf(it.output))} ext={extOf(it.output)} size={24} />
              <span class="names" title={it.output}>
                <span class="out">{baseName(it.output)}</span>
                <span class="in">{t("de {name}", { name: baseName(it.input) })}</span>
              </span>
              <span class="size">{formatSize(it.size_in)} → {formatSize(it.size_out)}</span>
              <span class="time">{hour(it.time)}</span>
              <span class="act">
                <button class="btn small" onclick={() => api.open(it.output)}>{t("Abrir")}</button>
                <button class="icon-btn small" title={t("Mostrar na pasta")} aria-label={t("Mostrar {name} na pasta", { name: baseName(it.output) })} onclick={() => api.reveal(it.output)}><Icon name="folder" size={16} /></button>
              </span>
            </li>
          {/each}
        </ul>
      {/each}
    </div>
  {/if}
</section>

<style>
  .page { padding: 24px 28px 0; height: 100%; display: flex; flex-direction: column; min-width: 0; }
  header { display: flex; align-items: center; gap: 14px; min-height: 34px; }
  .sum { flex: 1; }
  .ask { font-size: 13px; color: var(--text-2); }
  .scroll { overflow-y: auto; flex: 1; min-height: 0; padding-bottom: 32px; margin-top: 4px; }
  .scroll > :global(*) { max-width: 980px; }
  ul { list-style: none; padding: 4px; }
  li { display: grid; grid-template-columns: 24px minmax(0, 1fr) auto 48px auto; gap: 14px; align-items: center; padding: 6px 8px; border-radius: 6px; }
  li:hover { background: var(--layer-hover); }
  li + li { border-top: 1px solid var(--stroke); border-top-left-radius: 0; border-top-right-radius: 0; }
  .names { display: flex; flex-direction: column; min-width: 0; }
  .out { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-weight: 500; }
  .in { color: var(--text-3); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .size, .time { color: var(--text-2); font-size: 12.5px; white-space: nowrap; }
  .time { text-align: right; }
  .act { display: flex; gap: 2px; }
  .empty { margin-top: 18px; max-width: 980px; display: flex; flex-direction: column; align-items: center; gap: 8px; padding: 48px 24px; text-align: center; border-radius: var(--r-layer); border: 1.5px dashed var(--stroke-strong); color: var(--text-2); }
  .empty .t { font-weight: 600; color: var(--text); font-size: 15px; }
</style>
