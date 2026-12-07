//! Motor de PDF. O PDFium (baixado sob demanda) roda numa thread própria: os objetos
//! dele não podem trocar de thread, então cada pedido vira uma tarefa nessa fila.
//! Senha, compressão e limpeza de metadados usam o lopdf (compilado no app).

use pdfium_render::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};
use tauri::AppHandle;

use crate::modules::{self, Module};
use crate::ocr;
use crate::i18n;

type Task = Box<dyn FnOnce(&mut Ctx) + Send>;
static WORKER: OnceLock<Mutex<mpsc::Sender<Task>>> = OnceLock::new();

pub struct Ctx {
    lib_dir: PathBuf,
    pdfium: Option<&'static Pdfium>,
    sessions: HashMap<u64, Session>,
    next_session: u64,
    /// documentos abertos recentemente (miniaturas)
    cache: Vec<(String, PdfDocument<'static>)>,
    font_bytes: HashMap<PathBuf, Vec<u8>>,
}

/// Roda `f` na thread do PDFium (baixa o motor se faltar) e espera o resultado.
pub fn run<R: Send + 'static>(
    app: &AppHandle,
    f: impl FnOnce(&mut Ctx) -> Result<R, String> + Send + 'static,
) -> Result<R, String> {
    let dll = modules::ensure(app, Module::Pdfium)?;
    let dir = dll.parent().map(Path::to_path_buf).unwrap_or_default();
    let tx = WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Task>();
        std::thread::spawn(move || {
            ocr::init_thread();
            let mut ctx = Ctx {
                lib_dir: PathBuf::new(),
                pdfium: None,
                sessions: HashMap::new(),
                next_session: 1,
                cache: vec![],
                font_bytes: HashMap::new(),
            };
            for task in rx {
                task(&mut ctx);
            }
        });
        Mutex::new(tx)
    });
    let (rtx, rrx) = mpsc::channel();
    let task: Task = Box::new(move |ctx: &mut Ctx| {
        ctx.lib_dir = dir;
        let _ = rtx.send(f(ctx));
    });
    tx.lock().unwrap().send(task).map_err(|_| i18n::t("o motor de PDF parou"))?;
    rrx.recv().map_err(|_| i18n::t("o motor de PDF parou"))?
}

/// Erro legível. "needs_password" é tratado pela interface.
fn perr(e: PdfiumError) -> String {
    let s = format!("{e:?}");
    if s.contains("Password") {
        "needs_password".into()
    } else if s.contains("Format") || s.contains("File") {
        i18n::t("o arquivo não é um PDF válido ou está corrompido")
    } else {
        i18n::tf("falha no motor de PDF ({e})", &[("e", &s)])
    }
}

impl Ctx {
    fn pdfium(&mut self) -> Result<&'static Pdfium, String> {
        if let Some(p) = self.pdfium {
            return Ok(p);
        }
        let lib = Pdfium::pdfium_platform_library_name_at_path(&self.lib_dir);
        let bindings = Pdfium::bind_to_library(&lib).map_err(|e| i18n::tf("não consegui carregar o motor de PDF: {e}", &[("e", &format!("{e:?}"))]))?;
        let p: &'static Pdfium = Box::leak(Box::new(Pdfium::new(bindings)));
        self.pdfium = Some(p);
        Ok(p)
    }

    /// Abre lendo tudo para a memória (assim dá para salvar por cima do original).
    pub fn load(&mut self, path: &Path, password: Option<&str>) -> Result<PdfDocument<'static>, String> {
        let bytes = std::fs::read(path).map_err(|e| i18n::tf("não consegui ler o arquivo: {e}", &[("e", &e)]))?;
        let p = self.pdfium()?;
        p.load_pdf_from_byte_vec(bytes, password).map_err(perr)
    }

    fn new_doc(&mut self) -> Result<PdfDocument<'static>, String> {
        self.pdfium()?.create_new_pdf().map_err(perr)
    }

    fn cached(&mut self, path: &str, password: Option<&str>) -> Result<&PdfDocument<'static>, String> {
        if let Some(i) = self.cache.iter().position(|(p, _)| p == path) {
            let item = self.cache.remove(i);
            self.cache.push(item);
        } else {
            let doc = self.load(Path::new(path), password)?;
            self.cache.push((path.to_string(), doc));
            if self.cache.len() > 3 {
                self.cache.remove(0);
            }
        }
        Ok(&self.cache.last().unwrap().1)
    }

    fn font_data(&mut self, path: &Path) -> Result<Vec<u8>, String> {
        if let Some(b) = self.font_bytes.get(path) {
            return Ok(b.clone());
        }
        let b = std::fs::read(path).map_err(|e| i18n::tf("fonte não encontrada: {e}", &[("e", &e)]))?;
        self.font_bytes.insert(path.to_path_buf(), b.clone());
        Ok(b)
    }
}

fn save(doc: &PdfDocument, out: &Path) -> Result<(), String> {
    let tmp = out.with_extension("pdf.part");
    doc.save_to_file(&tmp).map_err(perr)?;
    std::fs::rename(&tmp, out).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        i18n::tf("não consegui gravar o PDF: {e}", &[("e", &e)])
    })
}

fn rot_from(deg: i32) -> PdfPageRenderRotation {
    match deg.rem_euclid(360) {
        90 => PdfPageRenderRotation::Degrees90,
        180 => PdfPageRenderRotation::Degrees180,
        270 => PdfPageRenderRotation::Degrees270,
        _ => PdfPageRenderRotation::None,
    }
}

fn rot_deg(r: PdfPageRenderRotation) -> i32 {
    match r {
        PdfPageRenderRotation::None => 0,
        PdfPageRenderRotation::Degrees90 => 90,
        PdfPageRenderRotation::Degrees180 => 180,
        PdfPageRenderRotation::Degrees270 => 270,
    }
}

fn encode(img: &image::DynamicImage, fmt: &str) -> Result<Vec<u8>, String> {
    let mut buf = Cursor::new(vec![]);
    match fmt {
        "png" => img.write_to(&mut buf, image::ImageFormat::Png),
        _ => {
            let rgb = img.to_rgb8();
            let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 88);
            rgb.write_with_encoder(enc)
        }
    }
    .map_err(|e| e.to_string())?;
    Ok(buf.into_inner())
}

fn render(page: &PdfPage, width: i32) -> Result<image::DynamicImage, String> {
    let cfg = PdfRenderConfig::new()
        .set_target_width(width.max(16))
        .render_form_data(true)
        .render_annotations(true);
    page.render_with_config(&cfg).map_err(perr)?.as_image().map_err(perr)
}

// ---------------------------------------------------------------- informação e miniaturas

#[derive(Serialize, Clone)]
pub struct PageInfo {
    /// tamanho como aparece na tela (já girado), em pontos
    pub w: f32,
    pub h: f32,
    pub rotation: i32,
}

#[derive(Serialize)]
pub struct PdfInfo {
    pub pages: Vec<PageInfo>,
    pub has_text: bool,
}

fn page_infos(doc: &PdfDocument) -> Vec<PageInfo> {
    doc.pages()
        .iter()
        .map(|p| PageInfo {
            w: p.width().value,
            h: p.height().value,
            rotation: p.rotation().map(rot_deg).unwrap_or(0),
        })
        .collect()
}

fn page_has_text(page: &PdfPage) -> bool {
    page.text().map(|t| t.all().trim().chars().count() > 8).unwrap_or(false)
}

pub fn info(ctx: &mut Ctx, path: &str, password: Option<&str>) -> Result<PdfInfo, String> {
    let doc = ctx.cached(path, password)?;
    let pages = page_infos(doc);
    let has_text = doc.pages().iter().take(5).any(|p| page_has_text(&p));
    Ok(PdfInfo { pages, has_text })
}

pub fn thumb(ctx: &mut Ctx, path: &str, password: Option<&str>, page: i32, width: i32) -> Result<Vec<u8>, String> {
    let doc = ctx.cached(path, password)?;
    let p = doc.pages().get(page).map_err(perr)?;
    encode(&render(&p, width)?, "jpg")
}

// ---------------------------------------------------------------- montar, dividir, extrair

#[derive(Deserialize, Clone, Debug)]
pub struct PageRef {
    pub path: String,
    pub page: i32,
    /// graus extras no sentido horário
    #[serde(default)]
    pub rotate: i32,
}

/// Monta um PDF novo com as páginas na ordem dada: serve para juntar, reordenar,
/// girar, apagar e extrair.
pub fn compose(ctx: &mut Ctx, items: &[PageRef], passwords: &HashMap<String, String>, out: &Path) -> Result<(), String> {
    if items.is_empty() {
        return Err(i18n::t("nenhuma página escolhida"));
    }
    let mut sources: HashMap<String, PdfDocument<'static>> = HashMap::new();
    for it in items {
        if !sources.contains_key(&it.path) {
            let d = ctx.load(Path::new(&it.path), passwords.get(&it.path).map(String::as_str))?;
            sources.insert(it.path.clone(), d);
        }
    }
    let mut doc = ctx.new_doc()?;
    for (i, it) in items.iter().enumerate() {
        let src = &sources[&it.path];
        let dest = i as PdfPageIndex;
        doc.pages_mut().copy_page_from_document(src, it.page, dest).map_err(perr)?;
        if it.rotate.rem_euclid(360) != 0 {
            let mut p = doc.pages().get(dest).map_err(perr)?;
            let cur = p.rotation().map(rot_deg).unwrap_or(0);
            p.set_rotation(rot_from(cur + it.rotate));
        }
    }
    save(&doc, out)
}

/// Uma parte por grupo de páginas (índices a partir de 0).
pub fn split(ctx: &mut Ctx, path: &str, password: Option<&str>, groups: &[Vec<i32>], out_dir: &Path, stem: &str) -> Result<Vec<String>, String> {
    let src = ctx.load(Path::new(path), password)?;
    let mut outs = vec![];
    for (gi, g) in groups.iter().enumerate() {
        let mut doc = ctx.new_doc()?;
        for (i, p) in g.iter().enumerate() {
            doc.pages_mut().copy_page_from_document(&src, *p, i as PdfPageIndex).map_err(perr)?;
        }
        let label = if g.len() == 1 {
            i18n::tf("pág. {n}", &[("n", &(g[0] + 1))])
        } else {
            i18n::tf("pág. {a}-{b}", &[("a", &(g[0] + 1)), ("b", &(g[g.len() - 1] + 1))])
        };
        let out = crate::util::unique_path(out_dir, &format!("{stem} ({label})"), "pdf");
        let _ = gi;
        save(&doc, &out)?;
        outs.push(out.display().to_string());
    }
    Ok(outs)
}

