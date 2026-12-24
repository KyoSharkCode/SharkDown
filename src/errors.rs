//! Turning yt-dlp's errors into messages anyone understands.

use crate::i18n::tr;

const PERMISSION_WORDS: &[&str] = &["permission denied", "[errno 13]", "[winerror 5]", "access is denied"];

/// Rules in order: the first one whose words appear in the error decides the message.
fn rules() -> [(&'static [&'static str], &'static str); 14] {
    [
        (
            // Not «sign in to confirm» alone: the age check says «sign in to confirm your age».
            &["not a bot"],
            tr(
                "El sitio pide comprobar que no eres un robot. Espera unos minutos o cambia de red y vuelve a intentarlo.",
                "The site asks to check you are not a robot. Wait a few minutes or change networks and try again.",
            ),
        ),
        (
            &["age-restricted", "age restricted", "confirm your age", "inappropriate for some users"],
            tr(
                "Este video tiene restricción de edad y solo se ve con una cuenta. SharkDown no usa cuentas, así que no puede descargarlo.",
                "This video is age-restricted and needs an account to watch. SharkDown does not use accounts, so it cannot download it.",
            ),
        ),
        (
            &["requested format is not available"],
            tr("Esa calidad no está disponible para este video. Prueba con «Mejor disponible».", "That quality is not available for this video. Try “Best available”."),
        ),
        (
            &["private video", "members-only", "join this channel", "members only"],
            tr("El video es privado o solo para miembros del canal.", "The video is private or for channel members only."),
        ),
        (
            &["this live event will begin", "premieres in", "live event will begin"],
            tr("El directo o el estreno aún no ha empezado.", "The live stream or premiere has not started yet."),
        ),
        (
            &["http error 429", "too many requests"],
            tr("Demasiadas peticiones seguidas. Espera unos minutos y vuelve a intentarlo.", "Too many requests in a row. Wait a few minutes and try again."),
        ),
        (
            &["http error 403", "403: forbidden"],
            tr(
                "El sitio rechazó la descarga. Suele arreglarse solo cuando SharkDown actualiza su motor; prueba más tarde.",
                "The site refused the download. It usually fixes itself when SharkDown updates its engine; try again later.",
            ),
        ),
        (
            &["no supported javascript runtime", "challenge solving failed", "signature extraction failed", "nsig extraction failed"],
            tr(
                "El sitio cambió algo y el motor de descargas necesita ponerse al día. SharkDown lo actualiza solo; prueba más tarde.",
                "The site changed something and the download engine needs to catch up. SharkDown updates it by itself; try again later.",
            ),
        ),
        (
            &["video unavailable", "has been removed", "no longer available", "this video is not available", "not available in your country"],
            tr("El video no está disponible (borrado o bloqueado en tu país).", "The video is not available (removed or blocked in your country)."),
        ),
        (&["unsupported url", "is not a valid url"], tr("Ese enlace no es compatible.", "That link is not supported.")),
        (
            &["ffmpeg not found", "ffprobe not found", "ffmpeg is not installed", "ffprobe and ffmpeg not found"],
            tr("Falta el conversor de audio y video de SharkDown. Reinstala SharkDown.", "SharkDown's audio and video converter is missing. Reinstall SharkDown."),
        ),
        (
            &["no space left on device", "[errno 28]", "[winerror 112]"],
            tr("No queda espacio en el disco.", "There is no space left on the disk."),
        ),
        // Its message depends on the folder Windows refused: see `permission_message`.
        (PERMISSION_WORDS, ""),
        (
            &["getaddrinfo", "network is unreachable", "timed out", "temporary failure in name resolution", "unable to download webpage", "unable to download api page", "urlopen error", "connection reset"],
            tr("No se pudo conectar. Revisa tu conexión a internet.", "Could not connect. Check your internet connection."),
        ),
    ]
}

