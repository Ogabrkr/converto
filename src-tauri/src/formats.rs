//! Catálogo de formatos: extensão → categoria → destinos possíveis, e os
//! argumentos de FFmpeg para cada destino.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Audio,
    Video,
    Image,
    Document,
    Sheet,
    Slides,
    Pdf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    Ffmpeg,
    Office,
    Pdf,
}

impl Category {
    pub fn key(self) -> &'static str {
        match self {
            Category::Audio => "audio",
            Category::Video => "video",
            Category::Image => "image",
            Category::Document => "document",
            Category::Sheet => "sheet",
            Category::Slides => "slides",
            Category::Pdf => "pdf",
        }
    }
    pub fn engine(self) -> Engine {
        match self {
            Category::Audio | Category::Video | Category::Image => Engine::Ffmpeg,
            Category::Pdf => Engine::Pdf,
            _ => Engine::Office,
        }
    }
    pub fn all() -> [Category; 7] {
        use Category::*;
        [Audio, Video, Image, Document, Sheet, Slides, Pdf]
    }
    /// Extensões de entrada reconhecidas.
    pub fn inputs(self) -> &'static [&'static str] {
        match self {
            Category::Audio => &["mp3", "wav", "flac", "m4a", "aac", "ogg", "oga", "opus", "wma", "aiff", "aif", "amr"],
            Category::Video => &["mp4", "mkv", "webm", "mov", "avi", "wmv", "flv", "m4v", "3gp", "mpg", "mpeg", "ts", "mts"],
            Category::Image => &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "gif", "ico", "avif"],
            Category::Document => &["docx", "doc", "odt", "rtf", "txt"],
            Category::Sheet => &["xlsx", "xls", "ods", "csv"],
            Category::Slides => &["pptx", "ppt", "odp"],
            Category::Pdf => &["pdf"],
        }
    }
    /// Destinos, na ordem em que aparecem nos menus (mais comum primeiro).
    pub fn targets(self) -> &'static [&'static str] {
        match self {
            Category::Audio => &["mp3", "wav", "flac", "m4a", "ogg", "opus"],
            Category::Video => &["mp4", "mkv", "webm", "mov", "gif", "mp3", "m4a"],
            Category::Image => &["png", "jpg", "webp", "bmp", "tiff", "ico", "pdf"],
            Category::Document => &["pdf", "docx", "odt"],
            Category::Sheet => &["pdf", "xlsx", "ods", "csv"],
            Category::Slides => &["pdf", "pptx", "odp"],
            Category::Pdf => &["png", "jpg", "txt"],
        }
    }
    /// Ações que não trocam de formato (ou trocam por consequência), na ordem dos menus.
    /// `fitN` = caber em N MB; `txt`/`srt` em áudio e vídeo = transcrição.
    pub fn actions(self) -> &'static [&'static str] {
        match self {
            Category::Audio => &["trim", "txt", "srt", "clean"],
            Category::Video => &["trim", "fit16", "fit10", "fit25", "txt", "srt", "clean"],
            Category::Image => &["clean", "fit1", "fit5"],
            Category::Pdf => &["compress", "ocr", "clean"],
            _ => &[],
        }
    }
}

/// Uma ação (e não uma conversão comum)?
#[allow(dead_code)]
pub fn is_action(target: &str) -> bool {
    matches!(target, "trim" | "clean" | "compress" | "ocr") || fit_mb(target).is_some()
}

/// "fit16" → 16 (MB).
pub fn fit_mb(target: &str) -> Option<f64> {
    target.strip_prefix("fit").and_then(|n| n.parse::<f64>().ok()).filter(|n| *n > 0.0)
}

/// Transcrição de áudio/vídeo?
pub fn is_transcription(cat: Option<Category>, target: &str) -> bool {
    matches!(cat, Some(Category::Audio | Category::Video)) && matches!(target, "txt" | "srt")
}

