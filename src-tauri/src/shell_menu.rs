//! Menu do botão direito no Explorer (menu clássico / "Mostrar mais opções").
//! Tudo em HKCU\Software\Classes — não precisa de administrador.

use crate::formats::{self, Category};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;
use crate::i18n;

const CLASSES: &str = r"Software\Classes";
const VERB: &str = "Converto";
/// nome antigo do app: limpamos ao registrar
const LEGACY_VERB: &str = "Transmuta";

fn menu_key(cat: Category) -> String {
    format!("Converto.Menu.{}", cat.key())
}

fn legacy_menu_key(cat: &str) -> String {
    format!("Transmuta.Menu.{cat}")
}

/// Texto de cada item do submenu.
pub fn label(cat: Category, target: &str) -> String {
    match (cat, target) {
        (_, "trim") => i18n::t("Cortar trecho…"),
        (_, "clean") => i18n::t("Remover dados pessoais"),
        (_, "compress") => i18n::t("Comprimir"),
        (_, "ocr") => i18n::t("Tornar pesquisável (OCR)"),
        (Category::Audio | Category::Video, "txt") => i18n::t("Transcrever para texto"),
        (Category::Audio | Category::Video, "srt") => i18n::t("Gerar legendas (SRT)"),
        (Category::Video, "fit16") => i18n::t("Caber em 16 MB (WhatsApp)"),
        (Category::Video, "fit10") => i18n::t("Caber em 10 MB (Discord)"),
        (Category::Video, "fit25") => i18n::t("Caber em 25 MB (e-mail)"),
        (_, t) if formats::fit_mb(t).is_some() => i18n::tf("Caber em {n} MB", &[("n", &formats::fit_mb(t).unwrap_or(0.0))]),
        (Category::Video, "gif") => i18n::t("GIF animado"),
        (Category::Video, "mp3" | "m4a") => i18n::tf("{f} (só o áudio)", &[("f", &target.to_uppercase())]),
        (Category::Pdf, "png" | "jpg") => i18n::tf("{f} (uma imagem por página)", &[("f", &target.to_uppercase())]),
        (Category::Pdf, "txt") => i18n::t("Texto (TXT)"),
        (_, t) => t.to_uppercase(),
    }
}

pub fn register(exe: &str) -> std::io::Result<()> {
    let _ = unregister_legacy();
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let classes = hkcu.open_subkey_with_flags(CLASSES, winreg::enums::KEY_ALL_ACCESS)?;
    let icon = format!("\"{exe}\",0");

    for cat in Category::all() {
        // Submenu compartilhado da categoria: Converto.Menu.<cat>\shell\NN_alvo
        let _ = classes.delete_subkey_all(menu_key(cat));
        let (menu, _) = classes.create_subkey(format!(r"{}\shell", menu_key(cat)))?;
        let mut n = 0;
        let mut item = |key: &str, text: &str, cmd: String, sep: bool| -> std::io::Result<()> {
            let (k, _) = menu.create_subkey(format!("{n:02}_{key}"))?;
            n += 1;
            k.set_value("MUIVerb", &text)?;
            k.set_value("MultiSelectModel", &"Player")?;
            if sep {
                k.set_value("CommandFlags", &0x20u32)?; // separador antes
            }
            let (c, _) = k.create_subkey("command")?;
            c.set_value("", &cmd)
        };
        for t in cat.targets() {
            item(t, &label(cat, t), format!("\"{exe}\" --to {t} \"%1\""), false)?;
        }
        for (i, t) in cat.actions().iter().enumerate() {
            item(t, &label(cat, t), format!("\"{exe}\" --to {t} \"%1\""), i == 0)?;
        }
        if cat == Category::Pdf {
            item("merge", &i18n::t("Juntar os PDFs selecionados"), format!("\"{exe}\" --merge \"%1\""), false)?;
            item("edit", &i18n::t("Editar PDF…"), format!("\"{exe}\" --edit \"%1\""), false)?;
        }
        item("more", &i18n::t("Abrir no Converto…"), format!("\"{exe}\" --open \"%1\""), true)?;

        // Item "Converter com Converto" em cada extensão da categoria.
        for ext in cat.inputs() {
            let (k, _) = classes.create_subkey(format!(r"SystemFileAssociations\.{ext}\shell\{VERB}"))?;
            k.set_value("MUIVerb", &i18n::t("Converter com Converto"))?;
            k.set_value("Icon", &icon)?;
            k.set_value("ExtendedSubCommandsKey", &menu_key(cat))?;
            k.set_value("MultiSelectModel", &"Player")?;
        }
    }

    // Pastas
    let (k, _) = classes.create_subkey(format!(r"Directory\shell\{VERB}"))?;
    k.set_value("MUIVerb", &i18n::t("Converter pasta com Converto"))?;
    k.set_value("Icon", &icon)?;
    let (c, _) = k.create_subkey("command")?;
    c.set_value("", &format!("\"{exe}\" --open \"%1\""))?;

    notify_shell();
    Ok(())
}

pub fn unregister() -> std::io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let classes = hkcu.open_subkey_with_flags(CLASSES, winreg::enums::KEY_ALL_ACCESS)?;
    for cat in Category::all() {
        let _ = classes.delete_subkey_all(menu_key(cat));
        for ext in cat.inputs() {
            let _ = classes.delete_subkey_all(format!(r"SystemFileAssociations\.{ext}\shell\{VERB}"));
        }
    }
    let _ = classes.delete_subkey_all(format!(r"Directory\shell\{VERB}"));
    let _ = unregister_legacy();
    notify_shell();
    Ok(())
}

/// Remove o que o app registrava quando se chamava TRANSMUTA.
fn unregister_legacy() -> std::io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let classes = hkcu.open_subkey_with_flags(CLASSES, winreg::enums::KEY_ALL_ACCESS)?;
    for cat in ["audio", "video", "image", "document", "sheet", "slides", "pdf"] {
        let _ = classes.delete_subkey_all(legacy_menu_key(cat));
    }
    for cat in Category::all() {
        for ext in cat.inputs() {
            let _ = classes.delete_subkey_all(format!(r"SystemFileAssociations\.{ext}\shell\{LEGACY_VERB}"));
        }
    }
    let _ = classes.delete_subkey_all(format!(r"Directory\shell\{LEGACY_VERB}"));
    Ok(())
}

/// Se o menu está ligado e foi escrito em outro idioma, escreve de novo no idioma atual.
pub fn refresh_language(exe: &str) {
    if status(exe) != "on" {
        return;
    }
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let current: String = hkcu
        .open_subkey(format!(r"{CLASSES}\Directory\shell\{VERB}"))
        .and_then(|k| k.get_value("MUIVerb"))
        .unwrap_or_default();
    if current != i18n::t("Converter pasta com Converto") {
        let _ = register(exe);
    }
}

/// O menu está registrado apontando para este executável?
pub fn status(exe: &str) -> &'static str {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(k) = hkcu.open_subkey(format!(r"{CLASSES}\{}\shell\00_mp3\command", menu_key(Category::Audio))) else {
        return "off";
    };
    let cmd: String = k.get_value("").unwrap_or_default();
    if cmd.to_ascii_lowercase().contains(&exe.to_ascii_lowercase()) { "on" } else { "other" }
}

fn notify_shell() {
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
}
