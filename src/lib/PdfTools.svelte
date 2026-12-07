<script lang="ts">
  import { t } from "./i18n.svelte";
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import Icon from "./Icon.svelte";
  import PdfOrganize from "./PdfOrganize.svelte";
  import PdfSplit from "./PdfSplit.svelte";
  import PdfFileList from "./PdfFileList.svelte";
  import PdfSingle from "./PdfSingle.svelte";

  let { onedit }: { onedit: (path: string) => void } = $props();

  type Tool = "organize" | "merge" | "split" | "images" | "to_images" | "to_text" | "protect" | "unlock" | "compress" | "ocr";

  const GROUPS = $derived<{ title: string; tools: { id: Tool | "edit"; icon: string; name: string; desc?: string }[] }[]>([
    {
      title: t("Editar"),
      tools: [
        { id: "edit", icon: "edit", name: t("Editar PDF"), desc: t("Inclusive o texto que já está escrito") },
        { id: "organize", icon: "pages", name: t("Organizar páginas"), desc: t("Girar, apagar e mudar a ordem") },
      ],
    },
    {
      title: t("Juntar e separar"),
      tools: [
        { id: "merge", icon: "merge", name: t("Juntar PDFs") },
        { id: "split", icon: "split", name: t("Dividir PDF") },
        { id: "images", icon: "image", name: t("Imagens em PDF") },
      ],
    },
    {
      title: t("Converter"),
      tools: [
        { id: "to_images", icon: "image", name: t("PDF em imagens") },
        { id: "to_text", icon: "textFile", name: t("PDF em texto") },
      ],
    },
    {
      title: t("Segurança e tamanho"),
      tools: [
        { id: "protect", icon: "lock", name: t("Proteger com senha") },
        { id: "unlock", icon: "unlock", name: t("Tirar a senha"), desc: t("Precisa saber a senha atual") },
        { id: "compress", icon: "compress", name: t("Comprimir") },
        { id: "ocr", icon: "scan", name: t("Tornar pesquisável"), desc: t("Para buscar e copiar o texto de páginas escaneadas") },
      ],
    },
  ]);

  let tool = $state<Tool | null>(null);
  const current = $derived(GROUPS.flatMap((g) => g.tools).find((t) => t.id === tool));

  async function choose(id: Tool | "edit") {
    if (id === "edit") {
      const r = await openDialog({ title: t("Escolher PDF para editar"), filters: [{ name: "PDF", extensions: ["pdf"] }] });
      if (typeof r === "string") onedit(r);
      return;
    }
    tool = id;
  }
</script>

<section class="pdf">
  {#if !tool}
    <div class="scroll">
      <h1 class="page-title">PDF</h1> <!-- i18n-ignore -->
      <p class="lead">{t("O original nunca é alterado: o resultado sai numa cópia.")}</p>
      {#each GROUPS as g (g.title)}
        <h2 class="section">{g.title}</h2>
        <div class="list">
          {#each g.tools as tl (tl.id)}
            <button class="setting tool" onclick={() => choose(tl.id)}>
              <span class="what">
                <Icon name={tl.icon} size={22} />
                <span class="label"><span>{tl.name}</span>{#if tl.desc}<small>{tl.desc}</small>{/if}</span>
              </span>
              <Icon name="chevronRight" size={16} />
            </button>
          {/each}
        </div>
      {/each}
    </div>
  {:else}
    <div class="scroll">
      <header class="crumb">
        <button class="crumb-link" onclick={() => (tool = null)}>PDF</button> <!-- i18n-ignore -->
        <Icon name="chevronRight" size={16} />
        <h1 class="page-title">{current?.name}</h1>
      </header>
      {#if tool === "organize"}
        <PdfOrganize />
      {:else if tool === "split"}
        <PdfSplit />
      {:else if tool === "merge" || tool === "images"}
        <PdfFileList kind={tool === "merge" ? "pdf" : "image"} />
      {:else}
        {#key tool}<PdfSingle {tool} />{/key}
      {/if}
    </div>
  {/if}
</section>

<style>
  .pdf { height: 100%; }
  .scroll { height: 100%; overflow-y: auto; padding: 24px 28px 40px; }
  .scroll > :global(*) { max-width: 1000px; }
  .lead { margin-top: 4px; }
  .list { display: grid; grid-template-columns: repeat(auto-fill, minmax(380px, 1fr)); gap: 4px; }
  .tool { text-align: left; width: 100%; color: var(--text); transition: background 0.12s; }
  .tool:hover { background: var(--layer-hover); }
  .tool:active { background: var(--layer-press); }
  .tool > :global(svg:last-child) { color: var(--text-3); flex: none; }
  .tool .what > :global(svg) { color: var(--acc); }
  .setting + .setting { margin-top: 0; }

  .crumb { display: flex; align-items: center; gap: 8px; margin-bottom: 18px; color: var(--text-3); }
  .crumb :global(h1) { color: var(--text); }
  .crumb-link { font: 600 26px/1.25 var(--font-display); color: var(--text-2); letter-spacing: -0.01em; border-radius: 4px; }
  .crumb-link:hover { color: var(--text); }
</style>
