<script lang="ts">
  import { save } from "@tauri-apps/plugin-dialog";
  import { api, baseName, capitalize, formatSize } from "./api";
  import { jobs } from "./jobs.svelte";
  import FilePick from "./FilePick.svelte";
  import Icon from "./Icon.svelte";
  import Done from "./Done.svelte";

  type Tool = "to_images" | "to_text" | "protect" | "unlock" | "compress" | "ocr";
  let { tool }: { tool: Tool } = $props();

  const LEAD: Record<Tool, string> = {
    to_images: "As imagens vão para uma pasta nova ao lado do PDF.",
    to_text: "Se o PDF for escaneado, use antes “Tornar pesquisável”.",
    protect: "Guarde a senha: sem ela não tem como abrir o arquivo.",
    unlock: "",
    compress: "Só as imagens de dentro são reduzidas; o texto continua nítido.",
    ocr: "Depois dá para buscar, copiar e editar o texto das páginas escaneadas.",
  };

  let path = $state<string | null>(null);
  let fmt = $state<"png" | "jpg">("png");
  let pw = $state("");
  let pw2 = $state("");
  let show = $state(false);
  let jobId = $state<number | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let done = $state<string | null>(null);

  const job = $derived(jobId == null ? null : jobs.list.find((j) => j.id === jobId));
  const queued = $derived(tool !== "protect" && tool !== "unlock");

  async function choose(paths: string[]) {
    path = paths[0];
    error = null;
    done = null;
    jobId = null;
    if (tool === "unlock" && !(await api.pdfNeedsPassword(path))) {
      error = "Este PDF já abre sem senha.";
    }
  }

  async function run() {
    if (!path) return;
    error = null;
    done = null;
    if (queued) {
      const target = tool === "to_images" ? fmt : tool === "to_text" ? "txt" : tool;
      const added = await api.addPaths([path], target, true);
      jobId = added[0]?.id ?? null;
      if (jobId == null) error = "Não deu para começar.";
      return;
    }
    if (tool === "protect" && pw !== pw2) {
      error = "As duas senhas estão diferentes.";
      return;
    }
    const def = await api.suggestOutput(path, tool === "protect" ? "protegido" : "sem senha", "pdf");
    const out = await save({ title: "Salvar PDF", defaultPath: def, filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (!out) return;
    busy = true;
    try {
      done = tool === "protect" ? await api.pdfProtect(path, pw, out) : await api.pdfUnlock(path, pw, out);
      pw = pw2 = "";
    } catch (e) {
      const m = String(e);
      error = m === "needs_password" ? "Senha errada." : capitalize(m);
    } finally {
      busy = false;
    }
  }

  function reset() {
    path = null;
    jobId = null;
    done = null;
    error = null;
  }

  const canRun = $derived(
    !!path && !busy && !(job && (job.status === "running" || job.status === "queued")) &&
      (tool === "protect" ? pw.length > 0 && pw2.length > 0 : tool === "unlock" ? pw.length > 0 && !error : true),
  );
  const ACTION: Record<Tool, string> = {
    to_images: "Converter",
    to_text: "Tirar o texto",
    protect: "Proteger e salvar",
    unlock: "Tirar a senha e salvar",
    compress: "Comprimir",
    ocr: "Reconhecer o texto",
  };
</script>

{#if LEAD[tool]}<p class="lead">{LEAD[tool]}</p>{/if}

{#if !path}
  <div class="space"><FilePick kind="pdf" onfiles={choose} /></div>
{:else}
  <div class="panel layer">
    <div class="file">
      <Icon name="pdf" size={20} />
      <span class="nm" title={path}>{baseName(path)}</span>
      <button class="btn small subtle" onclick={reset}>Trocar</button>
    </div>

    {#if tool === "to_images"}
      <div class="opt">
        <span>Formato das imagens</span>
        <div class="seg" role="radiogroup" aria-label="Formato das imagens">
          <button role="radio" aria-checked={fmt === "png"} onclick={() => (fmt = "png")}>PNG, melhor qualidade</button>
          <button role="radio" aria-checked={fmt === "jpg"} onclick={() => (fmt = "jpg")}>JPG, arquivos menores</button>
        </div>
      </div>
    {:else if tool === "protect" || tool === "unlock"}
      <div class="opt pwd">
        <label>
          <span>{tool === "protect" ? "Senha nova" : "Senha atual"}</span>
          <span class="pwrow">
            <input class="field" type={show ? "text" : "password"} bind:value={pw} autocomplete="new-password" />
            <button type="button" class="icon-btn" aria-label={show ? "Esconder a senha" : "Mostrar a senha"} onclick={() => (show = !show)}>
              <Icon name={show ? "unlock" : "lock"} size={18} />
            </button>
          </span>
        </label>
        {#if tool === "protect"}
          <label>
            <span>Repita a senha</span>
            <input class="field" type={show ? "text" : "password"} bind:value={pw2} autocomplete="new-password" />
          </label>
        {/if}
      </div>
    {:else if tool === "ocr"}
      <p class="opt faint small">Usa o idioma do Windows (português, se estiver instalado).</p>
    {/if}

    <div class="foot">
      {#if job && (job.status === "running" || job.status === "queued")}
        <div class="prog">
          <div class="bar" class:indet={job.progress < 0 || job.status === "queued"}><i style="width:{Math.max(0, job.progress) * 100}%"></i></div>
          <span class="muted small">{job.note ? capitalize(job.note) : job.status === "queued" ? "Na fila" : `${Math.round(Math.max(0, job.progress) * 100)}%`}</span>
        </div>
        <button class="btn" onclick={() => api.cancel(job.id)}>Cancelar</button>
      {:else}
        <button class="btn primary large" disabled={!canRun} onclick={run}>{busy ? "Salvando…" : ACTION[tool]}</button>
      {/if}
    </div>
  </div>

  {#each jobs.downloading as m (m.module)}
    <p class="notice info"><Icon name="download" size={18} />{capitalize(m.status)}</p>
  {/each}
{/if}

{#if error}<p class="notice error"><Icon name="info" size={18} />{error}</p>{/if}
{#if job?.status === "error"}
  <p class="notice error"><Icon name="info" size={18} />
    {job.error_code === "needs_password" ? "Este PDF tem senha. Use “Tirar a senha” antes." : capitalize(job.error ?? "Não deu certo.")}
  </p>
{/if}
{#if job?.status === "done" && job.output}
  <Done paths={[job.output]} note={tool === "compress" ? (job.size_out < job.size ? `${formatSize(job.size)} → ${formatSize(job.size_out)}` : "já estava bem compacto") : undefined} onagain={reset} />
{/if}
{#if done}<Done paths={[done]} onagain={reset} />{/if}

<style>
  .lead { margin-bottom: 16px; }
  .space, .panel, .notice { max-width: 760px; }
  .panel { padding: 6px 16px 16px; }
  .file { display: flex; align-items: center; gap: 12px; padding: 8px 0 12px; border-bottom: 1px solid var(--stroke); }
  .file > :global(svg) { color: var(--c-pdf); }
  .nm { font-weight: 500; flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .opt { display: flex; flex-direction: column; gap: 8px; margin-top: 16px; }
  .opt > span, .pwd label > span:first-child { font-size: 13px; color: var(--text-2); }
  .pwd { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
  .pwd label { display: flex; flex-direction: column; gap: 6px; }
  .pwrow { display: flex; gap: 4px; }
  .pwrow .field { flex: 1; }
  .small { font-size: 12.5px; }
  .foot { display: flex; align-items: center; justify-content: flex-end; gap: 12px; margin-top: 18px; }
  .prog { flex: 1; display: flex; flex-direction: column; gap: 6px; }
  .notice { margin-top: 14px; }
</style>
