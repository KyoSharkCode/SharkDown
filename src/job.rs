//! One download: its state and how yt-dlp's events move it forward.

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::i18n::{tr, trf};
use crate::progress::Event;
use crate::request::Request;

/// A pause longer than this many seconds is shown to the user with a notice.
pub const LONG_WAIT_SECONDS: f64 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Queued,
    Running,
    Done,
    Failed,
    Canceled,
}

impl Status {
    pub fn finished(self) -> bool {
        matches!(self, Status::Done | Status::Failed | Status::Canceled)
    }
}

/// What the download is doing, for the line under its title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Queued,
    Connecting,
    Downloading,
    Merging,
    ExtractingAudio,
    Converting,
    Processing,
    /// A pause asked by SharkDown between videos or by the site before going on.
    Waiting,
    Done,
    Failed,
    Canceled,
}

/// A pause in progress.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wait {
    pub seconds: f64,
    pub since: Instant,
}

impl Wait {
    /// Seconds still to wait.
    pub fn remaining(&self) -> f64 {
        (self.seconds - self.since.elapsed().as_secs_f64()).max(0.0)
    }

    /// The pause is long enough to tell the user about it.
    pub fn is_long(&self) -> bool {
        self.seconds > LONG_WAIT_SECONDS
    }
}

#[derive(Clone, Debug)]
pub struct Job {
    pub id: u64,
    pub request: Request,
    /// Where the files go.
    pub folder: PathBuf,
    pub title: String,
    pub thumbnail: Option<String>,
    pub status: Status,
    pub phase: Phase,
    /// From 0 to 100, for the whole job (every video of a playlist).
    pub percent: f32,
    /// Bytes per second.
    pub speed: Option<f64>,
    /// Seconds left for the file being downloaded.
    pub eta: Option<f64>,
    pub wait: Option<Wait>,
    /// Finished files, in order.
    pub files: Vec<PathBuf>,
    pub error: Option<String>,
    /// Playlist item being downloaded and how many there are.
    item: (u32, u32),
    /// Part of the item being downloaded (video, then audio) and how many there are.
    stream: (u32, u32),
    /// Fraction of the current part.
    fraction: f64,
}

impl Job {
    pub fn new(id: u64, request: Request, folder: PathBuf, title: &str, thumbnail: Option<&str>) -> Job {
        let title: String = title.trim().chars().take(200).collect();
        Job {
            id,
            title: if title.is_empty() { request.url.clone() } else { title },
            thumbnail: thumbnail.filter(|url| url.starts_with("https://")).map(String::from),
            request,
            folder,
            status: Status::Queued,
            phase: Phase::Queued,
            percent: 0.0,
            speed: None,
            eta: None,
            wait: None,
            files: Vec::new(),
            error: None,
            item: (1, 1),
            stream: (1, 1),
            fraction: 0.0,
        }
    }

    /// The last finished file.
    pub fn file(&self) -> Option<&Path> {
        self.files.last().map(PathBuf::as_path)
    }

    /// Back to the queue, as new (retrying a failed or canceled download).
    pub fn reset(&mut self) {
        *self = Job::new(self.id, self.request.clone(), self.folder.clone(), &self.title, self.thumbnail.as_deref());
    }

    pub fn started(&mut self) {
        self.status = Status::Running;
        self.phase = Phase::Connecting;
    }

    pub fn finish(&mut self) {
        self.status = Status::Done;
        self.phase = Phase::Done;
        self.percent = 100.0;
        self.clear_live();
    }

    pub fn fail(&mut self, message: String) {
        self.status = Status::Failed;
        self.phase = Phase::Failed;
        self.error = Some(message);
        self.clear_live();
    }

    pub fn cancel(&mut self) {
        self.status = Status::Canceled;
        self.phase = Phase::Canceled;
        self.clear_live();
    }

    fn clear_live(&mut self) {
        self.speed = None;
        self.eta = None;
        self.wait = None;
    }

