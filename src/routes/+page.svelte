<script lang="ts">
  import { setLang, t } from "$lib/i18n.svelte";
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { api, applyAppearance, extOf, type Settings } from "$lib/api";
  import { jobs } from "$lib/jobs.svelte";
  import { drop } from "$lib/drop.svelte";
  import { toast } from "$lib/toast.svelte";
  import Titlebar from "$lib/Titlebar.svelte";
  import Icon from "$lib/Icon.svelte";
  import Converter from "$lib/Converter.svelte";
  import PdfTools from "$lib/PdfTools.svelte";
  import PdfEditor from "$lib/PdfEditor.svelte";
  import Transcribe from "$lib/Transcribe.svelte";
  import WatchFolder from "$lib/WatchFolder.svelte";
  import History from "$lib/History.svelte";
  import SettingsPage from "$lib/SettingsPage.svelte";
  import FolderDialog from "$lib/FolderDialog.svelte";
  import TrimDialog from "$lib/TrimDialog.svelte";
  import Intro from "$lib/Intro.svelte";
  import PasswordPrompt from "$lib/PasswordPrompt.svelte";

  type View = "convert" | "pdf" | "transcribe" | "watch" | "history" | "settings";

  let view = $state<View>("convert");
  let settings = $state<Settings | null>(null);
  let showIntro = $state(false);
  let folders = $state<string[] | null>(null);
  let trimId = $state<number | null>(null);
  /** PDF aberto no editor (toma a área de conteúdo inteira) */
  let editing = $state<string | null>(null);

  const nav = $derived<{ id: View; label: string; icon: string }[]>([
    { id: "convert", label: t("Converter"), icon: "convert" },
    { id: "pdf", label: "PDF", icon: "pdf" },
    { id: "transcribe", label: t("Transcrever"), icon: "mic" },
    { id: "watch", label: t("Pasta mágica"), icon: "watch" },
    { id: "history", label: t("Histórico"), icon: "history" },
  ]);

  async function openPaths(paths: string[]) {
    if (!paths.length) return;
    view = "convert";
    editing = null;
    const { files, dirs } = await api.classify(paths);
    if (files.length) await api.addPaths(files);
    if (dirs.length) folders = dirs;
  }

  function openEditor(path: string) {
    editing = path;
  }

  async function paste() {
    try {
      const r = await api.paste();
      if (r.folders.length) folders = r.folders;
      if (r.image) toast.show(t("Imagem colada e salva em Imagens\\Converto"));
      else if (!r.jobs.length && !r.folders.length) toast.show(t("Nada para colar. Copie um arquivo ou uma imagem antes."));
      view = "convert";
      editing = null;
    } catch (e) {
      toast.show(String(e));
    }
  }

  function onkey(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    if (t?.closest("input, textarea, select, [contenteditable]")) return;
    if (editing) return;
    if (e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "v") {
      e.preventDefault();
      paste();
    }
  }

  function go(v: View) {
    if (editing) return;
    view = v;
  }

  onMount(() => {
    (async () => {
      settings = await api.getSettings();
      applyAppearance(settings.theme, settings.accent);
      setLang(settings.lang);
      await jobs.init();
      const st = await api.startup();
      if (st.edit) editing = st.edit;
      if (st.trim != null) trimId = st.trim;
      if (st.paths.length) openPaths(st.paths);
      const visible = await getCurrentWindow().isVisible();
      if (visible && !st.edit && st.trim == null && !st.paths.length) showIntro = settings.intro;
    })();

    const offs = [
      listen<string[]>("open-paths", (e) => openPaths(e.payload)),
      listen<number>("open-trim", (e) => {
        editing = null;
        view = "convert";
        trimId = e.payload;
      }),
      listen<string>("open-edit", (e) => openEditor(e.payload)),
      listen<Settings>("settings", (e) => {
        settings = e.payload;
        applyAppearance(e.payload.theme, e.payload.accent);
        setLang(e.payload.lang);
      }),
      getCurrentWebview().onDragDropEvent((e) => {
        const t = e.payload.type;
        if (t === "enter" || t === "over") drop.dragging = true;
        else if (t === "leave") drop.dragging = false;
        else if (t === "drop") {
          drop.dragging = false;
          const paths = e.payload.paths;
          if (drop.handler) drop.handler(paths);
          else if (paths.length === 1 && extOf(paths[0]) === "pdf" && view === "pdf") openEditor(paths[0]);
          else openPaths(paths);
        }
      }),
    ];
    // o menu de contexto do navegador não combina com um app nativo
    const noMenu = (e: MouseEvent) => {
      if (!(e.target as HTMLElement)?.closest("input, textarea")) e.preventDefault();
    };
    document.addEventListener("contextmenu", noMenu);
    return () => {
      offs.forEach((p) => p.then((f) => f()));
      document.removeEventListener("contextmenu", noMenu);
    };
  });
