//! Motores externos baixados sob demanda (FFmpeg, PDFium, Whisper e modelos) e o
//! LibreOffice (só detectado; instalado pelo winget).

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

use crate::util::hidden_command;
use crate::i18n;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Module {
    Ffmpeg,
    Pdfium,
    Whisper,
    /// modelo de transcrição rápido (base, quantizado)
    ModelFast,
    /// modelo de transcrição preciso (small, quantizado)
    ModelAccurate,
}

enum Pack {
    /// um único arquivo .gz → `file`
    Gz,
    /// .tgz/.zip extraído com o tar.exe do Windows
    Archive,
    /// arquivo baixado como está
    Raw,
}

struct Spec {
    dir: &'static str,
    /// arquivo que prova que o módulo está instalado
    file: &'static str,
    url: &'static str,
    sha256: &'static str,
    size: u64,
    pack: Pack,
    label: &'static str,
    license: &'static str,
}

fn spec(m: Module) -> Spec {
    match m {
        Module::Ffmpeg => Spec {
            dir: "ffmpeg",
            file: "ffmpeg.exe",
            url: "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffmpeg-win32-x64.gz",
            sha256: "8883a3dffbd0a16cf4ef95206ea05283f78908dbfb118f73c83f4951dcc06d77",
            size: 29_581_307,
            pack: Pack::Gz,
            label: "motor de mídia (28 MB)",
            license: "FFmpeg 6.1.1, build essentials de www.gyan.dev, licença GPL v3. Código-fonte: https://ffmpeg.org/download.html",
        },
        Module::Pdfium => Spec {
            dir: "pdfium",
            file: "bin/pdfium.dll",
            url: "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F8193/pdfium-win-x64.tgz",
            sha256: "7af887b8d1644395b5b2f536c67e58c8901e6cd5d3ae78b6d1aa94e6cb92017f",
            size: 4_052_362,
            pack: Pack::Archive,
            label: "motor de PDF (4 MB)",
            license: "PDFium (chromium/8193), licença BSD-3/Apache-2.0, build de github.com/bblanchon/pdfium-binaries",
        },
        Module::Whisper => Spec {
            dir: "whisper",
            file: "Release/whisper-cli.exe",
            url: "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip",
            sha256: "ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b",
            size: 9_168_428,
            pack: Pack::Archive,
            label: "motor de transcrição (9 MB)",
            license: "whisper.cpp (b5907), licença MIT, github.com/ggml-org/whisper.cpp",
        },
        Module::ModelFast => Spec {
            dir: "models",
            file: "ggml-base-q5_1.bin",
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base-q5_1.bin",
            sha256: "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898",
            size: 59_707_625,
            pack: Pack::Raw,
            label: "modelo de voz rápido (57 MB)",
            license: "Modelo Whisper (OpenAI), licença MIT, convertido por ggerganov/whisper.cpp",
        },
        Module::ModelAccurate => Spec {
            dir: "models",
            file: "ggml-small-q5_1.bin",
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin",
            sha256: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
            size: 190_085_487,
            pack: Pack::Raw,
            label: "modelo de voz preciso (181 MB)",
            license: "Modelo Whisper (OpenAI), licença MIT, convertido por ggerganov/whisper.cpp",
        },
    }
}

impl Module {
    pub fn key(self) -> &'static str {
        match self {
            Module::Ffmpeg => "ffmpeg",
            Module::Pdfium => "pdfium",
            Module::Whisper => "whisper",
            Module::ModelFast => "model_fast",
            Module::ModelAccurate => "model_accurate",
        }
    }
    pub fn from_key(k: &str) -> Option<Module> {
        [Module::Ffmpeg, Module::Pdfium, Module::Whisper, Module::ModelFast, Module::ModelAccurate]
            .into_iter()
            .find(|m| m.key() == k)
    }
}

static DOWNLOAD_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Serialize)]
pub struct ModuleProgress {
    pub module: &'static str,
    /// 0..1, ou -1 quando terminou com erro
    pub progress: f64,
    pub status: String,
}

#[derive(Clone, Serialize)]
pub struct ModuleState {
    pub key: &'static str,
    pub label: String,
    pub installed: bool,
    /// usando uma cópia já existente no PC (só FFmpeg)
    pub external: Option<String>,
    pub size: u64,
}

#[derive(Clone, Serialize)]
pub struct ModulesInfo {
    pub modules: Vec<ModuleState>,
    pub office: Option<String>,
    pub modules_dir: String,
}

