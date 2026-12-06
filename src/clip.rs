//! The part of a video to download: «from» and «to» times written by the user.

use crate::i18n::trf;

/// A time such as `90`, `1:30`, `0:01:30` or `1:30.5`, already checked.
#[derive(Clone, Debug, PartialEq)]
pub struct Time {
    /// The text as yt-dlp receives it.
    pub text: String,
    pub seconds: f64,
}

/// Reads a time written by the user. Empty text means «not given».
pub fn parse_time(text: &str) -> Result<Option<Time>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let invalid = || trf("Tiempo no válido: «{}». Usa 1:30 o 0:01:30.", "Invalid time: “{}”. Use 1:30 or 0:01:30.", &[text]);
    let (whole, fraction) = match text.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (text, None),
    };
    if fraction.is_some_and(|f| f.is_empty() || f.len() > 3 || !f.bytes().all(|b| b.is_ascii_digit())) {
        return Err(invalid());
    }
    let parts: Vec<&str> = whole.split(':').collect();
    if parts.len() > 3 {
        return Err(invalid());
    }
    let mut seconds = 0u64;
    for (index, part) in parts.iter().enumerate() {
        let digits_ok = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        // The first part may be any small number; the next ones are two-digit minutes/seconds.
        let size_ok = if index == 0 { part.len() <= 5 } else { part.len() == 2 };
        if !digits_ok || !size_ok {
            return Err(invalid());
        }
        let value: u64 = part.parse().map_err(|_| invalid())?;
        if index > 0 && value >= 60 {
            return Err(invalid());
        }
        seconds = seconds * 60 + value;
    }
    let fraction: f64 = fraction.map(|f| format!("0.{f}").parse().unwrap_or(0.0)).unwrap_or(0.0);
    Ok(Some(Time { text: text.to_string(), seconds: seconds as f64 + fraction }))
}

/// A checked part of a video: at least one end is given and the end comes after the start.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub start: Option<Time>,
    pub end: Option<Time>,
}

impl Clip {
    /// `None` when neither time is given (the whole video).
    pub fn parse(start: &str, end: &str) -> Result<Option<Clip>, String> {
        let start = parse_time(start)?;
        let end = parse_time(end)?;
        if let (Some(start), Some(end)) = (&start, &end) {
            if end.seconds <= start.seconds {
                return Err(trf(
                    "El final del recorte ({}) debe ser posterior al inicio ({}).",
                    "The end of the clip ({}) must come after the start ({}).",
                    &[&end.text, &start.text],
                ));
            }
        }
        if start.is_none() && end.is_none() {
            return Ok(None);
        }
        Ok(Some(Clip { start, end }))
    }

    /// The `--download-sections` value: `*START-END`.
    pub fn section(&self) -> String {
        let start = self.start.as_ref().map_or("0", |t| &t.text);
        let end = self.end.as_ref().map_or("inf", |t| &t.text);
        format!("*{start}-{end}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(text: &str) -> f64 {
        parse_time(text).unwrap().unwrap().seconds
    }

    #[test]
    fn reads_the_usual_ways_of_writing_a_time() {
        assert_eq!(seconds("90"), 90.0);
        assert_eq!(seconds("1:30"), 90.0);
        assert_eq!(seconds("0:01:30"), 90.0);
        assert_eq!(seconds("1:02:03"), 3723.0);
        assert_eq!(seconds("1:30.5"), 90.5);
        assert_eq!(seconds(" 0:05 "), 5.0);
        assert_eq!(parse_time("").unwrap(), None);
    }

    #[test]
    fn rejects_anything_else() {
        for bad in ["1;rm -rf", "1:3", "1:60", "a:00", "1:00:00:00", "-5", "1.", "1:30.1234", "1::30", "1:30 2"] {
            assert!(parse_time(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_clip_needs_its_end_after_its_start() {
        assert!(Clip::parse("1:00", "0:30").is_err());
        assert!(Clip::parse("1:00", "1:00").is_err());
        assert_eq!(Clip::parse("", "").unwrap(), None);
        assert_eq!(Clip::parse("0:10", "0:20").unwrap().unwrap().section(), "*0:10-0:20");
        assert_eq!(Clip::parse("", "1:30").unwrap().unwrap().section(), "*0-1:30");
        assert_eq!(Clip::parse("2:00", "").unwrap().unwrap().section(), "*2:00-inf");
    }
}
