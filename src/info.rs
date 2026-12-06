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
        /// Heights the video is offered in, highest first.
        heights: Vec<u32>,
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
    let mut heights: Vec<u32> = value
        .get("formats")
        .and_then(Value::as_array)
        .map(|formats| {
            formats
                .iter()
                .filter(|f| f.get("vcodec").and_then(Value::as_str).is_some_and(|codec| codec != "none"))
                .filter_map(|f| f.get("height").and_then(Value::as_u64))
                .filter_map(|h| u32::try_from(h).ok())
                .collect()
        })
        .unwrap_or_default();
    heights.sort_unstable_by(|a, b| b.cmp(a));
    heights.dedup();
    Ok(Info::Video {
        title: text(&value, &["title"]),
        channel: text(&value, &["uploader", "channel"]),
        duration: value.get("duration").and_then(Value::as_f64).filter(|d| *d > 0.0),
        thumbnail: image(value.get("thumbnail").and_then(Value::as_str)),
        heights,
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
                heights: vec![2160, 1080, 720],
                live: false,
            }
        );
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
