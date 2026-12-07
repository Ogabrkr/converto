//! Idioma dos textos que saem do backend: menu do botão direito, bandeja, avisos e erros.
//! A chave é o próprio texto em português; as traduções ficam em TABLE (en, es, fr, de).
//! O teste `todas_as_chaves_traduzidas` garante que todo t("…")/tf("…") do código tem tradução.

use std::sync::atomic::{AtomicUsize, Ordering};

pub const LANGS: [&str; 5] = ["pt", "en", "es", "fr", "de"];
static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// "auto" segue o idioma do Windows (inglês se não for um dos suportados).
pub fn set(setting: &str) {
    let code = if setting == "auto" || setting.is_empty() { system_lang() } else { setting.to_string() };
    let i = LANGS.iter().position(|l| *l == code).unwrap_or(1);
    CURRENT.store(i, Ordering::Relaxed);
}

pub fn lang() -> &'static str {
    LANGS[CURRENT.load(Ordering::Relaxed)]
}

fn system_lang() -> String {
    let first = windows::Globalization::ApplicationLanguages::Languages()
        .ok()
        .and_then(|v| v.GetAt(0).ok())
        .map(|h| h.to_string())
        .unwrap_or_default();
    first.split('-').next().unwrap_or("").to_lowercase()
}

/// Traduz um texto (a chave é o texto em português).
pub fn t(pt: &str) -> String {
    let i = CURRENT.load(Ordering::Relaxed);
    if i == 0 {
        return pt.to_string();
    }
    TABLE.iter().find(|(k, _)| *k == pt).map(|(_, tr)| tr[i - 1].to_string()).unwrap_or_else(|| pt.to_string())
}

/// Traduz e troca {nome} pelos valores.
pub fn tf(pt: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut s = t(pt);
    for (k, v) in args {
        s = s.replace(&format!("{{{k}}}"), &v.to_string());
    }
    s
}