/// Cada página vira uma imagem numa pasta "nome (páginas)". Devolve a pasta.
pub fn to_images(ctx: &mut Ctx, path: &Path, fmt: &str, out_dir: &Path, progress: &dyn Fn(f64)) -> Result<PathBuf, String> {
    let doc = ctx.load(path, None)?;
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = crate::util::unique_dir(out_dir, &format!("{stem} ({})", i18n::t("páginas")));
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let n = doc.pages().len();
    for (i, page) in doc.pages().iter().enumerate() {
        // ~150 DPI
        let w = ((page.width().value / 72.0) * 150.0).round() as i32;
        let img = render(&page, w.clamp(200, 5000))?;
        let bytes = encode(&img, fmt)?;
        std::fs::write(folder.join(format!("{stem} - {:03}.{fmt}", i + 1)), bytes).map_err(|e| e.to_string())?;
        progress((i + 1) as f64 / n.max(1) as f64);
    }
    Ok(folder)
}

pub fn to_text(ctx: &mut Ctx, path: &Path, out: &Path) -> Result<(), String> {
    let doc = ctx.load(path, None)?;
    let mut s = String::new();
    for (i, page) in doc.pages().iter().enumerate() {
        if i > 0 {
            s.push_str("\r\n\r\n");
        }
        let t = page.text().map(|t| t.all()).unwrap_or_default().replace('\u{2010}', "-").replace('\u{a0}', " ");
        s.push_str(&t.replace("\r\n", "\n").replace('\n', "\r\n"));
    }
    if s.trim().is_empty() {
        return Err(i18n::t("este PDF não tem texto (é escaneado?). Use “Tornar pesquisável” antes"));
    }
    std::fs::write(out, s.as_bytes()).map_err(|e| e.to_string())
}

/// Junta imagens (JPEG mantém a compressão original) num PDF A4, uma por página.
pub fn images_to_pdf(ctx: &mut Ctx, images: &[PathBuf], out: &Path) -> Result<(), String> {
    let mut doc = ctx.new_doc()?;
    for img_path in images {
        let ext = crate::formats::ext_of(img_path);
        let mut obj = if ext == "jpg" || ext == "jpeg" {
            PdfPageImageObject::new_from_jpeg_file(&doc, img_path).map_err(perr)?
        } else {
            let im = image::open(img_path).map_err(|e| i18n::tf("não consegui abrir a imagem: {e}", &[("e", &e)]))?;
            PdfPageImageObject::new(&doc, &im).map_err(perr)?
        };
        let (pw, ph) = (obj.width().map_err(perr)? as f32, obj.height().map_err(perr)? as f32);
        let landscape = pw > ph;
        let (page_w, page_h) = if landscape { (842.0, 595.0) } else { (595.0, 842.0) };
        let margin = 24.0;
        let s = ((page_w - 2.0 * margin) / pw).min((page_h - 2.0 * margin) / ph);
        let (w, h) = (pw * s, ph * s);
        obj.scale(w, h).map_err(perr)?;
        obj.translate(PdfPoints::new((page_w - w) / 2.0), PdfPoints::new((page_h - h) / 2.0)).map_err(perr)?;
        let mut page = doc
            .pages_mut()
            .create_page_at_end(PdfPagePaperSize::new_custom(PdfPoints::new(page_w), PdfPoints::new(page_h)))
            .map_err(perr)?;
        page.objects_mut().add_image_object(obj).map_err(perr)?;
    }
    save(&doc, out)
}

// ---------------------------------------------------------------- OCR: tornar pesquisável

/// Escreve texto invisível sobre as páginas escaneadas (dá para buscar e copiar).
pub fn make_searchable(ctx: &mut Ctx, path: &Path, out: &Path, progress: &dyn Fn(f64)) -> Result<usize, String> {
    let mut doc = ctx.load(path, None)?;
    let font = doc.fonts_mut().helvetica();
    let n = doc.pages().len();
    let mut done = 0;
    for i in 0..n {
        let mut page = doc.pages().get(i).map_err(perr)?;
        progress(i as f64 / n.max(1) as f64);
        if page_has_text(&page) {
            continue;
        }
        let lines = ocr_page(&mut page)?;
        if lines.is_empty() {
            continue;
        }
        page.set_content_regeneration_strategy(PdfPageContentRegenerationStrategy::Manual);
        for line in &lines {
            for w in &line.words {
                let size = (w.h * 0.92).max(1.0);
                let mut t = PdfPageTextObject::new(&doc, &w.text, font, PdfPoints::new(size)).map_err(perr)?;
                t.set_render_mode(PdfPageTextRenderMode::Invisible).map_err(perr)?;
                let mut added = page.objects_mut().add_text_object(t).map_err(perr)?;
                let natural = added.width().map(|p| p.value).unwrap_or(0.0);
                let sx = if natural > 0.5 { w.w / natural } else { 1.0 };
                added.scale(sx, 1.0).map_err(perr)?;
                added.translate(PdfPoints::new(w.x), PdfPoints::new(w.y + w.h * 0.2)).map_err(perr)?;
            }
        }
        page.regenerate_content().map_err(perr)?;
        done += 1;
    }
    progress(1.0);
    if done == 0 {
        return Err(i18n::t("nenhuma página precisava de OCR (o PDF já tem texto) ou nada foi reconhecido"));
    }
    save(&doc, out)?;
    Ok(done)
}

/// Uma linha reconhecida, em pontos do PDF (origem embaixo à esquerda, sem rotação).
#[derive(Serialize, Clone, Debug)]
pub struct OcrLinePt {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub words: Vec<OcrWordPt>,
    /// cor do fundo e do texto amostradas da imagem
    pub bg: [u8; 3],
    pub fg: [u8; 3],
}

#[derive(Serialize, Clone, Debug)]
pub struct OcrWordPt {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

fn ocr_page(page: &mut PdfPage) -> Result<Vec<OcrLinePt>, String> {
    // renderiza sem a rotação da página, para as coordenadas baterem com o PDF
    let rot = page.rotation().unwrap_or(PdfPageRenderRotation::None);
    if rot != PdfPageRenderRotation::None {
        page.set_rotation(PdfPageRenderRotation::None);
    }
    let (pw, ph) = (page.width().value, page.height().value);
    let max_dim = ocr::max_dimension().min(4200) as f32;
    let scale = (300.0 / 72.0_f32).min(max_dim / pw.max(ph));
    let cfg = PdfRenderConfig::new()
        .set_target_width((pw * scale) as i32)
        .set_format(PdfBitmapFormat::BGRA)
        .set_reverse_byte_order(false)
        .render_form_data(false);
    let rendered = page
        .render_with_config(&cfg)
        .map(|bmp| (bmp.width() as u32, bmp.height() as u32, bmp.as_raw_bytes()))
        .map_err(perr);
    if rot != PdfPageRenderRotation::None {
        page.set_rotation(rot);
    }
    let (w, h, bgra) = rendered?;
    let lines = ocr::recognize(&bgra, w, h)?;
    let s = w as f32 / pw;
    let px = |x: f32| x / s;
    Ok(lines
        .into_iter()
        .map(|l| {
            let (bg, fg) = sample_colors(&bgra, w, h, l.x, l.y, l.w, l.h);
            OcrLinePt {
                text: l.text,
                x: px(l.x),
                y: ph - px(l.y + l.h),
                w: px(l.w),
                h: px(l.h),
                words: l
                    .words
                    .into_iter()
                    .map(|wd| OcrWordPt { text: wd.text, x: px(wd.x), y: ph - px(wd.y + wd.h), w: px(wd.w), h: px(wd.h) })
                    .collect(),
                bg,
                fg,
            }
        })
        .collect())
}

/// Fundo = mediana da borda do retângulo; texto = pixel mais escuro (ou mais claro, em fundo escuro).
fn sample_colors(bgra: &[u8], w: u32, h: u32, x: f32, y: f32, rw: f32, rh: f32) -> ([u8; 3], [u8; 3]) {
    let px = |xx: i64, yy: i64| -> Option<[u8; 3]> {
        if xx < 0 || yy < 0 || xx >= w as i64 || yy >= h as i64 {
            return None;
        }
        let i = ((yy as u32 * w + xx as u32) * 4) as usize;
        Some([bgra[i + 2], bgra[i + 1], bgra[i]])
    };
    let lum = |c: &[u8; 3]| c[0] as u32 * 299 + c[1] as u32 * 587 + c[2] as u32 * 114;
    let (x0, y0, x1, y1) = ((x - 3.0) as i64, (y - 3.0) as i64, (x + rw + 3.0) as i64, (y + rh + 3.0) as i64);
    let mut border = vec![];
    let step = ((x1 - x0) / 40).max(1);
    let mut xx = x0;
    while xx <= x1 {
        border.extend(px(xx, y0));
        border.extend(px(xx, y1));
        xx += step;
    }
    let vstep = ((y1 - y0) / 10).max(1);
    let mut yy = y0;
    while yy <= y1 {
        border.extend(px(x0, yy));
        border.extend(px(x1, yy));
        yy += vstep;
    }
    border.sort_by_key(|c| lum(c));
    let bg = border.get(border.len() / 2).copied().unwrap_or([255, 255, 255]);
    let dark_bg = lum(&bg) < 128_000;
    let mut inside = vec![];
    let (ix0, iy0, ix1, iy1) = (x as i64, y as i64, (x + rw) as i64, (y + rh) as i64);
    let istep = (((ix1 - ix0) * (iy1 - iy0)) / 4000).max(1) as usize;
    let mut k = 0usize;
    for yy in iy0..iy1 {
        for xx in ix0..ix1 {
            k += 1;
            if k % istep == 0 {
                inside.extend(px(xx, yy));
            }
        }
    }
    inside.sort_by_key(|c| lum(c));
    let fg = if inside.is_empty() {
        if dark_bg { [255, 255, 255] } else { [0, 0, 0] }
    } else if dark_bg {
        inside[inside.len() - 1 - inside.len() / 20]
    } else {
        inside[inside.len() / 20]
    };
    (bg, fg)
}

// ---------------------------------------------------------------- lopdf: senha, compressão, limpeza

pub fn protect(path: &Path, password: &str, out: &Path) -> Result<(), String> {
    use lopdf::encryption::crypt_filters::{Aes256CryptFilter, CryptFilter};
    use lopdf::{EncryptionState, EncryptionVersion, Permissions};
    use std::collections::BTreeMap;
    use std::sync::Arc;
    if password.is_empty() {
        return Err(i18n::t("escolha uma senha"));
    }
    let mut doc = lopdf::Document::load(path).map_err(lerr)?;
    if doc.is_encrypted() {
        return Err(i18n::t("este PDF já tem senha; tire a senha antes"));
    }
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).map_err(|e| e.to_string())?;
    let aes: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
    let version = EncryptionVersion::V5 {
        encrypt_metadata: true,
        crypt_filters: BTreeMap::from([(b"StdCF".to_vec(), aes)]),
        file_encryption_key: &key,
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: password,
        user_password: password,
        permissions: Permissions::all(),
    };
    let state = EncryptionState::try_from(version).map_err(|e| format!("{e:?}"))?;
    ensure_id(&mut doc);
    doc.encrypt(&state).map_err(lerr)?;
    save_lopdf(&mut doc, out)
}

