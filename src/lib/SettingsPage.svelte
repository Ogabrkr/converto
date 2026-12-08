<script lang="ts">
  import { i18n, LANGS, t } from "./i18n.svelte";
  import { onMount } from "svelte";
  import { version } from "../../package.json";
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import { ACCENTS, api, applyAppearance, capitalize, formatSize, type ModulesInfo, type Settings } from "./api";
  import { jobs } from "./jobs.svelte";
  import Icon from "./Icon.svelte";

  let { settings = $bindable() }: { settings: Settings } = $props();

  let shell = $state<"on" | "off" | "other">("off");
  let mods = $state<ModulesInfo | null>(null);
  let busy = $state<string | null>(null);
  let error = $state<string | null>(null);
  let dark = $state(document.documentElement.dataset.theme === "dark");

  onMount(async () => {
    shell = await api.shellStatus();
  });
  // os nomes dos motores vêm do backend, no idioma atual: busca de novo quando o idioma muda
  $effect(() => {
    void i18n.lang;
    api.modules().then((m) => (mods = m));
  });

  function save(patch: Partial<Settings>) {
    settings = { ...settings, ...patch };
    api.saveSettings(settings);
    if (patch.accent || patch.theme) {
      applyAppearance(settings.theme, settings.accent);
      dark = document.documentElement.dataset.theme === "dark";
    }
  }

  async function chooseOutput() {
    const d = await openDialog({ directory: true, title: t("Pasta onde salvar as conversões") });
    if (typeof d === "string") save({ output_mode: "fixed", output_dir: d });
  }

  async function run(key: string, fn: () => Promise<unknown>) {
    busy = key;
    error = null;
    try {
      await fn();
    } catch (e) {
      error = capitalize(String(e));
    } finally {
      busy = null;
      mods = await api.modules();
    }
  }

  const cores = navigator.hardwareConcurrency || 2;
  const autoN = Math.min(4, Math.max(1, Math.floor(cores / 2)));
  const USE = $derived<Record<string, string>>({
    ffmpeg: t("Áudio, vídeo e imagens"),
    pdfium: t("Ferramentas de PDF e o editor"),
    whisper: t("Transcrição de áudio e vídeo"),
    model_fast: t("Transcrição na qualidade rápida"),
    model_accurate: t("Transcrição na qualidade precisa"),
  });
  const pct = (key: string) => {
    const m = jobs.modules[key];
    return m && m.progress >= 0 ? Math.round(m.progress * 100) : 0;
  };
  const used = $derived(mods ? mods.modules.filter((m) => m.installed && !m.external).reduce((a, m) => a + m.size, 0) : 0);
</script>

