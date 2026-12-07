//! Remove dados pessoais de imagens sem recomprimir: EXIF (GPS, câmera, datas),
//! XMP, IPTC e comentários. A orientação da foto é mantida para ela não girar.

use crate::i18n;

/// JPEG: mantém APP0 (JFIF), APP2 (perfil de cor) e APP14 (Adobe); tira APP1 (EXIF/XMP),
/// APP13 (IPTC), COM e os demais APPn. Se a foto dependia da orientação do EXIF, grava
/// um EXIF mínimo só com ela.
pub fn strip_jpeg(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return Err(i18n::tf("não parece um {f}", &[("f", &"JPEG")]));
    }
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(&[0xFF, 0xD8]);
    let mut orientation: Option<u16> = None;
    let mut i = 2;
    let mut wrote_orientation = false;
    while i + 4 <= data.len() {
        if data[i] != 0xFF {
            return Err(i18n::tf("{f} corrompido", &[("f", &"JPEG")]));
        }
        let marker = data[i + 1];
        if marker == 0xFF {
            i += 1;
            continue;
        }
        // marcadores sem tamanho
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            out.extend_from_slice(&data[i..i + 2]);
            i += 2;
            continue;
        }
        let len = u16::from_be_bytes([data[i + 2], data[i + 3]]) as usize;
        let end = i + 2 + len;
        if len < 2 || end > data.len() {
            return Err(i18n::tf("{f} corrompido", &[("f", &"JPEG")]));
        }
        let seg = &data[i..end];
        let payload = &data[i + 4..end];
        let keep = match marker {
            0xE0 | 0xE2 | 0xEE => true,
            0xE1 => {
                if payload.starts_with(b"Exif\0\0") && orientation.is_none() {
                    orientation = exif_orientation(&payload[6..]);
                }
                false
            }
            0xE3..=0xED | 0xEF | 0xFE => false,
            _ => true,
        };
        // antes do primeiro segmento que não é APPn, grava o EXIF mínimo
        if !wrote_orientation && !(0xE0..=0xEF).contains(&marker) && marker != 0xFE {
            if let Some(o) = orientation.filter(|o| *o > 1 && *o <= 8) {
                out.extend_from_slice(&minimal_exif(o));
            }
            wrote_orientation = true;
        }
        if keep {
            out.extend_from_slice(seg);
        }
        if marker == 0xDA {
            // início dos dados da imagem: copia o resto como está
            out.extend_from_slice(&data[end..]);
            return Ok(out);
        }
        i = end;
    }
    Err(i18n::tf("{f} incompleto", &[("f", &"JPEG")]))
}

/// Lê a tag Orientation (0x0112) do IFD0 de um bloco TIFF.
fn exif_orientation(tiff: &[u8]) -> Option<u16> {
    if tiff.len() < 8 {
        return None;
    }
    let le = match &tiff[0..2] {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16_at = |o: usize| -> Option<u16> {
        let b = tiff.get(o..o + 2)?;
        Some(if le { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) })
    };
    let u32_at = |o: usize| -> Option<u32> {
        let b = tiff.get(o..o + 4)?;
        Some(if le { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) } else { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) })
    };
    let ifd = u32_at(4)? as usize;
    let n = u16_at(ifd)? as usize;
    for k in 0..n.min(512) {
        let e = ifd + 2 + k * 12;
        if u16_at(e)? == 0x0112 {
            return u16_at(e + 8);
        }
    }
    None
}

/// APP1 com um EXIF que só tem a orientação.
fn minimal_exif(orientation: u16) -> Vec<u8> {
    let mut tiff = vec![];
    tiff.extend_from_slice(b"II*\0");
    tiff.extend_from_slice(&8u32.to_le_bytes()); // IFD0 logo depois do cabeçalho
    tiff.extend_from_slice(&1u16.to_le_bytes()); // 1 entrada
    tiff.extend_from_slice(&0x0112u16.to_le_bytes());
    tiff.extend_from_slice(&3u16.to_le_bytes()); // SHORT
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&orientation.to_le_bytes());
    tiff.extend_from_slice(&[0, 0]);
    tiff.extend_from_slice(&0u32.to_le_bytes()); // sem próximo IFD
    let mut seg = vec![0xFF, 0xE1];
    let len = (2 + 6 + tiff.len()) as u16;
    seg.extend_from_slice(&len.to_be_bytes());
    seg.extend_from_slice(b"Exif\0\0");
    seg.extend_from_slice(&tiff);
    seg
}

