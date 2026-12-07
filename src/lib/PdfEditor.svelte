<script lang="ts">
  import { t } from "./i18n.svelte";
  import { onMount, tick } from "svelte";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { open as openDialog, save } from "@tauri-apps/plugin-dialog";
  import { api, baseName, capitalize, type RGB } from "./api";
  import { withPassword } from "./ask.svelte";
  import { toast } from "./toast.svelte";
  import { drop } from "./drop.svelte";
  import { Ed, rgb, rgbToHex, hexToRgb, type Tool } from "./editor.svelte";
  import EdPage from "./EdPage.svelte";
  import Thumb from "./Thumb.svelte";
  import Icon from "./Icon.svelte";
  import SignaturePad from "./SignaturePad.svelte";

  let { path, onclose }: { path: string; onclose: () => void } = $props();

  let ed = $state<Ed | null>(null);
  let failed = $state<string | null>(null);
  let scroller = $state<HTMLDivElement | null>(null);
  let signing = $state(false);
  let confirmClose = $state(false);

  const TOOLS = $derived<{ id: Tool | "signature"; icon: string; label: string; key?: string }[]>([
    { id: "select", icon: "select", label: t("Selecionar e editar texto"), key: "V" },
    { id: "text", icon: "text", label: t("Escrever texto novo"), key: "T" },
    { id: "pen", icon: "pen", label: t("Caneta"), key: "P" },
    { id: "highlight", icon: "highlight", label: t("Marca-texto"), key: "M" },
    { id: "rect", icon: "square", label: t("Retângulo") },
    { id: "ellipse", icon: "circle", label: t("Elipse") },
    { id: "line", icon: "line", label: t("Linha") },
    { id: "whiteout", icon: "eraser", label: t("Corretivo (cobre com branco)") },
    { id: "image", icon: "image", label: t("Imagem") },
    { id: "signature", icon: "signature", label: t("Assinatura") },
  ]);
  const INKS = $derived<[string, RGB][]>([[t("Azul"), [28, 48, 140]], [t("Preto"), [22, 24, 29]], [t("Vermelho"), [200, 40, 40]], [t("Verde"), [24, 128, 74]]]);
  const MARKS = $derived<[string, RGB][]>([[t("Amarelo"), [255, 226, 0]], [t("Verde"), [130, 230, 120]], [t("Rosa"), [255, 150, 205]], [t("Azul"), [140, 205, 255]]]);

  onMount(() => {
    let sid: number | null = null;
    let closed = false;
    (async () => {
      try {
        const r = await withPassword(path, (pw) => api.edOpen(path, pw));
        if (!r) return onclose();
        if (closed) return api.edClose(r.value.sid);
        sid = r.value.sid;
        const e = new Ed(r.value.sid, r.value.path, r.value.name, r.value.pages);
        ed = e;
        await tick();
        e.scale = fitScale(e);
      } catch (err) {
        failed = capitalize(String(err));
      }
    })();
    // soltar um PDF aqui não deve ir para a fila de conversão
    const off = drop.use(() => toast.show(t("Feche este PDF antes de abrir outro.")));
    return () => {
      closed = true;
      off();
      if (sid != null) api.edClose(sid);
    };
  });

  function fitScale(e: Ed) {
    const avail = (scroller?.clientWidth ?? 900) - 64;
    const maxW = Math.max(...e.pages.map((p) => p.w));
    return Math.max(0.3, Math.min(1.5, Math.floor((avail / maxW) * 20) / 20));
  }

  function zoom(f: number) {
    if (!ed) return;
    ed.scale = Math.max(0.25, Math.min(4, Math.round(ed.scale * f * 100) / 100));
  }

  async function pickTool(id: Tool | "signature") {
    if (!ed) return;
    await ed.flush();
    ed.selected = null;
    if (id === "signature") {
      signing = true;
      return;
    }
    if (id === "image") {
      const r = await openDialog({ title: t("Escolher imagem"), filters: [{ name: t("Imagens"), extensions: ["png", "jpg", "jpeg", "webp", "bmp", "gif"] }] });
      if (typeof r !== "string") return;
      const url = convertFileSrc(r);
      const ratio = await new Promise<number>((res) => {
        const im = new Image();
        im.onload = () => res(im.naturalHeight / im.naturalWidth || 1);
        im.onerror = () => res(1);
        im.src = url;
      });
      ed.pending = { path: r, url, ratio };
    } else {
      ed.pending = null;
    }
    ed.tool = id;
  }

  function useSignature(png: Uint8Array, url: string, ratio: number) {
    signing = false;
    if (!ed) return;
    ed.pending = { png: Array.from(png), url, ratio };
    ed.tool = "image";
  }

  async function doSave(as: boolean) {
    if (!ed) return;
    await ed.flush();
    let out = as ? null : ed.savedTo;
    if (!out) {
      const def = await api.suggestOutput(path, t("editado"), "pdf");
      out = await save({ title: t("Salvar PDF"), defaultPath: def, filters: [{ name: "PDF", extensions: ["pdf"] }] });
      if (!out) return false;
    }
    const e = ed;
    const saved = await e.run(() => api.edSave(e.sid, out));
    if (!saved) return false;
    e.savedTo = saved;
    e.dirty = false;
    toast.show(t("Salvo: {name}", { name: baseName(saved) }), { label: t("Mostrar na pasta"), run: () => api.reveal(saved) });
    return true;
  }

  async function tryClose() {
    if (!ed) return onclose();
    await ed.flush();
    if (ed.dirty) confirmClose = true;
    else onclose();
  }

  function scrollTo(i: number) {
    scroller?.querySelector(`[data-page="${i}"]`)?.scrollIntoView({ behavior: "smooth", block: "start" });
  }

  async function rotatePage(i: number) {
    await ed?.flush();
    ed?.apply({ kind: "rotate_page", page: i, delta: 90 });
  }
  async function deletePage(i: number) {
    if (!ed || ed.pages.length < 2) return;
    await ed.flush();
    ed.apply({ kind: "delete_page", page: i });
  }

  function onkey(e: KeyboardEvent) {
    if (!ed || signing || confirmClose) return;
    const typing = !!(e.target as HTMLElement)?.closest("input, textarea");
    const k = e.key.toLowerCase();
    if (e.ctrlKey && k === "s") {
      e.preventDefault();
      doSave(e.shiftKey);
      return;
    }
    if (typing) return;
    if (e.ctrlKey && (k === "y" || (k === "z" && e.shiftKey))) {
      e.preventDefault();
      ed.undo(true);
    } else if (e.ctrlKey && k === "z") {
      e.preventDefault();
      ed.undo();
    } else if (e.ctrlKey && (k === "=" || k === "+")) {
      e.preventDefault();
      zoom(1.15);
    } else if (e.ctrlKey && k === "-") {
      e.preventDefault();
      zoom(1 / 1.15);
    } else if (e.key === "Delete" && ed.selected) { // i18n-ignore
      const s = ed.selected;
      ed.apply({ kind: "delete", page: s.page, objs: [s.obj] });
    } else if (e.key === "Escape") { // i18n-ignore
      ed.selected = null;
      ed.pending = null;
      ed.tool = "select";
    } else if (!e.ctrlKey && !e.altKey) {
      const t = TOOLS.find((t) => t.key?.toLowerCase() === k);
      if (t) pickTool(t.id);
    }
  }

  function onwheel(e: WheelEvent) {
    if (!e.ctrlKey) return;
    e.preventDefault();
    zoom(e.deltaY < 0 ? 1.1 : 1 / 1.1);
  }

  const usesInk = $derived(ed && ["pen", "rect", "ellipse", "line", "text"].includes(ed.tool));
  const usesWidth = $derived(ed && ["pen", "rect", "ellipse", "line"].includes(ed.tool));