    /// Moves the job forward with something yt-dlp printed.
    pub fn apply(&mut self, event: Event) {
        if self.status != Status::Running {
            return;
        }
        match event {
            Event::Progress { downloaded, total, speed, eta } => {
                self.wait = None;
                self.fraction = match (downloaded, total) {
                    (Some(done), Some(total)) if total > 0.0 => (done / total).clamp(0.0, 1.0),
                    _ => self.fraction,
                };
                self.speed = speed;
                self.eta = eta;
                self.phase = Phase::Downloading;
                self.recalc();
            }
            Event::PostProcess(name) => {
                self.clear_live();
                self.phase = if name.contains("Merger") {
                    Phase::Merging
                } else if name.contains("ExtractAudio") {
                    Phase::ExtractingAudio
                } else if name.contains("VideoConvertor") || name.contains("Recode") {
                    Phase::Converting
                } else {
                    Phase::Processing
                };
            }
            Event::File(file) => self.files.push(file),
            Event::Item { index, count } => {
                self.item = (index.max(1), count.max(1));
                self.stream = (1, 1);
                self.fraction = 0.0;
                self.recalc();
            }
            Event::Formats(count) => self.stream = (1, count.max(1)),
            Event::Destination(file) => {
                self.wait = None;
                // The next part of the same video (the audio after the video).
                if self.fraction >= 0.99 && self.stream.0 < self.stream.1 {
                    self.stream.0 += 1;
                    self.fraction = 0.0;
                }
                if self.title == self.request.url && !self.request.playlist {
                    self.title = title_from_file(&file);
                }
            }
            Event::Sleep(seconds) => {
                self.speed = None;
                self.eta = None;
                self.phase = Phase::Waiting;
                self.wait = Some(Wait { seconds, since: Instant::now() });
            }
        }
    }

    fn recalc(&mut self) {
        let (part, parts) = (self.stream.0 as f64, self.stream.1 as f64);
        let (item, items) = (self.item.0 as f64, self.item.1 as f64);
        let within = ((part - 1.0) + self.fraction) / parts;
        let overall = ((item - 1.0) + within) / items * 100.0;
        // Never backwards: a new part starting at 0 does not undo what is done.
        self.percent = self.percent.max(((overall * 10.0).round() / 10.0).clamp(0.0, 100.0) as f32);
    }

    /// The line under the title: what the download is doing now.
    pub fn phase_text(&self) -> String {
        match self.phase {
            Phase::Queued => tr("En cola", "Queued").into(),
            Phase::Connecting => tr("Conectando…", "Connecting…").into(),
            Phase::Downloading => {
                let mut text = String::from(tr("Descargando", "Downloading"));
                if self.stream.1 > 1 {
                    text += &format!(" ({}/{})", self.stream.0, self.stream.1);
                }
                if self.item.1 > 1 {
                    text += &trf(" · video {} de {}", " · video {} of {}", &[&self.item.0.to_string(), &self.item.1.to_string()]);
                }
                text
            }
            Phase::Merging => tr("Uniendo audio y video…", "Joining audio and video…").into(),
            Phase::ExtractingAudio => tr("Extrayendo el audio…", "Extracting the audio…").into(),
            Phase::Converting => tr("Convirtiendo a MP4 (H.264)…", "Converting to MP4 (H.264)…").into(),
            Phase::Processing => tr("Procesando…", "Processing…").into(),
            Phase::Waiting => {
                let seconds = self.wait.map_or(0.0, |wait| wait.remaining()).ceil().to_string();
                trf("Pausa: sigue en {} s", "Paused: resumes in {} s", &[&seconds])
            }
            Phase::Done => tr("Listo", "Done").into(),
            Phase::Failed => tr("Error", "Error").into(),
            Phase::Canceled => tr("Cancelada", "Canceled").into(),
        }
    }

    /// The notice for a long pause (more than [`LONG_WAIT_SECONDS`]), if there is one.
    pub fn long_wait_notice(&self) -> Option<String> {
        let wait = self.wait.filter(|wait| wait.is_long())?;
        let seconds = (wait.seconds.round() as u64).to_string();
        Some(trf(
            "El sitio pidió una pausa de {} s antes de seguir. SharkDown espera solo y continúa después; no hace falta hacer nada.",
            "The site asked for a {} s pause before going on. SharkDown waits and then carries on by itself; there is nothing to do.",
            &[&seconds],
        ))
    }
}

