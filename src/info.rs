//! What a link holds, read before downloading: title, thumbnail, qualities.

use serde_json::Value;

use crate::i18n::tr;

#[derive(Clone, Debug, PartialEq)]
pub enum Info {
    Video {
        title: String,
        channel: String,
        /// Seconds.
        duration: Option<f64>,
        thumbnail: Option<String>,
        /// Resolutions the video is offered in, highest first, measured on the short side
        /// as sites name them: 1920×1080 and 1080×1920 (a vertical video) are both 1080.
        resolutions: Vec<u32>,
        live: bool,
    },
    Playlist {
        title: String,
        channel: String,
        count: usize,
        thumbnail: Option<String>,
    },
}

fn text(value: &Value, keys: &[&str]) -> String {
    keys.iter().find_map(|key| value.get(key).and_then(Value::as_str)).unwrap_or("").trim().to_string()
}

/// Only images served over HTTPS are shown.
fn image(url: Option<&str>) -> Option<String> {
    url.filter(|url| url.starts_with("https://")).map(String::from)
}

/// The resolution of a format: its short side, the way yt-dlp's `res` measures it.
fn resolution(format: &Value) -> Option<u32> {
    let side = |key: &str| format.get(key).and_then(Value::as_u64).filter(|side| *side > 0);
    let short = match (side("width"), side("height")) {
        (Some(width), Some(height)) => width.min(height),
        (None, Some(side)) | (Some(side), None) => side,
        (None, None) => return None,
    };
    u32::try_from(short).ok()
}

/// Reads the JSON yt-dlp prints with `--dump-single-json`.
pub fn parse(json: &str) -> Result<Info, String> {
    let unreadable = || tr("No se pudo leer la información del video.", "Could not read the video information.").to_string();
    let value: Value = serde_json::from_str(json.trim()).map_err(|_| unreadable())?;
    if !value.is_object() {
        return Err(unreadable());
    }
    if value.get("_type").and_then(Value::as_str) == Some("playlist") {
        let entries: Vec<&Value> = value.get("entries").and_then(Value::as_array).map(|e| e.iter().filter(|e| !e.is_null()).collect()).unwrap_or_default();
        let thumbnail = entries.first().and_then(|first| {
            first.get("thumbnails").and_then(Value::as_array).and_then(|all| all.last()).and_then(|t| t.get("url")).and_then(Value::as_str)
        });
        let title = text(&value, &["title"]);
        return Ok(Info::Playlist {
            title: if title.is_empty() { tr("Lista de reproducción", "Playlist").into() } else { title },
            channel: text(&value, &["uploader", "channel"]),
            count: entries.len(),
            thumbnail: image(thumbnail),
        });
    }
    let mut resolutions: Vec<u32> = value
        .get("formats")
        .and_then(Value::as_array)
        .map(|formats| {
            formats
                .iter()
                // A format with video, or one whose codec the site does not say.
                .filter(|f| f.get("vcodec").and_then(Value::as_str) != Some("none"))
                .filter_map(resolution)
                .collect()
        })
        .unwrap_or_default();
    resolutions.sort_unstable_by(|a, b| b.cmp(a));
    resolutions.dedup();
    Ok(Info::Video {
        title: text(&value, &["title"]),
        channel: text(&value, &["uploader", "channel"]),
        duration: value.get("duration").and_then(Value::as_f64).filter(|d| *d > 0.0),
        thumbnail: image(value.get("thumbnail").and_then(Value::as_str)),
        resolutions,
        live: value.get("is_live").and_then(Value::as_bool).unwrap_or(false),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_video_and_its_qualities() {
        let json = r#"{"title":"Trailer de prueba","uploader":"Canal Demo","duration":125,"thumbnail":"https://i.example/t.jpg",
            "formats":[{"vcodec":"avc1","height":1080},{"vcodec":"vp09","height":2160},{"vcodec":"avc1","height":720},{"vcodec":"none"},{"vcodec":"avc1","height":1080}]}"#;
        assert_eq!(
            parse(json).unwrap(),
            Info::Video {
                title: "Trailer de prueba".into(),
                channel: "Canal Demo".into(),
                duration: Some(125.0),
                thumbnail: Some("https://i.example/t.jpg".into()),
                resolutions: vec![2160, 1080, 720],
                live: false,
            }
        );
    }

    #[test]
    fn vertical_videos_are_measured_on_their_short_side() {
        // A short: 1080×1920 is 1080p, not 1920p.
        let json = r#"{"title":"Short","formats":[{"vcodec":"avc1","width":1080,"height":1920},{"vcodec":"vp09","width":720,"height":1280},
            {"vcodec":"avc1","width":480,"height":854},{"vcodec":"none","width":0,"height":0},{"width":1920,"height":1080},{"height":360}]}"#;
        let Info::Video { resolutions, .. } = parse(json).unwrap() else { panic!("not a video") };
        assert_eq!(resolutions, vec![1080, 720, 480, 360]);
    }

    #[test]
    fn reads_a_playlist() {
        let json = r#"{"_type":"playlist","title":"Lista","channel":"Kyo","entries":[{"thumbnails":[{"url":"http://a"},{"url":"https://b"}]},{},null]}"#;
        assert_eq!(
            parse(json).unwrap(),
            Info::Playlist { title: "Lista".into(), channel: "Kyo".into(), count: 2, thumbnail: Some("https://b".into()) }
        );
    }

    #[test]
    fn ignores_insecure_thumbnails_and_rejects_garbage() {
        let Info::Video { thumbnail, .. } = parse(r#"{"title":"x","thumbnail":"http://inseguro"}"#).unwrap() else { panic!() };
        assert_eq!(thumbnail, None);
        assert!(parse("no es json").is_err());
        assert!(parse("[1,2]").is_err());
    }
}