pub fn unlock(path: &Path, password: &str, out: &Path) -> Result<(), String> {
    let mut doc = lopdf::Document::load_with_password(path, password).map_err(|e| {
        let s = format!("{e:?}");
        if s.contains("Password") || s.contains("Decryption") { i18n::t("senha incorreta") } else { lerr(e) }
    })?;
    if doc.is_encrypted() {
        doc.decrypt(password).map_err(|_| i18n::t("senha incorreta"))?;
    }
    if !doc.was_encrypted() && !doc.is_encrypted() && doc.trailer.get(b"Encrypt").is_err() {
        return Err(i18n::t("este PDF não tem senha"));
    }
    doc.trailer.remove(b"Encrypt");
    save_lopdf(&mut doc, out)
}

fn ensure_id(doc: &mut lopdf::Document) {
    if doc.trailer.get(b"ID").is_err() {
        let mut id = [0u8; 16];
        let _ = getrandom::fill(&mut id);
        let s = lopdf::Object::String(id.to_vec(), lopdf::StringFormat::Hexadecimal);
        doc.trailer.set("ID", lopdf::Object::Array(vec![s.clone(), s]));
    }
}

fn lerr(e: lopdf::Error) -> String {
    let s = format!("{e:?}");
    if s.contains("Decryption") || s.contains("Password") {
        "needs_password".into()
    } else {
        i18n::tf("não consegui ler o PDF ({e})", &[("e", &s.chars().take(80).collect::<String>())])
    }
}

fn save_lopdf(doc: &mut lopdf::Document, out: &Path) -> Result<(), String> {
    let tmp = out.with_extension("pdf.part");
    {
        let mut f = std::io::BufWriter::new(std::fs::File::create(&tmp).map_err(|e| e.to_string())?);
        doc.save_to(&mut f).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, out).map_err(|e| e.to_string())
}

/// Tira autor, programa, datas, XMP e outras marcas do documento.
pub fn clean(path: &Path, out: &Path) -> Result<(), String> {
    let mut doc = lopdf::Document::load(path).map_err(lerr)?;
    if doc.is_encrypted() {
        return Err("needs_password".into());
    }
    strip_pdf_metadata(&mut doc);
    save_lopdf(&mut doc, out)
}

fn strip_pdf_metadata(doc: &mut lopdf::Document) {
    if let Ok(info) = doc.trailer.get(b"Info").and_then(lopdf::Object::as_reference) {
        doc.objects.remove(&info);
    }
    doc.trailer.remove(b"Info");
    if let Ok(cat) = doc.catalog_mut() {
        cat.remove(b"Metadata");
        cat.remove(b"PieceInfo");
    }
    let pages: Vec<_> = doc.get_pages().values().copied().collect();
    for id in pages {
        if let Ok(d) = doc.get_dictionary_mut(id) {
            d.remove(b"Metadata");
            d.remove(b"PieceInfo");
        }
    }
    doc.prune_objects();
}

/// Comprime: recomprime fotos grandes (JPEG, máx. 2000 px, qualidade 70), compacta os
/// fluxos e usa object streams. Se não ganhar nada, devolve Ok(false).
pub fn compress(path: &Path, out: &Path) -> Result<bool, String> {
    let before = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let mut doc = lopdf::Document::load(path).map_err(lerr)?;
    if doc.is_encrypted() {
        return Err("needs_password".into());
    }
    let ids: Vec<lopdf::ObjectId> = doc.objects.keys().copied().collect();
    for id in ids {
        if let Some(lopdf::Object::Stream(s)) = doc.objects.get_mut(&id) {
            let _ = recompress_image(s);
        }
    }
    doc.prune_objects();
    doc.delete_zero_length_streams();
    doc.compress();
    let tmp = out.with_extension("pdf.part");
    {
        let mut f = std::io::BufWriter::new(std::fs::File::create(&tmp).map_err(|e| e.to_string())?);
        doc.save_modern(&mut f).map_err(|e| e.to_string())?;
    }
    let after = std::fs::metadata(&tmp).map(|m| m.len()).unwrap_or(u64::MAX);
    if after >= before {
        let _ = std::fs::remove_file(&tmp);
        std::fs::copy(path, out).map_err(|e| e.to_string())?;
        return Ok(false);
    }
    std::fs::rename(&tmp, out).map_err(|e| e.to_string())?;
    Ok(true)
}

fn recompress_image(s: &mut lopdf::Stream) -> Option<()> {
    use lopdf::Object;
    let d = &s.dict;
    if d.get(b"Subtype").ok()?.as_name().ok()? != b"Image" {
        return None;
    }
    if d.get(b"SMask").is_ok() || d.get(b"Mask").is_ok() || d.get(b"Decode").is_ok() || d.get(b"ImageMask").is_ok() {
        return None;
    }
    let w = d.get(b"Width").ok()?.as_i64().ok()? as u32;
    let h = d.get(b"Height").ok()?.as_i64().ok()? as u32;
    if w.max(h) < 1200 || s.content.len() < 150_000 {
        return None;
    }
    let filter = match d.get(b"Filter").ok()? {
        Object::Name(n) => n.clone(),
        Object::Array(a) if a.len() == 1 => a[0].as_name().ok()?.to_vec(),
        _ => return None,
    };
    let img: image::DynamicImage = if filter == b"DCTDecode" {
        image::load_from_memory_with_format(&s.content, image::ImageFormat::Jpeg).ok()?
    } else if filter == b"FlateDecode" {
        if d.get(b"BitsPerComponent").ok()?.as_i64().ok()? != 8 || d.get(b"DecodeParms").is_ok() {
            return None;
        }
        let cs = d.get(b"ColorSpace").ok()?.as_name().ok()?.to_vec();
        let raw = s.decompressed_content().ok()?;
        match cs.as_slice() {
            b"DeviceRGB" => image::DynamicImage::ImageRgb8(image::RgbImage::from_raw(w, h, raw)?),
            b"DeviceGray" => image::DynamicImage::ImageLuma8(image::GrayImage::from_raw(w, h, raw)?),
            _ => return None,
        }
    } else {
        return None;
    };
    if img.color() != image::ColorType::Rgb8 && img.color() != image::ColorType::L8 {
        return None;
    }
    let scale = (2000.0 / w.max(h) as f32).min(1.0);
    let img = if scale < 1.0 {
        img.resize((w as f32 * scale) as u32, (h as f32 * scale) as u32, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let gray = img.color() == image::ColorType::L8;
    let mut buf = Cursor::new(vec![]);
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 70);
    if gray {
        img.to_luma8().write_with_encoder(enc).ok()?;
    } else {
        img.to_rgb8().write_with_encoder(enc).ok()?;
    }
    let bytes = buf.into_inner();
    if bytes.len() >= s.content.len() {
        return None;
    }
    s.dict.set("Filter", Object::Name(b"DCTDecode".to_vec()));
    s.dict.set("Width", Object::Integer(img.width() as i64));
    s.dict.set("Height", Object::Integer(img.height() as i64));
    s.dict.set("BitsPerComponent", Object::Integer(8));
    s.dict.set("ColorSpace", Object::Name(if gray { b"DeviceGray".to_vec() } else { b"DeviceRGB".to_vec() }));
    s.dict.remove(b"DecodeParms");
    s.set_content(bytes);
    s.allows_compression = false;
    Some(())
}

/// O PDF pede senha?
pub fn needs_password(path: &Path) -> bool {
    lopdf::Document::load(path).map(|d| d.is_encrypted()).unwrap_or(false)
}

// ---------------------------------------------------------------- editor

struct Session {
    doc: PdfDocument<'static>,
    password: Option<String>,
    path: PathBuf,
    undo: Vec<Vec<u8>>,
    redo: Vec<Vec<u8>>,
    fonts: HashMap<PathBuf, PdfFontToken>,
    dirty: bool,
}

#[derive(Serialize)]
pub struct EdDoc {
    pub sid: u64,
    pub name: String,
    pub path: String,
    pub pages: Vec<PageInfo>,
}

#[derive(Serialize)]
pub struct EdState {
    pub pages: Vec<PageInfo>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub dirty: bool,
}

/// Um parágrafo editável (um ou mais objetos de texto do PDF).
#[derive(Serialize, Clone, Debug)]
pub struct TextBlock {
    pub objs: Vec<usize>,
    /// [esquerda, baixo, direita, cima] em pontos, sem rotação
    pub rect: [f32; 4],
    pub text: String,
    pub size: f32,
    pub color: [u8; 3],
    pub font: String,
    pub bold: bool,
    pub italic: bool,
    pub serif: bool,
    pub mono: bool,
    /// left | center | right | justify
    pub align: String,
    pub line_h: f32,
    /// x da primeira linha (recuo) e linha de base dela
    pub first_x: f32,
    pub baseline: f32,
    pub lines: usize,
}

#[derive(Serialize)]
pub struct ImageItem {
    pub obj: usize,
    pub rect: [f32; 4],
}

#[derive(Serialize)]
pub struct FieldItem {
    pub annot: usize,
    pub name: String,
    /// text | checkbox
    pub kind: String,
    pub value: String,
    pub checked: bool,
    pub rect: [f32; 4],
}

#[derive(Serialize)]
pub struct PageItems {
    pub blocks: Vec<TextBlock>,
    pub images: Vec<ImageItem>,
    pub fields: Vec<FieldItem>,
    /// página escaneada (imagem grande e sem texto)
    pub scanned: bool,
    /// tamanho sem rotação, em pontos
    pub uw: f32,
    pub uh: f32,
    pub rotation: i32,
}

fn session<'a>(ctx: &'a mut Ctx, sid: u64) -> Result<&'a mut Session, String> {
    ctx.sessions.get_mut(&sid).ok_or_else(|| i18n::t("o documento foi fechado"))
}

pub fn ed_open(ctx: &mut Ctx, path: &str, password: Option<&str>) -> Result<EdDoc, String> {
    let doc = ctx.load(Path::new(path), password)?;
    let pages = page_infos(&doc);
    let sid = ctx.next_session;
    ctx.next_session += 1;
    ctx.sessions.insert(sid, Session {
        doc,
        password: password.map(String::from),
        path: PathBuf::from(path),
        undo: vec![],
        redo: vec![],
        fonts: HashMap::new(),
        dirty: false,
    });
    let name = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(EdDoc { sid, name, path: path.to_string(), pages })
}

pub fn ed_close(ctx: &mut Ctx, sid: u64) {
    ctx.sessions.remove(&sid);
}

pub fn ed_state(ctx: &mut Ctx, sid: u64) -> Result<EdState, String> {
    let s = session(ctx, sid)?;
    Ok(EdState { pages: page_infos(&s.doc), can_undo: !s.undo.is_empty(), can_redo: !s.redo.is_empty(), dirty: s.dirty })
}

pub fn ed_render(ctx: &mut Ctx, sid: u64, page: i32, width: i32) -> Result<Vec<u8>, String> {
    let s = session(ctx, sid)?;
    let p = s.doc.pages().get(page).map_err(perr)?;
    encode(&render(&p, width)?, "jpg")
}