/// PNG: tira tEXt, zTXt, iTXt, eXIf e tIME.
pub fn strip_png(data: &[u8]) -> Result<Vec<u8>, String> {
    const SIG: &[u8] = b"\x89PNG\r\n\x1a\n";
    if !data.starts_with(SIG) {
        return Err(i18n::tf("não parece um {f}", &[("f", &"PNG")]));
    }
    let mut out = SIG.to_vec();
    let mut i = 8;
    while i + 12 <= data.len() {
        let len = u32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
        let end = i + 12 + len;
        if end > data.len() {
            return Err(i18n::tf("{f} corrompido", &[("f", &"PNG")]));
        }
        let kind = &data[i + 4..i + 8];
        let drop = matches!(kind, b"tEXt" | b"zTXt" | b"iTXt" | b"eXIf" | b"tIME");
        if !drop {
            out.extend_from_slice(&data[i..end]);
        }
        if kind == b"IEND" {
            return Ok(out);
        }
        i = end;
    }
    Err(i18n::tf("{f} incompleto", &[("f", &"PNG")]))
}

/// WebP: tira os blocos EXIF e XMP e desliga as flags no VP8X.
pub fn strip_webp(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"WEBP" {
        return Err(i18n::tf("não parece um {f}", &[("f", &"WebP")]));
    }
    let mut body = vec![];
    let mut i = 12;
    while i + 8 <= data.len() {
        let len = u32::from_le_bytes([data[i + 4], data[i + 5], data[i + 6], data[i + 7]]) as usize;
        let padded = len + (len & 1);
        let end = (i + 8 + padded).min(data.len());
        let kind = &data[i..i + 4];
        if kind == b"VP8X" && i + 8 < data.len() {
            let mut chunk = data[i..end].to_vec();
            chunk[8] &= !(0x08 | 0x04); // EXIF e XMP
            body.extend_from_slice(&chunk);
        } else if kind != b"EXIF" && kind != b"XMP " {
            body.extend_from_slice(&data[i..end]);
        }
        i = end;
    }
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
    out.extend_from_slice(b"WEBP");
    out.extend_from_slice(&body);
    Ok(out)
}

/// Despacha pelo tipo. `None` = formato que o FFmpeg deve tratar.
pub fn strip_image(ext: &str, data: &[u8]) -> Option<Result<Vec<u8>, String>> {
    match ext {
        "jpg" | "jpeg" => Some(strip_jpeg(data)),
        "png" => Some(strip_png(data)),
        "webp" => Some(strip_webp(data)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jpeg_with_exif(orientation: u16) -> Vec<u8> {
        let mut v = vec![0xFF, 0xD8];
        v.extend_from_slice(&[0xFF, 0xE0, 0, 4, 1, 2]); // APP0 curto
        // APP1 com EXIF que tem orientação e "GPS" de mentira
        let mut seg = minimal_exif(orientation);
        seg.extend_from_slice(b"GPS-SECRETO");
        let len = (seg.len() - 2) as u16;
        seg[2..4].copy_from_slice(&len.to_be_bytes());
        v.extend_from_slice(&seg);
        v.extend_from_slice(&[0xFF, 0xFE, 0, 6, b'o', b'i', b'!', b'!']); // COM
        v.extend_from_slice(&[0xFF, 0xDB, 0, 3, 9]); // DQT
        v.extend_from_slice(&[0xFF, 0xDA, 0, 2, 0xAA, 0xBB, 0xFF, 0xD9]);
        v
    }

    #[test]
    fn jpeg_perde_exif_mas_guarda_orientacao() {
        let out = strip_jpeg(&jpeg_with_exif(6)).unwrap();
        let s = String::from_utf8_lossy(&out);
        assert!(!s.contains("GPS-SECRETO"));
        assert!(!s.contains("oi!!"));
        assert!(out.windows(6).any(|w| w == b"Exif\0\0"));
        assert_eq!(exif_orientation(&minimal_exif(6)[10..]), Some(6));
        assert!(out.ends_with(&[0xAA, 0xBB, 0xFF, 0xD9]));
    }

    #[test]
    fn jpeg_sem_rotacao_fica_sem_exif() {
        let out = strip_jpeg(&jpeg_with_exif(1)).unwrap();
        assert!(!out.windows(4).any(|w| w == b"Exif"));
    }

    #[test]
    fn png_perde_texto() {
        let mut v = b"\x89PNG\r\n\x1a\n".to_vec();
        let chunk = |kind: &[u8], body: &[u8]| {
            let mut c = (body.len() as u32).to_be_bytes().to_vec();
            c.extend_from_slice(kind);
            c.extend_from_slice(body);
            c.extend_from_slice(&[0, 0, 0, 0]);
            c
        };
        v.extend(chunk(b"IHDR", &[0; 13]));
        v.extend(chunk(b"tEXt", b"Author\0Fulano"));
        v.extend(chunk(b"IDAT", &[1, 2, 3]));
        v.extend(chunk(b"IEND", &[]));
        let out = strip_png(&v).unwrap();
        assert!(!String::from_utf8_lossy(&out).contains("Fulano"));
        assert!(out.ends_with(&[b'I', b'E', b'N', b'D', 0, 0, 0, 0]));
    }
}