pub fn modules_dir(app: &AppHandle) -> PathBuf {
    app.path()
        .app_local_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("converto"))
        .join("modules")
}

fn installed_path(app: &AppHandle, m: Module) -> PathBuf {
    let s = spec(m);
    modules_dir(app).join(s.dir).join(s.file)
}

/// Procura um executável no PATH.
fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(name)).find(|p| p.is_file())
}

/// Caminho do módulo se já estiver disponível (sem baixar).
pub fn find(app: &AppHandle, m: Module) -> Option<PathBuf> {
    let p = installed_path(app, m);
    if p.is_file() {
        return Some(p);
    }
    if m == Module::Ffmpeg {
        return which("ffmpeg.exe");
    }
    None
}

pub fn find_ffmpeg(app: &AppHandle) -> Option<PathBuf> {
    find(app, Module::Ffmpeg)
}

pub fn find_office() -> Option<PathBuf> {
    let mut cands = vec![];
    for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
        if let Some(pf) = std::env::var_os(var) {
            cands.push(PathBuf::from(pf).join("LibreOffice").join("program").join("soffice.exe"));
        }
    }
    cands.into_iter().find(|p| p.is_file()).or_else(|| which("soffice.exe"))
}

pub fn info(app: &AppHandle) -> ModulesInfo {
    let modules = [Module::Ffmpeg, Module::Pdfium, Module::Whisper, Module::ModelFast, Module::ModelAccurate]
        .into_iter()
        .map(|m| {
            let own = installed_path(app, m).is_file();
            let found = find(app, m);
            ModuleState {
                key: m.key(),
                label: i18n::t(spec(m).label),
                installed: found.is_some(),
                external: if own { None } else { found.map(|p| p.display().to_string()) },
                size: spec(m).size,
            }
        })
        .collect();
    ModulesInfo {
        modules,
        office: find_office().map(|p| p.display().to_string()),
        modules_dir: modules_dir(app).display().to_string(),
    }
}

fn emit(app: &AppHandle, m: Module, progress: f64, status: &str) {
    let _ = app.emit("module", ModuleProgress { module: m.key(), progress, status: status.to_string() });
}

/// Garante que o módulo existe; baixa se faltar. Bloqueia a thread.
pub fn ensure(app: &AppHandle, m: Module) -> Result<PathBuf, String> {
    if let Some(p) = find(app, m) {
        return Ok(p);
    }
    let _guard = DOWNLOAD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = find(app, m) {
        return Ok(p);
    }
    let r = download(app, m);
    match &r {
        Ok(_) => emit(app, m, 1.0, "pronto"),
        Err(e) => emit(app, m, -1.0, e),
    }
    r
}

pub fn ensure_ffmpeg(app: &AppHandle) -> Result<PathBuf, String> {
    ensure(app, Module::Ffmpeg)
}