</script>

<svelte:window onkeydown={onkey} />

<div class="app">
  <Titlebar title={editing ? `${editing.split(/[\\/]/).pop()} · Converto` : "Converto"} />
  <div class="body">
    <nav class="rail" aria-label={t("Seções")}>
      {#each nav as n (n.id)}
        <button class="item" class:on={view === n.id && !editing} aria-current={view === n.id && !editing ? "page" : undefined}
          disabled={!!editing} onclick={() => go(n.id)}>
          <span class="pill" aria-hidden="true"></span>
          <Icon name={n.icon} size={22} />
          <span class="lbl">{n.label}</span>
        </button>
      {/each}
      <button class="item bottom" class:on={view === "settings" && !editing} aria-current={view === "settings" && !editing ? "page" : undefined}
        disabled={!!editing} onclick={() => go("settings")}>
        <span class="pill" aria-hidden="true"></span>
        <Icon name="settings" size={22} />
        <span class="lbl">{t("Ajustes")}</span>
      </button>
    </nav>

    <main class="content">
      {#if editing}
        <PdfEditor path={editing} onclose={() => (editing = null)} />
      {:else if view === "convert"}
        <Converter onfolders={(d) => (folders = d)} ontrim={(id) => (trimId = id)} />
      {:else if view === "pdf"}
        <PdfTools onedit={openEditor} />
      {:else if view === "transcribe" && settings}
        <Transcribe bind:settings />
      {:else if view === "watch" && settings}
        <WatchFolder bind:settings />
      {:else if view === "history"}
        <History />
      {:else if view === "settings" && settings}
        <SettingsPage bind:settings />
      {/if}
    </main>
  </div>

  {#if folders}
    <FolderDialog {folders} onclose={() => (folders = null)} />
  {/if}
  {#if trimId != null}
    <TrimDialog id={trimId} onclose={() => (trimId = null)} />
  {/if}

  <PasswordPrompt />

  {#if toast.msg}
    <div class="toast" role="status">
      <span>{toast.msg.text}</span>
      {#if toast.msg.action}
        <button class="btn small subtle" onclick={() => { toast.msg?.action?.run(); toast.hide(); }}>{toast.msg.action.label}</button>
      {/if}
    </div>
  {/if}

  {#if showIntro && settings}
    <Intro sound={settings.sound} ondone={() => (showIntro = false)} />
  {/if}
</div>

<style>
  .app { height: 100vh; display: flex; flex-direction: column; background: var(--rail); }
  .body { flex: 1; min-height: 0; display: flex; }

  .rail { width: 76px; flex: none; display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 4px 4px 8px; background: var(--rail); }
  .item {
    position: relative;
    width: 68px;
    min-height: 58px;
    padding: 8px 2px 6px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    border-radius: 6px;
    color: var(--text-2);
    transition: background 0.12s, color 0.12s;
  }
  .item:hover { background: var(--layer-hover); color: var(--text); }
  .item:active { background: var(--layer-press); }
  .item:disabled { opacity: 0.45; pointer-events: none; }
  .item.on { background: var(--layer); color: var(--text); box-shadow: var(--shadow); }
  .item.on :global(svg) { color: var(--acc); }
  .lbl { font-size: 11px; line-height: 1.2; text-align: center; font-weight: 500; }
  .item.on .lbl { font-weight: 600; }
  .pill { position: absolute; left: 0; top: 50%; width: 3px; height: 0; border-radius: 2px; background: var(--acc); transform: translateY(-50%); transition: height 0.2s var(--ease-out); }
  .item.on .pill { height: 18px; }
  .bottom { margin-top: auto; }

  .content {
    flex: 1;
    min-width: 0;
    background: var(--ground);
    border-top-left-radius: var(--r-layer);
    border-top: 1px solid var(--stroke);
    border-left: 1px solid var(--stroke);
    overflow: hidden;
    position: relative;
  }

  .toast {
    position: fixed;
    left: 50%;
    bottom: 22px;
    transform: translateX(-50%);
    z-index: 60;
    display: flex;
    align-items: center;
    gap: 12px;
    max-width: min(620px, calc(100vw - 48px));
    padding: 10px 12px 10px 16px;
    background: var(--layer);
    color: var(--text);
    border: 1px solid var(--stroke);
    border-radius: var(--r-layer);
    box-shadow: var(--shadow-pop);
    animation: up 0.22s var(--ease-out);
  }
  @keyframes up { from { opacity: 0; transform: translate(-50%, 8px); } }
</style>
