//! Pasta mágica: arquivos novos numa pasta vigiada são convertidos sozinhos.
//! O resultado vai para "Convertidos" dentro dela (assim não entra em laço) e,
//! se pedido, o original vai para "Originais".

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

use crate::formats;
use crate::queue::{JobOpts, Queue};
use crate::store::{read_state, write_state, Store, WatchRule};
use crate::i18n;

pub const OUT_DIR: &str = "Convertidos";
pub const ORIG_DIR: &str = "Originais";

/// Arquivos já vistos por regra (os que estavam lá quando a regra foi criada contam como vistos).
type Seen = HashMap<u64, HashSet<String>>;

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let state_file = app.state::<Store>().dir().join("watch-state.json");
        let mut seen: Seen = read_state(&state_file);
        // tamanho e data da última olhada, para só pegar arquivos que pararam de crescer
        let mut pending: HashMap<PathBuf, (u64, u64)> = HashMap::new();
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let (rules, paused) = {
                let s = app.state::<Store>().settings.lock().unwrap().clone();
                (s.watch, s.watch_paused)
            };
            let mut changed = false;
            let ids: HashSet<u64> = rules.iter().map(|r| r.id).collect();
            if seen.keys().any(|k| !ids.contains(k)) {
                seen.retain(|k, _| ids.contains(k));
                changed = true;
            }
            for rule in rules.iter().filter(|r| r.enabled && !r.folder.is_empty()) {
                let files = candidates(rule);
                let names: HashSet<String> = files.iter().filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).collect();
                let first_time = !seen.contains_key(&rule.id);
                let set = seen.entry(rule.id).or_default();
                if first_time {
                    // regra nova: o que já estava na pasta fica como está
                    set.extend(names.iter().cloned());
                    changed = true;
                    continue;
                }
                // esquece o que saiu da pasta (se voltar, converte de novo)
                let before = set.len();
                set.retain(|n| names.contains(n));
                changed |= set.len() != before;
                if paused {
                    continue;
                }
                for f in files {
                    let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    if set.contains(&name) {
                        continue;
                    }
                    let Ok(m) = std::fs::metadata(&f) else { continue };
                    let stamp = (m.len(), m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0));
                    if pending.get(&f) != Some(&stamp) {
                        pending.insert(f.clone(), stamp);
                        continue;
                    }
                    // ainda sendo copiado? (o Windows bloqueia a escrita)
                    if std::fs::OpenOptions::new().append(true).open(&f).is_err() {
                        continue;
                    }
                    pending.remove(&f);
                    set.insert(name);
                    changed = true;
                    let folder = Path::new(&rule.folder);
                    let opts = JobOpts {
                        out_dir: Some(folder.join(i18n::t(OUT_DIR)).display().to_string()),
                        move_to: rule.move_originals.then(|| folder.join(i18n::t(ORIG_DIR)).display().to_string()),
                    };
                    let q = app.state::<Arc<Queue>>();
                    q.add_with(&app, &[f.display().to_string()], Some(&rule.target), true, "watch", opts);
                }
            }
            if changed {
                write_state(&state_file, &seen);
            }
        }
    });
}

/// Arquivos da pasta (sem subpastas) que essa regra sabe converter.
fn candidates(rule: &WatchRule) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(&rule.folder) else { return vec![] };
    rd.flatten()
        .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
        .map(|e| e.path())
        .filter(|p| {
            let ext = formats::ext_of(p);
            let Some(cat) = formats::category_of(&ext) else { return false };
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if name.starts_with('~') || name.starts_with('.') || name.ends_with(".part") || name.ends_with(".crdownload") || name.ends_with(".tmp") {
                return false;
            }
            (rule.kind == "any" || rule.kind == cat.key()) && formats::targets_for(&ext).contains(&rule.target.as_str())
        })
        .collect()
}

/// Liga/desliga abrir com o Windows (na bandeja, sem janela).
pub fn set_autostart(enable: bool) {
    use winreg::enums::HKEY_CURRENT_USER;
    let hkcu = winreg::RegKey::predef(HKEY_CURRENT_USER);
    let Ok((run, _)) = hkcu.create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run") else { return };
    if enable {
        let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
        let _ = run.set_value("Converto", &format!("\"{exe}\" --hidden"));
    } else {
        let _ = run.delete_value("Converto");
    }
}
