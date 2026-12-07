import { decimalSep, num, t } from "./i18n.svelte";
import { invoke } from "@tauri-apps/api/core";

export type Category = "audio" | "video" | "image" | "document" | "sheet" | "slides" | "pdf";
export type Status = "pending" | "queued" | "running" | "done" | "error" | "canceled";

export interface Job {
  id: number;
  input: string;
  inputs: string[];
  name: string;
  ext: string;
  category: Category | null;
  size: number;
  targets: string[];
  target: string | null;
  status: Status;
  progress: number;
  note: string | null;
  output: string | null;
  size_out: number;
  error: string | null;
  error_code: string | null;
  origin: "app" | "shell" | "watch";
  trim: [number, number] | null;
}

export interface WatchRule {
  id: number;
  folder: string;
  kind: string;
  target: string;
  move_originals: boolean;
  enabled: boolean;
}

export interface Settings {
  theme: "system" | "light" | "dark";
  accent: string;
  intro: boolean;
  sound: boolean;
  close_to_tray: boolean;
  output_mode: "same" | "fixed";
  output_dir: string | null;
  parallel: number;
  whisper_model: "fast" | "accurate";
  whisper_lang: string;
  /** idioma da interface: auto | pt | en | es | fr | de */
  lang: string;
  autostart: boolean;
  watch: WatchRule[];
  watch_paused: boolean;
}

export interface HistoryItem {
  input: string;
  output: string;
  target: string;
  ok: boolean;
  size_in: number;
  size_out: number;
  time: number;
}

export interface ScanResult {
  root: string;
  files: string[];
  types: { ext: string; count: number; category: Category | null }[];
  truncated: boolean;
}

export interface ModuleState {
  key: string;
  label: string;
  installed: boolean;
  external: string | null;
  size: number;
}

export interface ModulesInfo {
  modules: ModuleState[];
  office: string | null;
  modules_dir: string;
}

export interface ModuleProgress {
  module: string;
  progress: number;
  status: string;
}

export interface PageInfo {
  w: number;
  h: number;
  rotation: number;
}

export interface PdfInfo {
  pages: PageInfo[];
  has_text: boolean;
}

export interface PageRef {
  path: string;
  page: number;
  rotate: number;
}

export interface EdDoc {
  sid: number;
  name: string;
  path: string;
  pages: PageInfo[];
}

export interface EdState {
  pages: PageInfo[];
  can_undo: boolean;
  can_redo: boolean;
  dirty: boolean;
}

export type Rect4 = [number, number, number, number];
export type RGB = [number, number, number];

export interface TextBlock {
  objs: number[];
  rect: Rect4;
  text: string;
  size: number;
  color: RGB;
  font: string;
  bold: boolean;
  italic: boolean;
  serif: boolean;
  mono: boolean;
  align: string;
  line_h: number;
  first_x: number;
  baseline: number;
  lines: number;
}

export interface PageItems {
  blocks: TextBlock[];
  images: { obj: number; rect: Rect4 }[];
  fields: { annot: number; name: string; kind: "text" | "checkbox"; value: string; checked: boolean; rect: Rect4 }[];
  scanned: boolean;
  uw: number;
  uh: number;
  rotation: number;
}

export interface OcrLine {
  text: string;
  x: number;
  y: number;
  w: number;
  h: number;
  bg: RGB;
  fg: RGB;
}