<section class="page">
  <h1 class="page-title">{t("Configurações")}</h1>

  <h2 class="section">{t("Aparência")}</h2>
  <div class="setting">
    <div class="what">
      <Icon name="globe" size={20} />
      <div class="label"><span>{t("Idioma")}</span><small>{t("No automático, segue o idioma do Windows.")}</small></div>
    </div>
    <select class="pick" value={settings.lang || "auto"} aria-label={t("Idioma")} onchange={(e) => save({ lang: e.currentTarget.value })}>
      <option value="auto">{t("Automático")}</option>
      {#each LANGS as l}<option value={l.id} lang={l.tag}>{l.name}</option>{/each}
    </select>
  </div>
  <div class="setting">
    <div class="what">
      <Icon name="sparkle" size={20} />
      <div class="label"><span>{t("Tema")}</span><small>{t("No automático, segue o modo claro ou escuro do Windows.")}</small></div>
    </div>
    <div class="seg" role="radiogroup" aria-label={t("Tema")}>
      <button role="radio" aria-checked={settings.theme === "system"} onclick={() => save({ theme: "system" })}>{t("Automático")}</button>
      <button role="radio" aria-checked={settings.theme === "light"} onclick={() => save({ theme: "light" })}>{t("Claro")}</button>
      <button role="radio" aria-checked={settings.theme === "dark"} onclick={() => save({ theme: "dark" })}>{t("Escuro")}</button>
    </div>
  </div>
  <div class="setting">
    <div class="what">
      <Icon name="circle" size={20} />
      <div class="label"><span>{t("Cor de destaque")}</span><small>{(ACCENTS[settings.accent] ?? ACCENTS.cobalt).name}</small></div>
    </div>
    <div class="swatches" role="radiogroup" aria-label={t("Cor de destaque")}>
      {#each Object.entries(ACCENTS) as [key, a]}
        <button class="sw" role="radio" aria-checked={settings.accent === key} aria-label={a.name} title={a.name}
          style="--c:{dark ? a.dark : a.light}" onclick={() => save({ accent: key })}>
          {#if settings.accent === key}<Icon name="check" size={14} stroke={2.2} />{/if}
        </button>
      {/each}
    </div>
  </div>
  <label class="setting">
    <div class="what">
      <Icon name="play" size={20} />
      <div class="label"><span>{t("Animação ao abrir")}</span><small>{t("Não aparece quando você converte pelo botão direito.")}</small></div>
    </div>
    <input type="checkbox" class="toggle" checked={settings.intro} onchange={(e) => save({ intro: e.currentTarget.checked })} />
  </label>
  <label class="setting">
    <div class="what">
      <Icon name="mic" size={20} />
      <div class="label"><span>{t("Som da animação")}</span></div>
    </div>
    <input type="checkbox" class="toggle" checked={settings.sound} disabled={!settings.intro} onchange={(e) => save({ sound: e.currentTarget.checked })} />
  </label>

  <h2 class="section">{t("Conversão")}</h2>
  <div class="setting">
    <div class="what">
      <Icon name="folder" size={20} />
      <div class="label">
        <span>{t("Onde salvar")}</span>
        <small>{settings.output_mode === "fixed" && settings.output_dir ? settings.output_dir : t("Na mesma pasta do arquivo original. O original nunca é alterado.")}</small>
      </div>
    </div>
    <div class="inline">
      {#if settings.output_mode === "fixed"}
        <button class="btn small subtle" onclick={() => save({ output_mode: "same", output_dir: null })}>{t("Usar a mesma pasta")}</button>
      {/if}
      <button class="btn small" onclick={chooseOutput}>{t("Escolher pasta")}</button>
    </div>
  </div>
  <div class="setting">
    <div class="what">
      <Icon name="pages" size={20} />
      <div class="label"><span>{t("Conversões ao mesmo tempo")}</span><small>{t("No automático, {n} por vez neste PC", { n: autoN })}</small></div>
    </div>
    <select class="pick" value={String(settings.parallel)} onchange={(e) => save({ parallel: Number(e.currentTarget.value) })}>
      <option value="0">{t("Automático")}</option>
      {#each [1, 2, 3, 4, 6] as n}<option value={String(n)}>{n}</option>{/each}
    </select>
  </div>

  <h2 class="section">Windows</h2> <!-- i18n-ignore -->
  <div class="setting">
    <div class="what">
      <Icon name="more" size={20} stroke={3} />
      <div class="label">
        <span>{t("Menu do botão direito")}</span>
        <small>
          {#if shell === "on"}{t("Ativo. No Windows 11 fica em “Mostrar mais opções”.")}
          {:else if shell === "other"}{t("Aponta para outra cópia do app. Ative de novo para usar esta.")}
          {:else}{t("Desativado")}{/if}
        </small>
      </div>
    </div>
    <div class="inline">
      {#if shell === "on"}
        <button class="btn small subtle" onclick={async () => (shell = await api.shellSet(false))}>{t("Desativar")}</button>
      {/if}
      <button class="btn small" onclick={async () => (shell = await api.shellSet(true))}>{shell === "on" ? t("Reparar") : t("Ativar")}</button>
    </div>
  </div>
  <label class="setting">
    <div class="what">
      <Icon name="close" size={20} />
      <div class="label"><span>{t("Fechar deixa o app na bandeja")}</span></div>
    </div>
    <input type="checkbox" class="toggle" checked={settings.close_to_tray} onchange={(e) => save({ close_to_tray: e.currentTarget.checked })} />
  </label>
  <label class="setting">
    <div class="what">
      <Icon name="play" size={20} />
      <div class="label"><span>{t("Abrir com o Windows")}</span><small>{t("Começa escondido na bandeja")}</small></div>
    </div>
    <input type="checkbox" class="toggle" checked={settings.autostart} onchange={(e) => save({ autostart: e.currentTarget.checked })} />
  </label>

  <h2 class="section">{t("Motores")}</h2>
  <p class="note muted">{t("O Converto baixa cada motor só na primeira vez que precisa dele.")} {used ? t("Ocupando {size} agora.", { size: formatSize(used) }) : ""}</p>
  {#if mods}
    {#each mods.modules as m (m.key)}
      <div class="setting">
        <div class="what">
          <Icon name={m.installed ? "check" : "download"} size={20} />
          <div class="label">
            <span>{capitalize(m.label.replace(/\s*\(.*\)$/, ""))}</span>
            <small>
              {USE[m.key] ?? ""} ·
              {#if m.external}{t("usando o que já está no PC")}{:else if m.installed}{t("baixado, {size}", { size: formatSize(m.size) })}{:else}{t("não baixado ({size})", { size: formatSize(m.size) })}{/if}
            </small>
          </div>
        </div>
        <div class="inline">
          {#if !m.installed}
            <button class="btn small" disabled={busy !== null} onclick={() => run(m.key, () => api.moduleDownload(m.key))}>
              {busy === m.key ? t("Baixando {n}%", { n: pct(m.key) }) : t("Baixar agora")}
            </button>
          {:else if !m.external}
            <button class="btn small subtle" disabled={busy !== null} onclick={() => run(m.key, () => api.moduleRemove(m.key))}>{t("Remover")}</button>
          {/if}
        </div>
      </div>
    {/each}
    <div class="setting">
      <div class="what">
        <Icon name={mods.office ? "check" : "download"} size={20} />
        <div class="label">
          <span>LibreOffice</span> <!-- i18n-ignore -->
          <small>{mods.office ? t("Instalado. Word, Excel e PowerPoint para PDF e entre si.") : t("Necessário para converter Word, Excel e PowerPoint (cerca de 350 MB, instalado pelo Windows).")}</small>
        </div>
      </div>
      {#if !mods.office}
        <button class="btn small" disabled={busy !== null} onclick={() => run("lo", api.installOffice)}>{busy === "lo" ? t("Instalando…") : t("Instalar")}</button>
      {/if}
    </div>
  {:else}
    <p class="muted">{t("Carregando…")}</p>
  {/if}
  {#if error}<p class="notice error"><Icon name="info" size={18} />{error}</p>{/if}

  <p class="about">
    {t("Converto {v} · código aberto (MIT). Motores: FFmpeg (GPL v3), PDFium (BSD), whisper.cpp (MIT) e LibreOffice (MPL 2.0).", { v: version })}
  </p>
</section>

<style>
  .page { padding: 24px 28px 40px; height: 100%; overflow-y: auto; }
  .page > :global(*) { max-width: 860px; }
  .swatches { display: flex; gap: 8px; }
  .sw { width: 28px; height: 28px; border-radius: 50%; background: var(--c); color: #fff; display: grid; place-items: center; transition: transform 0.12s; }
  :global([data-theme="dark"]) .sw { color: #111; }
  .sw:hover { transform: scale(1.08); }
  .sw[aria-checked="true"] { box-shadow: 0 0 0 2px var(--layer), 0 0 0 4px var(--c); }
  .note { font-size: 13px; margin: -4px 0 10px; }
  .notice { margin-top: 10px; }
  .about { color: var(--text-3); font-size: 12px; margin-top: 30px; }
</style>
