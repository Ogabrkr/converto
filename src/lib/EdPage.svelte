<script lang="ts">
  import { t } from "./i18n.svelte";
  import { onMount, tick } from "svelte";
  import { api, blobUrl, type PageItems, type TextBlock } from "./api";
  import { boxOf, geoOf, rectOf, rgb, toUser, toView, type Box, type Ed } from "./editor.svelte";
  import Icon from "./Icon.svelte";

  let { ed, index }: { ed: Ed; index: number } = $props();

  const info = $derived(ed.pages[index]);
  const g = $derived(geoOf(info));
  const S = $derived(ed.scale);

  let el: HTMLDivElement;
  let overlay = $state<HTMLDivElement | null>(null);
  let visible = $state(false);
  let url = $state<string | null>(null);
  let items = $state<PageItems | null>(null);
  let renderKey = "";
  let itemsKey = -1;
  let token = 0;

  onMount(() => {
    ed.commitFns.set(index, commit);
    const io = new IntersectionObserver((es) => {
      for (const e of es) {
        visible = e.isIntersecting;
        if (e.isIntersecting && e.intersectionRatio > 0.35) ed.current = index;
      }
    }, { rootMargin: "300px 0px", threshold: [0, 0.35] });
    io.observe(el);
    return () => {
      io.disconnect();
      ed.commitFns.delete(index);
      if (url) URL.revokeObjectURL(url);
    };
  });

  // imagem da página: refaz quando a página muda ou quando o zoom pede mais resolução
  $effect(() => {
    if (!visible) return;
    const v = ed.versions[index];
    const px = Math.min(3200, Math.ceil((info.w * S * devicePixelRatio) / 200) * 200);
    const key = `${v}:${px}`;
    if (key === renderKey) return;
    renderKey = key;
    const my = ++token;
    const t = setTimeout(() => {
      api.edRender(ed.sid, index, px).then((b) => {
        if (my !== token) return;
        const old = url;
        url = blobUrl(b);
        if (old) setTimeout(() => URL.revokeObjectURL(old), 500);
      }).catch(() => {});
    }, url ? 120 : 0);
    return () => clearTimeout(t);
  });

  $effect(() => {
    if (!visible) return;
    const v = ed.versions[index];
    if (v === itemsKey) return;
    itemsKey = v;
    api.edItems(ed.sid, index).then((it) => (items = it)).catch(() => {});
  });

  // ---------------------------------------------------------------- ponteiro

  type Drag =
    | { kind: "draw"; start: [number, number]; now: [number, number]; points: [number, number][] }
    | { kind: "move"; objs: number[]; box: Box; start: [number, number]; now: [number, number]; moved: boolean; block?: TextBlock; image?: { obj: number; rect: [number, number, number, number] } };
  let drag = $state<Drag | null>(null);

  function pt(e: PointerEvent): [number, number] {
    const r = overlay!.getBoundingClientRect();
    return [Math.max(0, Math.min(info.w, (e.clientX - r.left) / S)), Math.max(0, Math.min(info.h, (e.clientY - r.top) / S))];
  }

  async function onDown(e: PointerEvent) {
    if (e.button !== 0 || ed.busy) return;
    const target = e.target as HTMLElement;
    if (target.closest(".editing, .fmt, .field-in, .sel-bar")) return;
    // clicar fora do texto em edição confirma a edição
    if (ed.editing) {
      await commit();
      if (ed.tool === "select") return;
    }
    const p = pt(e);
    if (ed.tool === "select") {
      ed.selected = null;
      return;
    }
    if (ed.tool === "text") {
      ed.editing = { kind: "new", page: index, left: p[0], top: p[1] - ed.textSize * 0.15, text: "", size: ed.textSize, color: ed.color, bold: false, italic: false, family: ed.family };
      await tick();
      focusEditor();
      return;
    }
    overlay!.setPointerCapture(e.pointerId);
    drag = { kind: "draw", start: p, now: p, points: [p] };
  }

  function grab(e: PointerEvent, objs: number[], box: Box, extra: { block?: TextBlock; image?: { obj: number; rect: [number, number, number, number] } }) {
    if (e.button !== 0 || ed.tool !== "select" || ed.busy) return;
    e.stopPropagation();
    if (ed.editing) {
      commit();
      return;
    }
    overlay!.setPointerCapture(e.pointerId);
    const p = pt(e);
    drag = { kind: "move", objs, box, start: p, now: p, moved: false, ...extra };
  }

  function onMove(e: PointerEvent) {
    if (!drag) return;
    const p = pt(e);
    drag.now = p;
    if (drag.kind === "draw" && ed.tool === "pen") {
      const last = drag.points[drag.points.length - 1];
      if (Math.hypot(p[0] - last[0], p[1] - last[1]) > 0.8) drag.points.push(p);
    }
    if (drag.kind === "move" && !drag.moved && Math.hypot((p[0] - drag.start[0]) * S, (p[1] - drag.start[1]) * S) > 4) drag.moved = true;
  }

  async function onUp() {
    const d = drag;
    drag = null;
    if (!d) return;
    if (d.kind === "move") {
      if (d.moved) {
        const [ux0, uy0] = toUser(d.start[0], d.start[1], g);
        const [ux1, uy1] = toUser(d.now[0], d.now[1], g);
        await ed.apply({ kind: "move", page: index, objs: d.objs, dx: ux1 - ux0, dy: uy1 - uy0 });
      } else if (d.block) {
        const b = d.block;
        ed.editing = { kind: "block", page: index, block: b, text: b.text, size: b.size, color: b.color, bold: b.bold, italic: b.italic };
        await tick();
        focusEditor();
      } else if (d.image) {
        ed.selected = { page: index, kind: "image", obj: d.image.obj, rect: d.image.rect };
      }
      return;
    }
    const box = boxFrom(d.start, d.now);
    const tiny = box.width < 3 && box.height < 3;
    const t = ed.tool;
    if (t === "pen") {
      if (d.points.length < 2) return;
      await ed.apply({ kind: "ink", page: index, points: d.points.map(([x, y]) => toUser(x, y, g)), color: ed.color, width: ed.strokeW });
    } else if (t === "line") {
      if (tiny) return;
      await ed.apply({ kind: "line", page: index, from: toUser(d.start[0], d.start[1], g), to: toUser(d.now[0], d.now[1], g), color: ed.color, width: ed.strokeW });
    } else if (t === "highlight" || t === "whiteout" || t === "rect" || t === "ellipse") {
      if (tiny) return;
      const r = rectOf(box, g);
      if (t === "highlight") await ed.apply({ kind: "highlight", page: index, rect: r, color: ed.highlight });
      else if (t === "whiteout") await ed.apply({ kind: "whiteout", page: index, rect: r });
      else await ed.apply({ kind: "shape", page: index, rect: r, shape: t, stroke: ed.color, fill: null, width: ed.strokeW });
    } else if (t === "image" && ed.pending) {
      const pi = ed.pending;
      let b = box;
      if (box.width < 12) {
        const w = Math.min(180, info.w * 0.4);
        b = { left: d.start[0] - w / 2, top: d.start[1] - (w * pi.ratio) / 2, width: w, height: w * pi.ratio };
      } else {
        b = { ...box, height: box.width * pi.ratio };
      }
      await ed.apply({ kind: "image", page: index, rect: rectOf(b, g), path: pi.path, png: pi.png });
      ed.pending = null;
      ed.tool = "select";
    }
  }

  function boxFrom(a: [number, number], b: [number, number]): Box {
    return { left: Math.min(a[0], b[0]), top: Math.min(a[1], b[1]), width: Math.abs(b[0] - a[0]), height: Math.abs(b[1] - a[1]) };
  }

  // ---------------------------------------------------------------- texto

  let editorEl = $state<HTMLTextAreaElement | null>(null);
  function focusEditor() {
    editorEl?.focus();
    if (editorEl && ed.editing?.kind !== "new") editorEl.setSelectionRange(editorEl.value.length, editorEl.value.length);
    grow();
  }
  function grow() {
    if (!editorEl) return;
    editorEl.style.height = "auto";
    editorEl.style.height = editorEl.scrollHeight + "px";
  }

  async function commit() {
    const e = ed.editing;
    if (!e || e.page !== index) return;
    ed.editing = null;
    if (e.kind === "block") {
      const b = e.block;
      const same = e.text === b.text && e.size === b.size && e.bold === b.bold && e.italic === b.italic && e.color.join() === b.color.join();
      if (same) return;
      const { text: _t, lines: _l, ...block } = b;
      await ed.apply({
        kind: "text", page: index, block, text: e.text,
        size: e.size !== b.size ? e.size : undefined,
        color: e.color.join() !== b.color.join() ? e.color : undefined,
        bold: e.bold !== b.bold ? e.bold : undefined,
        italic: e.italic !== b.italic ? e.italic : undefined,
      });
    } else if (e.kind === "new") {
      if (!e.text.trim()) return;
      const [x, y] = toUser(e.left + 2, e.top + e.size * 0.95, g);
      await ed.apply({ kind: "add_text", page: index, x, y, text: e.text, size: e.size, color: e.color, bold: e.bold, italic: e.italic, family: e.family });
    } else {
      if (e.text === e.line.text) return;
      const l = e.line;
      await ed.apply({ kind: "scanned", page: index, rect: [l.x, l.y, l.x + l.w, l.y + l.h], text: e.text, size: l.h, bg: l.bg, fg: l.fg, bold: e.bold });
      const lines = ed.ocr[index];
      if (lines) lines[e.index] = { ...l, text: e.text };
    }
  }

  async function deleteBlock() {
    const e = ed.editing;
    if (!e || e.kind !== "block") return;
    ed.editing = null;
    await ed.apply({ kind: "delete", page: index, objs: e.block.objs });
  }

  function editKey(e: KeyboardEvent) {
    if (e.key === "Escape") { // i18n-ignore
      e.stopPropagation();
      ed.editing = null;
    } else if (e.key === "Enter" && e.ctrlKey) { // i18n-ignore
      e.preventDefault();
      commit();
    }
  }

  async function runOcr() {
    ed.ocrBusy = index;
    const lines = await ed.run(() => api.edOcr(ed.sid, index));
    ed.ocrBusy = null;
    if (lines) {
      ed.ocr[index] = lines;
      if (!lines.length) ed.error = t("Não encontrei texto nesta página.");
    }
  }

  function editScan(i: number) {
    const l = ed.ocr[index][i];
    ed.editing = { kind: "scan", page: index, line: l, index: i, text: l.text, bold: false };
    tick().then(focusEditor);
  }

  const fontFamily = (b: { serif: boolean; mono: boolean }) =>
    b.mono ? "Consolas, 'Courier New', monospace" : b.serif ? "'Times New Roman', Georgia, serif" : "Arial, 'Segoe UI', sans-serif";

  const editingHere = $derived(ed.editing && ed.editing.page === index ? ed.editing : null);
  const editBox = $derived.by((): Box | null => {
    const e = editingHere;
    if (!e) return null;
    if (e.kind === "block") return boxOf(e.block.rect, g);
    if (e.kind === "new") return { left: e.left, top: e.top, width: Math.max(160, info.w - e.left - 24), height: e.size * 1.3 };
    return boxOf([e.line.x, e.line.y, e.line.x + e.line.w, e.line.y + e.line.h], g);
  });
  const editStyle = $derived.by(() => {
    const e = editingHere;
    const b = editBox;
    if (!e || !b) return "";
    const base = `left:${(b.left - 2) * S}px; top:${(b.top - 2) * S}px; min-height:${(b.height + 4) * S}px;`;
    if (e.kind === "block") {
      const lh = e.block.lines > 1 ? e.block.line_h / e.block.size : 1.2;
      return base + `width:${(b.width + 6) * S}px; font-size:${e.size * S}px; line-height:${lh}; font-family:${fontFamily(e.block)}; font-weight:${e.bold ? 700 : 400}; font-style:${e.italic ? "italic" : "normal"}; color:${rgb(e.color)}; text-align:${e.block.align === "justify" ? "justify" : e.block.align};`;
    }
    if (e.kind === "new") {
      const fam = e.family === "serif" ? fontFamily({ serif: true, mono: false }) : e.family === "mono" ? fontFamily({ serif: false, mono: true }) : fontFamily({ serif: false, mono: false });
      return base + `width:${b.width * S}px; font-size:${e.size * S}px; line-height:1.25; font-family:${fam}; font-weight:${e.bold ? 700 : 400}; font-style:${e.italic ? "italic" : "normal"}; color:${rgb(e.color)};`;
    }
    return base + `width:${(b.width + 40) * S}px; font-size:${e.line.h * 0.82 * S}px; line-height:1.15; font-family:Arial, sans-serif; font-weight:${e.bold ? 700 : 400}; color:${rgb(e.line.fg)}; background:${rgb(e.line.bg)};`;
  });

  const cursor = $derived(
    ed.tool === "select" ? "default" : ed.tool === "text" ? "text" : ed.tool === "image" ? (ed.pending ? "copy" : "default") : "crosshair",
  );