/// The message for what yt-dlp wrote to its error output.
pub fn friendly(stderr: &str) -> String {
    let lower = stderr.to_lowercase();
    for (words, message) in rules() {
        if words.iter().any(|word| lower.contains(word)) {
            if message.is_empty() {
                return permission_message(stderr);
            }
            return message.to_string();
        }
    }
    if lower.contains("postprocessing") || lower.contains("conversion failed") {
        return tr("La descarga terminó, pero no se pudo convertir el archivo.", "The download finished, but the file could not be converted.").into();
    }
    // yt-dlp's own last error line, shortened.
    stderr
        .lines()
        .rev()
        .map(str::trim)
        .find_map(|line| line.strip_prefix("ERROR:"))
        .map(|line| line.trim().chars().take(220).collect())
        .unwrap_or_else(|| tr("La descarga falló.", "The download failed.").into())
}

/// The folder of the file Windows did not let yt-dlp write, from Python's message:
/// `[Errno 13] Permission denied: 'C:\\Windows\\System32\\tmp1.tmp'`.
fn denied_folder(stderr: &str) -> Option<String> {
    let line = stderr.lines().rev().find(|line| {
        let lower = line.to_lowercase();
        PERMISSION_WORDS.iter().any(|word| lower.contains(word))
    })?;
    let quoted = line.rsplit_once('\'')?.0;
    let file = quoted.rsplit_once('\'')?.1.replace("\\\\", "\\");
    // The folder is what comes before the last separator (by hand: on Linux, where the
    // tests also run, `\\` is not a separator for `Path`).
    let folder = file.rsplit_once(['\\', '/'])?.0.trim_end_matches(['\\', '/']);
    (!folder.is_empty()).then(|| folder.to_string())
}

fn permission_message(stderr: &str) -> String {
    match denied_folder(stderr) {
        Some(folder) => crate::i18n::trf(
            "Windows no deja que SharkDown escriba en «{}». Si es tu carpeta de descargas, elige otra en «Guardar en».",
            "Windows does not let SharkDown write to «{}». If it is your download folder, choose another one in «Save to».",
            &[&folder],
        ),
        None => tr(
            "Windows no deja que SharkDown escriba donde lo necesita. Si pasa con tu carpeta de descargas, elige otra en «Guardar en».",
            "Windows does not let SharkDown write where it needs to. If it happens with your download folder, choose another one in «Save to».",
        )
        .into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_the_usual_errors() {
        assert!(friendly("ERROR: [youtube] abc: Sign in to confirm you’re not a bot.").contains("robot"));
        assert!(friendly("ERROR: [youtube] abc: Sign in to confirm your age").contains("edad"));
        assert!(friendly("ERROR: [youtube] abc: Private video. Sign in if you've been granted access").contains("privado"));
        assert!(friendly("ERROR: [youtube] abc: Video unavailable").contains("no está disponible"));
        assert!(friendly("ERROR: unable to download video data: HTTP Error 403: Forbidden").contains("rechazó"));
        assert!(friendly("ERROR: [Errno 28] No space left on device").contains("espacio"));
    }

    #[test]
    fn a_refused_folder_is_named() {
        crate::i18n::set_language(crate::i18n::Language::Spanish);
        let message = friendly("[info] Testing format 616\nERROR: [Errno 13] Permission denied: 'C:\\\\Windows\\\\System32\\\\tmpx87gtn_a.tmp'");
        assert!(message.contains("«C:\\Windows\\System32»"), "{message}");
        let message = friendly("ERROR: unable to open for writing: [WinError 5] Acceso denegado: 'R:\\\\Videos\\\\x.mp4.part'");
        assert!(message.contains("«R:\\Videos»"), "{message}");
        assert!(friendly("ERROR: Permission denied").contains("donde lo necesita"));
    }

    #[test]
    fn tells_unavailable_quality_from_unavailable_video() {
        assert!(friendly("ERROR: [youtube] abc: Requested format is not available. Use --list-formats").contains("calidad"));
    }

    #[test]
    fn otherwise_shows_the_last_error_line() {
        assert_eq!(friendly("WARNING: algo\nERROR: Algo raro pasó\n"), "Algo raro pasó");
        assert_eq!(friendly(""), "La descarga falló.");
    }
}