export type Edit =
  | { kind: "text"; page: number; block: Omit<TextBlock, "text" | "lines">; text: string; size?: number; color?: RGB; bold?: boolean; italic?: boolean }
  | { kind: "add_text"; page: number; x: number; y: number; text: string; size: number; color: RGB; bold: boolean; italic: boolean; family: string }
  | { kind: "ink"; page: number; points: [number, number][]; color: RGB; width: number; opacity?: number }
  | { kind: "shape"; page: number; rect: Rect4; shape: "rect" | "ellipse"; stroke: RGB | null; fill: RGB | null; width: number }
  | { kind: "line"; page: number; from: [number, number]; to: [number, number]; color: RGB; width: number }
  | { kind: "highlight"; page: number; rect: Rect4; color: RGB }
  | { kind: "whiteout"; page: number; rect: Rect4; color?: RGB }
  | { kind: "image"; page: number; rect: Rect4; path?: string; png?: number[] }
  | { kind: "delete"; page: number; objs: number[] }
  | { kind: "move"; page: number; objs: number[]; dx: number; dy: number }
  | { kind: "field"; page: number; annot: number; value?: string; checked?: boolean }
  | { kind: "scanned"; page: number; rect: Rect4; text: string; size: number; bg: RGB; fg: RGB; bold?: boolean }
  | { kind: "rotate_page"; page: number; delta: number }
  | { kind: "delete_page"; page: number };

export interface Startup {
  paths: string[];
  trim: number | null;
  edit: string | null;
}

export const api = {
  listJobs: () => invoke<Job[]>("list_jobs"),
  addPaths: (paths: string[], target: string | null = null, start = false) =>
    invoke<Job[]>("add_paths", { paths, target, start }),
  setTarget: (id: number, target: string) => invoke("set_target", { id, target }),
  setTrim: (id: number, start: number, end: number) => invoke("set_trim", { id, start, end }),
  start: (ids: number[] | null = null) => invoke("start_jobs", { ids }),
  cancel: (id: number) => invoke("cancel_job", { id }),
  remove: (id: number) => invoke("remove_job", { id }),
  clearFinished: () => invoke("clear_finished"),
  classify: (paths: string[]) => invoke<{ files: string[]; dirs: string[] }>("classify_paths", { paths }),
  scanFolder: (path: string, recursive: boolean) => invoke<ScanResult>("scan_folder", { path, recursive }),
  mediaInfo: (path: string) => invoke<{ duration: number | null; video: boolean; audio: boolean }>("media_info", { path }),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke("save_settings", { settings }),
  history: () => invoke<HistoryItem[]>("get_history"),
  clearHistory: () => invoke("clear_history"),
  modules: () => invoke<ModulesInfo>("modules_info"),
  moduleDownload: (key: string) => invoke("module_download", { key }),
  moduleRemove: (key: string) => invoke("module_remove", { key }),
  installOffice: () => invoke("install_office"),
  reveal: (path: string) => invoke("reveal", { path }),
  open: (path: string) => invoke("open_path", { path }),
  shellStatus: () => invoke<"on" | "off" | "other">("shell_menu_status"),
  shellSet: (enable: boolean) => invoke<"on" | "off" | "other">("shell_menu_set", { enable }),
  paste: () => invoke<{ jobs: Job[]; folders: string[]; image: string | null }>("paste_clipboard"),
  startup: () => invoke<Startup>("take_startup"),
  miniDone: () => invoke("mini_done"),
  quit: () => invoke("quit"),
  suggestOutput: (path: string, suffix: string, ext: string) => invoke<string>("suggest_output", { path, suffix, ext }),

  pdfInfo: (path: string, password: string | null = null) => invoke<PdfInfo>("pdf_info", { path, password }),
  pdfThumb: (path: string, page: number, width: number, password: string | null = null) =>
    invoke<ArrayBuffer>("pdf_thumb", { path, password, page, width }),
  pdfCompose: (items: PageRef[], out: string, passwords: Record<string, string> = {}) =>
    invoke<string>("pdf_compose", { items, passwords, out }),
  pdfSplit: (path: string, groups: number[][], password: string | null = null) =>
    invoke<string[]>("pdf_split", { path, password, groups }),
  pdfFromImages: (images: string[], out: string) => invoke<string>("pdf_from_images", { images, out }),
  pdfProtect: (path: string, password: string, out: string) => invoke<string>("pdf_protect", { path, password, out }),
  pdfUnlock: (path: string, password: string, out: string) => invoke<string>("pdf_unlock", { path, password, out }),
  pdfNeedsPassword: (path: string) => invoke<boolean>("pdf_needs_password", { path }),

  edOpen: (path: string, password: string | null = null) => invoke<EdDoc>("ed_open", { path, password }),
  edRender: (sid: number, page: number, width: number) => invoke<ArrayBuffer>("ed_render", { sid, page, width }),
  edItems: (sid: number, page: number) => invoke<PageItems>("ed_items", { sid, page }),
  edApply: (sid: number, edit: Edit) => invoke<EdState>("ed_apply", { sid, edit }),
  edUndo: (sid: number, redo = false) => invoke<EdState>("ed_undo", { sid, redo }),
  edState: (sid: number) => invoke<EdState>("ed_state", { sid }),
  edSave: (sid: number, out: string | null = null) => invoke<string>("ed_save", { sid, out }),
  edClose: (sid: number) => invoke("ed_close", { sid }),
  edOcr: (sid: number, page: number) => invoke<OcrLine[]>("ed_ocr", { sid, page }),
};