fn rect_of(q: PdfQuadPoints) -> [f32; 4] {
    let r = q.to_rect();
    [r.left().value, r.bottom().value, r.right().value, r.top().value]
}

struct Piece {
    idx: usize,
    text: String,
    l: f32,
    b: f32,
    r: f32,
    t: f32,
    x: f32,
    y: f32,
    size: f32,
    color: [u8; 3],
    font: String,
    bold: bool,
    italic: bool,
    serif: bool,
    mono: bool,
}

struct Line {
    pieces: Vec<Piece>,
}

impl Line {
    fn l(&self) -> f32 { self.pieces.iter().map(|p| p.l).fold(f32::MAX, f32::min) }
    fn r(&self) -> f32 { self.pieces.iter().map(|p| p.r).fold(f32::MIN, f32::max) }
    fn y(&self) -> f32 { self.pieces[0].y }
    fn size(&self) -> f32 { self.pieces.iter().map(|p| p.size).fold(0.0, f32::max) }
    fn text(&self) -> String {
        let mut s = String::new();
        let mut prev_r: Option<f32> = None;
        for p in &self.pieces {
            if let Some(pr) = prev_r {
                let gap = p.l - pr;
                if gap > p.size * 0.18 && !s.ends_with(' ') && !p.text.starts_with(' ') {
                    s.push(' ');
                }
            }
            s.push_str(&p.text);
            prev_r = Some(p.r);
        }
        s.trim_end().to_string()
    }
}

/// O PDFium devolve espaços como NBSP e marcas de hífen como caracteres de controle.
fn normalize_text(s: &str) -> String {
    s.chars()
        .filter_map(|c| match c {
            '\u{a0}' | '\u{2007}' | '\u{202f}' => Some(' '),
            '\u{2}' => Some('-'),
            '\u{fffe}' | '\u{feff}' => None,
            c if c.is_control() && c != '\t' => None,
            c => Some(c),
        })
        .collect()
}

fn clean_font_name(name: &str) -> String {
    let n = match name.split_once('+') {
        Some((pre, rest)) if pre.len() == 6 && pre.chars().all(|c| c.is_ascii_uppercase()) => rest,
        _ => name,
    };
    n.to_string()
}

pub fn ed_items(ctx: &mut Ctx, sid: u64, page_idx: i32) -> Result<PageItems, String> {
    let s = session(ctx, sid)?;
    let page = s.doc.pages().get(page_idx).map_err(perr)?;
    let rotation = page.rotation().map(rot_deg).unwrap_or(0);
    let (w, h) = (page.width().value, page.height().value);
    let (uw, uh) = if rotation % 180 == 90 { (h, w) } else { (w, h) };

    let mut pieces = vec![];
    let mut images = vec![];
    let mut image_area = 0.0f32;
    for (idx, obj) in page.objects().iter().enumerate() {
        if let Some(t) = obj.as_text_object() {
            let text = normalize_text(&t.text());
            if text.trim().is_empty() || !t.is_visible() {
                continue;
            }
            // texto girado ou espelhado fica de fora (continua aparecendo, só não é editável)
            let rot = t.get_rotation_clockwise_degrees();
            if rot.abs() > 0.5 && (rot - 360.0).abs() > 0.5 {
                continue;
            }
            let Ok(b) = obj.bounds() else { continue };
            let font = t.font();
            let name = clean_font_name(&font.name());
            let lname = name.to_ascii_lowercase();
            let bold = lname.contains("bold") || lname.contains("black") || lname.contains("heavy") || lname.contains("semibold")
                || font.is_bold_reenforced()
                || matches!(font.weight(), Ok(PdfFontWeight::Weight700Bold | PdfFontWeight::Weight800 | PdfFontWeight::Weight900 | PdfFontWeight::Weight600));
            let italic = lname.contains("italic") || lname.contains("oblique") || font.is_italic();
            let serif = font.is_serif() || lname.contains("times") || lname.contains("georgia") || lname.contains("garamond") || lname.contains("cambria");
            let mono = font.is_fixed_pitch() || lname.contains("courier") || lname.contains("mono") || lname.contains("consola");
            let c = obj.fill_color().unwrap_or(PdfColor::new(0, 0, 0, 255));
            let (x, y) = t.get_translation();
            let r = rect_of(b);
            pieces.push(Piece {
                idx,
                text,
                l: r[0],
                b: r[1],
                r: r[2],
                t: r[3],
                x: x.value,
                y: y.value,
                size: t.scaled_font_size().value.max(1.0),
                color: [c.red(), c.green(), c.blue()],
                font: name,
                bold,
                italic,
                serif,
                mono,
            });
        } else if obj.as_image_object().is_some() {
            if let Ok(b) = obj.bounds() {
                let r = rect_of(b);
                image_area += (r[2] - r[0]).max(0.0) * (r[3] - r[1]).max(0.0);
                images.push(ImageItem { obj: idx, rect: r });
            }
        }
    }
    let scanned = pieces.is_empty() && image_area > uw * uh * 0.5;

    // linhas: mesma linha de base e pedaços vizinhos
    pieces.sort_by(|a, b| b.y.partial_cmp(&a.y).unwrap_or(std::cmp::Ordering::Equal).then(a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal)));
    let mut lines: Vec<Line> = vec![];
    for p in pieces {
        let joined = lines.iter_mut().rev().take(4).find(|ln| {
            let tol = ln.size().max(p.size) * 0.35;
            (ln.y() - p.y).abs() < tol && p.l - ln.r() < p.size * 1.6 && p.l > ln.l() - 1.0
        });
        match joined {
            Some(ln) => {
                ln.pieces.push(p);
                ln.pieces.sort_by(|a, b| a.l.partial_cmp(&b.l).unwrap_or(std::cmp::Ordering::Equal));
            }
            None => lines.push(Line { pieces: vec![p] }),
        }
    }
    lines.sort_by(|a, b| b.y().partial_cmp(&a.y()).unwrap_or(std::cmp::Ordering::Equal));

    // parágrafos: linhas seguidas, mesmo tamanho, espaçamento normal e alinhadas
    let mut paras: Vec<Vec<Line>> = vec![];
    for ln in lines {
        let fits = paras.last().map_or(false, |para: &Vec<Line>| {
            let last = para.last().unwrap();
            let (s0, s1) = (last.size(), ln.size());
            let ratio = s1 / s0;
            let gap = last.y() - ln.y();
            let pl = para.iter().map(|l| l.l()).fold(f32::MAX, f32::min);
            let pr = para.iter().map(|l| l.r()).fold(f32::MIN, f32::max);
            let same_style = last.pieces[0].bold == ln.pieces[0].bold;
            (0.85..1.18).contains(&ratio)
                && gap > s0 * 0.8
                && gap < s0 * 1.75
                && ln.l() < pr
                && ln.r() > pl
                && (ln.l() - pl).abs() < s0 * 3.0
                && same_style
                && (para.len() < 2 || (gap - (para[para.len() - 2].y() - last.y())).abs() < s0 * 0.25)
        });
        if fits {
            paras.last_mut().unwrap().push(ln);
        } else {
            paras.push(vec![ln]);
        }
    }

    let blocks = paras.into_iter().map(|para| block_of(&para)).collect();

    // campos de formulário
    let mut fields = vec![];
    for (i, a) in page.annotations().iter().enumerate() {
        let Some(f) = a.as_form_field() else { continue };
        let Ok(b) = a.bounds() else { continue };
        let r = [b.left().value, b.bottom().value, b.right().value, b.top().value];
        let name = f.name().unwrap_or_default();
        if let Some(t) = f.as_text_field() {
            fields.push(FieldItem { annot: i, name, kind: "text".into(), value: t.value().unwrap_or_default(), checked: false, rect: r });
        } else if let Some(c) = f.as_checkbox_field() {
            fields.push(FieldItem { annot: i, name, kind: "checkbox".into(), value: String::new(), checked: c.is_checked().unwrap_or(false), rect: r });
        }
    }

    Ok(PageItems { blocks, images, fields, scanned, uw, uh, rotation })
}

fn block_of(para: &[Line]) -> TextBlock {
    let first = &para[0];
    let p0 = &first.pieces[0];
    let l = para.iter().map(|l| l.l()).fold(f32::MAX, f32::min);
    let r = para.iter().map(|l| l.r()).fold(f32::MIN, f32::max);
    let b = para.iter().flat_map(|l| l.pieces.iter().map(|p| p.b)).fold(f32::MAX, f32::min);
    let t = para.iter().flat_map(|l| l.pieces.iter().map(|p| p.t)).fold(f32::MIN, f32::max);
    let size = first.size();
    let line_h = if para.len() > 1 { (first.y() - para[para.len() - 1].y()) / (para.len() - 1) as f32 } else { size * 1.2 };
    let mut text = String::new();
    for (i, ln) in para.iter().enumerate() {
        let s = ln.text();
        if i > 0 {
            if text.ends_with('-') && s.chars().next().is_some_and(|c| c.is_lowercase()) {
                text.pop();
            } else {
                text.push(' ');
            }
        }
        text.push_str(s.trim_start());
    }
    let width = r - l;
    let align = if para.len() >= 2 {
        let lefts_same = para.iter().all(|ln| (ln.l() - l).abs() < 2.5);
        let body = &para[..para.len() - 1];
        let rights_same = body.iter().all(|ln| (ln.r() - r).abs() < 2.5);
        let centers_same = para.iter().all(|ln| (((ln.l() + ln.r()) / 2.0) - (l + r) / 2.0).abs() < 2.5);
        if centers_same && !lefts_same {
            "center"
        } else if rights_same && para.len() >= 3 && lefts_same && width > size * 10.0 {
            "justify"
        } else if para.iter().all(|ln| (ln.r() - r).abs() < 2.5) && !lefts_same {
            "right"
        } else {
            "left"
        }
    } else {
        "left"
    };
    TextBlock {
        objs: para.iter().flat_map(|l| l.pieces.iter().map(|p| p.idx)).collect(),
        rect: [l, b, r, t],
        text,
        size,
        color: p0.color,
        font: p0.font.clone(),
        bold: p0.bold,
        italic: p0.italic,
        serif: p0.serif,
        mono: p0.mono,
        align: align.into(),
        line_h,
        first_x: first.l(),
        baseline: first.y(),
        lines: para.len(),
    }
}