fn download(app: &AppHandle, m: Module) -> Result<PathBuf, String> {
    let s = spec(m);
    let dir = modules_dir(app).join(s.dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let part = dir.join(format!("{}.download", m.key()));
    let _ = std::fs::remove_file(&part);
    emit(app, m, 0.0, &i18n::tf("baixando o {m}…", &[("m", &i18n::t(s.label))]));

    // curl.exe vem com o Windows 10 (1803+) e 11.
    let mut child = hidden_command("curl.exe")
        .args(["-L", "--fail", "--silent", "--show-error", "--retry", "2", "-o"])
        .arg(&part)
        .arg(s.url)
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| i18n::tf("não foi possível iniciar o download: {e}", &[("e", &e)]))?;
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            if !status.success() {
                let mut err = String::new();
                if let Some(mut st) = child.stderr.take() {
                    let _ = st.read_to_string(&mut err);
                }
                let _ = std::fs::remove_file(&part);
                return Err(i18n::tf("falha ao baixar o {m} (sem internet?) {e}", &[("m", &i18n::t(s.label)), ("e", &err.trim())]));
            }
            break;
        }
        let size = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        emit(app, m, (size as f64 / s.size as f64).min(0.99), &i18n::tf("baixando o {m}…", &[("m", &i18n::t(s.label))]));
        std::thread::sleep(std::time::Duration::from_millis(250));
    }

    emit(app, m, 0.99, "verificando…");
    let hash = sha256_file(&part)?;
    if hash != s.sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(i18n::t("o arquivo baixado não confere (hash diferente); tente de novo"));
    }
    let target = dir.join(s.file);
    match s.pack {
        Pack::Raw => std::fs::rename(&part, &target).map_err(|e| e.to_string())?,
        Pack::Gz => {
            let f = std::fs::File::open(&part).map_err(|e| e.to_string())?;
            let mut dec = flate2::read::GzDecoder::new(std::io::BufReader::new(f));
            let tmp = target.with_extension("part");
            {
                let mut out = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
                let mut buf = vec![0u8; 1 << 20];
                loop {
                    let n = dec.read(&mut buf).map_err(|e| i18n::tf("falha ao descompactar: {e}", &[("e", &e)]))?;
                    if n == 0 {
                        break;
                    }
                    out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                }
            }
            let _ = std::fs::remove_file(&part);
            std::fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
        }
        Pack::Archive => {
            // tar.exe do Windows (bsdtar) abre .tgz e .zip
            let tar = std::env::var_os("SystemRoot")
                .map(|r| PathBuf::from(r).join("System32").join("tar.exe"))
                .filter(|p| p.is_file())
                .unwrap_or_else(|| PathBuf::from("tar.exe"));
            let out = hidden_command(tar)
                .arg("-xf")
                .arg(&part)
                .arg("-C")
                .arg(&dir)
                .output()
                .map_err(|e| i18n::tf("falha ao extrair: {e}", &[("e", &e)]))?;
            let _ = std::fs::remove_file(&part);
            if !out.status.success() || !target.is_file() {
                return Err(i18n::tf("falha ao extrair o {m}", &[("m", &i18n::t(s.label))]));
            }
            prune(m, &dir);
        }
    }
    let _ = std::fs::write(dir.join(format!("LEIA-ME-{}.txt", m.key())), format!("{}\nObtido de: {}\n", s.license, s.url));
    Ok(target)
}

/// Apaga o que o pacote traz e o app não usa (economiza disco).
fn prune(m: Module, dir: &Path) {
    match m {
        Module::Pdfium => {
            let _ = std::fs::remove_dir_all(dir.join("include"));
            let _ = std::fs::remove_dir_all(dir.join("lib"));
        }
        Module::Whisper => {
            let rel = dir.join("Release");
            if let Ok(rd) = std::fs::read_dir(&rel) {
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().to_ascii_lowercase();
                    let keep = name == "whisper-cli.exe" || name == "whisper.dll" || (name.starts_with("ggml") && name.ends_with(".dll"));
                    if !keep {
                        let _ = std::fs::remove_file(e.path());
                    }
                }
            }
        }
        _ => {}
    }
}

fn sha256_file(p: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|x| format!("{x:02x}")).collect())
}

pub fn remove(app: &AppHandle, m: Module) -> Result<(), String> {
    let s = spec(m);
    if m == Module::ModelFast || m == Module::ModelAccurate {
        let _ = std::fs::remove_file(installed_path(app, m));
        return Ok(());
    }
    let dir = modules_dir(app).join(s.dir);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Instala o LibreOffice pelo winget (o próprio instalador pede administrador).
pub fn install_office(app: &AppHandle) -> Result<(), String> {
    let _ = app.emit("module", ModuleProgress { module: "office", progress: 0.0, status: i18n::t("instalando o LibreOffice pelo winget…") });
    let out = hidden_command("winget")
        .args(["install", "-e", "--id", "TheDocumentFoundation.LibreOffice", "--silent",
            "--accept-source-agreements", "--accept-package-agreements"])
        .output()
        .map_err(|_| i18n::t("winget não encontrado"))?;
    if find_office().is_some() {
        let _ = app.emit("module", ModuleProgress { module: "office", progress: 1.0, status: i18n::t("pronto") });
        Ok(())
    } else {
        let msg = String::from_utf8_lossy(&out.stdout);
        let last = msg.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
        let _ = app.emit("module", ModuleProgress { module: "office", progress: -1.0, status: last.clone() });
        Err(if last.is_empty() { i18n::t("a instalação não terminou") } else { last })
    }
}

/// Traz os motores já baixados quando o app se chamava TRANSMUTA (evita baixar de novo).
pub fn migrate_legacy(app: &AppHandle) {
    let new = modules_dir(app);
    let Some(root) = new.parent() else { return };
    let old = root.with_file_name("com.transmuta.app").join("modules");
    if old.is_dir() && !new.exists() {
        let _ = std::fs::create_dir_all(root);
        if std::fs::rename(&old, &new).is_err() {
            let _ = std::fs::create_dir_all(&new);
        }
    }
}
