//! OCR com o reconhecedor que já vem no Windows 10/11 (Windows.Media.Ocr):
//! nada para baixar, usa os idiomas instalados no PC.

use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use crate::i18n;

#[derive(Debug, Clone)]
pub struct OcrWord {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone)]
pub struct OcrLine {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub words: Vec<OcrWord>,
}

/// Prepara a thread para usar as APIs WinRT.
pub fn init_thread() {
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
    }
}

pub fn max_dimension() -> u32 {
    OcrEngine::MaxImageDimension().unwrap_or(4096)
}

fn engine() -> Result<OcrEngine, String> {
    // primeiro o português, depois os idiomas do perfil do usuário
    if let Ok(lang) = windows::Globalization::Language::CreateLanguage(&windows::core::HSTRING::from("pt-BR")) {
        if OcrEngine::IsLanguageSupported(&lang).unwrap_or(false) {
            if let Ok(e) = OcrEngine::TryCreateFromLanguage(&lang) {
                return Ok(e);
            }
        }
    }
    OcrEngine::TryCreateFromUserProfileLanguages()
        .map_err(|_| i18n::t("o Windows não tem o reconhecimento de texto instalado para o seu idioma (Configurações > Hora e idioma > Idioma)"))
}

/// Reconhece o texto de uma imagem BGRA (largura × altura × 4 bytes).
pub fn recognize(bgra: &[u8], w: u32, h: u32) -> Result<Vec<OcrLine>, String> {
    let e = |err: windows::core::Error| i18n::tf("falha no OCR do Windows: {e}", &[("e", &err.message())]);
    let writer = DataWriter::new().map_err(e)?;
    writer.WriteBytes(bgra).map_err(e)?;
    let buffer = writer.DetachBuffer().map_err(e)?;
    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(&buffer, BitmapPixelFormat::Bgra8, w as i32, h as i32, BitmapAlphaMode::Premultiplied)
        .map_err(e)?;
    let engine = engine()?;
    let result = engine.RecognizeAsync(&bitmap).map_err(e)?.join().map_err(e)?;
    let mut out = vec![];
    for line in result.Lines().map_err(e)? {
        let mut words = vec![];
        for wd in line.Words().map_err(e)? {
            let r = wd.BoundingRect().map_err(e)?;
            words.push(OcrWord { text: wd.Text().map_err(e)?.to_string(), x: r.X, y: r.Y, w: r.Width, h: r.Height });
        }
        if words.is_empty() {
            continue;
        }
        let x = words.iter().map(|w| w.x).fold(f32::MAX, f32::min);
        let y = words.iter().map(|w| w.y).fold(f32::MAX, f32::min);
        let r = words.iter().map(|w| w.x + w.w).fold(f32::MIN, f32::max);
        let b = words.iter().map(|w| w.y + w.h).fold(f32::MIN, f32::max);
        out.push(OcrLine { text: line.Text().map_err(e)?.to_string(), x, y, w: r - x, h: b - y, words });
    }
    Ok(out)
}