/// Fonte do Windows que mais se parece com a original.
pub fn system_font(family: &str, bold: bool, italic: bool, serif: bool, mono: bool) -> PathBuf {
    let dir = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("Fonts");
    let norm: String = family.to_ascii_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    // [normal, negrito, itálico, negrito itálico]
    const TABLE: &[(&str, [&str; 4])] = &[
        ("calibri", ["calibri.ttf", "calibrib.ttf", "calibrii.ttf", "calibriz.ttf"]),
        ("segoeui", ["segoeui.ttf", "segoeuib.ttf", "segoeuii.ttf", "segoeuiz.ttf"]),
        ("arialnarrow", ["arialn.ttf", "arialnb.ttf", "arialni.ttf", "arialnbi.ttf"]),
        ("arial", ["arial.ttf", "arialbd.ttf", "ariali.ttf", "arialbi.ttf"]),
        ("helvetica", ["arial.ttf", "arialbd.ttf", "ariali.ttf", "arialbi.ttf"]),
        ("verdana", ["verdana.ttf", "verdanab.ttf", "verdanai.ttf", "verdanaz.ttf"]),
        ("tahoma", ["tahoma.ttf", "tahomabd.ttf", "tahoma.ttf", "tahomabd.ttf"]),
        ("trebuchet", ["trebuc.ttf", "trebucbd.ttf", "trebucit.ttf", "trebucbi.ttf"]),
        ("georgia", ["georgia.ttf", "georgiab.ttf", "georgiai.ttf", "georgiaz.ttf"]),
        ("cambria", ["georgia.ttf", "cambriab.ttf", "cambriai.ttf", "cambriaz.ttf"]),
        ("timesnewroman", ["times.ttf", "timesbd.ttf", "timesi.ttf", "timesbi.ttf"]),
        ("times", ["times.ttf", "timesbd.ttf", "timesi.ttf", "timesbi.ttf"]),
        ("garamond", ["GARA.TTF", "GARABD.TTF", "GARAIT.TTF", "GARABD.TTF"]),
        ("bookantiqua", ["BKANT.TTF", "ANTQUAB.TTF", "ANTQUAI.TTF", "ANTQUABI.TTF"]),
        ("palatino", ["pala.ttf", "palab.ttf", "palai.ttf", "palabi.ttf"]),
        ("centurygothic", ["GOTHIC.TTF", "GOTHICB.TTF", "GOTHICI.TTF", "GOTHICBI.TTF"]),
        ("comicsans", ["comic.ttf", "comicbd.ttf", "comici.ttf", "comicz.ttf"]),
        ("couriernew", ["cour.ttf", "courbd.ttf", "couri.ttf", "courbi.ttf"]),
        ("courier", ["cour.ttf", "courbd.ttf", "couri.ttf", "courbi.ttf"]),
        ("consolas", ["consola.ttf", "consolab.ttf", "consolai.ttf", "consolaz.ttf"]),
        ("lucidaconsole", ["lucon.ttf", "lucon.ttf", "lucon.ttf", "lucon.ttf"]),
        ("liberationserif", ["times.ttf", "timesbd.ttf", "timesi.ttf", "timesbi.ttf"]),
        ("dejavuserif", ["times.ttf", "timesbd.ttf", "timesi.ttf", "timesbi.ttf"]),
        ("nimbusrom", ["times.ttf", "timesbd.ttf", "timesi.ttf", "timesbi.ttf"]),
        ("liberationmono", ["cour.ttf", "courbd.ttf", "couri.ttf", "courbi.ttf"]),
    ];
    let v = (bold as usize) + 2 * (italic as usize);
    let pick = |files: &[&str; 4]| -> Option<PathBuf> {
        let p = dir.join(files[v]);
        if p.is_file() {
            return Some(p);
        }
        let p = dir.join(files[0]);
        p.is_file().then_some(p)
    };
    if let Some((_, files)) = TABLE.iter().find(|(k, _)| norm.contains(k)) {
        if let Some(p) = pick(files) {
            return p;
        }
    }
    let class = if mono {
        ["cour.ttf", "courbd.ttf", "couri.ttf", "courbi.ttf"]
    } else if serif {
        ["times.ttf", "timesbd.ttf", "timesi.ttf", "timesbi.ttf"]
    } else {
        ["arial.ttf", "arialbd.ttf", "ariali.ttf", "arialbi.ttf"]
    };
    pick(&class).unwrap_or_else(|| dir.join("arial.ttf"))
}

/// Mede texto com as larguras da própria fonte TrueType.
struct Measure<'a> {
    face: ttf_parser::Face<'a>,
    /// correção quando o texto sai numa fonte do PDF e é medido com a parecida do Windows
    factor: f32,
}

impl<'a> Measure<'a> {
    fn new(data: &'a [u8]) -> Result<Self, String> {
        Ok(Measure { face: ttf_parser::Face::parse(data, 0).map_err(|e| i18n::tf("fonte inválida: {e}", &[("e", &e)]))?, factor: 1.0 })
    }
    fn width(&self, s: &str, size: f32) -> f32 {
        let upem = self.face.units_per_em() as f32;
        let units: f32 = s
            .chars()
            .map(|c| if c == '\u{a0}' { ' ' } else { c })
            .map(|c| {
                self.face
                    .glyph_index(c)
                    .and_then(|g| self.face.glyph_hor_advance(g))
                    .map(|a| a as f32)
                    .unwrap_or(upem * 0.5)
            })
            .sum();
        units * size / upem * self.factor
    }
    /// Espaço antes do desenho da primeira letra (as caixas do PDF medem o desenho, o texto começa antes).
    fn lead(&self, s: &str, size: f32) -> f32 {
        let upem = self.face.units_per_em() as f32;
        s.chars()
            .next()
            .and_then(|c| self.face.glyph_index(c))
            .and_then(|g| self.face.glyph_hor_side_bearing(g))
            .map(|b| b as f32 * size / upem)
            .unwrap_or(0.0)
    }
}

/// Quebra o texto em linhas que cabem em `width` (a primeira pode ter recuo).
fn wrap(m: &Measure, text: &str, size: f32, width: f32, first_indent: f32) -> Vec<(String, bool)> {
    // (linha, termina parágrafo?)
    let mut out = vec![];
    for para in text.split('\n') {
        let sep = if para.contains('\u{a0}') { "\u{a0}" } else { " " };
        let words: Vec<&str> = para.split_whitespace().collect();
        if words.is_empty() {
            out.push((String::new(), true));
            continue;
        }
        let mut line = String::new();
        for w in words {
            let avail = if out.is_empty() { width - first_indent } else { width };
            let candidate = if line.is_empty() { w.to_string() } else { format!("{line}{sep}{w}") };
            if !line.is_empty() && m.width(&candidate, size) > avail + 0.5 {
                out.push((std::mem::take(&mut line), false));
                line = w.to_string();
            } else {
                line = candidate;
            }
        }
        out.push((line, true));
    }
    out
}

#[derive(Deserialize, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Edit {
    /// Troca o texto de um parágrafo existente (com reflow).
    Text {
        page: i32,
        block: TextBlockIn,
        text: String,
        size: Option<f32>,
        color: Option<[u8; 3]>,
        bold: Option<bool>,
        italic: Option<bool>,
    },
    AddText { page: i32, x: f32, y: f32, text: String, size: f32, color: [u8; 3], bold: bool, italic: bool, family: String },
    Ink { page: i32, points: Vec<[f32; 2]>, color: [u8; 3], width: f32, opacity: Option<f32> },
    Shape { page: i32, rect: [f32; 4], shape: String, stroke: Option<[u8; 3]>, fill: Option<[u8; 3]>, width: f32 },
    Line { page: i32, from: [f32; 2], to: [f32; 2], color: [u8; 3], width: f32 },
    Highlight { page: i32, rect: [f32; 4], color: [u8; 3] },
    Whiteout { page: i32, rect: [f32; 4], color: Option<[u8; 3]> },
    Image { page: i32, rect: [f32; 4], path: Option<String>, png: Option<Vec<u8>> },
    Delete { page: i32, objs: Vec<usize> },
    Move { page: i32, objs: Vec<usize>, dx: f32, dy: f32 },
    Field { page: i32, annot: usize, value: Option<String>, checked: Option<bool> },
    /// Página escaneada: cobre a linha reconhecida e escreve o texto novo por cima.
    Scanned { page: i32, rect: [f32; 4], text: String, size: f32, bg: [u8; 3], fg: [u8; 3], #[serde(default)] bold: bool },
    RotatePage { page: i32, delta: i32 },
    DeletePage { page: i32 },
}

#[derive(Deserialize, Debug, Clone)]
pub struct TextBlockIn {
    pub objs: Vec<usize>,
    pub rect: [f32; 4],
    pub size: f32,
    pub color: [u8; 3],
    pub font: String,
    pub bold: bool,
    pub italic: bool,
    pub serif: bool,
    pub mono: bool,
    pub align: String,
    pub line_h: f32,
    pub first_x: f32,
    pub baseline: f32,
}

fn color(c: [u8; 3]) -> PdfColor {
    PdfColor::new(c[0], c[1], c[2], 255)
}

fn pts(v: f32) -> PdfPoints {
    PdfPoints::new(v)
}

fn rect(r: [f32; 4]) -> PdfRect {
    PdfRect::new_from_values(r[1].min(r[3]), r[0].min(r[2]), r[1].max(r[3]), r[0].max(r[2]))
}

pub fn ed_apply(ctx: &mut Ctx, sid: u64, edit: Edit) -> Result<EdState, String> {
    // fonte necessária (lida fora do empréstimo da sessão)
    let font_path = match &edit {
        Edit::Text { block, bold, italic, .. } => Some(system_font(&block.font, bold.unwrap_or(block.bold), italic.unwrap_or(block.italic), block.serif, block.mono)),
        Edit::AddText { family, bold, italic, .. } => Some(system_font(family, *bold, *italic, family == "serif", family == "mono")),
        Edit::Scanned { bold, .. } => Some(system_font("arial", *bold, false, false, false)),
        _ => None,
    };
    let font_bytes = match &font_path {
        Some(p) => Some(ctx.font_data(p)?),
        None => None,
    };
    let s = session(ctx, sid)?;
    let snapshot = s.doc.save_to_bytes().map_err(perr)?;
    let lazy = LazyFont { path: font_path, bytes: font_bytes.as_deref(), cache: &mut s.fonts };
    apply_edit(&mut s.doc, edit, lazy, font_bytes.as_deref())?;
    s.undo.push(snapshot);
    if s.undo.len() > 40 {
        s.undo.remove(0);
    }
    s.redo.clear();
    s.dirty = true;
    ed_state(ctx, sid)
}

/// Carrega a fonte do Windows no documento só se for usada (cada fonte embutida pesa ~1 MB).
struct LazyFont<'a> {
    path: Option<PathBuf>,
    bytes: Option<&'a [u8]>,
    cache: &'a mut HashMap<PathBuf, PdfFontToken>,
}

impl LazyFont<'_> {
    fn get(&mut self, doc: &mut PdfDocument<'static>) -> Result<PdfFontToken, String> {
        let path = self.path.clone().ok_or("fonte")?;
        if let Some(t) = self.cache.get(&path) {
            return Ok(*t);
        }
        let t = doc.fonts_mut().load_true_type_from_bytes(self.bytes.ok_or("fonte")?, true).map_err(perr)?;
        self.cache.insert(path, t);
        Ok(t)
    }
}

