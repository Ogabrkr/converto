//! Configurações e histórico, gravados como JSON em %APPDATA%\com.converto.app.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// system | light | dark
    pub theme: String,
    /// Cor de destaque: cobalt | teal | violet | green | orange | graphite
    pub accent: String,
    pub intro: bool,
    pub sound: bool,
    pub close_to_tray: bool,
    /// "same" (mesma pasta do original) ou "fixed"
    pub output_mode: String,
    pub output_dir: Option<String>,
    /// 0 = automático (metade dos núcleos, entre 1 e 4)
    pub parallel: u32,
    /// transcrição: fast | accurate
    pub whisper_model: String,
    /// pt | en | es | auto
    pub whisper_lang: String,
    /// abrir com o Windows (na bandeja), para a pasta mágica funcionar
    pub autostart: bool,
    pub watch: Vec<WatchRule>,
    pub watch_paused: bool,
    /// idioma da interface: auto | pt | en | es | fr | de
    pub lang: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct WatchRule {
    pub id: u64,
    pub folder: String,
    /// categoria de entrada (audio, video, image…) ou "any"
    pub kind: String,
    pub target: String,
    pub move_originals: bool,
    pub enabled: bool,
}

impl Default for WatchRule {
    fn default() -> Self {
        WatchRule { id: 0, folder: String::new(), kind: "any".into(), target: "mp3".into(), move_originals: false, enabled: true }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "system".into(),
            accent: "cobalt".into(),
            intro: true,
            sound: true,
            close_to_tray: true,
            output_mode: "same".into(),
            output_dir: None,
            parallel: 0,
            whisper_model: "fast".into(),
            whisper_lang: "pt".into(),
            autostart: false,
            watch: vec![],
            watch_paused: false,
            lang: "auto".into(),
        }
    }
}

impl Settings {
    pub fn workers(&self) -> usize {
        if self.parallel > 0 {
            return self.parallel.min(8) as usize;
        }
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
        (cores / 2).clamp(1, 4)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryItem {
    pub input: String,
    pub output: String,
    pub target: String,
    pub ok: bool,
    pub size_in: u64,
    pub size_out: u64,
    /// segundos desde 1970
    pub time: u64,
}

pub struct Store {
    dir: PathBuf,
    pub settings: Mutex<Settings>,
    pub history: Mutex<Vec<HistoryItem>>,
}

const HISTORY_MAX: usize = 500;

impl Store {
    pub fn load(app: &AppHandle) -> Store {
        let dir = app
            .path()
            .app_config_dir()
            .unwrap_or_else(|_| std::env::temp_dir().join("converto"));
        let _ = std::fs::create_dir_all(&dir);
        // traz o histórico do nome antigo (TRANSMUTA), se existir
        let legacy = dir.with_file_name("com.transmuta.app");
        if !dir.join("history.json").exists() && legacy.join("history.json").is_file() {
            let _ = std::fs::copy(legacy.join("history.json"), dir.join("history.json"));
        }
        let settings = read_json(&dir.join("settings.json")).unwrap_or_default();
        let history = read_json(&dir.join("history.json")).unwrap_or_default();
        Store { dir, settings: Mutex::new(settings), history: Mutex::new(history) }
    }

    pub fn save_settings(&self, s: Settings) {
        write_json(&self.dir.join("settings.json"), &s);
        *self.settings.lock().unwrap() = s;
    }

    pub fn push_history(&self, item: HistoryItem) {
        let mut h = self.history.lock().unwrap();
        h.insert(0, item);
        h.truncate(HISTORY_MAX);
        write_json(&self.dir.join("history.json"), &*h);
    }

    pub fn clear_history(&self) {
        let mut h = self.history.lock().unwrap();
        h.clear();
        write_json(&self.dir.join("history.json"), &*h);
    }
}

/// Idioma salvo, lido sem o Tauri (para o instalador registrar o menu no idioma certo).
pub fn saved_lang() -> String {
    let Ok(appdata) = std::env::var("APPDATA") else { return "auto".into() };
    let p = std::path::Path::new(&appdata).join("com.converto.app").join("settings.json");
    read_json::<Settings>(&p).map(|s| s.lang).unwrap_or_else(|| "auto".into())
}

fn read_json<T: for<'de> Deserialize<'de>>(p: &std::path::Path) -> Option<T> {
    let s = std::fs::read_to_string(p).ok()?;
    serde_json::from_str(&s).ok()
}

fn write_json<T: Serialize>(p: &std::path::Path, v: &T) {
    if let Ok(s) = serde_json::to_string_pretty(v) {
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(&tmp, p);
        }
    }
}

impl Store {
    pub fn dir(&self) -> &std::path::Path {
        &self.dir
    }
}

pub fn read_state<T: for<'de> Deserialize<'de> + Default>(p: &std::path::Path) -> T {
    read_json(p).unwrap_or_default()
}

pub fn write_state<T: Serialize>(p: &std::path::Path, v: &T) {
    write_json(p, v)
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
