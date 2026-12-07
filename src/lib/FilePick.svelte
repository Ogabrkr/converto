<script lang="ts">
  import { t } from "./i18n.svelte";
  import { onMount } from "svelte";
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import { extOf } from "./api";
  import { drop } from "./drop.svelte";
  import { toast } from "./toast.svelte";
  import Icon from "./Icon.svelte";

  /** Área para escolher ou soltar arquivos de um tipo só. */
  let {
    kind,
    multiple = false,
    compact = false,
    label,
    onfiles,
  }: { kind: "pdf" | "image"; multiple?: boolean; compact?: boolean; label?: string; onfiles: (paths: string[]) => void } = $props();

  const IMG = ["jpg", "jpeg", "png", "webp", "bmp", "gif", "tif", "tiff"];
  const ok = (p: string) => (kind === "pdf" ? extOf(p) === "pdf" : IMG.includes(extOf(p)));

  function take(paths: string[]) {
    const good = paths.filter(ok);
    if (!good.length) {
      toast.show(kind === "pdf" ? t("Aqui só entra arquivo PDF.") : t("Aqui só entram imagens (JPG, PNG, WebP…)."));
      return;
    }
    onfiles(multiple ? good : [good[0]]);
  }

  async function pick() {
    const r = await openDialog({
      multiple,
      title: kind === "pdf" ? t("Escolher PDF") : t("Escolher imagens"),
      filters: [kind === "pdf" ? { name: "PDF", extensions: ["pdf"] } : { name: t("Imagens"), extensions: IMG }],
    });
    if (r) take(Array.isArray(r) ? r : [r]);
  }

  onMount(() => drop.use(take));
</script>

{#if compact}
  <button class="btn" onclick={pick}><Icon name="plus" size={16} />{label ?? (kind === "pdf" ? t("Adicionar PDF") : t("Adicionar imagens"))}</button>
{:else}
  <div class="pick" class:dragging={drop.dragging}>
    <Icon name={kind === "pdf" ? "pdf" : "image"} size={32} stroke={1.25} />
    <p>{drop.dragging ? t("Pode soltar") : label ?? (kind === "pdf" ? (multiple ? t("Arraste os PDFs para cá") : t("Arraste um PDF para cá")) : t("Arraste as imagens para cá"))}</p>
    <button class="btn primary" onclick={pick}>{kind === "pdf" ? (multiple ? t("Escolher PDFs") : t("Escolher PDF")) : t("Escolher imagens")}</button>
  </div>
{/if}

<style>
  .pick {
    display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 10px;
    min-height: 220px; padding: 24px; border-radius: var(--r-layer);
    border: 1.5px dashed var(--stroke-strong); background: var(--layer-2); color: var(--text-2);
    transition: background 0.15s, border-color 0.15s;
  }
  .pick.dragging { border-color: var(--acc); background: var(--acc-soft); color: var(--text); }
  p { font-weight: 500; color: var(--text); }
</style>