/// Normaliza sinônimos para comparar "mesmo formato".
fn canon(ext: &str) -> &str {
    match ext {
        "jpeg" => "jpg",
        "tif" => "tiff",
        "aif" => "aiff",
        "oga" => "ogg",
        "mpeg" => "mpg",
        other => other,
    }
}

pub fn ext_of(path: &std::path::Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default()
}

pub fn category_of(ext: &str) -> Option<Category> {
    let ext = ext.to_ascii_lowercase();
    Category::all().into_iter().find(|c| c.inputs().contains(&ext.as_str()))
}

/// Destinos possíveis para um arquivo com essa extensão (sem o próprio formato).
pub fn targets_for(ext: &str) -> Vec<&'static str> {
    let ext = ext.to_ascii_lowercase();
    let Some(cat) = category_of(&ext) else { return vec![] };
    let mut out: Vec<&'static str> = cat
        .targets()
        .iter()
        .copied()
        .filter(|t| canon(t) != canon(&ext))
        .collect();
    // GIF animado também pode virar vídeo.
    if ext == "gif" {
        out.extend(["mp4", "webm"]);
    }
    out.extend(cat.actions().iter().copied().filter(|a| *a != "trim" || ext != "gif"));
    out
}

/// Formato padrão sugerido para um arquivo.
pub fn default_target(ext: &str) -> Option<&'static str> {
    let ext = ext.to_ascii_lowercase();
    let preferred: &[&str] = match category_of(&ext)? {
        Category::Audio => &["mp3", "wav"],
        Category::Video => &["mp4", "mkv"],
        Category::Image => &["png", "jpg"],
        Category::Document | Category::Sheet | Category::Slides => &["pdf"],
        Category::Pdf => &["png", "txt"],
    };
    let possible = targets_for(&ext);
    preferred.iter().copied().find(|p| possible.contains(p)).or(possible.first().copied())
}

/// Engine para converter `src_ext` → `target`.
pub fn engine_for(src_ext: &str, target: &str) -> Option<Engine> {
    let cat = category_of(src_ext)?;
    if cat == Category::Image && target == "pdf" {
        return Some(Engine::Pdf);
    }
    Some(cat.engine())
}

/// Formato de saída ao cortar: o mesmo, quando dá para regravar nele.
pub fn trim_ext(src_ext: &str) -> &'static str {
    match canon(&src_ext.to_ascii_lowercase()) {
        "mp3" => "mp3",
        "wav" => "wav",
        "flac" => "flac",
        "m4a" => "m4a",
        "ogg" => "ogg",
        "opus" => "opus",
        "mkv" => "mkv",
        "webm" => "webm",
        "mov" => "mov",
        e if category_of(e) == Some(Category::Audio) => "mp3",
        _ => "mp4",
    }
}

/// Argumentos para regravar um trecho (sempre recodifica: o corte fica exato).
pub fn trim_args(src_ext: &str, probe: &Probe) -> Vec<String> {
    let out = trim_ext(src_ext);
    let v = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    match out {
        "mp4" | "mov" | "mkv" => {
            let mut a = v(&["-map", "0:v:0", "-map", "0:a?", "-c:v", "libx264", "-preset", "fast", "-crf", "20",
                "-pix_fmt", "yuv420p", "-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2", "-c:a", "aac", "-b:a", "192k"]);
            if out == "mp4" {
                a.extend(v(&["-movflags", "+faststart"]));
            }
            a
        }
        "webm" => ffmpeg_args("mkv", "webm", probe),
        t => ffmpeg_args(src_ext, t, probe),
    }
}

/// Extensão do arquivo que a ação produz.
pub fn output_ext(src_ext: &str, target: &str) -> String {
    let cat = category_of(src_ext);
    match target {
        "trim" => trim_ext(src_ext).to_string(),
        "clean" | "compress" | "ocr" => canon(src_ext).to_string(),
        "merge" => "pdf".into(),
        t if fit_mb(t).is_some() => match cat {
            Some(Category::Video) => "mp4".into(),
            Some(Category::Audio) => "mp3".into(),
            _ => "jpg".into(),
        },
        t => t.to_string(),
    }
}