fn apply_edit(doc: &mut PdfDocument<'static>, edit: Edit, mut fonts: LazyFont, font_bytes: Option<&[u8]>) -> Result<(), String> {
    match edit {
        Edit::RotatePage { page, delta } => {
            let mut p = doc.pages().get(page).map_err(perr)?;
            let cur = p.rotation().map(rot_deg).unwrap_or(0);
            p.set_rotation(rot_from(cur + delta));
            return Ok(());
        }
        Edit::DeletePage { page } => {
            if doc.pages().len() <= 1 {
                return Err(i18n::t("o PDF precisa de pelo menos uma página"));
            }
            doc.pages().get(page).map_err(perr)?.delete().map_err(perr)?;
            return Ok(());
        }
        _ => {}
    }
    let page_idx = match &edit {
        Edit::Text { page, .. } | Edit::AddText { page, .. } | Edit::Ink { page, .. } | Edit::Shape { page, .. }
        | Edit::Line { page, .. } | Edit::Highlight { page, .. } | Edit::Whiteout { page, .. } | Edit::Image { page, .. }
        | Edit::Delete { page, .. } | Edit::Move { page, .. } | Edit::Field { page, .. } | Edit::Scanned { page, .. } => *page,
        Edit::RotatePage { .. } | Edit::DeletePage { .. } => unreachable!(),
    };
    let mut page = doc.pages().get(page_idx).map_err(perr)?;
    page.set_content_regeneration_strategy(PdfPageContentRegenerationStrategy::Manual);

    match edit {
        Edit::Text { block, text, size, color: c, bold, italic, .. } => {
            let mut m = Measure::new(font_bytes.ok_or("fonte")?)?;
            let size = size.unwrap_or(block.size);
            let c = c.unwrap_or(block.color);
            let mut objs = block.objs.clone();
            objs.sort_unstable();
            objs.dedup();

            // Reaproveita a fonte original quando ela já tem todas as letras do texto novo
            // (fica idêntico ao resto do documento e o arquivo não cresce).
            let mut text = text;
            let same_style = bold.is_none_or(|b| b == block.bold) && italic.is_none_or(|i| i == block.italic);
            let reuse = if same_style { original_font(&page, &objs, &block.font, &text, &m) } else { None };
            let font = match reuse {
                Some(r) => {
                    m.factor = r.factor;
                    if r.nbsp {
                        text = text.replace(' ', "\u{a0}");
                    }
                    r.token
                }
                None => {
                    text = safe_hyphens(&text, &m);
                    fonts.get(doc)?
                }
            };

            let scale = size / block.size;
            let line_h = (block.line_h * scale).max(size * 0.9);
            let left = block.rect[0];
            let mut width = block.rect[2] - block.rect[0];
            // nunca mais estreito que a maior palavra
            for w in text.split(|c: char| c.is_whitespace()) {
                width = width.max(m.width(w, size));
            }
            let indent = (block.first_x - left).max(0.0);
            for i in objs.into_iter().rev() {
                let _ = page.objects_mut().remove_object_at_index(i);
            }
            let lines = wrap(&m, &text, size, width, indent);
            for (n, (ln, ends_para)) in lines.iter().enumerate() {
                let y = block.baseline - n as f32 * line_h;
                if ln.is_empty() {
                    continue;
                }
                let x0 = if n == 0 { left + indent } else { left };
                let avail = left + width - x0;
                let lw = m.width(ln, size);
                match block.align.as_str() {
                    "justify" if !ends_para && ln.contains(char::is_whitespace) => {
                        // palavra por palavra, espalhando a sobra nos espaços
                        let words: Vec<&str> = ln.split(char::is_whitespace).collect();
                        let natural: f32 = words.iter().map(|w| m.width(w, size)).sum();
                        let lead = m.lead(ln, size);
                        let gap = ((avail + lead - natural) / (words.len() - 1) as f32).max(m.width(" ", size) * 0.6);
                        let mut x = x0 - lead;
                        for w in words {
                            add_text(doc, &mut page, w, font, size, c, x, y)?;
                            x += m.width(w, size) + gap;
                        }
                    }
                    "center" => add_text(doc, &mut page, ln, font, size, c, x0 + (avail - lw) / 2.0, y)?,
                    "right" => add_text(doc, &mut page, ln, font, size, c, x0 + avail - lw, y)?,
                    _ => add_text(doc, &mut page, ln, font, size, c, x0 - m.lead(ln, size), y)?,
                }
            }
        }
        Edit::AddText { x, y, text, size, color: c, .. } => {
            let font = fonts.get(doc)?;
            let text = safe_hyphens(&text, &Measure::new(font_bytes.ok_or("fonte")?)?);
            // Em página girada, o texto é girado junto para aparecer de pé na tela,
            // e a linha seguinte desce no sentido em que a página é vista.
            let rot = page.rotation().map(rot_deg).unwrap_or(0);
            let (dx, dy) = match rot {
                90 => (1.0, 0.0),
                180 => (0.0, 1.0),
                270 => (-1.0, 0.0),
                _ => (0.0, -1.0),
            };
            for (n, ln) in text.lines().enumerate() {
                if !ln.trim().is_empty() {
                    let step = n as f32 * size * 1.25;
                    add_text_turned(doc, &mut page, ln, font, size, c, x + dx * step, y + dy * step, rot as f32)?;
                }
            }
        }
        Edit::Scanned { rect: r, text, size, bg, fg, .. } => {
            let font = fonts.get(doc)?;
            let m = Measure::new(font_bytes.ok_or("fonte")?)?;
            let text = safe_hyphens(&text, &m);
            let pad = 1.5;
            let cover = PdfPagePathObject::new_rect(doc, rect([r[0] - pad, r[1] - pad, r[2] + pad, r[3] + pad]), None, None, Some(color(bg))).map_err(perr)?;
            page.objects_mut().add_path_object(cover).map_err(perr)?;
            let lines = wrap(&m, &text, size, (r[2] - r[0]).max(m.width("M", size)), 0.0);
            let top = r[3];
            for (n, (ln, _)) in lines.iter().enumerate() {
                if !ln.is_empty() {
                    add_text(doc, &mut page, ln, font, size, fg, r[0], top - size * 0.82 - n as f32 * size * 1.2)?;
                }
            }
        }
        Edit::Ink { points, color: c, width, opacity, .. } => {
            if points.len() < 2 {
                return Ok(());
            }
            let alpha = (opacity.unwrap_or(1.0).clamp(0.05, 1.0) * 255.0) as u8;
            let mut path = PdfPagePathObject::new(doc, pts(points[0][0]), pts(points[0][1]), Some(color(c).with_alpha(alpha)), Some(pts(width)), None).map_err(perr)?;
            for p in &points[1..] {
                path.line_to(pts(p[0]), pts(p[1])).map_err(perr)?;
            }
            path.set_line_cap(PdfPageObjectLineCap::Round).map_err(perr)?;
            path.set_line_join(PdfPageObjectLineJoin::Round).map_err(perr)?;
            page.objects_mut().add_path_object(path).map_err(perr)?;
        }
        Edit::Shape { rect: r, shape, stroke, fill, width, .. } => {
            let stroke_c = stroke.map(color);
            let stroke_w = stroke.map(|_| pts(width));
            let path = if shape == "ellipse" {
                PdfPagePathObject::new_ellipse(doc, rect(r), stroke_c, stroke_w, fill.map(color))
            } else {
                PdfPagePathObject::new_rect(doc, rect(r), stroke_c, stroke_w, fill.map(color))
            }
            .map_err(perr)?;
            page.objects_mut().add_path_object(path).map_err(perr)?;
        }
        Edit::Line { from, to, color: c, width, .. } => {
            let mut path = PdfPagePathObject::new_line(doc, pts(from[0]), pts(from[1]), pts(to[0]), pts(to[1]), color(c), pts(width)).map_err(perr)?;
            path.set_line_cap(PdfPageObjectLineCap::Round).map_err(perr)?;
            page.objects_mut().add_path_object(path).map_err(perr)?;
        }
        Edit::Highlight { rect: r, color: c, .. } => {
            let mut path = PdfPagePathObject::new_rect(doc, rect(r), None, None, Some(color(c))).map_err(perr)?;
            path.set_blend_mode(PdfPageObjectBlendMode::Multiply).map_err(perr)?;
            page.objects_mut().add_path_object(path).map_err(perr)?;
        }
        Edit::Whiteout { rect: r, color: c, .. } => {
            let path = PdfPagePathObject::new_rect(doc, rect(r), None, None, Some(color(c.unwrap_or([255, 255, 255])))).map_err(perr)?;
            page.objects_mut().add_path_object(path).map_err(perr)?;
        }
        Edit::Image { rect: r, path, png, .. } => {
            let img = match (path, png) {
                (Some(p), _) => image::open(&p).map_err(|e| i18n::tf("não consegui abrir a imagem: {e}", &[("e", &e)]))?,
                (None, Some(bytes)) => image::load_from_memory(&bytes).map_err(|e| e.to_string())?,
                _ => return Err(i18n::t("sem imagem")),
            };
            let mut obj = PdfPageImageObject::new(doc, &img).map_err(perr)?;
            let rr = rect(r);
            obj.scale(rr.width().value, rr.height().value).map_err(perr)?;
            obj.translate(rr.left(), rr.bottom()).map_err(perr)?;
            page.objects_mut().add_image_object(obj).map_err(perr)?;
        }
        Edit::Delete { objs, .. } => {
            let mut objs = objs;
            objs.sort_unstable();
            objs.dedup();
            for i in objs.into_iter().rev() {
                page.objects_mut().remove_object_at_index(i).map_err(perr)?;
            }
        }
        Edit::Move { objs, dx, dy, .. } => {
            for i in objs {
                let mut o = page.objects().get(i).map_err(perr)?;
                o.translate(pts(dx), pts(dy)).map_err(perr)?;
            }
        }
        Edit::Field { annot, value, checked, .. } => {
            let mut a = page.annotations().get(annot).map_err(perr)?;
            let f = a.as_form_field_mut().ok_or(i18n::t("não é um campo"))?;
            if let (Some(v), Some(t)) = (value, f.as_text_field_mut()) {
                t.set_value(&v).map_err(perr)?;
            } else if let (Some(c), Some(cb)) = (checked, f.as_checkbox_field_mut()) {
                cb.set_checked(c).map_err(perr)?;
            }
        }
        Edit::RotatePage { .. } | Edit::DeletePage { .. } => {}
    }
    page.regenerate_content().map_err(perr)?;
    Ok(())
}


/// As fontes que o PDFium embute (CID) perdem o hífen comum: usa o hífen tipográfico.
fn safe_hyphens(s: &str, m: &Measure) -> String {
    let rep = if m.face.glyph_index('\u{2010}').is_some() { '\u{2010}' } else { '\u{2212}' };
    s.chars().map(|c| if matches!(c, '-' | '\u{ad}' | '\u{2011}') { rep } else { c }).collect()
}

struct Reuse {
    token: PdfFontToken,
    factor: f32,
    /// o PDF guarda espaço como NBSP nessa fonte
    nbsp: bool,
}

