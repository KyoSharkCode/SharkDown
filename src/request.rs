//! What the user asks for, and the arguments yt-dlp receives for it.
//!
//! Every value that reaches yt-dlp comes from a closed list or has been checked
//! here, and the link always goes last, after `--`, so it can never be read as
//! an option.

use std::path::Path;

use crate::clip::Clip;
use crate::i18n::tr;
use crate::tools::Tools;

/// Resolutions the quality menu offers, highest first. A resolution is the short side of
/// the picture, as sites name it: 1080 is 1920×1080 and also a vertical 1080×1920.
pub const RESOLUTIONS: [u32; 6] = [2160, 1440, 1080, 720, 480, 360];

/// Prefixes of the lines SharkDown asks yt-dlp to print (see [`crate::progress`]).
pub const PROGRESS_TAG: &str = "SDP|";
pub const POSTPROCESS_TAG: &str = "SDPP|";
pub const FILE_TAG: &str = "SDFILE|";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    /// The best the site offers.
    Best,
    /// The best up to this resolution (one of [`RESOLUTIONS`]).
    UpTo(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Container {
    /// The most compatible: H.264 and AAC when the site has them.
    Mp4,
    /// Keeps whatever the site serves (VP9, AV1, Opus…).
    Mkv,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioFormat {
    Mp3,
    M4a,
    Wav,
    Opus,
}

impl AudioFormat {
    pub const ALL: [AudioFormat; 4] = [AudioFormat::Mp3, AudioFormat::M4a, AudioFormat::Wav, AudioFormat::Opus];

    pub fn code(self) -> &'static str {
        match self {
            AudioFormat::Mp3 => "mp3",
            AudioFormat::M4a => "m4a",
            AudioFormat::Wav => "wav",
            AudioFormat::Opus => "opus",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Video {
        quality: Quality,
        container: Container,
        /// Convert to MP4 with H.264 and AAC, which almost every editor opens.
        h264: bool,
    },
    Audio(AudioFormat),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub url: String,
    pub mode: Mode,
    /// Download the whole playlist the link points to.
    pub playlist: bool,
    /// Only a part of the video.
    pub clip: Option<Clip>,
}

impl Request {
    /// A request for `url`, checked: an error tells the user what is wrong.
    pub fn new(url: &str, mode: Mode, playlist: bool, clip: Option<Clip>) -> Result<Request, String> {
        let url = url.trim();
        if !is_web_link(url) {
            return Err(tr("Pega un enlace que empiece por http:// o https://", "Paste a link that starts with http:// or https://").into());
        }
        if let Mode::Video { quality: Quality::UpTo(resolution), .. } = mode {
            if !RESOLUTIONS.contains(&resolution) {
                return Err(tr("Esa calidad no existe.", "That quality does not exist.").into());
            }
        }
        Ok(Request { url: url.to_string(), mode, playlist, clip })
    }

    /// Short description for the list of downloads, such as «1080p · MP4».
    pub fn label(&self) -> String {
        match self.mode {
            Mode::Audio(format) => format!("{} {}", tr("Audio", "Audio"), format.code().to_uppercase()),
            Mode::Video { quality, container, h264 } => {
                let quality = match quality {
                    Quality::Best => tr("Mejor", "Best").to_string(),
                    Quality::UpTo(resolution) => format!("{resolution}p"),
                };
                let format = match (h264, container) {
                    (true, _) => "MP4 H.264",
                    (false, Container::Mp4) => "MP4",
                    (false, Container::Mkv) => "MKV",
                };
                format!("{quality} · {format}")
            }
        }
    }
}

/// An `http://` or `https://` link with something after it and no spaces or control characters.
pub fn is_web_link(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"));
    rest.is_some_and(|rest| {
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        !host.is_empty() && !url.chars().any(|c| c.is_whitespace() || c.is_control())
    })
}

/// Options shared by every call to yt-dlp.
pub fn common_args(tools: &Tools) -> Vec<String> {
    let mut args: Vec<String> = [
        // Nothing outside SharkDown changes what yt-dlp does: no config files, no
        // accounts, no cookies.
        "--ignore-config",
        "--no-cookies",
        "--no-cookies-from-browser",
        "--no-colors",
        // SharkDown reads yt-dlp's output as UTF-8 whatever the language of Windows.
        "--encoding",
        "utf-8",
    ]
    .map(String::from)
    .to_vec();
    if let Some(dir) = &tools.ffmpeg_dir {
        args.push("--ffmpeg-location".into());
        args.push(dir.display().to_string());
    }
    if let Some(deno) = &tools.deno {
        // YouTube needs a JavaScript engine; SharkDown brings Deno.
        args.push("--js-runtimes".into());
        args.push(format!("deno:{}", deno.display()));
    }
    args
}

/// Arguments to read the title, thumbnail and qualities of a link without downloading.
pub fn info_args(url: &str, playlist: bool, tools: &Tools) -> Vec<String> {
    let mut args = common_args(tools);
    args.extend(["--dump-single-json", "--skip-download", "--no-warnings", "--flat-playlist"].map(String::from));
    args.push(if playlist { "--yes-playlist" } else { "--no-playlist" }.into());
    args.push("--".into());
    args.push(url.to_string());
    args
}

/// The thumbnail as a square cover for audio files, cut from its centre like an album
/// cover. A thumbnail is converted (and so cut) unless it is already in the target
/// format: JPG ones become PNG and the rest JPG, so every one goes through the cut.
const COVER_ARGS: [&str; 5] = [
    "--embed-thumbnail",
    "--convert-thumbnails",
    "jpg>png/jpg",
    "--postprocessor-args",
    "ThumbnailsConvertor+FFmpeg_o:-vf crop=\"'if(gt(ih,iw),iw,ih)':'if(gt(iw,ih),ih,iw)'\"",
];

/// Arguments to download `request` into `folder`.
pub fn download_args(request: &Request, tools: &Tools, folder: &Path) -> Vec<String> {
    let mut args = common_args(tools);
    let mut push = |values: &[&str]| args.extend(values.iter().map(|value| value.to_string()));
    push(&[
        "--newline",
        "--no-quiet",
        "--progress",
        "--no-mtime",
        "--windows-filenames",
        "--retries",
        "10",
        "--fragment-retries",
        "10",
        "--concurrent-fragments",
        "4",
        // When the site refuses a request, wait longer each time (2, 4, 8… up to 60 s)
        // before trying again, instead of insisting at once.
        "--retry-sleep",
        "http:exp=2:60",
        "--retry-sleep",
        "fragment:exp=2:60",
    ]);
    if request.playlist {
        // Short pauses between the videos of a list so the site does not take
        // SharkDown for a robot.
        push(&["--yes-playlist", "--sleep-requests", "1", "--sleep-interval", "3", "--max-sleep-interval", "8"]);
    } else {
        push(&["--no-playlist"]);
    }
    let template = if request.playlist {
        "%(playlist_title).80s/%(playlist_index)03d - %(title).150s.%(ext)s"
    } else {
        "%(title).150s.%(ext)s"
    };
    push(&["-P", &folder.display().to_string(), "-o", template]);

    match request.mode {
        Mode::Audio(format) => {
            push(&["-f", "ba/b", "-x", "--audio-format", format.code()]);
            if matches!(format, AudioFormat::Mp3 | AudioFormat::M4a) {
                push(&["--audio-quality", "0"]);
            }
            push(&["--embed-metadata"]);
            if request.playlist {
                // In a list, the album is the list (unless the site names one) and the
                // track number is the position in it. Only for lists: a single video has
                // no list, and these would read «NA».
                push(&[
                    "--parse-metadata",
                    "%(album,playlist_title)s:%(album)s",
                    "--parse-metadata",
                    "%(track_number,playlist_index)s:%(track_number)s",
                ]);
            }
            // WAV cannot hold a picture.
            if format != AudioFormat::Wav {
                push(&COVER_ARGS);
            }
        }
        Mode::Video { quality, container, h264 } => {
            // The quality is a preference in the sort, not a filter: yt-dlp's `res` is the
            // short side, so a vertical video at 1080×1920 counts as 1080p (filtering on
            // height would take its 480×854 version), and a video that only exists above
            // the chosen quality still downloads, at the closest one.
            let resolution = match quality {
                Quality::Best => "res".to_string(),
                Quality::UpTo(resolution) => format!("res:{resolution}"),
            };
            // The whole thumbnail goes in as the picture of the video.
            push(&["-f", "bv*+ba/b", "--embed-metadata", "--embed-thumbnail"]);
            if h264 {
                // Joined as MKV, then converted to MP4 with H.264 and AAC.
                push(&[
                    "--merge-output-format",
                    "mkv",
                    "--recode-video",
                    "mp4",
                    "--postprocessor-args",
                    "VideoConvertor:-c:v libx264 -crf 18 -preset veryfast -pix_fmt yuv420p -c:a aac -b:a 192k",
                    "-S",
                    &resolution,
                ]);
            } else if container == Container::Mkv {
                push(&["-S", &resolution, "--merge-output-format", "mkv"]);
            } else {
                push(&["-S", &format!("{resolution},vcodec:h264,acodec:aac"), "--merge-output-format", "mp4"]);
            }
        }
    }

    if let Some(clip) = &request.clip {
        push(&["--download-sections", &clip.section(), "--force-keyframes-at-cuts"]);
    }

    push(&[
        "--progress-template",
        &format!(
            "download:{PROGRESS_TAG}%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s"
        ),
        "--progress-template",
        &format!("postprocess:{POSTPROCESS_TAG}%(progress.postprocessor)s|%(progress.status)s"),
        "--print",
        &format!("after_move:{FILE_TAG}%(filepath)s"),
        "--",
        &request.url,
    ]);
    args
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn tools() -> Tools {
        Tools { ytdlp: PathBuf::from("yt-dlp"), deno: Some(PathBuf::from("/h/deno")), ffmpeg_dir: Some(PathBuf::from("/h")) }
    }

    fn video(quality: Quality) -> Mode {
        Mode::Video { quality, container: Container::Mp4, h264: false }
    }

    fn args(request: &Request) -> Vec<String> {
        download_args(request, &tools(), Path::new("/descargas"))
    }

    fn has(args: &[String], pair: [&str; 2]) -> bool {
        args.windows(2).any(|w| w[0] == pair[0] && w[1] == pair[1])
    }

    #[test]
    fn accepts_only_web_links() {
        assert!(is_web_link("https://www.youtube.com/watch?v=abc"));
        assert!(is_web_link("HTTP://example.com"));
        for bad in ["javascript:alert(1)", "file:///etc/passwd", "https://", "https:///x", "--exec=calc", "https://a.com/x y", "ftp://a.com", "https://a.com/\nx"] {
            assert!(!is_web_link(bad), "{bad}");
            assert!(Request::new(bad, video(Quality::Best), false, None).is_err());
        }
    }

    #[test]
    fn the_link_always_goes_last_after_a_double_dash() {
        let request = Request::new(" https://e.com/v ", video(Quality::UpTo(1080)), false, None).unwrap();
        let args = args(&request);
        assert_eq!(args[args.len() - 1], "https://e.com/v");
        assert_eq!(args[args.len() - 2], "--");
        assert!(args.contains(&"--no-playlist".to_string()));
        let info = info_args(&request.url, true, &tools());
        assert_eq!(info[info.len() - 2..], ["--".to_string(), request.url.clone()]);
        assert!(info.contains(&"--yes-playlist".to_string()));
    }

    #[test]
    fn never_uses_accounts_or_cookies() {
        let args = args(&Request::new("https://e.com/v", video(Quality::Best), false, None).unwrap());
        assert!(!args.iter().any(|a| a == "--cookies-from-browser" || a == "--cookies" || a == "--username"));
        assert!(args.contains(&"--no-cookies".to_string()) && args.contains(&"--ignore-config".to_string()));
    }

    #[test]
    fn passes_the_bundled_tools_and_utf8() {
        let args = args(&Request::new("https://e.com/v", video(Quality::Best), false, None).unwrap());
        assert!(has(&args, ["--js-runtimes", "deno:/h/deno"]));
        assert!(has(&args, ["--ffmpeg-location", "/h"]));
        assert!(has(&args, ["--encoding", "utf-8"]));
        assert!(has(&args, ["-P", "/descargas"]));
    }

    #[test]
    fn quality_filter_and_formats() {
        // The quality goes in the sort, measured on the short side (vertical videos too).
        let a = args(&Request::new("https://e.com/v", video(Quality::UpTo(1080)), false, None).unwrap());
        assert!(has(&a, ["-f", "bv*+ba/b"]));
        assert!(has(&a, ["-S", "res:1080,vcodec:h264,acodec:aac"]));
        assert!(has(&a, ["--merge-output-format", "mp4"]));
        assert!(!a.iter().any(|arg| arg.contains("height")));
        let best = args(&Request::new("https://e.com/v", video(Quality::Best), false, None).unwrap());
        assert!(has(&best, ["-S", "res,vcodec:h264,acodec:aac"]));
        let mkv = Mode::Video { quality: Quality::UpTo(720), container: Container::Mkv, h264: false };
        let a = args(&Request::new("https://e.com/v", mkv, false, None).unwrap());
        assert!(has(&a, ["-S", "res:720"]) && has(&a, ["--merge-output-format", "mkv"]));
        let h264 = Mode::Video { quality: Quality::UpTo(1440), container: Container::Mp4, h264: true };
        assert!(has(&args(&Request::new("https://e.com/v", h264, false, None).unwrap()), ["-S", "res:1440"]));
        assert!(Request::new("https://e.com/v", video(Quality::UpTo(999)), false, None).is_err());
    }

    #[test]
    fn convert_and_clip_add_their_options() {
        let mode = Mode::Video { quality: Quality::Best, container: Container::Mp4, h264: true };
        let clip = Clip::parse("0:10", "0:20").unwrap();
        let a = args(&Request::new("https://e.com/v", mode, false, clip).unwrap());
        assert!(has(&a, ["--recode-video", "mp4"]));
        assert!(has(&a, ["--download-sections", "*0:10-0:20"]));
        assert!(a.contains(&"--force-keyframes-at-cuts".to_string()));
    }

    #[test]
    fn audio_gets_a_square_cover_and_lists_fill_album_and_track() {
        let mp3 = args(&Request::new("https://e.com/v", Mode::Audio(AudioFormat::Mp3), false, None).unwrap());
        assert!(mp3.contains(&"--embed-thumbnail".to_string()) && has(&mp3, ["--convert-thumbnails", "jpg>png/jpg"]));
        assert!(mp3.iter().any(|arg| arg.starts_with("ThumbnailsConvertor+FFmpeg_o:-vf crop=")));
        assert!(!mp3.contains(&"--parse-metadata".to_string()), "a single video has no album from a list");
        let wav = args(&Request::new("https://e.com/v", Mode::Audio(AudioFormat::Wav), false, None).unwrap());
        assert!(!wav.contains(&"--embed-thumbnail".to_string()));
        let list = args(&Request::new("https://e.com/l", Mode::Audio(AudioFormat::Opus), true, None).unwrap());
        assert!(has(&list, ["--parse-metadata", "%(album,playlist_title)s:%(album)s"]));
        assert!(has(&list, ["--parse-metadata", "%(track_number,playlist_index)s:%(track_number)s"]));
    }

    #[test]
    fn video_keeps_the_whole_thumbnail() {
        let video = args(&Request::new("https://e.com/v", video(Quality::Best), false, None).unwrap());
        assert!(video.contains(&"--embed-thumbnail".to_string()) && video.contains(&"--embed-metadata".to_string()));
        assert!(!video.contains(&"--convert-thumbnails".to_string()), "no square cut for video");
    }

    #[test]
    fn audio_uses_extract_audio_with_the_chosen_format() {
        let a = args(&Request::new("https://e.com/v", Mode::Audio(AudioFormat::Mp3), false, None).unwrap());
        assert!(a.contains(&"-x".to_string()) && has(&a, ["--audio-format", "mp3"]) && has(&a, ["--audio-quality", "0"]));
        let wav = args(&Request::new("https://e.com/v", Mode::Audio(AudioFormat::Wav), false, None).unwrap());
        assert!(!wav.contains(&"--audio-quality".to_string()));
    }

    #[test]
    fn playlists_pause_between_videos_and_single_videos_do_not() {
        let list = args(&Request::new("https://e.com/l", video(Quality::Best), true, None).unwrap());
        assert!(list.contains(&"--yes-playlist".to_string()) && has(&list, ["--sleep-interval", "3"]) && has(&list, ["--max-sleep-interval", "8"]));
        let single = args(&Request::new("https://e.com/v", video(Quality::Best), false, None).unwrap());
        assert!(!single.contains(&"--sleep-interval".to_string()));
        assert!(has(&single, ["--retry-sleep", "http:exp=2:60"]));
    }

    #[test]
    fn labels() {
        crate::i18n::set_language(crate::i18n::Language::Spanish);
        assert_eq!(Request::new("https://e.com/v", video(Quality::UpTo(720)), false, None).unwrap().label(), "720p · MP4");
        assert_eq!(Request::new("https://e.com/v", Mode::Audio(AudioFormat::Opus), false, None).unwrap().label(), "Audio OPUS");
    }
}