/// «C:\x\Trailer.f399.mp4» → «Trailer».
fn title_from_file(file: &str) -> String {
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let name = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    // Separate parts carry the format number: «Trailer.f399».
    match name.rsplit_once('.') {
        Some((stem, format)) if format.len() > 1 && format.starts_with('f') && format[1..].bytes().all(|b| b.is_ascii_digit()) => stem.to_string(),
        _ => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::{Mode, Quality};

    fn job(playlist: bool) -> Job {
        let mode = Mode::Video { quality: Quality::Best, container: crate::request::Container::Mp4, h264: false };
        let request = Request::new("https://e.com/v", mode, playlist, None).unwrap();
        let mut job = Job::new(1, request, PathBuf::from("/d"), "", None);
        job.started();
        job
    }

    fn progress(done: f64, total: f64) -> Event {
        Event::Progress { downloaded: Some(done), total: Some(total), speed: Some(1e6), eta: Some(3.0) }
    }

    #[test]
    fn video_and_audio_parts_add_up() {
        let mut job = job(false);
        job.apply(Event::Formats(2));
        job.apply(Event::Destination("/d/Trailer de prueba.f399.mp4".into()));
        assert_eq!(job.title, "Trailer de prueba");
        job.apply(progress(50.0, 100.0));
        assert_eq!(job.percent, 25.0);
        job.apply(progress(100.0, 100.0));
        job.apply(Event::Destination("/d/Trailer de prueba.f251.webm".into()));
        job.apply(progress(0.0, 100.0));
        assert_eq!(job.percent, 50.0);
        job.apply(progress(50.0, 100.0));
        assert_eq!(job.percent, 75.0);
        assert_eq!(job.phase, Phase::Downloading);
        job.apply(Event::PostProcess("Merger".into()));
        assert_eq!(job.phase, Phase::Merging);
        assert_eq!(job.speed, None);
    }

    #[test]
    fn playlist_items_add_up() {
        let mut job = job(true);
        job.apply(Event::Item { index: 2, count: 4 });
        job.apply(progress(50.0, 100.0));
        assert_eq!(job.percent, 37.5);
        job.apply(Event::File(PathBuf::from("/d/Lista/002 - Uno.mp4")));
        assert_eq!(job.file(), Some(Path::new("/d/Lista/002 - Uno.mp4")));
        // The title of a playlist is not replaced by a file name.
        job.apply(Event::Destination("/d/Lista/003 - Dos.mp4".into()));
        assert_eq!(job.title, "https://e.com/v");
    }

    #[test]
    fn a_long_pause_brings_a_notice_and_a_short_one_does_not() {
        let mut job = job(true);
        job.apply(Event::Sleep(5.0));
        assert_eq!(job.phase, Phase::Waiting);
        assert!(job.long_wait_notice().is_none());
        job.apply(Event::Sleep(42.0));
        assert!(job.long_wait_notice().unwrap().contains("42"));
        job.apply(progress(10.0, 100.0));
        assert!(job.wait.is_none() && job.long_wait_notice().is_none());
        assert!(!Wait { seconds: 30.0, since: Instant::now() }.is_long());
    }

    #[test]
    fn finished_jobs_ignore_late_events_and_can_be_reset() {
        let mut job = job(false);
        job.apply(progress(40.0, 100.0));
        job.cancel();
        job.apply(progress(90.0, 100.0));
        assert_eq!(job.percent, 40.0);
        assert!(job.status.finished());
        job.reset();
        assert_eq!((job.status, job.percent), (Status::Queued, 0.0));
    }

    #[test]
    fn titles_from_file_names() {
        assert_eq!(title_from_file("C:\\x\\Hola.mundo.mp4"), "Hola.mundo");
        assert_eq!(title_from_file("/x/Video.f137.mp4"), "Video");
        assert_eq!(title_from_file("Sin extension"), "Sin extension");
    }
}