/// A fonte do primeiro objeto do bloco serve para o texto novo?
fn original_font(page: &PdfPage, objs: &[usize], block_font: &str, text: &str, m: &Measure) -> Option<Reuse> {
    let objects = page.objects();
    let first = objects.get(*objs.first()?).ok()?;
    let t = first.as_text_object()?;
    let font = t.font();
    if clean_font_name(&font.name()) != block_font {
        return None;
    }
    // letras disponíveis: tudo que já aparece na página com essa mesma fonte
    let mut have: std::collections::HashSet<char> = std::collections::HashSet::new();
    for o in objects.iter() {
        if let Some(tt) = o.as_text_object() {
            if clean_font_name(&tt.font().name()) == block_font {
                have.extend(tt.text().chars());
            }
        }
    }
    let nbsp = have.contains(&'\u{a0}') && !have.contains(&' ');
    let ok = text.chars().all(|c| c == '\n' || (c == ' ' && (nbsp || have.contains(&' '))) || have.contains(&c));
    if !ok {
        return None;
    }
    // calibra a medida: largura real dos pedaços originais ÷ largura pela fonte do Windows
    // A caixa de um pedaço de texto é a da tinta (um pouco menor que o avanço), então só
    // pedaços compridos servem; a mediana ignora os esticados pela justificação.
    let mut ratios = vec![];
    for &i in objs {
        if let Ok(o) = objects.get(i) {
            if let (Some(tt), Ok(b)) = (o.as_text_object(), o.bounds()) {
                let txt = normalize_text(&tt.text());
                let txt = txt.trim();
                if txt.chars().filter(|c| !c.is_whitespace()).count() < 5 {
                    continue;
                }
                let est = m.width(txt, tt.scaled_font_size().value);
                if est > 2.0 {
                    ratios.push(b.width().value / est);
                }
            }
        }
    }
    ratios.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = ratios.get(ratios.len() / 2).copied().unwrap_or(1.0);
    // mesma fonte (só a diferença de tinta): não corrige
    let factor = if (median - 1.0).abs() < 0.08 { 1.0 } else { median.clamp(0.6, 1.6) };
    Some(Reuse { token: font.token(), factor, nbsp })
}

#[allow(clippy::too_many_arguments)]
fn add_text(doc: &PdfDocument<'static>, page: &mut PdfPage<'static>, s: &str, font: PdfFontToken, size: f32, c: [u8; 3], x: f32, y: f32) -> Result<(), String> {
    add_text_turned(doc, page, s, font, size, c, x, y, 0.0)
}

/// Texto com a base em (x, y), girado `ccw` graus no sentido anti-horário em volta desse ponto.
#[allow(clippy::too_many_arguments)]
fn add_text_turned(doc: &PdfDocument<'static>, page: &mut PdfPage<'static>, s: &str, font: PdfFontToken, size: f32, c: [u8; 3], x: f32, y: f32, ccw: f32) -> Result<(), String> {
    let mut t = PdfPageTextObject::new(doc, s, font, pts(size)).map_err(perr)?;
    t.set_fill_color(color(c)).map_err(perr)?;
    if ccw != 0.0 {
        t.rotate_counter_clockwise_degrees(ccw).map_err(perr)?;
    }
    t.translate(pts(x), pts(y)).map_err(perr)?;
    page.objects_mut().add_text_object(t).map_err(perr)?;
    Ok(())
}

fn reload(ctx: &mut Ctx, sid: u64, bytes: Vec<u8>) -> Result<(), String> {
    let pdfium = ctx.pdfium()?;
    let s = session(ctx, sid)?;
    s.doc = pdfium.load_pdf_from_byte_vec(bytes, s.password.as_deref()).map_err(perr)?;
    s.fonts.clear();
    Ok(())
}

pub fn ed_undo(ctx: &mut Ctx, sid: u64, redo: bool) -> Result<EdState, String> {
    let s = session(ctx, sid)?;
    let from = if redo { s.redo.pop() } else { s.undo.pop() };
    let Some(bytes) = from else { return ed_state(ctx, sid) };
    let current = s.doc.save_to_bytes().map_err(perr)?;
    if redo { s.undo.push(current) } else { s.redo.push(current) }
    s.dirty = true;
    reload(ctx, sid, bytes)?;
    ed_state(ctx, sid)
}

pub fn ed_save(ctx: &mut Ctx, sid: u64, out: Option<String>) -> Result<String, String> {
    let s = session(ctx, sid)?;
    let target = out.map(PathBuf::from).unwrap_or_else(|| s.path.clone());
    save(&s.doc, &target)?;
    s.dirty = false;
    if target != s.path {
        s.path = target.clone();
    }
    // tira da lista de miniaturas para não mostrar a versão antiga
    let key = target.display().to_string();
    ctx.cache.retain(|(p, _)| *p != key);
    Ok(key)
}

