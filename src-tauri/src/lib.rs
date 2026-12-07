mod clipboard;
mod formats;
mod i18n;
mod meta;
mod modules;
mod ocr;
mod pdf;
mod queue;
mod shell_menu;
mod store;
mod util;
mod watch;

use queue::{Job, Queue};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use store::{HistoryItem, Settings, Store};
use tauri::ipc::Response;
use tauri::menu::{CheckMenuItem, MenuBuilder, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const APP_NAME: &str = "Converto";

// ---------------------------------------------------------------- CLI

#[derive(Debug, PartialEq)]
enum Cli {
    Normal,
    Hidden,
    To { fmt: String, paths: Vec<String> },
    Open { paths: Vec<String> },
    Merge { paths: Vec<String> },
    Edit { path: String },
    Register,
    Unregister,
}

fn parse_cli(args: &[String]) -> Cli {
    let rest: Vec<&String> = args.iter().skip(1).collect();
    let tail = |from: usize| rest[from..].iter().map(|s| s.to_string()).collect::<Vec<_>>();
    match rest.first().map(|s| s.as_str()) {
        Some("--register-shell") => Cli::Register,
        Some("--unregister-shell") => Cli::Unregister,
        Some("--hidden") => Cli::Hidden,
        Some("--to") if rest.len() >= 3 => Cli::To { fmt: rest[1].to_ascii_lowercase(), paths: tail(2) },
        Some("--open") => Cli::Open { paths: tail(1) },
        Some("--merge") if rest.len() >= 2 => Cli::Merge { paths: tail(1) },
        Some("--edit") if rest.len() >= 2 => Cli::Edit { path: rest[1].to_string() },
        // Arquivos soltos no ícone do app ou "Abrir com"
        Some(p) if !p.starts_with("--") => Cli::Open { paths: tail(0) },
        _ => Cli::Normal,
    }
}

// ---------------------------------------------------------------- estado

#[derive(Default)]
struct AppState {
    /// Processo aberto pelo botão direito e a janela principal nunca apareceu.
    shell_only: AtomicBool,
    /// O que a interface deve fazer quando abrir (ela ainda não estava ouvindo eventos).
    startup: Mutex<Startup>,
    /// "Juntar PDFs" chega um arquivo por vez (um processo por item); juntamos aqui.
    merge: Mutex<(Vec<String>, Option<Instant>)>,
}

#[derive(Default, Clone, Serialize)]
struct Startup {
    paths: Vec<String>,
    trim: Option<u64>,
    edit: Option<String>,
}

fn exe_path() -> String {
    std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default()
}

fn show_main(app: &AppHandle) {
    app.state::<AppState>().shell_only.store(false, Ordering::SeqCst);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required";

fn show_mini(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("mini") {
        let _ = w.show();
        let _ = app.emit_to("mini", "mini-wake", ());
        return;
    }
    let (w, h) = (380.0, 156.0);
    let mut b = WebviewWindowBuilder::new(app, "mini", WebviewUrl::App("mini".into()))
        .title("Converto — conversões")
        .inner_size(w, h)
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .shadow(true)
        // precisa ser igual ao da janela principal (mesmo ambiente WebView2)
        .additional_browser_args(BROWSER_ARGS)
        .background_color(tauri::window::Color(243, 245, 249, 255));
    if let Ok(Some(m)) = app.primary_monitor() {
        let scale = m.scale_factor();
        let area = m.work_area();
        let x = (area.position.x as f64 + area.size.width as f64) / scale - w - 16.0;
        let y = (area.position.y as f64 + area.size.height as f64) / scale - h - 16.0;
        b = b.position(x, y);
    }
    let _ = b.build();
}

fn handle_cli(app: &AppHandle, cli: Cli, startup: bool) {
    let state = app.state::<AppState>();
    match cli {
        Cli::To { fmt, paths } if fmt == "trim" => {
            // cortar precisa escolher o trecho: abre o app com a janela de corte
            let q = app.state::<Arc<Queue>>();
            let added = q.add(app, &paths, Some("trim"), false, "app");
            if let Some(j) = added.first() {
                if startup {
                    state.startup.lock().unwrap().trim = Some(j.id);
                } else {
                    let _ = app.emit_to("main", "open-trim", j.id);
                }
            }
            show_main(app);
        }
        Cli::To { fmt, paths } => {
            let q = app.state::<Arc<Queue>>();
            let files: Vec<String> = paths.iter().filter(|p| Path::new(p).is_file()).cloned().collect();
            q.add(app, &files, Some(&fmt), true, "shell");
            show_mini(app);
        }
        Cli::Merge { paths } => {
            let mut m = state.merge.lock().unwrap();
            m.0.extend(paths);
            let first = m.1.is_none();
            m.1 = Some(Instant::now());
            drop(m);
            if first {
                // espera os outros processos do mesmo clique chegarem
                let app2 = app.clone();
                std::thread::spawn(move || loop {
                    std::thread::sleep(Duration::from_millis(250));
                    let st = app2.state::<AppState>();
                    let mut m = st.merge.lock().unwrap();
                    if m.1.is_some_and(|t| t.elapsed() > Duration::from_millis(900)) {
                        let files = std::mem::take(&mut m.0);
                        m.1 = None;
                        drop(m);
                        let q = app2.state::<Arc<Queue>>();
                        if q.add_merge(&app2, files, "shell").is_some() {
                            show_mini(&app2);
                        } else if st.shell_only.load(Ordering::SeqCst) {
                            app2.exit(0);
                        }
                        return;
                    }
                });
            }
        }
        Cli::Edit { path } => {
            if startup {
                state.startup.lock().unwrap().edit = Some(path);
            } else {
                let _ = app.emit_to("main", "open-edit", path);
            }
            show_main(app);
        }
        Cli::Open { paths } => {
            if startup {
                state.startup.lock().unwrap().paths = paths;
            } else {
                let _ = app.emit_to("main", "open-paths", paths);
            }
            show_main(app);
        }
        Cli::Hidden => {}
        Cli::Normal | Cli::Register | Cli::Unregister => show_main(app),
    }
}

// ---------------------------------------------------------------- comandos: fila

#[tauri::command]
fn list_jobs(q: State<Arc<Queue>>) -> Vec<Job> {
    q.list()
}

#[tauri::command]
fn add_paths(app: AppHandle, q: State<Arc<Queue>>, paths: Vec<String>, target: Option<String>, start: bool) -> Vec<Job> {
    q.add(&app, &paths, target.as_deref(), start, "app")
}

#[tauri::command]
fn set_target(app: AppHandle, q: State<Arc<Queue>>, id: u64, target: String) {
    q.set_target(&app, id, &target)
}

#[tauri::command]
fn set_trim(app: AppHandle, q: State<Arc<Queue>>, id: u64, start: f64, end: f64) {
    q.set_trim(&app, id, start, end)
}

#[tauri::command]
fn start_jobs(app: AppHandle, q: State<Arc<Queue>>, ids: Option<Vec<u64>>) {
    q.start(&app, ids)
}

#[tauri::command]
fn cancel_job(app: AppHandle, q: State<Arc<Queue>>, id: u64) {
    q.cancel(&app, id)
}

#[tauri::command]
fn remove_job(app: AppHandle, q: State<Arc<Queue>>, id: u64) {
    q.remove(&app, id)
}

#[tauri::command]
fn clear_finished(app: AppHandle, q: State<Arc<Queue>>) {
    q.clear_finished(&app)
}

#[derive(Serialize)]
struct TypeCount {
    ext: String,
    count: usize,
    category: Option<formats::Category>,
}

#[derive(Serialize)]
struct ScanResult {
    root: String,
    files: Vec<String>,
    types: Vec<TypeCount>,
    truncated: bool,
}

const SCAN_LIMIT: usize = 20_000;

#[tauri::command]
async fn scan_folder(path: String, recursive: bool) -> ScanResult {
    tauri::async_runtime::spawn_blocking(move || {
        let mut files = vec![];
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut stack = vec![PathBuf::from(&path)];
        let mut truncated = false;
        'outer: while let Some(dir) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_dir() {
                    if recursive {
                        stack.push(p);
                    }
                } else if ft.is_file() {
                    let ext = formats::ext_of(&p);
                    if formats::category_of(&ext).is_some() {
                        if files.len() >= SCAN_LIMIT {
                            truncated = true;
                            break 'outer;
                        }
                        *counts.entry(ext).or_default() += 1;
                        files.push(p.display().to_string());
                    }
                }
            }
        }
        let mut types: Vec<TypeCount> = counts
            .into_iter()
            .map(|(ext, count)| TypeCount { category: formats::category_of(&ext), ext, count })
            .collect();
        types.sort_by(|a, b| b.count.cmp(&a.count));
        ScanResult { root: path, files, types, truncated }
    })
    .await
    .unwrap_or(ScanResult { root: String::new(), files: vec![], types: vec![], truncated: false })
}

