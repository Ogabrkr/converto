//! Ctrl+V: arquivos copiados no Explorer ou imagem (print) da área de transferência.

use clipboard_win::{formats, get_clipboard};
use std::path::PathBuf;
use crate::i18n;

pub enum Pasted {
    Files(Vec<String>),
    Image(PathBuf),
    Nothing,
}

pub fn read(save_dir: PathBuf) -> Result<Pasted, String> {
    if let Ok(files) = get_clipboard::<Vec<String>, _>(formats::FileList) {
        if !files.is_empty() {
            return Ok(Pasted::Files(files));
        }
    }
    let Ok(bmp) = get_clipboard::<Vec<u8>, _>(formats::Bitmap) else {
        return Ok(Pasted::Nothing);
    };
    let img = image::load_from_memory_with_format(&bmp, image::ImageFormat::Bmp)
        .map_err(|e| i18n::tf("imagem colada em formato desconhecido: {e}", &[("e", &e)]))?;
    std::fs::create_dir_all(&save_dir).map_err(|e| e.to_string())?;
    let name = chrono_like_name();
    let path = crate::util::unique_path(&save_dir, &name, "png");
    img.save_with_format(&path, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(Pasted::Image(path))
}

/// colado-AAAA-MM-DD-hhmmss (hora local, sem depender de crate de datas)
fn chrono_like_name() -> String {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut t = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    format!(
        "colado-{:04}-{:02}-{:02}-{:02}{:02}{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

#[cfg(test)]
mod tests {
    /// Manual: copie uma imagem antes e rode `cargo test -- --ignored clipboard`.
    #[test]
    #[ignore]
    fn clipboard_le_imagem() {
        let dir = std::env::temp_dir().join("converto-clip-test");
        match super::read(dir).unwrap() {
            super::Pasted::Image(p) => println!("imagem salva em {}", p.display()),
            super::Pasted::Files(f) => println!("arquivos: {f:?}"),
            super::Pasted::Nothing => panic!("nada na área de transferência"),
        }
    }
}
