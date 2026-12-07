<script lang="ts">
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import Icon from "./Icon.svelte";
  import PdfOrganize from "./PdfOrganize.svelte";
  import PdfSplit from "./PdfSplit.svelte";
  import PdfFileList from "./PdfFileList.svelte";
  import PdfSingle from "./PdfSingle.svelte";

  let { onedit }: { onedit: (path: string) => void } = $props();

  type Tool = "organize" | "merge" | "split" | "images" | "to_images" | "to_text" | "protect" | "unlock" | "compress" | "ocr";

  const GROUPS: { title: string; tools: { id: Tool | "edit"; icon: string; name: string; desc?: string }[] }[] = [
    {
      title: "Editar",
      tools: [
        { id: "edit", icon: "edit", name: "Editar PDF", desc: "Inclusive o texto que já está escrito" },
        { id: "organize", icon: "pages", name: "Organizar páginas", desc: "Girar, apagar e mudar a ordem" },
      ],
    },
    {
      title: "Juntar e separar",
      tools: [
        { id: "merge", icon: "merge", name: "Juntar PDFs" },
        { id: "split", icon: "split", name: "Dividir PDF" },
        { id: "images", icon: "image", name: "Imagens em PDF" },
      ],
    },
    {
      title: "Converter",
      tools: [
        { id: "to_images", icon: "image", name: "PDF em imagens" },
        { id: "to_text", icon: "textFile", name: "PDF em texto" },
      ],
    },
    {
      title: "Segurança e tamanho",
      tools: [
        { id: "protect", icon: "lock", name: "Proteger com senha" },
        { id: "unlock", icon: "unlock", name: "Tirar a senha", desc: "Precisa saber a senha atual" },
        { id: "compress", icon: "compress", name: "Comprimir" },
        { id: "ocr", icon: "scan", name: "Tornar pesquisável", desc: "Para buscar e copiar o texto de páginas escaneadas" },
      ],
    },
  ];

  let tool = $state<Tool | null>(null);
  const current = $derived(GROUPS.flatMap((g) => g.tools).find((t) => t.id === tool));

  async function choose(id: Tool | "edit") {
    if (id === "edit") {
      const r = await openDialog({ title: "Escolher PDF para editar", filters: [{ name: "PDF", extensions: ["pdf"] }] });
      if (typeof r === "string") onedit(r);
      return;
    }
    tool = id;
  }
</script>

<section class="pdf">
  {#if !tool}
    <div class="scroll">
      <h1 class="page-title">PDF</h1>
      <p class="lead">O original nunca é alterado: o resultado sai numa cópia.</p>
      {#each GROUPS as g (g.title)}
        <h2 class="section">{g.title}</h2>
        <div class="list">
          {#each g.tools as t (t.id)}
            <button class="setting tool" onclick={() => choose(t.id)}>
              <span class="what">
                <Icon name={t.icon} size={22} />
                <span class="label"><span>{t.name}</span>{#if t.desc}<small>{t.desc}</small>{/if}</span>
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
        <button class="crumb-link" onclick={() => (tool = null)}>PDF</button>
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