#[derive(Serialize)]
struct Classified {
    files: Vec<String>,
    dirs: Vec<String>,
}

#[tauri::command]
fn classify_paths(paths: Vec<String>) -> Classified {
    let (dirs, files) = paths.into_iter().partition(|p| Path::new(p).is_dir());
    Classified { files, dirs }
}

#[derive(Serialize)]
struct MediaInfo {
    duration: Option<f64>,
    video: bool,
    audio: bool,
}

/// Duração e faixas de um arquivo de mídia (janela de cortar trecho).
#[tauri::command]
async fn media_info(app: AppHandle, path: String) -> Result<MediaInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let ffmpeg = modules::ensure_ffmpeg(&app)?;
        let out = util::hidden_command(ffmpeg)
            .args(["-hide_banner", "-nostdin", "-i"])
            .arg(&path)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .output()
            .map_err(|e| e.to_string())?;
        let p = formats::parse_probe(&String::from_utf8_lossy(&out.stderr));
        Ok(MediaInfo { duration: p.duration_s, video: p.video.is_some(), audio: p.audio.is_some() })
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---------------------------------------------------------------- comandos: configurações

#[tauri::command]
fn get_settings(store: State<Store>) -> Settings {
    store.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(app: AppHandle, store: State<Store>, settings: Settings) {
    let before = store.settings.lock().unwrap().clone();
    if before.autostart != settings.autostart {
        watch::set_autostart(settings.autostart);
    }
    store.save_settings(settings.clone());
    if before.lang != settings.lang {
        i18n::set(&settings.lang);
        let exe = exe_path();
        std::thread::spawn(move || shell_menu::refresh_language(&exe));
    }
    sync_tray(&app, &settings);
    let _ = app.emit("settings", settings);
}

#[tauri::command]
fn get_history(store: State<Store>) -> Vec<HistoryItem> {
    store.history.lock().unwrap().clone()
}

#[tauri::command]
fn clear_history(store: State<Store>) {
    store.clear_history()
}

#[tauri::command]
fn modules_info(app: AppHandle) -> modules::ModulesInfo {
    modules::info(&app)
}

#[tauri::command]
async fn module_download(app: AppHandle, key: String) -> Result<(), String> {
    let m = modules::Module::from_key(&key).ok_or(i18n::t("módulo desconhecido"))?;
    tauri::async_runtime::spawn_blocking(move || modules::ensure(&app, m).map(|_| ()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn module_remove(app: AppHandle, key: String) -> Result<(), String> {
    let m = modules::Module::from_key(&key).ok_or(i18n::t("módulo desconhecido"))?;
    modules::remove(&app, m)
}

#[tauri::command]
async fn install_office(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || modules::install_office(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn reveal(path: String) {
    util::reveal(&path)
}

#[tauri::command]
fn open_path(path: String) {
    util::open(&path)
}

#[tauri::command]
fn shell_menu_status() -> String {
    shell_menu::status(&exe_path()).to_string()
}

#[tauri::command]
fn shell_menu_set(enable: bool) -> Result<String, String> {
    let r = if enable { shell_menu::register(&exe_path()) } else { shell_menu::unregister() };
    r.map_err(|e| e.to_string())?;
    Ok(shell_menu::status(&exe_path()).to_string())
}

#[derive(Serialize)]
struct PasteResult {
    jobs: Vec<Job>,
    folders: Vec<String>,
    image: Option<String>,
}

#[tauri::command]
fn paste_clipboard(app: AppHandle, q: State<Arc<Queue>>) -> Result<PasteResult, String> {
    let dir = app
        .path()
        .picture_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
        .join(APP_NAME);
    match clipboard::read(dir)? {
        clipboard::Pasted::Files(list) => {
            let (folders, files): (Vec<String>, Vec<String>) = list.into_iter().partition(|p| Path::new(p).is_dir());
            Ok(PasteResult { jobs: q.add(&app, &files, None, false, "app"), folders, image: None })
        }
        clipboard::Pasted::Image(p) => {
            let s = p.display().to_string();
            Ok(PasteResult { jobs: q.add(&app, &[s.clone()], None, false, "app"), folders: vec![], image: Some(s) })
        }
        clipboard::Pasted::Nothing => Ok(PasteResult { jobs: vec![], folders: vec![], image: None }),
    }
}

#[tauri::command]
fn take_startup(state: State<AppState>) -> Startup {
    std::mem::take(&mut *state.startup.lock().unwrap())
}

/// A janelinha terminou: fecha; se o app só existia por causa do botão direito, encerra.
#[tauri::command]
fn mini_done(app: AppHandle, q: State<Arc<Queue>>) {
    if q.shell_busy() {
        return;
    }
    if let Some(w) = app.get_webview_window("mini") {
        let _ = w.destroy();
    }
    let st = app.state::<AppState>();
    let has_watch = app.state::<Store>().settings.lock().unwrap().watch.iter().any(|r| r.enabled);
    if st.shell_only.load(Ordering::SeqCst) && !has_watch {
        app.exit(0);
    }
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

/// Idioma em uso (o "auto" já resolvido pelo idioma do Windows).
#[tauri::command]
fn ui_lang() -> &'static str {
    i18n::lang()
}

/// Nome de saída sugerido: "pasta/nome (sufixo).ext", sem sobrescrever.
#[tauri::command]
fn suggest_output(path: String, suffix: String, ext: String) -> String {
    let p = Path::new(&path);
    let dir = p.parent().unwrap_or(Path::new("."));
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "arquivo".into());
    let stem = if suffix.is_empty() { stem } else { format!("{stem} ({suffix})") };
    util::unique_path(dir, &stem, &ext).display().to_string()
}

// ---------------------------------------------------------------- comandos: PDF

async fn blocking<R: Send + 'static>(f: impl FnOnce() -> Result<R, String> + Send + 'static) -> Result<R, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn pdf_info(app: AppHandle, path: String, password: Option<String>) -> Result<pdf::PdfInfo, String> {
    blocking(move || pdf::run(&app, move |c| pdf::info(c, &path, password.as_deref()))).await
}

#[tauri::command]
async fn pdf_thumb(app: AppHandle, path: String, password: Option<String>, page: i32, width: i32) -> Result<Response, String> {
    let bytes = blocking(move || pdf::run(&app, move |c| pdf::thumb(c, &path, password.as_deref(), page, width))).await?;
    Ok(Response::new(bytes))
}

#[tauri::command]
async fn pdf_compose(app: AppHandle, items: Vec<pdf::PageRef>, passwords: HashMap<String, String>, out: String) -> Result<String, String> {
    blocking(move || pdf::run(&app, move |c| pdf::compose(c, &items, &passwords, Path::new(&out)).map(|_| out))).await
}

#[tauri::command]
async fn pdf_split(app: AppHandle, path: String, password: Option<String>, groups: Vec<Vec<i32>>) -> Result<Vec<String>, String> {
    blocking(move || {
        let p = Path::new(&path);
        let dir = p.parent().map(Path::to_path_buf).unwrap_or_default();
        let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        pdf::run(&app, move |c| pdf::split(c, &path, password.as_deref(), &groups, &dir, &stem))
    })
    .await
}

#[tauri::command]
async fn pdf_from_images(app: AppHandle, images: Vec<String>, out: String) -> Result<String, String> {
    blocking(move || {
        // formatos que o decodificador interno não abre viram PNG temporário
        let mut tmp = vec![];
        let mut list = vec![];
        for (i, img) in images.iter().enumerate() {
            let p = PathBuf::from(img);
            let ext = formats::ext_of(&p);
            if matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "bmp") {
                list.push(p);
            } else {
                let ffmpeg = modules::ensure_ffmpeg(&app)?;
                let t = std::env::temp_dir().join(format!("converto-pdfimg-{}-{i}.png", std::process::id()));
                let ok = util::hidden_command(ffmpeg)
                    .args(["-hide_banner", "-nostdin", "-y", "-i"])
                    .arg(&p)
                    .args(["-frames:v", "1", "-update", "1"])
                    .arg(&t)
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false);
                if !ok {
                    return Err(i18n::tf("não consegui ler a imagem {p}", &[("p", &p.display())]));
                }
                tmp.push(t.clone());
                list.push(t);
            }
        }
        let o = out.clone();
        let r = pdf::run(&app, move |c| pdf::images_to_pdf(c, &list, Path::new(&o)));
        for t in tmp {
            let _ = std::fs::remove_file(t);
        }
        r.map(|_| out)
    })
    .await
}

#[tauri::command]
async fn pdf_protect(path: String, password: String, out: String) -> Result<String, String> {
    blocking(move || pdf::protect(Path::new(&path), &password, Path::new(&out)).map(|_| out)).await
}

#[tauri::command]
async fn pdf_unlock(path: String, password: String, out: String) -> Result<String, String> {
    blocking(move || pdf::unlock(Path::new(&path), &password, Path::new(&out)).map(|_| out)).await
}

#[tauri::command]
fn pdf_needs_password(path: String) -> bool {
    pdf::needs_password(Path::new(&path))
}

// ---------------------------------------------------------------- comandos: editor de PDF

#[tauri::command]
async fn ed_open(app: AppHandle, path: String, password: Option<String>) -> Result<pdf::EdDoc, String> {
    blocking(move || pdf::run(&app, move |c| pdf::ed_open(c, &path, password.as_deref()))).await
}

#[tauri::command]
async fn ed_render(app: AppHandle, sid: u64, page: i32, width: i32) -> Result<Response, String> {
    let bytes = blocking(move || pdf::run(&app, move |c| pdf::ed_render(c, sid, page, width))).await?;
    Ok(Response::new(bytes))
}

#[tauri::command]
async fn ed_items(app: AppHandle, sid: u64, page: i32) -> Result<pdf::PageItems, String> {
    blocking(move || pdf::run(&app, move |c| pdf::ed_items(c, sid, page))).await
}

#[tauri::command]
async fn ed_apply(app: AppHandle, sid: u64, edit: pdf::Edit) -> Result<pdf::EdState, String> {
    blocking(move || pdf::run(&app, move |c| pdf::ed_apply(c, sid, edit))).await
}

#[tauri::command]
async fn ed_undo(app: AppHandle, sid: u64, redo: bool) -> Result<pdf::EdState, String> {
    blocking(move || pdf::run(&app, move |c| pdf::ed_undo(c, sid, redo))).await
}

#[tauri::command]
async fn ed_state(app: AppHandle, sid: u64) -> Result<pdf::EdState, String> {
    blocking(move || pdf::run(&app, move |c| pdf::ed_state(c, sid))).await
}

#[tauri::command]
async fn ed_save(app: AppHandle, sid: u64, out: Option<String>) -> Result<String, String> {
    blocking(move || pdf::run(&app, move |c| pdf::ed_save(c, sid, out))).await
}

#[tauri::command]
async fn ed_close(app: AppHandle, sid: u64) -> Result<(), String> {
    blocking(move || pdf::run(&app, move |c| {
        pdf::ed_close(c, sid);
        Ok(())
    }))
    .await
}

#[tauri::command]
async fn ed_ocr(app: AppHandle, sid: u64, page: i32) -> Result<Vec<pdf::OcrLinePt>, String> {
    blocking(move || pdf::run(&app, move |c| pdf::ed_ocr(c, sid, page))).await
}

// ---------------------------------------------------------------- bandeja

struct TrayItems {
    open: MenuItem<tauri::Wry>,
    watch: CheckMenuItem<tauri::Wry>,
    quit: MenuItem<tauri::Wry>,
}

fn sync_tray(app: &AppHandle, s: &Settings) {
    if let Some(items) = app.try_state::<TrayItems>() {
        let _ = items.watch.set_checked(!s.watch_paused);
        let _ = items.watch.set_enabled(!s.watch.is_empty());
        let _ = items.open.set_text(i18n::t("Abrir o Converto"));
        let _ = items.watch.set_text(i18n::t("Pasta mágica ativa"));
        let _ = items.quit.set_text(i18n::t("Sair"));
    }
}

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", i18n::t("Abrir o Converto"), true, None::<&str>)?;
    let s = app.state::<Store>().settings.lock().unwrap().clone();
    let watch = CheckMenuItem::with_id(app, "watch", i18n::t("Pasta mágica ativa"), !s.watch.is_empty(), !s.watch_paused, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", i18n::t("Sair"), true, None::<&str>)?;
    let menu = MenuBuilder::new(app).item(&open).item(&watch).separator().item(&quit).build()?;
    app.manage(TrayItems { open: open.clone(), watch: watch.clone(), quit: quit.clone() });
    TrayIconBuilder::with_id("tray")
        .icon(app.default_window_icon().unwrap().clone())
        .tooltip(APP_NAME)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "open" => show_main(app),
            "watch" => {
                let store = app.state::<Store>();
                let mut s = store.settings.lock().unwrap().clone();
                s.watch_paused = !s.watch_paused;
                store.save_settings(s.clone());
                sync_tray(app, &s);
                let _ = app.emit("settings", s);
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

// ---------------------------------------------------------------- run

pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    let cli = parse_cli(&args);
    match cli {
        Cli::Register => {
            i18n::set(&store::saved_lang());
            let _ = shell_menu::register(&exe_path());
            return;
        }
        Cli::Unregister => {
            let _ = shell_menu::unregister();
            watch::set_autostart(false);
            return;
        }
        _ => {}
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            handle_cli(app, parse_cli(&argv), false);
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            list_jobs, add_paths, set_target, set_trim, start_jobs, cancel_job, remove_job, clear_finished,
            scan_folder, classify_paths, media_info, get_settings, save_settings, get_history, clear_history,
            modules_info, module_download, module_remove, install_office, reveal, open_path, shell_menu_status,
            shell_menu_set, paste_clipboard, take_startup, mini_done, quit, suggest_output, ui_lang,
            pdf_info, pdf_thumb, pdf_compose, pdf_split, pdf_from_images, pdf_protect, pdf_unlock, pdf_needs_password,
            ed_open, ed_render, ed_items, ed_apply, ed_undo, ed_state, ed_save, ed_close, ed_ocr
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            let store = Store::load(&handle);
            i18n::set(&store.settings.lock().unwrap().lang);
            app.manage(store);
            {
                let exe = exe_path();
                std::thread::spawn(move || shell_menu::refresh_language(&exe));
            }
            modules::migrate_legacy(&handle);
            let q = Queue::new();
            app.manage(q.clone());
            q.run_dispatcher(handle.clone());
            watch::start(handle.clone());
            build_tray(app)?;

            if matches!(cli, Cli::To { ref fmt, .. } if fmt != "trim") || matches!(cli, Cli::Merge { .. }) {
                handle.state::<AppState>().shell_only.store(true, Ordering::SeqCst);
            }
            handle_cli(&handle, cli, true);
            Ok(())
        })
        .on_window_event(|w, e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                if w.label() == "main" {
                    let app = w.app_handle();
                    if app.state::<Store>().settings.lock().unwrap().close_to_tray {
                        api.prevent_close();
                        let _ = w.hide();
                    } else {
                        app.exit(0);
                    }
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Converto");
}

#[cfg(test)]
mod tests {
    use super::*;
    fn a(xs: &[&str]) -> Vec<String> {
        std::iter::once("app.exe").chain(xs.iter().copied()).map(String::from).collect()
    }
    #[test]
    fn cli() {
        assert_eq!(parse_cli(&a(&[])), Cli::Normal);
        assert_eq!(parse_cli(&a(&["--to", "MP3", "C:\\a b.opus"])), Cli::To { fmt: "mp3".into(), paths: vec!["C:\\a b.opus".into()] });
        assert_eq!(parse_cli(&a(&["--open", "C:\\x"])), Cli::Open { paths: vec!["C:\\x".into()] });
        assert_eq!(parse_cli(&a(&["C:\\y.png"])), Cli::Open { paths: vec!["C:\\y.png".into()] });
        assert_eq!(parse_cli(&a(&["--to", "mp3"])), Cli::Normal);
        assert_eq!(parse_cli(&a(&["--merge", "C:\\a.pdf"])), Cli::Merge { paths: vec!["C:\\a.pdf".into()] });
        assert_eq!(parse_cli(&a(&["--edit", "C:\\a.pdf"])), Cli::Edit { path: "C:\\a.pdf".into() });
    }
}
