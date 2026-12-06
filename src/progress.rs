//! Reading what yt-dlp prints while it downloads.
//!
//! Most of it comes from the templates SharkDown passes ([`crate::request`]); the
//! rest are yt-dlp's own messages about playlists, formats and pauses.

use std::path::PathBuf;

use crate::request::{FILE_TAG, POSTPROCESS_TAG, PROGRESS_TAG};

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Bytes of the file being downloaded now.
    Progress { downloaded: Option<f64>, total: Option<f64>, speed: Option<f64>, eta: Option<f64> },
    /// A processing step started (joining, converting…): the name yt-dlp gives it.
    PostProcess(String),
    /// A finished file, already in its final place.
    File(PathBuf),
    /// Item `index` of `count` of a playlist starts.
    Item { index: u32, count: u32 },
    /// The video is downloaded in this many separate parts (video + audio = 2).
    Formats(u32),
    /// A new file starts downloading, with its name.
    Destination(String),
    /// yt-dlp waits this many seconds before going on.
    Sleep(f64),
}

fn number(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|n| n.is_finite())
}

/// The event a line of yt-dlp's output stands for, if any.
pub fn parse_line(line: &str) -> Option<Event> {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix(PROGRESS_TAG) {
        let mut fields = rest.split('|').map(number);
        let downloaded = fields.next().flatten();
        let total = fields.next().flatten();
        let estimate = fields.next().flatten();
        let speed = fields.next().flatten();
        let eta = fields.next().flatten();
        return Some(Event::Progress { downloaded, total: total.or(estimate), speed, eta });
    }
    if let Some(rest) = line.strip_prefix(POSTPROCESS_TAG) {
        let (name, status) = rest.split_once('|')?;
        return (status.trim() == "started").then(|| Event::PostProcess(name.trim().to_string()));
    }
    if let Some(rest) = line.strip_prefix(FILE_TAG) {
        let file = rest.trim();
        return (!file.is_empty() && file != "NA").then(|| Event::File(PathBuf::from(file)));
    }
    if let Some(rest) = line.strip_prefix("[download] Downloading item ") {
        // «[download] Downloading item 2 of 10»
        let (index, count) = rest.split_once(" of ")?;
        return Some(Event::Item { index: index.trim().parse().ok()?, count: count.trim().parse().ok()? });
    }
    if let Some(rest) = line.strip_prefix("[download] Destination:") {
        return Some(Event::Destination(rest.trim().to_string()));
    }
    if let Some(at) = line.find("Downloading 1 format(s): ") {
        // «[info] abc: Downloading 1 format(s): 399+251»
        let formats = &line[at + "Downloading 1 format(s): ".len()..];
        return Some(Event::Formats(formats.split('+').count() as u32));
    }
    if let Some(at) = line.find("Sleeping ") {
        // «[download] Sleeping 5.00 seconds ...», «Sleeping 4.00 seconds ...» (before a retry)
        let rest = &line[at + "Sleeping ".len()..];
        let (seconds, after) = rest.split_once(' ')?;
        return after.starts_with("seconds").then(|| number(seconds)).flatten().map(Event::Sleep);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_progress_template() {
        assert_eq!(
            parse_line("SDP|1000|4000|NA|2000000.5|7"),
            Some(Event::Progress { downloaded: Some(1000.0), total: Some(4000.0), speed: Some(2000000.5), eta: Some(7.0) })
        );
        // Without the real size, the estimate is used.
        assert_eq!(
            parse_line("SDP|10|NA|50|NA|NA"),
            Some(Event::Progress { downloaded: Some(10.0), total: Some(50.0), speed: None, eta: None })
        );
    }

    #[test]
    fn reads_processing_and_files() {
        assert_eq!(parse_line("SDPP|Merger|started"), Some(Event::PostProcess("Merger".into())));
        assert_eq!(parse_line("SDPP|Merger|finished"), None);
        assert_eq!(parse_line("SDFILE|C:\\Videos\\SharkDown\\Trailer ñ.mp4"), Some(Event::File(PathBuf::from("C:\\Videos\\SharkDown\\Trailer ñ.mp4"))));
        assert_eq!(parse_line("SDFILE|NA"), None);
    }

    #[test]
    fn reads_ytdlp_messages() {
        assert_eq!(parse_line("[download] Downloading item 3 of 12"), Some(Event::Item { index: 3, count: 12 }));
        assert_eq!(parse_line("[info] abc: Downloading 1 format(s): 399+251"), Some(Event::Formats(2)));
        assert_eq!(parse_line("[info] abc: Downloading 1 format(s): 251"), Some(Event::Formats(1)));
        assert_eq!(parse_line("[download] Destination: C:\\x\\Video.f399.mp4"), Some(Event::Destination("C:\\x\\Video.f399.mp4".into())));
        assert_eq!(parse_line("[youtube] abc: Downloading webpage"), None);
        assert_eq!(parse_line(""), None);
    }

    #[test]
    fn reads_pauses() {
        assert_eq!(parse_line("[download] Sleeping 5.00 seconds ..."), Some(Event::Sleep(5.0)));
        assert_eq!(parse_line("[download] Sleeping 42.17 seconds as required by the site..."), Some(Event::Sleep(42.17)));
        assert_eq!(parse_line("[download] Sleeping 32.00 seconds ..."), Some(Event::Sleep(32.0)));
        assert_eq!(parse_line("Sleeping 3 seconds ..."), Some(Event::Sleep(3.0)));
        assert_eq!(parse_line("Sleeping well tonight"), None);
    }
}