/// Codecs detectados na entrada (para decidir se dá para só "trocar a caixa").
#[derive(Default, Debug, Clone)]
pub struct Probe {
    pub duration_s: Option<f64>,
    pub video: Option<String>,
    pub audio: Option<String>,
    pub has_subtitles: bool,
}

/// Lê a saída de `ffmpeg -i arquivo` (stderr).
pub fn parse_probe(stderr: &str) -> Probe {
    let mut p = Probe::default();
    for line in stderr.lines() {
        let l = line.trim();
        if p.duration_s.is_none() {
            if let Some(rest) = l.strip_prefix("Duration: ") {
                p.duration_s = parse_hms(rest.split(',').next().unwrap_or(""));
            }
        }
        if l.starts_with("Stream #") {
            if let Some(i) = l.find("Video: ") {
                if p.video.is_none() && !l.contains("(attached pic)") {
                    p.video = Some(first_word(&l[i + 7..]));
                }
            } else if let Some(i) = l.find("Audio: ") {
                if p.audio.is_none() {
                    p.audio = Some(first_word(&l[i + 7..]));
                }
            } else if l.contains("Subtitle: ") {
                p.has_subtitles = true;
            }
        }
    }
    p
}

fn first_word(s: &str) -> String {
    s.split(|c: char| c == ' ' || c == ',' || c == '(')
        .next()
        .unwrap_or("")
        .to_string()
}

pub fn parse_hms(s: &str) -> Option<f64> {
    let mut parts = s.trim().split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let sec: f64 = parts.next()?.parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + sec)
}

