import { api, type Edit, type EdState, type OcrLine, type PageInfo, type Rect4, type RGB, type TextBlock } from "./api";

export type Tool = "select" | "text" | "pen" | "highlight" | "rect" | "ellipse" | "line" | "whiteout" | "image";

/** Página sem rotação: tamanho em pontos e rotação de exibição. */
export interface Geo {
  uw: number;
  uh: number;
  rot: number;
}

export function geoOf(p: PageInfo): Geo {
  const rot = ((p.rotation % 360) + 360) % 360;
  return rot % 180 === 90 ? { uw: p.h, uh: p.w, rot } : { uw: p.w, uh: p.h, rot };
}

/** Ponto do PDF (origem embaixo à esquerda) → ponto na tela da página (origem em cima à esquerda), em pontos. */
export function toView(x: number, y: number, g: Geo): [number, number] {
  switch (g.rot) {
    case 90: return [y, x];
    case 180: return [g.uw - x, y];
    case 270: return [g.uh - y, g.uw - x];
    default: return [x, g.uh - y];
  }
}

export function toUser(dx: number, dy: number, g: Geo): [number, number] {
  switch (g.rot) {
    case 90: return [dy, dx];
    case 180: return [g.uw - dx, dy];
    case 270: return [g.uw - dy, g.uh - dx];
    default: return [dx, g.uh - dy];
  }
}

export interface Box { left: number; top: number; width: number; height: number }

export function boxOf(r: Rect4, g: Geo): Box {
  const [ax, ay] = toView(r[0], r[1], g);
  const [bx, by] = toView(r[2], r[3], g);
  return { left: Math.min(ax, bx), top: Math.min(ay, by), width: Math.abs(bx - ax), height: Math.abs(by - ay) };
}

export function rectOf(b: Box, g: Geo): Rect4 {
  const [ax, ay] = toUser(b.left, b.top, g);
  const [bx, by] = toUser(b.left + b.width, b.top + b.height, g);
  return [Math.min(ax, bx), Math.min(ay, by), Math.max(ax, bx), Math.max(ay, by)];
}

export const rgb = (c: RGB) => `rgb(${c[0]},${c[1]},${c[2]})`;
export function hexToRgb(h: string): RGB {
  const n = parseInt(h.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}
export const rgbToHex = (c: RGB) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");

export type Editing =
  | { kind: "block"; page: number; block: TextBlock; text: string; size: number; color: RGB; bold: boolean; italic: boolean }
  | { kind: "new"; page: number; left: number; top: number; text: string; size: number; color: RGB; bold: boolean; italic: boolean; family: string }
  | { kind: "scan"; page: number; line: OcrLine; index: number; text: string; bold: boolean };

export type Selected = { page: number; kind: "image"; obj: number; rect: Rect4 } | null;

/** Imagem esperando lugar na página (arquivo ou assinatura desenhada). */
export interface PendingImage { path?: string; png?: number[]; url: string; ratio: number }

export class Ed {
  sid: number;
  path: string;
  name: string;
  pages = $state<PageInfo[]>([]);
  versions = $state<number[]>([]);
  canUndo = $state(false);
  canRedo = $state(false);
  dirty = $state(false);
  busy = $state(false);
  error = $state<string | null>(null);
  scale = $state(1);
  current = $state(0);

  tool = $state<Tool>("select");
  color = $state<RGB>([28, 48, 140]);
  strokeW = $state(2);
  textSize = $state(12);
  family = $state("sans");
  highlight = $state<RGB>([255, 226, 0]);

  editing = $state<Editing | null>(null);
  selected = $state<Selected>(null);
  pending = $state<PendingImage | null>(null);
  /** linhas reconhecidas por OCR, por página */
  ocr = $state<Record<number, OcrLine[]>>({});
  ocrBusy = $state<number | null>(null);
  savedTo = $state<string | null>(null);
  /** cada página registra como confirmar o texto em edição */
  commitFns = new Map<number, () => Promise<void>>();

  async flush() {
    const e = this.editing;
    if (e) await this.commitFns.get(e.page)?.();
  }

  constructor(sid: number, path: string, name: string, pages: PageInfo[]) {
    this.sid = sid;
    this.path = path;
    this.name = name;
    this.pages = pages;
    this.versions = pages.map(() => 0);
  }

  sync(st: EdState, page: number | null) {
    const sameCount = st.pages.length === this.pages.length;
    this.pages = st.pages;
    this.canUndo = st.can_undo;
    this.canRedo = st.can_redo;
    this.dirty = st.dirty;
    if (page != null && sameCount) {
      this.versions[page] = (this.versions[page] ?? 0) + 1;
    } else {
      this.versions = st.pages.map((_, i) => (this.versions[i] ?? 0) + 1);
      this.ocr = {};
    }
  }

  async run<T>(fn: () => Promise<T>): Promise<T | undefined> {
    this.busy = true;
    this.error = null;
    try {
      return await fn();
    } catch (e) {
      this.error = String(e).charAt(0).toUpperCase() + String(e).slice(1);
    } finally {
      this.busy = false;
    }
  }

  async apply(edit: Edit) {
    this.selected = null;
    const st = await this.run(() => api.edApply(this.sid, edit));
    if (st) this.sync(st, edit.kind === "rotate_page" || edit.kind === "delete_page" ? null : edit.page);
  }

  async undo(redo = false) {
    if (redo ? !this.canRedo : !this.canUndo) return;
    this.editing = null;
    this.selected = null;
    const st = await this.run(() => api.edUndo(this.sid, redo));
    if (st) this.sync(st, null);
  }
}