/** Bytes de imagem que vêm do backend → URL para <img>. */
export function blobUrl(buf: ArrayBuffer, type = "image/jpeg"): string {
  return URL.createObjectURL(new Blob([buf], { type }));
}

// ---------------------------------------------------------------- aparência

/** Destaques com contraste conferido nos dois temas (texto branco no claro, escuro no escuro). */
export const ACCENTS: Record<string, { name: string; light: string; lightHover: string; dark: string; darkHover: string }> = {
  cobalt: { get name() { return t("Cobalto"); }, light: "#2e5be8", lightHover: "#2549c9", dark: "#7b97ff", darkHover: "#95acff" },
  teal: { get name() { return t("Petróleo"); }, light: "#0f7c80", lightHover: "#0b676b", dark: "#4cc9c4", darkHover: "#6fd6d2" },
  violet: { get name() { return t("Violeta"); }, light: "#6b4fd8", lightHover: "#5a3fc4", dark: "#a996ff", darkHover: "#bcadff" },
  green: { get name() { return t("Verde"); }, light: "#18804a", lightHover: "#126b3d", dark: "#5ccb8e", darkHover: "#7ad7a5" },
  orange: { get name() { return t("Âmbar"); }, light: "#b45309", lightHover: "#974407", dark: "#f3a94e", darkHover: "#f6bb70" },
  graphite: { get name() { return t("Grafite"); }, light: "#3d4452", lightHover: "#2c323d", dark: "#c3c8d4", darkHover: "#d6dae3" },
};

let currentAccent = "cobalt";
let mq: MediaQueryList | null = null;

function effectiveDark(theme: string): boolean {
  if (theme === "dark") return true;
  if (theme === "light") return false;
  return matchMedia("(prefers-color-scheme: dark)").matches;
}

export function applyAppearance(theme: string, accent: string) {
  currentAccent = ACCENTS[accent] ? accent : "cobalt";
  const root = document.documentElement;
  const paint = () => {
    const dark = effectiveDark(theme);
    root.dataset.theme = dark ? "dark" : "light";
    const a = ACCENTS[currentAccent];
    root.style.setProperty("--acc", dark ? a.dark : a.light);
    root.style.setProperty("--acc-hover", dark ? a.darkHover : a.lightHover);
  };
  paint();
  if (mq) mq.onchange = null;
  if (theme === "system") {
    mq = matchMedia("(prefers-color-scheme: dark)");
    mq.onchange = paint;
  }
}

// ---------------------------------------------------------------- textos

export const CATEGORY_LABEL: Record<Category, string> = {
  get audio() {
    return t("Áudio");
  },
  get video() {
    return t("Vídeo");
  },
  get image() {
    return t("Imagem");
  },
  get document() {
    return t("Documento");
  },
  get sheet() {
    return t("Planilha");
  },
  get slides() {
    return t("Apresentação");
  },
  pdf: "PDF",
};