/// OCR de uma página do editor (para editar páginas escaneadas).
pub fn ed_ocr(ctx: &mut Ctx, sid: u64, page_idx: i32) -> Result<Vec<OcrLinePt>, String> {
    let s = session(ctx, sid)?;
    let mut page = s.doc.pages().get(page_idx).map_err(perr)?;
    ocr_page(&mut page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nome_de_fonte_sem_prefixo_de_subconjunto() {
        assert_eq!(clean_font_name("ABCDEF+Calibri-Bold"), "Calibri-Bold");
        assert_eq!(clean_font_name("Arial"), "Arial");
    }

    #[test]
    fn acha_fonte_do_sistema() {
        let p = system_font("TimesNewRomanPS-BoldMT", true, false, true, false);
        assert!(p.display().to_string().to_ascii_lowercase().contains("times"));
        let p = system_font("UnknownSans", false, false, false, false);
        assert!(p.display().to_string().to_ascii_lowercase().contains("arial"));
    }

    #[test]
    fn quebra_linhas_pela_largura() {
        let data = std::fs::read(system_font("arial", false, false, false, false)).unwrap();
        let m = Measure::new(&data).unwrap();
        let lines = wrap(&m, "um texto comprido que precisa quebrar em mais de uma linha", 12.0, 120.0, 0.0);
        assert!(lines.len() >= 3);
        assert!(lines.iter().all(|(l, _)| m.width(l, 12.0) <= 120.5 || !l.contains(' ')));
        assert!(lines.last().unwrap().1);
    }

    /// Teste com o PDFium de verdade: `PDFIUM_DIR=… OUT_DIR=… cargo test integracao -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn integracao_pdfium() {
        let lib = PathBuf::from(std::env::var("PDFIUM_DIR").expect("PDFIUM_DIR"));
        let out = PathBuf::from(std::env::var("OUT_DIR_TEST").expect("OUT_DIR_TEST"));
        std::fs::create_dir_all(&out).unwrap();
        ocr::init_thread();
        let mut ctx = Ctx { lib_dir: lib, pdfium: None, sessions: HashMap::new(), next_session: 1, cache: vec![], font_bytes: HashMap::new() };

        // 1) PDF "como o Word gera": uma linha por objeto de texto
        let base = out.join("base.pdf");
        {
            let mut doc = ctx.new_doc().unwrap();
            let arial = std::fs::read(system_font("arial", false, false, false, false)).unwrap();
            let arialb = std::fs::read(system_font("arial", true, false, false, false)).unwrap();
            let f = doc.fonts_mut().load_true_type_from_bytes(&arial, true).unwrap();
            let fb = doc.fonts_mut().load_true_type_from_bytes(&arialb, true).unwrap();
            let mut page = doc.pages_mut().create_page_at_end(PdfPagePaperSize::a4()).unwrap();
            add_text(&doc, &mut page, "Relatório mensal de vendas", fb, 20.0, [20, 30, 90], 72.0, 760.0).unwrap();
            let lines = [
                "Este parágrafo foi escrito para testar a edição de texto",
                "existente. Ele tem várias linhas, cada uma num objeto de",
                "texto separado, como acontece com PDFs exportados pelo",
                "Word. A edição precisa reorganizar as quebras de linha.",
            ];
            for (i, l) in lines.iter().enumerate() {
                add_text(&doc, &mut page, l, f, 11.0, [0, 0, 0], 72.0, 720.0 - i as f32 * 14.0).unwrap();
            }
            add_text(&doc, &mut page, "Segundo parágrafo, separado por um espaço maior.", f, 11.0, [0, 0, 0], 72.0, 640.0).unwrap();
            page.regenerate_content().unwrap();
            save(&doc, &base).unwrap();
        }

        // 2) editor: acha os parágrafos
        let ed = ed_open(&mut ctx, base.to_str().unwrap(), None).unwrap();
        let items = ed_items(&mut ctx, ed.sid, 0).unwrap();
        for b in &items.blocks {
            println!("bloco: {} linhas, {:.1}pt, {} | {}", b.lines, b.size, b.align, b.text);
        }
        assert_eq!(items.blocks.len(), 3, "título, parágrafo de 4 linhas, segundo parágrafo");
        let para = items.blocks.iter().find(|b| b.lines == 4).expect("parágrafo de 4 linhas");
        assert!(para.text.contains("existente. Ele tem"));

        // 3) troca o texto (mais comprido, com acentos) e confere o reflow
        let novo = "Texto NOVO com acentuação: coração, informação e pão. Este parágrafo ficou bem mais comprido do que o original, então as linhas precisam ser quebradas de novo dentro da mesma largura, sem invadir a margem.";
        let block_in = TextBlockIn {
            objs: para.objs.clone(), rect: para.rect, size: para.size, color: para.color, font: para.font.clone(),
            bold: para.bold, italic: para.italic, serif: para.serif, mono: para.mono, align: para.align.clone(),
            line_h: para.line_h, first_x: para.first_x, baseline: para.baseline,
        };
        let st = ed_apply(&mut ctx, ed.sid, Edit::Text { page: 0, block: block_in, text: novo.into(), size: None, color: None, bold: None, italic: None }).unwrap();
        assert!(st.can_undo);
        let items2 = ed_items(&mut ctx, ed.sid, 0).unwrap();
        let p2 = items2.blocks.iter().find(|b| b.text.contains("NOVO")).expect("texto novo");
        println!("depois: {} linhas | {}", p2.lines, p2.text);
        assert!(p2.lines >= 4);
        assert!(p2.rect[2] <= para.rect[2] + 2.0, "não pode passar da margem direita");
        // anotações: realce e tinta
        ed_apply(&mut ctx, ed.sid, Edit::Highlight { page: 0, rect: [70.0, 755.0, 300.0, 780.0], color: [255, 230, 0] }).unwrap();
        ed_apply(&mut ctx, ed.sid, Edit::Ink { page: 0, points: vec![[80.0, 500.0], [120.0, 520.0], [160.0, 490.0]], color: [200, 0, 0], width: 2.0, opacity: None }).unwrap();
        ed_apply(&mut ctx, ed.sid, Edit::AddText { page: 0, x: 72.0, y: 470.0, text: "Assinado: Fulano".into(), size: 12.0, color: [0, 0, 120], bold: false, italic: true, family: "serif".into() }).unwrap();
        let st = ed_undo(&mut ctx, ed.sid, false).unwrap();
        assert!(st.can_redo);
        ed_undo(&mut ctx, ed.sid, true).unwrap();
        let edited = out.join("editado.pdf");
        ed_save(&mut ctx, ed.sid, Some(edited.display().to_string())).unwrap();
        std::fs::write(out.join("editado.jpg"), ed_render(&mut ctx, ed.sid, 0, 900).unwrap()).unwrap();
        ed_close(&mut ctx, ed.sid);

        let txt = out.join("editado.txt");
        to_text(&mut ctx, &edited, &txt).unwrap();
        let t = std::fs::read_to_string(&txt).unwrap();
        assert!(t.contains("coração") && t.contains("Assinado"), "texto extraído: {t}");

        // 4) juntar, girar, dividir
        let merged = out.join("juntado.pdf");
        let items = vec![
            PageRef { path: base.display().to_string(), page: 0, rotate: 0 },
            PageRef { path: edited.display().to_string(), page: 0, rotate: 90 },
        ];
        compose(&mut ctx, &items, &HashMap::new(), &merged).unwrap();
        let inf = info(&mut ctx, merged.to_str().unwrap(), None).unwrap();
        assert_eq!(inf.pages.len(), 2);
        assert_eq!(inf.pages[1].rotation, 90);
        let parts = split(&mut ctx, merged.to_str().unwrap(), None, &[vec![0], vec![1]], &out, "juntado").unwrap();
        assert_eq!(parts.len(), 2);

        // 5) senha
        let prot = out.join("com-senha.pdf");
        protect(&merged, "s3nha", &prot).unwrap();
        assert!(needs_password(&prot));
        assert_eq!(ctx.load(&prot, None).err().as_deref(), Some("needs_password"));
        assert!(ctx.load(&prot, Some("s3nha")).is_ok());
        let unl = out.join("sem-senha.pdf");
        assert!(unlock(&prot, "errada", &unl).is_err());
        unlock(&prot, "s3nha", &unl).unwrap();
        assert!(!needs_password(&unl));
        assert_eq!(info(&mut ctx, unl.to_str().unwrap(), None).unwrap().pages.len(), 2);

        // 6) limpar e comprimir
        clean(&merged, &out.join("limpo.pdf")).unwrap();
        compress(&merged, &out.join("comprimido.pdf")).unwrap();

        // 7) escaneado → OCR
        let pages = to_images(&mut ctx, &base, "png", &out, &|_| {}).unwrap();
        let img = std::fs::read_dir(&pages).unwrap().flatten().next().unwrap().path();
        let scan = out.join("escaneado.pdf");
        images_to_pdf(&mut ctx, &[img], &scan).unwrap();
        let searchable = out.join("pesquisavel.pdf");
        let n = make_searchable(&mut ctx, &scan, &searchable, &|_| {}).unwrap();
        assert_eq!(n, 1);
        let st = out.join("pesquisavel.txt");
        to_text(&mut ctx, &searchable, &st).unwrap();
        let t = std::fs::read_to_string(&st).unwrap();
        println!("OCR: {}", t.replace("\r\n", " | "));
        assert!(t.to_lowercase().contains("vendas"), "OCR deveria achar 'vendas': {t}");

        // 8) editar página escaneada: reconhece e troca uma linha
        let ed = ed_open(&mut ctx, scan.to_str().unwrap(), None).unwrap();
        let it = ed_items(&mut ctx, ed.sid, 0).unwrap();
        assert!(it.scanned);
        let lines = ed_ocr(&mut ctx, ed.sid, 0).unwrap();
        assert!(!lines.is_empty());
        let l = &lines[0];
        println!("1ª linha OCR: {} bg {:?} fg {:?}", l.text, l.bg, l.fg);
        ed_apply(&mut ctx, ed.sid, Edit::Scanned { page: 0, rect: [l.x, l.y, l.x + l.w, l.y + l.h], text: "Relatório anual de vendas".into(), size: l.h, bg: l.bg, fg: l.fg, bold: true }).unwrap();
        std::fs::write(out.join("escaneado-editado.jpg"), ed_render(&mut ctx, ed.sid, 0, 900).unwrap()).unwrap();
        ed_close(&mut ctx, ed.sid);
    }
    /// PDF real (fontes em subconjunto): `REAL_PDF=… PDFIUM_DIR=… OUT_DIR_TEST=… cargo test pdf_real -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn pdf_real() {
        let lib = PathBuf::from(std::env::var("PDFIUM_DIR").unwrap());
        let out = PathBuf::from(std::env::var("OUT_DIR_TEST").unwrap());
        let real = std::env::var("REAL_PDF").unwrap();
        std::fs::create_dir_all(&out).unwrap();
        let mut ctx = Ctx { lib_dir: lib, pdfium: None, sessions: HashMap::new(), next_session: 1, cache: vec![], font_bytes: HashMap::new() };
        let before = std::fs::metadata(&real).unwrap().len();
        let ed = ed_open(&mut ctx, &real, None).unwrap();
        let items = ed_items(&mut ctx, ed.sid, 0).unwrap();
        for b in &items.blocks {
            println!("bloco: {} linhas, {:.1}pt {} {} | {}", b.lines, b.size, b.font, b.align, b.text);
        }
        let to_in = |b: &TextBlock| TextBlockIn {
            objs: b.objs.clone(), rect: b.rect, size: b.size, color: b.color, font: b.font.clone(), bold: b.bold,
            italic: b.italic, serif: b.serif, mono: b.mono, align: b.align.clone(), line_h: b.line_h, first_x: b.first_x, baseline: b.baseline,
        };
        // 1) só letras que já existem: reaproveita a fonte, arquivo quase não cresce
        let b = items.blocks.iter().find(|b| b.text.contains("4.500,00")).expect("parágrafo do valor");
        let novo = b.text.replace("4.500,00", "5.400,00");
        ed_apply(&mut ctx, ed.sid, Edit::Text { page: 0, block: to_in(b), text: novo, size: None, color: None, bold: None, italic: None }).unwrap();
        let o1 = out.join("real-valor.pdf");
        ed_save(&mut ctx, ed.sid, Some(o1.display().to_string())).unwrap();
        std::fs::write(out.join("real-valor.jpg"), ed_render(&mut ctx, ed.sid, 0, 1000).unwrap()).unwrap();
        let after = std::fs::metadata(&o1).unwrap().len();
        println!("tamanho: {before} → {after}");
        assert!(after < before * 2, "não deveria embutir fonte nova");
        let t = out.join("real-valor.txt");
        to_text(&mut ctx, &o1, &t).unwrap();
        let txt = std::fs::read_to_string(&t).unwrap();
        assert!(txt.contains("5.400,00"), "{txt}");
        // 2) letras novas: usa a fonte parecida do Windows
        let items = ed_items(&mut ctx, ed.sid, 0).unwrap();
        let b = items.blocks.iter().find(|b| b.text.contains("quinto dia")).expect("parágrafo do pagamento");
        ed_apply(&mut ctx, ed.sid, Edit::Text { page: 0, block: to_in(b), text: "Pagamento via PIX (chave XYZ-Kw) até o décimo dia útil.".into(), size: None, color: None, bold: None, italic: None }).unwrap();
        let o2 = out.join("real-pix.pdf");
        ed_save(&mut ctx, ed.sid, Some(o2.display().to_string())).unwrap();
        std::fs::write(out.join("real-pix.jpg"), ed_render(&mut ctx, ed.sid, 0, 1000).unwrap()).unwrap();
        println!("com fonte nova: {}", std::fs::metadata(&o2).unwrap().len());
        let t = out.join("real-pix.txt");
        to_text(&mut ctx, &o2, &t).unwrap();
        assert!(std::fs::read_to_string(&t).unwrap().contains("XYZ-Kw"));
    }

    /// Alinhamento depois de editar e texto novo em página girada:
    /// `REAL_PDF=… PDFIUM_DIR=… OUT_DIR_TEST=… cargo test alinhamento_e_giro -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn alinhamento_e_giro() {
        let lib = PathBuf::from(std::env::var("PDFIUM_DIR").unwrap());
        let out = PathBuf::from(std::env::var("OUT_DIR_TEST").unwrap());
        let real = std::env::var("REAL_PDF").unwrap();
        std::fs::create_dir_all(&out).unwrap();
        let mut ctx = Ctx { lib_dir: lib, pdfium: None, sessions: HashMap::new(), next_session: 1, cache: vec![], font_bytes: HashMap::new() };
        let ed = ed_open(&mut ctx, &real, None).unwrap();
        let items = ed_items(&mut ctx, ed.sid, 0).unwrap();
        let b = items.blocks.iter().max_by_key(|b| b.lines).unwrap().clone();
        let to_in = |b: &TextBlock| TextBlockIn {
            objs: b.objs.clone(), rect: b.rect, size: b.size, color: b.color, font: b.font.clone(), bold: b.bold,
            italic: b.italic, serif: b.serif, mono: b.mono, align: b.align.clone(), line_h: b.line_h, first_x: b.first_x, baseline: b.baseline,
        };
        // texto novo que começa com outra letra: a margem esquerda não pode andar
        let novo = format!("Pelo valor combinado, {}", b.text);
        ed_apply(&mut ctx, ed.sid, Edit::Text { page: 0, block: to_in(&b), text: novo, size: None, color: None, bold: None, italic: None }).unwrap();
        let after = ed_items(&mut ctx, ed.sid, 0).unwrap();
        let b2 = after.blocks.iter().find(|x| x.text.starts_with("Pelo valor")).expect("parágrafo editado");
        println!("margem antes {:.2} depois {:.2}", b.rect[0], b2.rect[0]);
        assert!((b2.rect[0] - b.rect[0]).abs() < 0.6, "a margem esquerda andou");
        assert!(b2.rect[2] <= b.rect[2] + 1.0, "passou da margem direita");

        // página girada 90°: o texto novo tem que ficar de pé e as linhas descerem na tela
        ed_apply(&mut ctx, ed.sid, Edit::RotatePage { page: 0, delta: 90 }).unwrap();
        let it = ed_items(&mut ctx, ed.sid, 0).unwrap();
        assert_eq!(it.rotation, 90);
        // ponto (60, 80) da tela da página girada → coordenada do PDF (x = dy, y = dx)
        ed_apply(&mut ctx, ed.sid, Edit::AddText { page: 0, x: 80.0, y: 60.0, text: "Texto em página girada
segunda linha".into(), size: 16.0, color: [200, 30, 30], bold: true, italic: false, family: "sans".into() }).unwrap();
        let img = ed_render(&mut ctx, ed.sid, 0, 900).unwrap();
        std::fs::write(out.join("girada.jpg"), img).unwrap();
        let it = ed_items(&mut ctx, ed.sid, 0).unwrap();
        let t = it.blocks.iter().find(|b| b.text.contains("girada"));
        println!("texto girado entra como bloco editável: {}", t.is_some());
    }

}