/// Argumentos de FFmpeg entre `-i entrada` e o arquivo de saída.
pub fn ffmpeg_args(src_ext: &str, target: &str, probe: &Probe) -> Vec<String> {
    let src_ext = src_ext.to_ascii_lowercase();
    let cat = category_of(&src_ext);
    let v = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let even = "scale=trunc(iw/2)*2:trunc(ih/2)*2";
    // Fundo branco para formatos sem transparência (senão PNG transparente vira preto).
    let flatten = "format=yuva444p,split[a][b];[a]drawbox=c=white:t=fill,format=yuv444p[bg];[bg][b]overlay";

    let is_video_src = cat == Some(Category::Video) || src_ext == "gif";
    match target {
        // ---------- áudio ----------
        "mp3" => v(&["-vn", "-map_metadata", "0", "-c:a", "libmp3lame", "-b:a", "192k"]),
        "wav" => v(&["-vn", "-c:a", "pcm_s16le"]),
        "flac" => v(&["-vn", "-c:a", "flac"]),
        "m4a" => v(&["-vn", "-c:a", "aac", "-b:a", "192k"]),
        "ogg" => v(&["-vn", "-c:a", "libvorbis", "-q:a", "5"]),
        "opus" => v(&["-vn", "-c:a", "libopus", "-b:a", "128k"]),

        // ---------- vídeo ----------
        "mkv" if is_video_src && src_ext != "gif" => v(&["-map", "0", "-c", "copy"]),
        "mp4" | "mov" if is_video_src => {
            let vcopy = matches!(probe.video.as_deref(), Some("h264") | Some("hevc"));
            let acopy = matches!(probe.audio.as_deref(), None | Some("aac") | Some("mp3"));
            if vcopy && acopy && src_ext != "gif" {
                let mut a = v(&["-map", "0:v:0", "-map", "0:a?", "-c", "copy"]);
                if target == "mp4" {
                    a.extend(v(&["-movflags", "+faststart"]));
                }
                if probe.video.as_deref() == Some("hevc") {
                    a.extend(v(&["-tag:v", "hvc1"]));
                }
                a
            } else {
                let mut a = v(&["-map", "0:v:0", "-map", "0:a?", "-c:v", "libx264", "-preset", "medium", "-crf", "23",
                    "-pix_fmt", "yuv420p", "-vf", even, "-c:a", "aac", "-b:a", "160k"]);
                if target == "mp4" {
                    a.extend(v(&["-movflags", "+faststart"]));
                }
                a
            }
        }
        "webm" if is_video_src => v(&["-map", "0:v:0", "-map", "0:a?", "-c:v", "libvpx-vp9", "-crf", "32", "-b:v", "0",
            "-row-mt", "1", "-deadline", "good", "-cpu-used", "4", "-c:a", "libopus", "-b:a", "128k"]),
        "gif" if is_video_src => v(&["-an", "-vf",
            "fps=12,scale='min(640,iw)':-2:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse", "-loop", "0"]),

        // ---------- imagem ----------
        "png" => v(&["-frames:v", "1", "-update", "1"]),
        "jpg" => {
            let mut a = v(&["-frames:v", "1", "-update", "1", "-q:v", "2", "-vf"]);
            a.push(format!("{flatten},format=yuvj444p"));
            a
        }
        "bmp" => {
            let mut a = v(&["-frames:v", "1", "-update", "1", "-vf"]);
            a.push(format!("{flatten},format=bgr24"));
            a
        }
        "tiff" => v(&["-frames:v", "1", "-update", "1"]),
        "webp" => v(&["-frames:v", "1", "-c:v", "libwebp", "-quality", "85"]),
        "ico" => v(&["-frames:v", "1", "-vf",
            "scale='min(256,iw)':'min(256,ih)':force_original_aspect_ratio=decrease"]),

        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categorias() {
        assert_eq!(category_of("OPUS"), Some(Category::Audio));
        assert_eq!(category_of("docx"), Some(Category::Document));
        assert_eq!(category_of("xyz"), None);
    }

    #[test]
    fn destinos_sem_o_proprio_formato() {
        let t = targets_for("jpeg");
        assert!(!t.contains(&"jpg"));
        assert!(t.contains(&"png"));
        assert!(targets_for("gif").contains(&"mp4"));
        assert_eq!(default_target("opus"), Some("mp3"));
        assert_eq!(default_target("mp3"), Some("wav"));
        assert_eq!(default_target("docx"), Some("pdf"));
        assert_eq!(default_target("pdf"), Some("png"));
        assert!(targets_for("mp4").contains(&"fit16"));
        assert!(!targets_for("gif").contains(&"trim"));
        assert_eq!(fit_mb("fit16"), Some(16.0));
        assert!(is_action("fit10") && is_action("clean") && !is_action("mp3"));
        assert_eq!(output_ext("mov", "fit16"), "mp4");
        assert_eq!(output_ext("jpeg", "clean"), "jpg");
        assert_eq!(engine_for("png", "pdf"), Some(Engine::Pdf));
    }

    #[test]
    fn le_probe_do_ffmpeg() {
        let s = "Input #0, matroska,webm, from 'a.mkv':\n  Duration: 00:01:02.50, start: 0.000000, bitrate: 1 kb/s\n  Stream #0:0: Video: h264 (High), yuv420p\n  Stream #0:1(por): Audio: aac (LC), 48000 Hz\n  Stream #0:2: Subtitle: subrip\n";
        let p = parse_probe(s);
        assert_eq!(p.duration_s, Some(62.5));
        assert_eq!(p.video.as_deref(), Some("h264"));
        assert_eq!(p.audio.as_deref(), Some("aac"));
        assert!(p.has_subtitles);
        // mkv h264+aac → mp4 sem recodificar
        assert!(ffmpeg_args("mkv", "mp4", &p).contains(&"copy".to_string()));
    }

    #[test]
    fn capa_de_mp3_nao_conta_como_video() {
        let p = parse_probe("  Stream #0:1: Video: mjpeg, yuvj420p (attached pic)\n");
        assert!(p.video.is_none());
    }
}
