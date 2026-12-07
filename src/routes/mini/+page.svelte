<script lang="ts">
  import { setLang, t } from "$lib/i18n.svelte";
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { listen } from "@tauri-apps/api/event";
  import { api, applyAppearance, capitalize, targetLabel, type Settings } from "$lib/api";
  import { jobs } from "$lib/jobs.svelte";
  import FileIcon from "$lib/FileIcon.svelte";
  import Logo from "$lib/Logo.svelte";
  import Icon from "$lib/Icon.svelte";

  let baseline = $state(0);
  let ready = $state(false);
  let hiddenByUser = false;
  let timer: number | undefined;

  const mine = $derived(jobs.list.filter((j) => j.origin === "shell" && j.id > baseline));
  const busy = $derived(mine.filter((j) => j.status === "queued" || j.status === "running"));
  const done = $derived(mine.filter((j) => j.status === "done"));
  const failed = $derived(mine.filter((j) => j.status === "error"));
  const current = $derived(mine.find((j) => j.status === "running") ?? busy[0]);
  const finished = $derived(ready && mine.length > 0 && busy.length === 0);
  const overall = $derived(
    mine.length
      ? mine.reduce((a, j) => a + (j.status === "running" ? Math.max(0, j.progress) : ["done", "error", "canceled"].includes(j.status) ? 1 : 0), 0) / mine.length
      : 0,
  );

  $effect(() => {
    clearTimeout(timer);
    if (!finished) return;
    if (failed.length === 0 || hiddenByUser) timer = window.setTimeout(() => api.miniDone(), hiddenByUser ? 0 : 5000);
  });

  function close() {
    if (finished) api.miniDone();
    else {
      hiddenByUser = true;
      getCurrentWindow().hide();
    }
  }

  onMount(async () => {
    const s = await api.getSettings();
    applyAppearance(s.theme, s.accent);
    setLang(s.lang);
    listen<Settings>("settings", (e) => {
      applyAppearance(e.payload.theme, e.payload.accent);
      setLang(e.payload.lang);
    });
    await jobs.init();
    listen("mini-wake", () => (hiddenByUser = false));
    const old = jobs.list.filter((j) => j.origin === "shell" && ["done", "error", "canceled"].includes(j.status));
    baseline = old.reduce((m, j) => Math.max(m, j.id), 0);
    ready = true;
  });
</script>

<div class="mini" data-tauri-drag-region>
  <header data-tauri-drag-region>
    <Logo size={14} />
    <span class="brand" data-tauri-drag-region>Converto</span> <!-- i18n-ignore -->
    {#if mine.length > 1}<span class="count" data-tauri-drag-region>{t("{a} de {b}", { a: done.length + failed.length, b: mine.length })}</span>{/if}
    <button class="x" aria-label={t("Fechar")} onclick={close}><Icon name="close" size={14} /></button>
  </header>

  {#if !ready || (!finished && !current)}
    <p class="muted line">{t("Preparando…")}</p>
  {:else if !finished && current}
    <div class="job">
      <FileIcon category={current.category} ext={current.ext} size={24} />
      <div class="txt">
        <span class="name">{current.name}</span>
        <span class="muted small">{current.note ? capitalize(current.note) : targetLabel(current.target ?? "", current.category)}</span>
      </div>
      <span class="pct">{current.progress >= 0 && !current.note ? Math.round(overall * 100) + "%" : ""}</span>
    </div>
    <div class="bar" class:indet={current.progress < 0}><i style="width:{Math.round(overall * 100)}%"></i></div>
  {:else if failed.length === 0}
    <div class="end">
      <span class="ok"><Icon name="check" size={16} stroke={2} />{done.length === 1 ? done[0].output?.split(/[\\/]/).pop() : t("{n} arquivos prontos", { n: done.length })}</span>
      {#if done.length}
        <div class="btns">
          {#if done.length === 1}<button class="btn small primary" onclick={() => api.open(done[0].output!)}>{t("Abrir")}</button>{/if}
          <button class="btn small" onclick={() => api.reveal(done[done.length - 1].output!)}>{t("Mostrar na pasta")}</button>
        </div>
      {/if}
    </div>
  {:else}
    <div class="end">
      <span class="err">
        {failed.length === mine.length ? t("Não deu para converter.") : t("{a} de {b} falharam.", { a: failed.length, b: mine.length })}
        {failed[0].error ? capitalize(failed[0].error) : ""}
      </span>
      <div class="btns">
        {#if failed[0].error_code === "needs_office"}
          <button class="btn small primary" onclick={() => api.installOffice().then(() => api.start(failed.map((f) => f.id)))}>{t("Instalar LibreOffice")}</button>
        {:else}
          <button class="btn small" onclick={() => api.start(failed.map((f) => f.id))}>{t("Tentar de novo")}</button>
        {/if}
        {#if done.length}<button class="btn small subtle" onclick={() => api.reveal(done[0].output!)}>{t("Mostrar na pasta")}</button>{/if}
      </div>
    </div>
  {/if}
</div>

<style>
  :global(html), :global(body) { background: var(--layer); }
  .mini {
    height: 100vh;
    padding: 10px 14px 14px;
    background: var(--layer);
    border: 1px solid var(--stroke);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  header { display: flex; align-items: center; gap: 8px; }
  .brand { font-size: 12px; color: var(--text-2); }
  .count { margin-left: auto; color: var(--text-2); font-size: 12px; }
  .x { margin-left: auto; width: 28px; height: 28px; display: grid; place-items: center; color: var(--text-2); border-radius: 4px; }
  .count + .x { margin-left: 6px; }
  .x:hover { color: var(--text); background: var(--layer-hover); }
  .job { display: flex; align-items: center; gap: 12px; }
  .txt { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .name { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-weight: 600; }
  .small { font-size: 12.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .line { margin-top: 6px; }
  .pct { font: 600 18px/1 var(--font-display); }
  .end { display: flex; flex-direction: column; gap: 10px; }
  .ok { display: flex; align-items: center; gap: 6px; color: var(--ok); font-weight: 500; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .err { color: var(--err); font-size: 13px; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .btns { display: flex; gap: 6px; }
</style>