</script>

<div class="page" bind:this={el} style="width:{info.w * S}px; height:{info.h * S}px" data-page={index}>
  {#if url}<img src={url} alt="Página {index + 1}" draggable="false" />{:else}<div class="blank"></div>{/if}

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="overlay tool-{ed.tool}" bind:this={overlay} style="cursor:{cursor}"
    onpointerdown={onDown} onpointermove={onMove} onpointerup={onUp} onpointercancel={() => (drag = null)}>

    {#if items && ed.tool === "select"}
      {#each items.blocks as b, i (i)}
        {@const bx = boxOf(b.rect, g)}
        {#if !(editingHere?.kind === "block" && editingHere.block === b)}
          <button class="blk" title={t("Clique para editar, arraste para mover")}
            style="left:{(bx.left - 2) * S}px; top:{(bx.top - 2) * S}px; width:{(bx.width + 4) * S}px; height:{(bx.height + 4) * S}px"
            onpointerdown={(e) => grab(e, b.objs, bx, { block: b })}
            onkeydown={(e) => { if (e.key === "Enter") { ed.editing = { kind: "block", page: index, block: b, text: b.text, size: b.size, color: b.color, bold: b.bold, italic: b.italic }; tick().then(focusEditor); } }}
            aria-label="Texto: {b.text.slice(0, 60)}"></button>
        {/if}
      {/each}
      {#each items.images as im (im.obj)}
        {@const bx = boxOf(im.rect, g)}
        <button class="img" class:on={ed.selected?.page === index && ed.selected.obj === im.obj}
          style="left:{bx.left * S}px; top:{bx.top * S}px; width:{bx.width * S}px; height:{bx.height * S}px"
          aria-label={t("Imagem")} title={t("Clique para selecionar, arraste para mover")}
          onpointerdown={(e) => grab(e, [im.obj], bx, { image: { obj: im.obj, rect: im.rect } })}></button>
      {/each}
    {/if}

    {#if items}
      {#each items.fields as f (f.annot)}
        {@const bx = boxOf(f.rect, g)}
        {#if f.kind === "text"}
          <input class="field-in" value={f.value} aria-label={f.name || t("Campo")} title={f.name}
            style="left:{bx.left * S}px; top:{bx.top * S}px; width:{bx.width * S}px; height:{bx.height * S}px; font-size:{Math.min(bx.height * 0.7, 12) * S}px"
            onchange={(e) => ed.apply({ kind: "field", page: index, annot: f.annot, value: e.currentTarget.value })} />
        {:else}
          <input type="checkbox" class="field-in check" checked={f.checked} aria-label={f.name || t("Caixa de marcar")}
            style="left:{bx.left * S}px; top:{bx.top * S}px; width:{bx.width * S}px; height:{bx.height * S}px"
            onchange={(e) => ed.apply({ kind: "field", page: index, annot: f.annot, checked: e.currentTarget.checked })} />
        {/if}
      {/each}
    {/if}

    {#if ed.ocr[index] && (ed.tool === "select" || ed.tool === "text")}
      {#each ed.ocr[index] as l, i (i)}
        {@const bx = boxOf([l.x, l.y, l.x + l.w, l.y + l.h], g)}
        {#if !(editingHere?.kind === "scan" && editingHere.index === i)}
          <button class="scanl" style="left:{(bx.left - 2) * S}px; top:{(bx.top - 2) * S}px; width:{(bx.width + 4) * S}px; height:{(bx.height + 4) * S}px"
            aria-label={t("Linha reconhecida: {text}", { text: l.text })} title={t("Clique para editar")}
            onpointerdown={(e) => { e.stopPropagation(); if (ed.editing) commit(); else editScan(i); }}></button>
        {/if}
      {/each}
    {/if}

    <!-- prévia do que está sendo desenhado -->
    {#if drag?.kind === "draw"}
      {@const b = boxFrom(drag.start, drag.now)}
      <svg class="live" viewBox="0 0 {info.w} {info.h}" preserveAspectRatio="none">
        {#if ed.tool === "pen"}
          <polyline points={drag.points.map((p) => p.join(",")).join(" ")} fill="none" stroke={rgb(ed.color)} stroke-width={ed.strokeW} stroke-linecap="round" stroke-linejoin="round" />
        {:else if ed.tool === "line"}
          <line x1={drag.start[0]} y1={drag.start[1]} x2={drag.now[0]} y2={drag.now[1]} stroke={rgb(ed.color)} stroke-width={ed.strokeW} stroke-linecap="round" />
        {:else if ed.tool === "ellipse"}
          <ellipse cx={b.left + b.width / 2} cy={b.top + b.height / 2} rx={b.width / 2} ry={b.height / 2} fill="none" stroke={rgb(ed.color)} stroke-width={ed.strokeW} />
        {:else if ed.tool === "rect"}
          <rect x={b.left} y={b.top} width={b.width} height={b.height} fill="none" stroke={rgb(ed.color)} stroke-width={ed.strokeW} />
        {:else if ed.tool === "highlight"}
          <rect x={b.left} y={b.top} width={b.width} height={b.height} fill={rgb(ed.highlight)} opacity="0.45" />
        {:else if ed.tool === "whiteout"}
          <rect x={b.left} y={b.top} width={b.width} height={b.height} fill="#fff" stroke="#9aa3b5" stroke-width={0.6} stroke-dasharray="3 2" />
        {:else if ed.tool === "image" && ed.pending}
          <image href={ed.pending.url} x={b.left} y={b.top} width={Math.max(b.width, 1)} height={Math.max(b.width, 1) * ed.pending.ratio} preserveAspectRatio="none" opacity="0.8" />
        {/if}
      </svg>
    {/if}

    {#if drag?.kind === "move" && drag.moved}
      <div class="ghost" style="left:{(drag.box.left + drag.now[0] - drag.start[0]) * S}px; top:{(drag.box.top + drag.now[1] - drag.start[1]) * S}px; width:{drag.box.width * S}px; height:{drag.box.height * S}px"></div>
    {/if}

    {#if ed.selected?.page === index}
      {@const bx = boxOf(ed.selected.rect, g)}
      <div class="sel-bar" style="left:{bx.left * S}px; top:{Math.max(0, bx.top * S - 40)}px">
        <button class="btn small subtle" onclick={() => { const s = ed.selected!; ed.apply({ kind: "delete", page: index, objs: [s.obj] }); }}>
          <Icon name="trash" size={16} />{t("Apagar imagem")}
        </button>
      </div>
    {/if}

    {#if editingHere && editBox}
      {#if editingHere.kind !== "scan"}
        {@const e = editingHere}
        <div class="fmt" style="left:{Math.max(0, editBox.left * S - 2)}px; top:{Math.max(0, editBox.top * S - 46)}px">
          <label class="sz" title={t("Tamanho da letra")}>
            <input type="number" min="4" max="200" step="0.5" value={Math.round(e.size * 10) / 10}
              onchange={(ev) => { const v = Number(ev.currentTarget.value); if (v >= 4) { e.size = v; tick().then(grow); } }} aria-label={t("Tamanho da letra")} />
            <span>pt</span> <!-- i18n-ignore -->
          </label>
          <button class="icon-btn small" class:on={e.bold} aria-pressed={e.bold} title={t("Negrito")} aria-label={t("Negrito")} onclick={() => (e.bold = !e.bold)}><b>{t("Negrito").charAt(0)}</b></button>
          <button class="icon-btn small" class:on={e.italic} aria-pressed={e.italic} title={t("Itálico")} aria-label={t("Itálico")} onclick={() => (e.italic = !e.italic)}><i>{t("Itálico").charAt(0)}</i></button>
          <label class="color" title={t("Cor do texto")} style="--c:{rgb(e.color)}">
            <input type="color" value={"#" + e.color.map((v) => v.toString(16).padStart(2, "0")).join("")}
              oninput={(ev) => { const n = parseInt(ev.currentTarget.value.slice(1), 16); e.color = [(n >> 16) & 255, (n >> 8) & 255, n & 255]; }} aria-label={t("Cor do texto")} />
          </label>
          {#if e.kind === "block"}
            <span class="sep"></span>
            <button class="icon-btn small" title={t("Apagar este texto")} aria-label={t("Apagar este texto")} onclick={deleteBlock}><Icon name="trash" size={16} /></button>
          {/if}
          <span class="sep"></span>
          <button class="btn small subtle" onclick={() => (ed.editing = null)}>{t("Cancelar")}</button>
          <button class="btn small primary" onclick={commit}>{t("Aplicar")}</button>
        </div>
      {:else}
        <div class="fmt" style="left:{Math.max(0, editBox.left * S - 2)}px; top:{Math.max(0, editBox.top * S - 46)}px">
          <button class="icon-btn small" class:on={editingHere.bold} aria-pressed={editingHere.bold} title={t("Negrito")} aria-label={t("Negrito")}
            onclick={() => { if (editingHere?.kind === "scan") editingHere.bold = !editingHere.bold; }}><b>{t("Negrito").charAt(0)}</b></button>
          <span class="sep"></span>
          <button class="btn small subtle" onclick={() => (ed.editing = null)}>{t("Cancelar")}</button>
          <button class="btn small primary" onclick={commit}>{t("Aplicar")}</button>
        </div>
      {/if}
      <textarea class="editing" bind:this={editorEl} value={editingHere.text} style={editStyle} spellcheck="false"
        oninput={(ev) => { if (editingHere) editingHere.text = ev.currentTarget.value; grow(); }} onkeydown={editKey} aria-label={t("Texto")}
        placeholder={editingHere.kind === "new" ? t("Digite aqui") : ""}></textarea>
    {/if}
  </div>

  {#if items?.scanned && !ed.ocr[index] && visible}
    <div class="scan-hint layer">
      <Icon name="scan" size={18} />
      <span>{t("Página escaneada. Para mudar o texto, reconheça primeiro.")}</span>
      <button class="btn small primary" disabled={ed.ocrBusy != null} onclick={runOcr}>{ed.ocrBusy === index ? t("Reconhecendo…") : t("Reconhecer texto")}</button>
    </div>
  {/if}
</div>

<style>
  .page { position: relative; background: #fff; box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.06), 0 2px 10px rgba(20, 30, 60, 0.12); flex: none; }
  img, .blank { position: absolute; inset: 0; width: 100%; height: 100%; display: block; }
  .overlay { position: absolute; inset: 0; touch-action: none; }

  .blk, .img, .scanl { position: absolute; border-radius: 2px; background: transparent; cursor: text; }
  .blk:hover, .blk:focus-visible { outline: 1px solid color-mix(in srgb, var(--acc) 70%, transparent); background: color-mix(in srgb, var(--acc) 6%, transparent); }
  .img { cursor: move; }
  .img:hover { outline: 1px dashed color-mix(in srgb, var(--acc) 70%, transparent); }
  .img.on { outline: 2px solid var(--acc); }
  .scanl { outline: 1px dashed color-mix(in srgb, var(--acc) 60%, transparent); }
  .scanl:hover { background: color-mix(in srgb, var(--acc) 10%, transparent); }

  .field-in { position: absolute; border: 1px solid color-mix(in srgb, var(--acc) 50%, transparent); background: rgba(232, 240, 255, 0.92); color: #111; padding: 0 3px; border-radius: 2px; font-family: Arial, sans-serif; }
  .field-in:focus { outline: 2px solid var(--acc); outline-offset: 0; }
  .field-in.check { appearance: auto; margin: 0; accent-color: var(--acc); }

  .live { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; overflow: visible; }
  .ghost { position: absolute; outline: 2px dashed var(--acc); background: color-mix(in srgb, var(--acc) 8%, transparent); pointer-events: none; }

  .editing {
    position: absolute;
    z-index: 3;
    resize: none;
    overflow: hidden;
    border: 0;
    outline: 2px solid var(--acc);
    outline-offset: 1px;
    border-radius: 1px;
    background: #fff;
    padding: 2px;
    white-space: pre-wrap;
    caret-color: var(--acc);
  }
  .fmt, .sel-bar {
    position: absolute;
    z-index: 4;
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 3px;
    background: var(--layer);
    color: var(--text);
    border: 1px solid var(--stroke);
    border-radius: 6px;
    box-shadow: var(--shadow-pop);
    white-space: nowrap;
    cursor: default;
  }
  .sz { display: flex; align-items: center; gap: 2px; padding: 0 6px 0 4px; font-size: 12px; color: var(--text-2); }
  .sz input { width: 48px; height: 26px; border: 1px solid var(--stroke-strong); border-radius: 4px; background: var(--layer); padding: 0 4px; font-size: 13px; }
  .color { position: relative; width: 28px; height: 28px; display: grid; place-items: center; border-radius: 4px; cursor: pointer; }
  .color:hover { background: var(--layer-hover); }
  .color::after { content: ""; width: 16px; height: 16px; border-radius: 50%; background: var(--c); box-shadow: 0 0 0 1px var(--stroke-strong); }
  .color input { position: absolute; inset: 0; opacity: 0; cursor: pointer; }
  .sep { width: 1px; height: 20px; background: var(--stroke); margin: 0 4px; }

  .scan-hint { position: absolute; left: 50%; top: 16px; transform: translateX(-50%); display: flex; align-items: center; gap: 10px; padding: 8px 8px 8px 12px; z-index: 2; white-space: nowrap; }
  .scan-hint > :global(svg) { color: var(--acc); }
</style>