</script>

<svelte:window onkeydown={onkey} />

<div class="editor">
  <header class="cmd">
    <button class="btn subtle" onclick={tryClose}><Icon name="back" size={16} />{t("Fechar")}</button>
    <div class="doc">
      <span class="nm" title={ed?.savedTo ?? path}>{baseName(ed?.savedTo ?? path)}</span>
      {#if ed?.dirty}<span class="dirty">{t("Alterações não salvas")}</span>{/if}
    </div>
    <div class="grp">
      <button class="icon-btn" title={t("Desfazer") + " (Ctrl+Z)"} aria-label={t("Desfazer")} disabled={!ed?.canUndo || ed?.busy} onclick={() => ed?.undo()}><Icon name="undo" size={18} /></button>
      <button class="icon-btn" title={t("Refazer") + " (Ctrl+Y)"} aria-label={t("Refazer")} disabled={!ed?.canRedo || ed?.busy} onclick={() => ed?.undo(true)}><Icon name="redo" size={18} /></button>
    </div>
    <div class="grp zoom">
      <button class="icon-btn" title={t("Diminuir") + " (Ctrl+-)"} aria-label={t("Diminuir")} onclick={() => zoom(1 / 1.15)}><Icon name="zoomOut" size={18} /></button>
      <button class="pct" title={t("Ajustar à largura")} onclick={() => ed && (ed.scale = fitScale(ed))}>{Math.round((ed?.scale ?? 1) * 100)}%</button>
      <button class="icon-btn" title={t("Aumentar") + " (Ctrl++)"} aria-label={t("Aumentar")} onclick={() => zoom(1.15)}><Icon name="zoomIn" size={18} /></button>
    </div>
    <button class="btn" disabled={!ed || ed.busy} onclick={() => doSave(true)}>{t("Salvar como…")}</button>
    <button class="btn primary" disabled={!ed || ed.busy} onclick={() => doSave(false)}><Icon name="save" size={16} />{t("Salvar")}</button>
  </header>

  {#if ed}
    <div class="tools">
      <div class="tool-row" role="toolbar" aria-label={t("Ferramentas")}>
        {#each TOOLS as tl (tl.id)}
          <button class="icon-btn" class:on={ed.tool === tl.id && !(tl.id === "image" && ed.pending?.png) || (tl.id === "signature" && ed.tool === "image" && !!ed.pending?.png)}
            title={tl.key ? `${tl.label} (${tl.key})` : tl.label} aria-label={tl.label} onclick={() => pickTool(tl.id)}>
            <Icon name={tl.icon} size={20} />
          </button>
          {#if tl.id === "select" || tl.id === "highlight" || tl.id === "whiteout"}<span class="sep"></span>{/if}
        {/each}
      </div>

      <div class="opts">
        {#if ed.tool === "select"}
          <span class="muted">{t("Clique num texto para mudar o que está escrito. Arraste para mover.")}</span>
        {:else if ed.tool === "image"}
          <span class="muted">{t("Clique na página para colocar, ou arraste para escolher o tamanho.")}</span>
        {:else if ed.tool === "whiteout"}
          <span class="muted">{t("Arraste sobre o que quer esconder.")}</span>
        {:else if ed.tool === "highlight"}
          <div class="swatches" role="radiogroup" aria-label={t("Cor do marca-texto")}>
            {#each MARKS as [n, c]}
              <button role="radio" aria-checked={ed.highlight.join() === c.join()} aria-label={n} title={n} style="--c:{rgb(c)}" onclick={() => ed && (ed.highlight = c)}></button>
            {/each}
          </div>
        {/if}
        {#if usesInk}
          <div class="swatches" role="radiogroup" aria-label={t("Cor")}>
            {#each INKS as [n, c]}
              <button role="radio" aria-checked={ed.color.join() === c.join()} aria-label={n} title={n} style="--c:{rgb(c)}" onclick={() => ed && (ed.color = c)}></button>
            {/each}
            <label class="custom" title={t("Outra cor")}>
              <input type="color" value={rgbToHex(ed.color)} oninput={(e) => ed && (ed.color = hexToRgb(e.currentTarget.value))} aria-label={t("Outra cor")} />
            </label>
          </div>
        {/if}
        {#if usesWidth}
          <label class="opt">{t("Espessura")}
            <input type="range" min="0.5" max="8" step="0.5" bind:value={ed.strokeW} aria-label={t("Espessura")} />
            <span class="v">{ed.strokeW} pt</span> <!-- i18n-ignore -->
          </label>
        {/if}
        {#if ed.tool === "text"}
          <label class="opt">{t("Tamanho")}
            <select class="pick sm" bind:value={ed.textSize}>
              {#each [8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 36, 48] as s}<option value={s}>{s}</option>{/each}
            </select>
          </label>
          <label class="opt">{t("Letra")}
            <select class="pick sm" bind:value={ed.family}>
              <option value="sans">{t("Sem serifa")}</option>
              <option value="serif">{t("Com serifa")}</option>
              <option value="mono">{t("Monoespaçada")}</option>
            </select>
          </label>
        {/if}
      </div>
    </div>
  {/if}

  <div class="main">
    {#if ed}
      <aside class="side" aria-label={t("Páginas")}>
        {#each ed.pages as p, i (i)}
          <div class="th" class:cur={ed.current === i}>
            <button class="th-btn" onclick={() => scrollTo(i)} aria-label="Ir para a página {i + 1}">
              {#key ed.versions[i]}
                <Thumb ratio={p.h / p.w} load={() => api.edRender(ed!.sid, i, 150)} />
              {/key}
            </button>
            <span class="n">{i + 1}</span>
            <div class="th-act">
              <button class="icon-btn small" title={t("Girar página")} aria-label={t("Girar a página {n}", { n: i + 1 })} onclick={() => rotatePage(i)}><Icon name="rotate" size={15} /></button>
              <button class="icon-btn small" title={t("Apagar página")} aria-label={t("Apagar a página {n}", { n: i + 1 })} disabled={ed.pages.length < 2} onclick={() => deletePage(i)}><Icon name="trash" size={15} /></button>
            </div>
          </div>
        {/each}
      </aside>
    {/if}

    <div class="scroller" bind:this={scroller} onwheel={onwheel}>
      {#if failed}
        <div class="fail">
          <p class="notice error"><Icon name="info" size={18} />{failed}</p>
          <button class="btn" onclick={onclose}>{t("Voltar")}</button>
        </div>
      {:else if !ed}
        <p class="muted loading">{t("Abrindo o PDF…")}</p>
      {:else}
        <div class="pages">
          {#each ed.pages as _, i (i)}
            <EdPage {ed} index={i} />
          {/each}
        </div>
      {/if}
    </div>

    {#if ed?.error}
      <div class="err notice error" role="alert">
        <Icon name="info" size={18} /><span>{ed.error}</span>
        <button class="icon-btn small" aria-label={t("Fechar aviso")} onclick={() => ed && (ed.error = null)}><Icon name="close" size={14} /></button>
      </div>
    {/if}
    {#if ed?.busy}<div class="busy bar indet" aria-hidden="true"><i></i></div>{/if}
  </div>
</div>

{#if signing}
  <SignaturePad onuse={useSignature} onclose={() => (signing = false)} />
{/if}

{#if confirmClose}
  <div class="scrim" role="presentation" onclick={() => (confirmClose = false)}></div>
  <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="cc-title">
    <div class="d-body">
      <h2 id="cc-title">{t("Salvar as alterações?")}</h2>
      <p class="d-sub">{t("Se fechar sem salvar, as mudanças feitas neste PDF se perdem. O arquivo original continua como estava.")}</p>
    </div>
    <div class="d-foot">
      <button class="btn" onclick={() => (confirmClose = false)}>{t("Cancelar")}</button>
      <button class="btn" onclick={onclose}>{t("Fechar sem salvar")}</button>
      <button class="btn primary" onclick={async () => { confirmClose = false; if (await doSave(false)) onclose(); }}>{t("Salvar")}</button>
    </div>
  </div>
{/if}

<style>
  .editor { height: 100%; display: flex; flex-direction: column; }
  .cmd { display: flex; align-items: center; gap: 8px; padding: 8px 12px; background: var(--layer); border-bottom: 1px solid var(--stroke); }
  .doc { flex: 1; min-width: 0; display: flex; align-items: baseline; gap: 10px; padding-left: 6px; }
  .nm { font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .dirty { font-size: 12px; color: var(--text-2); white-space: nowrap; }
  .grp { display: flex; align-items: center; gap: 2px; padding: 0 6px; border-right: 1px solid var(--stroke); }
  .pct { min-width: 52px; height: 32px; border-radius: 4px; font-size: 13px; font-weight: 500; color: var(--text-2); }
  .pct:hover { background: var(--layer-hover); color: var(--text); }

  .tools { display: flex; align-items: center; gap: 16px; padding: 6px 12px; background: var(--layer); border-bottom: 1px solid var(--stroke); flex-wrap: wrap; }
  .tool-row { display: flex; align-items: center; gap: 2px; }
  .sep { width: 1px; height: 22px; background: var(--stroke); margin: 0 4px; }
  .opts { display: flex; align-items: center; gap: 18px; flex: 1; min-width: 0; min-height: 32px; font-size: 13px; }
  .opts .muted { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .swatches { display: flex; align-items: center; gap: 6px; }
  .swatches button, .custom { width: 22px; height: 22px; border-radius: 50%; background: var(--c); box-shadow: 0 0 0 1px var(--stroke-strong); position: relative; }
  .swatches button[aria-checked="true"] { box-shadow: 0 0 0 2px var(--layer), 0 0 0 4px var(--acc); }
  .custom { background: conic-gradient(#e33, #ec3, #3c5, #3be, #45f, #d3d, #e33); cursor: pointer; }
  .custom input { position: absolute; inset: 0; opacity: 0; cursor: pointer; }
  .opt { display: flex; align-items: center; gap: 8px; color: var(--text-2); }
  .opt input[type="range"] { width: 110px; }
  .v { min-width: 40px; color: var(--text); }
  .pick.sm { height: 28px; font-size: 13px; }

  .main { flex: 1; min-height: 0; display: flex; position: relative; }
  .side { width: 148px; flex: none; overflow-y: auto; padding: 14px 14px 24px; display: flex; flex-direction: column; gap: 14px; border-right: 1px solid var(--stroke); background: var(--layer-2); }
  .th { position: relative; display: flex; flex-direction: column; align-items: center; gap: 6px; }
  .th-btn { width: 100%; padding: 4px; border-radius: 4px; border: 2px solid transparent; }
  .th.cur .th-btn { border-color: var(--acc); }
  .th-btn:hover { background: var(--layer-hover); }
  .n { font-size: 12px; color: var(--text-2); }
  .th.cur .n { color: var(--text); font-weight: 600; }
  .th-act { position: absolute; top: 8px; right: 8px; display: flex; gap: 2px; padding: 2px; border-radius: 4px; background: var(--layer); box-shadow: var(--shadow-pop); opacity: 0; transition: opacity 0.12s; }
  .th:hover .th-act, .th:focus-within .th-act { opacity: 1; }

  .scroller { flex: 1; min-width: 0; overflow: auto; background: var(--ground); }
  .pages { display: flex; flex-direction: column; align-items: center; gap: 18px; padding: 24px 32px 64px; width: max-content; min-width: 100%; }
  .loading { padding: 32px; }
  .fail { padding: 32px; display: flex; flex-direction: column; gap: 14px; align-items: flex-start; max-width: 640px; }
  .err { position: absolute; left: 50%; bottom: 18px; transform: translateX(-50%); z-index: 5; box-shadow: var(--shadow-pop); max-width: min(640px, 90%); }
  .err span { flex: 1; }
  .busy { position: absolute; left: 0; right: 0; top: 0; height: 2px; border-radius: 0; background: transparent; z-index: 5; }
</style>