const ACTIONS = new Set(["trim", "clean", "compress", "ocr", "merge"]);

export function isAction(t: string, category: Category | null): boolean {
  return ACTIONS.has(t) || /^fit\d/.test(t) || ((category === "audio" || category === "video") && (t === "txt" || t === "srt"));
}

export function targetLabel(tg: string, category: Category | null): string {
  if (tg === "trim") return t("Cortar trecho");
  if (tg === "clean") return t("Remover dados pessoais");
  if (tg === "compress") return t("Comprimir");
  if (tg === "ocr") return t("Tornar pesquisável (OCR)");
  if (tg === "merge") return t("Juntar PDFs");
  const fit = /^fit(\d+(?:\.\d+)?)$/.exec(tg);
  if (fit) {
    const n = fit[1];
    if (category === "video") {
      if (n === "16") return t("Caber em 16 MB (WhatsApp)");
      if (n === "10") return t("Caber em 10 MB (Discord)");
      if (n === "25") return t("Caber em 25 MB (e-mail)");
    }
    return t("Caber em {n} MB", { n });
  }
  if (category === "audio" || category === "video") {
    if (tg === "txt") return t("Transcrever (texto)");
    if (tg === "srt") return t("Legendas (SRT)");
  }
  if (category === "video" && (tg === "mp3" || tg === "m4a")) return t("{f} (só o áudio)", { f: tg.toUpperCase() });
  if (category === "video" && tg === "gif") return t("GIF animado");
  if (category === "pdf" && (tg === "png" || tg === "jpg")) return t("{f} (páginas)", { f: tg.toUpperCase() });
  if (category === "pdf" && tg === "txt") return t("Texto (TXT)");
  return tg.toUpperCase();
}

export function formatSize(n: number): string {
  if (n < 1024) return `${n} B`;
  const u = ["KB", "MB", "GB", "TB"];
  let v = n / 1024;
  let i = 0;
  while (v >= 1024 && i < u.length - 1) {
    v /= 1024;
    i++;
  }
  return `${num(v, v < 10 ? 1 : 0)} ${u[i]}`;
}

export function formatTime(s: number): string {
  if (!isFinite(s) || s < 0) s = 0;
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  const ss = sec.toFixed(1).padStart(4, "0").replace(".", decimalSep());
  return h ? `${h}:${String(m).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}

export function parseTime(t: string): number | null {
  const parts = t.trim().replace(",", ".").split(":").map(Number);
  if (parts.some((p) => !isFinite(p) || p < 0)) return null;
  return parts.reduce((acc, p) => acc * 60 + p, 0);
}

export const baseName = (p: string) => p.split(/[\\/]/).pop() ?? p;
export const extOf = (p: string) => {
  const b = baseName(p);
  const i = b.lastIndexOf(".");
  return i > 0 ? b.slice(i + 1).toLowerCase() : "";
};
export const capitalize = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);

const EXT_CATEGORY: Record<string, Category> = {};
for (const [cat, exts] of Object.entries({
  audio: "mp3 wav flac m4a aac ogg oga opus wma aiff aif amr",
  video: "mp4 mkv webm mov avi wmv flv m4v 3gp mpg mpeg ts mts gif",
  image: "png jpg jpeg webp bmp tif tiff ico avif", // i18n-ignore
  document: "docx doc odt rtf txt srt", // i18n-ignore
  sheet: "xlsx xls ods csv", // i18n-ignore
  slides: "pptx ppt odp", // i18n-ignore
  pdf: "pdf",
})) for (const e of exts.split(" ")) EXT_CATEGORY[e] = cat as Category;

export const categoryOfExt = (ext: string): Category | null => EXT_CATEGORY[ext.toLowerCase()] ?? null;