// en, es, fr, de
const TABLE: &[(&str, [&str; 4])] = &[
    // ---- menu do botão direito
    ("Converter com Converto", ["Convert with Converto", "Convertir con Converto", "Convertir avec Converto", "Mit Converto konvertieren"]),
    ("Converter pasta com Converto", ["Convert folder with Converto", "Convertir carpeta con Converto", "Convertir le dossier avec Converto", "Ordner mit Converto konvertieren"]),
    ("Juntar os PDFs selecionados", ["Merge selected PDFs", "Unir los PDF seleccionados", "Fusionner les PDF sélectionnés", "Ausgewählte PDFs zusammenfügen"]),
    ("Editar PDF…", ["Edit PDF…", "Editar PDF…", "Modifier le PDF…", "PDF bearbeiten…"]),
    ("Abrir no Converto…", ["Open in Converto…", "Abrir en Converto…", "Ouvrir dans Converto…", "In Converto öffnen…"]),
    ("Cortar trecho…", ["Trim…", "Recortar fragmento…", "Couper un extrait…", "Ausschnitt schneiden…"]),
    ("Remover dados pessoais", ["Remove personal data", "Quitar datos personales", "Supprimer les données personnelles", "Persönliche Daten entfernen"]),
    ("Comprimir", ["Compress", "Comprimir", "Compresser", "Komprimieren"]),
    ("Tornar pesquisável (OCR)", ["Make searchable (OCR)", "Hacer buscable (OCR)", "Rendre consultable (OCR)", "Durchsuchbar machen (OCR)"]),
    ("Transcrever para texto", ["Transcribe to text", "Transcribir a texto", "Transcrire en texte", "In Text transkribieren"]),
    ("Gerar legendas (SRT)", ["Create subtitles (SRT)", "Generar subtítulos (SRT)", "Créer des sous-titres (SRT)", "Untertitel erstellen (SRT)"]),
    ("Caber em 16 MB (WhatsApp)", ["Fit in 16 MB (WhatsApp)", "Reducir a 16 MB (WhatsApp)", "Réduire à 16 Mo (WhatsApp)", "Max. 16 MB (WhatsApp)"]),
    ("Caber em 10 MB (Discord)", ["Fit in 10 MB (Discord)", "Reducir a 10 MB (Discord)", "Réduire à 10 Mo (Discord)", "Max. 10 MB (Discord)"]),
    ("Caber em 25 MB (e-mail)", ["Fit in 25 MB (email)", "Reducir a 25 MB (correo)", "Réduire à 25 Mo (e-mail)", "Max. 25 MB (E-Mail)"]),
    ("Caber em {n} MB", ["Fit in {n} MB", "Reducir a {n} MB", "Réduire à {n} Mo", "Max. {n} MB"]),
    ("GIF animado", ["Animated GIF", "GIF animado", "GIF animé", "Animiertes GIF"]),
    ("{f} (só o áudio)", ["{f} (audio only)", "{f} (solo audio)", "{f} (audio seul)", "{f} (nur Ton)"]),
    ("{f} (uma imagem por página)", ["{f} (one image per page)", "{f} (una imagen por página)", "{f} (une image par page)", "{f} (ein Bild pro Seite)"]),
    ("Texto (TXT)", ["Text (TXT)", "Texto (TXT)", "Texte (TXT)", "Text (TXT)"]),
    // ---- bandeja
    ("Abrir o Converto", ["Open Converto", "Abrir Converto", "Ouvrir Converto", "Converto öffnen"]),
    ("Pasta mágica ativa", ["Magic folder on", "Carpeta mágica activa", "Dossier magique actif", "Magischer Ordner aktiv"]),
    ("Sair", ["Quit", "Salir", "Quitter", "Beenden"]),
    // ---- nomes de arquivos e pastas criados
    ("sem dados", ["no data", "sin datos", "sans données", "ohne Daten"]),
    ("trecho", ["clip", "fragmento", "extrait", "Ausschnitt"]),
    ("juntado", ["merged", "unido", "fusionné", "zusammengefügt"]),
    ("comprimido", ["compressed", "comprimido", "compressé", "komprimiert"]),
    ("pesquisável", ["searchable", "buscable", "consultable", "durchsuchbar"]),
    ("páginas", ["pages", "páginas", "pages", "Seiten"]),
    ("pág. {n}", ["p. {n}", "pág. {n}", "p. {n}", "S. {n}"]),
    ("pág. {a}-{b}", ["pp. {a}-{b}", "págs. {a}-{b}", "p. {a}-{b}", "S. {a}-{b}"]),
    ("Convertidos", ["Converted", "Convertidos", "Convertis", "Konvertiert"]),
    ("Originais", ["Originals", "Originales", "Originaux", "Originale"]),
    ("{n} PDFs juntados", ["{n} merged PDFs", "{n} PDF unidos", "{n} PDF fusionnés", "{n} zusammengefügte PDFs"]),
    // ---- andamento
    ("já estava otimizado", ["already optimized", "ya estaba optimizado", "déjà optimisé", "war schon optimiert"]),
    ("já cabia", ["already fit", "ya cabía", "tenait déjà", "passte schon"]),
    ("ajustando para caber…", ["adjusting to fit…", "ajustando para que quepa…", "ajustement de la taille…", "wird angepasst…"]),
    ("baixando o motor de mídia…", ["downloading the media engine…", "descargando el motor multimedia…", "téléchargement du moteur multimédia…", "Medien-Engine wird geladen…"]),
    ("baixando o motor de transcrição…", ["downloading the transcription engine…", "descargando el motor de transcripción…", "téléchargement du moteur de transcription…", "Transkriptions-Engine wird geladen…"]),
    ("baixando o modelo de voz (só na primeira vez)…", ["downloading the voice model (first time only)…", "descargando el modelo de voz (solo la primera vez)…", "téléchargement du modèle vocal (première fois seulement)…", "Sprachmodell wird geladen (nur beim ersten Mal)…"]),
    ("preparando o áudio…", ["preparing audio…", "preparando el audio…", "préparation de l’audio…", "Audio wird vorbereitet…"]),
    ("transcrevendo…", ["transcribing…", "transcribiendo…", "transcription…", "wird transkribiert…"]),
    ("na fila do LibreOffice…", ["waiting for LibreOffice…", "en cola de LibreOffice…", "en attente de LibreOffice…", "wartet auf LibreOffice…"]),
    ("instalando o LibreOffice pelo winget…", ["installing LibreOffice with winget…", "instalando LibreOffice con winget…", "installation de LibreOffice via winget…", "LibreOffice wird mit winget installiert…"]),
    ("baixando o {m}…", ["downloading the {m}…", "descargando el {m}…", "téléchargement du {m}…", "{m} wird geladen…"]),
    ("pronto", ["done", "listo", "terminé", "fertig"]),
    ("motor de mídia (28 MB)", ["media engine (28 MB)", "motor multimedia (28 MB)", "moteur multimédia (28 Mo)", "Medien-Engine (28 MB)"]),
    ("motor de PDF (4 MB)", ["PDF engine (4 MB)", "motor de PDF (4 MB)", "moteur PDF (4 Mo)", "PDF-Engine (4 MB)"]),
    ("motor de transcrição (9 MB)", ["transcription engine (9 MB)", "motor de transcripción (9 MB)", "moteur de transcription (9 Mo)", "Transkriptions-Engine (9 MB)"]),
    ("modelo de voz rápido (57 MB)", ["fast voice model (57 MB)", "modelo de voz rápido (57 MB)", "modèle vocal rapide (57 Mo)", "schnelles Sprachmodell (57 MB)"]),
    ("modelo de voz preciso (181 MB)", ["accurate voice model (181 MB)", "modelo de voz preciso (181 MB)", "modèle vocal précis (181 Mo)", "genaues Sprachmodell (181 MB)"]),
    // ---- erros
    ("Formato não suportado", ["Unsupported format", "Formato no compatible", "Format non pris en charge", "Format nicht unterstützt"]),
    ("formato não suportado", ["unsupported format", "formato no compatible", "format non pris en charge", "Format nicht unterstützt"]),
    ("sem formato de destino", ["no output format", "sin formato de destino", "aucun format de sortie", "kein Zielformat"]),
    ("ação não disponível para este tipo", ["action not available for this type", "acción no disponible para este tipo", "action indisponible pour ce type", "Aktion für diesen Typ nicht verfügbar"]),
    ("PDF com senha. Use PDF › Tirar a senha antes", ["Password-protected PDF. Use PDF › Remove password first", "PDF con contraseña. Usa PDF › Quitar la contraseña antes", "PDF protégé. Utilisez d’abord PDF › Retirer le mot de passe", "PDF mit Passwort. Erst PDF › Passwort entfernen verwenden"]),
    ("não consegui rodar o FFmpeg: {e}", ["couldn’t run FFmpeg: {e}", "no se pudo ejecutar FFmpeg: {e}", "impossible de lancer FFmpeg : {e}", "FFmpeg konnte nicht gestartet werden: {e}"]),
    ("o FFmpeg não gerou o arquivo", ["FFmpeg didn’t create the file", "FFmpeg no generó el archivo", "FFmpeg n’a pas créé le fichier", "FFmpeg hat keine Datei erzeugt"]),
    ("escolha o trecho antes de cortar", ["choose the part to keep first", "elige el fragmento antes de recortar", "choisissez l’extrait avant de couper", "erst den Ausschnitt wählen"]),
    ("não sei limpar este formato", ["can’t clean this format", "no sé limpiar este formato", "impossible de nettoyer ce format", "dieses Format kann nicht bereinigt werden"]),
    ("não consegui ler a duração do vídeo", ["couldn’t read the video length", "no se pudo leer la duración del vídeo", "impossible de lire la durée de la vidéo", "Videolänge konnte nicht gelesen werden"]),
    ("o vídeo é longo demais para caber em {mb} MB com qualidade aceitável; corte um trecho antes", ["the video is too long to fit in {mb} MB at acceptable quality; trim it first", "el vídeo es demasiado largo para caber en {mb} MB con calidad aceptable; recorta un fragmento antes", "la vidéo est trop longue pour tenir dans {mb} Mo avec une qualité acceptable ; coupez un extrait d’abord", "das Video ist zu lang für {mb} MB in brauchbarer Qualität; erst einen Ausschnitt schneiden"]),
    ("não consegui ler a duração do áudio", ["couldn’t read the audio length", "no se pudo leer la duración del audio", "impossible de lire la durée de l’audio", "Audiolänge konnte nicht gelesen werden"]),
    ("o áudio é longo demais para caber em {mb} MB", ["the audio is too long to fit in {mb} MB", "el audio es demasiado largo para caber en {mb} MB", "l’audio est trop long pour tenir dans {mb} Mo", "das Audio ist zu lang für {mb} MB"]),
    ("não consegui deixar a imagem com menos de {mb} MB", ["couldn’t get the image under {mb} MB", "no se pudo dejar la imagen por debajo de {mb} MB", "impossible de réduire l’image sous {mb} Mo", "Bild konnte nicht unter {mb} MB gebracht werden"]),
    ("este arquivo não tem áudio", ["this file has no audio", "este archivo no tiene audio", "ce fichier n’a pas d’audio", "diese Datei hat keinen Ton"]),
    ("não consegui rodar o Whisper: {e}", ["couldn’t run Whisper: {e}", "no se pudo ejecutar Whisper: {e}", "impossible de lancer Whisper : {e}", "Whisper konnte nicht gestartet werden: {e}"]),
    ("a transcrição falhou", ["transcription failed", "la transcripción falló", "la transcription a échoué", "Transkription fehlgeschlagen"]),
    ("a transcrição falhou: {e}", ["transcription failed: {e}", "la transcripción falló: {e}", "la transcription a échoué : {e}", "Transkription fehlgeschlagen: {e}"]),
    ("precisa do LibreOffice para converter documentos", ["LibreOffice is needed to convert documents", "se necesita LibreOffice para convertir documentos", "LibreOffice est nécessaire pour convertir des documents", "LibreOffice wird zum Konvertieren von Dokumenten benötigt"]),
    ("não consegui abrir o LibreOffice: {e}", ["couldn’t open LibreOffice: {e}", "no se pudo abrir LibreOffice: {e}", "impossible d’ouvrir LibreOffice : {e}", "LibreOffice konnte nicht geöffnet werden: {e}"]),
    ("o LibreOffice não conseguiu converter este arquivo", ["LibreOffice couldn’t convert this file", "LibreOffice no pudo convertir este archivo", "LibreOffice n’a pas pu convertir ce fichier", "LibreOffice konnte diese Datei nicht konvertieren"]),
    ("arquivo corrompido ou não é do tipo que parece", ["the file is damaged or not the type it seems", "archivo dañado o no es del tipo que parece", "fichier endommagé ou d’un autre type qu’il n’y paraît", "Datei beschädigt oder nicht vom angegebenen Typ"]),
    ("o arquivo não tem a faixa necessária (ex.: vídeo sem áudio)", ["the file lacks the needed track (e.g. video without audio)", "el archivo no tiene la pista necesaria (p. ej., vídeo sin audio)", "le fichier n’a pas la piste nécessaire (ex. : vidéo sans audio)", "der Datei fehlt die nötige Spur (z. B. Video ohne Ton)"]),
    ("sem permissão para gravar na pasta de saída", ["no permission to write to the output folder", "sin permiso para escribir en la carpeta de salida", "pas l’autorisation d’écrire dans le dossier de sortie", "keine Schreibrechte im Zielordner"]),
    ("disco cheio", ["disk full", "disco lleno", "disque plein", "Datenträger voll"]),
    ("falha na conversão", ["conversion failed", "la conversión falló", "échec de la conversion", "Konvertierung fehlgeschlagen"]),
    ("módulo desconhecido", ["unknown module", "módulo desconocido", "module inconnu", "unbekanntes Modul"]),
    ("não consegui ler a imagem {p}", ["couldn’t read the image {p}", "no se pudo leer la imagen {p}", "impossible de lire l’image {p}", "Bild {p} konnte nicht gelesen werden"]),
    ("não foi possível iniciar o download: {e}", ["couldn’t start the download: {e}", "no se pudo iniciar la descarga: {e}", "impossible de lancer le téléchargement : {e}", "Download konnte nicht gestartet werden: {e}"]),
    ("falha ao baixar o {m} (sem internet?) {e}", ["couldn’t download the {m} (no internet?) {e}", "no se pudo descargar el {m} (¿sin internet?) {e}", "échec du téléchargement du {m} (pas d’internet ?) {e}", "{m} konnte nicht geladen werden (kein Internet?) {e}"]),
    ("o arquivo baixado não confere (hash diferente); tente de novo", ["the downloaded file doesn’t match (different hash); try again", "el archivo descargado no coincide (hash distinto); inténtalo de nuevo", "le fichier téléchargé ne correspond pas (hash différent) ; réessayez", "die geladene Datei stimmt nicht (anderer Hash); bitte erneut versuchen"]),
    ("falha ao descompactar: {e}", ["couldn’t unpack: {e}", "no se pudo descomprimir: {e}", "échec de la décompression : {e}", "Entpacken fehlgeschlagen: {e}"]),
    ("falha ao extrair: {e}", ["couldn’t extract: {e}", "no se pudo extraer: {e}", "échec de l’extraction : {e}", "Extrahieren fehlgeschlagen: {e}"]),
    ("falha ao extrair o {m}", ["couldn’t extract the {m}", "no se pudo extraer el {m}", "échec de l’extraction du {m}", "{m} konnte nicht extrahiert werden"]),
    ("winget não encontrado", ["winget not found", "winget no encontrado", "winget introuvable", "winget nicht gefunden"]),
    ("a instalação não terminou", ["the installation didn’t finish", "la instalación no terminó", "l’installation ne s’est pas terminée", "die Installation wurde nicht abgeschlossen"]),
    ("não parece um {f}", ["doesn’t look like a {f}", "no parece un {f}", "ne semble pas être un {f}", "scheint kein {f} zu sein"]),
    ("{f} corrompido", ["damaged {f}", "{f} dañado", "{f} endommagé", "{f} beschädigt"]),
    ("{f} incompleto", ["incomplete {f}", "{f} incompleto", "{f} incomplet", "{f} unvollständig"]),
    ("o Windows não tem o reconhecimento de texto instalado para o seu idioma (Configurações > Hora e idioma > Idioma)", ["Windows doesn’t have text recognition installed for your language (Settings > Time & language > Language)", "Windows no tiene el reconocimiento de texto instalado para tu idioma (Configuración > Hora e idioma > Idioma)", "Windows n’a pas la reconnaissance de texte installée pour votre langue (Paramètres > Heure et langue > Langue)", "Windows hat keine Texterkennung für Ihre Sprache installiert (Einstellungen > Zeit und Sprache > Sprache)"]),
    ("falha no OCR do Windows: {e}", ["Windows OCR failed: {e}", "falló el OCR de Windows: {e}", "échec de l’OCR de Windows : {e}", "Windows-OCR fehlgeschlagen: {e}"]),
    ("imagem colada em formato desconhecido: {e}", ["pasted image in an unknown format: {e}", "imagen pegada en formato desconocido: {e}", "image collée dans un format inconnu : {e}", "eingefügtes Bild in unbekanntem Format: {e}"]),
    ("o motor de PDF parou", ["the PDF engine stopped", "el motor de PDF se detuvo", "le moteur PDF s’est arrêté", "die PDF-Engine wurde beendet"]),
    ("o arquivo não é um PDF válido ou está corrompido", ["the file isn’t a valid PDF or is damaged", "el archivo no es un PDF válido o está dañado", "le fichier n’est pas un PDF valide ou est endommagé", "die Datei ist kein gültiges PDF oder beschädigt"]),
    ("falha no motor de PDF ({e})", ["PDF engine error ({e})", "error del motor de PDF ({e})", "erreur du moteur PDF ({e})", "Fehler der PDF-Engine ({e})"]),
    ("não consegui carregar o motor de PDF: {e}", ["couldn’t load the PDF engine: {e}", "no se pudo cargar el motor de PDF: {e}", "impossible de charger le moteur PDF : {e}", "PDF-Engine konnte nicht geladen werden: {e}"]),
    ("não consegui ler o arquivo: {e}", ["couldn’t read the file: {e}", "no se pudo leer el archivo: {e}", "impossible de lire le fichier : {e}", "Datei konnte nicht gelesen werden: {e}"]),
    ("fonte não encontrada: {e}", ["font not found: {e}", "fuente no encontrada: {e}", "police introuvable : {e}", "Schriftart nicht gefunden: {e}"]),
    ("não consegui gravar o PDF: {e}", ["couldn’t save the PDF: {e}", "no se pudo guardar el PDF: {e}", "impossible d’enregistrer le PDF : {e}", "PDF konnte nicht gespeichert werden: {e}"]),
    ("nenhuma página escolhida", ["no pages selected", "ninguna página elegida", "aucune page choisie", "keine Seite ausgewählt"]),
    ("este PDF não tem texto (é escaneado?). Use “Tornar pesquisável” antes", ["this PDF has no text (is it scanned?). Use “Make searchable” first", "este PDF no tiene texto (¿está escaneado?). Usa “Hacer buscable” antes", "ce PDF n’a pas de texte (numérisé ?). Utilisez d’abord « Rendre consultable »", "dieses PDF enthält keinen Text (gescannt?). Erst „Durchsuchbar machen“ verwenden"]),
    ("não consegui abrir a imagem: {e}", ["couldn’t open the image: {e}", "no se pudo abrir la imagen: {e}", "impossible d’ouvrir l’image : {e}", "Bild konnte nicht geöffnet werden: {e}"]),
    ("nenhuma página precisava de OCR (o PDF já tem texto) ou nada foi reconhecido", ["no page needed OCR (the PDF already has text) or nothing was recognized", "ninguna página necesitaba OCR (el PDF ya tiene texto) o no se reconoció nada", "aucune page n’avait besoin d’OCR (le PDF contient déjà du texte) ou rien n’a été reconnu", "keine Seite brauchte OCR (das PDF enthält schon Text) oder nichts wurde erkannt"]),
    ("escolha uma senha", ["choose a password", "elige una contraseña", "choisissez un mot de passe", "Passwort wählen"]),
    ("este PDF já tem senha; tire a senha antes", ["this PDF already has a password; remove it first", "este PDF ya tiene contraseña; quítala antes", "ce PDF a déjà un mot de passe ; retirez-le d’abord", "dieses PDF hat schon ein Passwort; erst entfernen"]),
    ("senha incorreta", ["wrong password", "contraseña incorrecta", "mot de passe incorrect", "falsches Passwort"]),
    ("este PDF não tem senha", ["this PDF has no password", "este PDF no tiene contraseña", "ce PDF n’a pas de mot de passe", "dieses PDF hat kein Passwort"]),
    ("não consegui ler o PDF ({e})", ["couldn’t read the PDF ({e})", "no se pudo leer el PDF ({e})", "impossible de lire le PDF ({e})", "PDF konnte nicht gelesen werden ({e})"]),
    ("o documento foi fechado", ["the document was closed", "el documento se cerró", "le document a été fermé", "das Dokument wurde geschlossen"]),
    ("fonte inválida: {e}", ["invalid font: {e}", "fuente no válida: {e}", "police non valide : {e}", "ungültige Schriftart: {e}"]),
    ("o PDF precisa de pelo menos uma página", ["the PDF needs at least one page", "el PDF necesita al menos una página", "le PDF doit avoir au moins une page", "das PDF braucht mindestens eine Seite"]),
    ("sem imagem", ["no image", "sin imagen", "aucune image", "kein Bild"]),
    ("não é um campo", ["not a form field", "no es un campo", "ce n’est pas un champ", "kein Formularfeld"]),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Procura t("…") e tf("…") em todo o código e confere se cada texto tem tradução.
    #[test]
    fn todas_as_chaves_traduzidas() {
        let sources = [
            include_str!("lib.rs"), include_str!("queue.rs"), include_str!("pdf.rs"), include_str!("modules.rs"),
            include_str!("shell_menu.rs"), include_str!("meta.rs"), include_str!("ocr.rs"), include_str!("clipboard.rs"),
            include_str!("watch.rs"), include_str!("formats.rs"), include_str!("store.rs"), include_str!("util.rs"),
        ];
        let mut missing = vec![];
        let mut n = 0;
        for src in sources {
            for pat in ["t(\"", "tf(\""] {
                let mut from = 0;
                while let Some(i) = src[from..].find(pat) {
                    let at = from + i;
                    from = at + pat.len();
                    let prev = src[..at].chars().last().unwrap_or(' ');
                    if prev.is_alphanumeric() || prev == '_' {
                        continue;
                    }
                    let rest = &src[from..];
                    let end = rest.find('"').unwrap();
                    let key = &rest[..end];
                    n += 1;
                    if !TABLE.iter().any(|(k, _)| *k == key) {
                        missing.push(key.to_string());
                    }
                }
            }
        }
        assert!(n > 50, "achou poucas chamadas ({n}): o leitor do teste quebrou?");
        assert!(missing.is_empty(), "sem tradução: {missing:#?}");
    }

    #[test]
    fn placeholders_iguais() {
        for (k, tr) in TABLE {
            let ph = |s: &str| {
                let mut v: Vec<String> = s.split('{').skip(1).filter_map(|p| p.split('}').next().map(String::from)).collect();
                v.sort();
                v
            };
            for t in tr {
                assert_eq!(ph(k), ph(t), "placeholders diferentes em {k:?} → {t:?}");
            }
        }
    }

    #[test]
    fn troca_de_idioma() {
        set("de");
        assert_eq!(t("Sair"), "Beenden");
        assert_eq!(tf("Caber em {n} MB", &[("n", &8)]), "Max. 8 MB");
        set("pt");
        assert_eq!(t("Sair"), "Sair");
        set("xx");
        assert_eq!(lang(), "en");
        set("pt");
    }
}
