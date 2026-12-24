//! The queue with a pretend yt-dlp (`examples/mock_ytdlp.rs`): no internet needed.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use sharkdown::downloads::{self, Downloads};
use sharkdown::info::Info;
use sharkdown::job::{Job, Phase, Status};
use sharkdown::request::{AudioFormat, Container, Mode, Quality, Request};
use sharkdown::tools::Tools;

fn mock() -> PathBuf {
    // `cargo test` builds the examples into target/<profile>/examples. This test runs
    // from somewhere below target/<profile> (deps/ or, in newer versions of Cargo,
    // build/<package>/<hash>/out/), so look upwards for that folder.
    let name = format!("mock_ytdlp{}", std::env::consts::EXE_SUFFIX);
    let exe = std::env::current_exe().unwrap();
    let found = exe.ancestors().skip(1).map(|dir| dir.join("examples").join(&name)).find(|mock| mock.is_file());
    found.unwrap_or_else(|| panic!("no encuentro {name} sobre {} (cargo test compila los ejemplos)", exe.display()))
}

fn tools() -> Tools {
    Tools { ytdlp: mock(), deno: None, ffmpeg_dir: None }
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sharkdown-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn video() -> Mode {
    Mode::Video { quality: Quality::UpTo(1080), container: Container::Mp4, h264: false }
}

fn request(url: &str, mode: Mode, playlist: bool) -> Request {
    Request::new(url, mode, playlist, None).unwrap()
}

fn wait_for(downloads: &Downloads, id: u64, what: impl Fn(&Job) -> bool) -> Job {
    let start = Instant::now();
    loop {
        let job = downloads.job(id).expect("el trabajo existe");
        if what(&job) {
            return job;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "tiempo agotado; estado: {:?} {:?}", job.status, job.error);
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn reads_the_information_of_a_link() {
    let Info::Video { title, resolutions, .. } = downloads::fetch_info(&tools(), "https://example.com/watch?v=1", false).unwrap() else { panic!() };
    assert_eq!(title, "Tráiler de prueba ñ");
    assert_eq!(resolutions, [2160, 1080, 720]);
    let Info::Video { resolutions, .. } = downloads::fetch_info(&tools(), "https://example.com/shorts/1", false).unwrap() else { panic!() };
    assert_eq!(resolutions, [1080, 720, 480]);
    let Info::Playlist { count, .. } = downloads::fetch_info(&tools(), "https://example.com/playlist?list=1", true).unwrap() else { panic!() };
    assert_eq!(count, 3);
    let error = downloads::fetch_info(&tools(), "https://example.com/fail", false).unwrap_err();
    assert!(error.contains("no está disponible"), "{error}");
    assert!(downloads::fetch_info(&tools(), "file:///etc/passwd", false).is_err());
    assert_eq!(downloads::ytdlp_version(&mock()).as_deref(), Some("2099.01.01"));
}

#[test]
fn a_download_finishes_with_its_file_and_reports_progress() {
    let folder = temp("ok");
    let args_file = folder.join("argumentos.txt");
    std::env::set_var("SHARKDOWN_MOCK_ARGS", &args_file);
    let changes = Arc::new(AtomicUsize::new(0));
    let counter = changes.clone();
    let downloads = Downloads::new(tools(), 2, move || {
        counter.fetch_add(1, Ordering::Relaxed);
    });
    let id = downloads.add(request("https://example.com/watch?v=1", video(), false), folder.clone(), "", None);
    let midway = wait_for(&downloads, id, |job| job.status == Status::Done || (job.percent > 0.0 && job.percent < 100.0));
    let job = wait_for(&downloads, id, |job| job.status == Status::Done);
    assert!(midway.percent < 100.0 || midway.status == Status::Done);
    assert_eq!(job.percent, 100.0);
    assert_eq!(job.title, "Tráiler de prueba ñ");
    let file = job.file().expect("archivo final");
    assert!(file.exists() && file.starts_with(&folder));
    assert!(changes.load(Ordering::Relaxed) > 3);
    let args = std::fs::read_to_string(&args_file).unwrap_or_default();
    if !args.is_empty() {
        // Another test may have overwritten the file (a lookup of the same link, at the
        // same time): only check it when it holds this download's arguments.
        let download = args.lines().any(|a| a == "--progress-template");
        if download && args.lines().last() == Some("https://example.com/watch?v=1") {
            assert!(args.lines().any(|a| a == "--no-playlist"));
            assert!(args.lines().any(|a| Path::new(a) == folder));
        }
    }
}

#[test]
fn a_failure_shows_an_understandable_message() {
    let downloads = Downloads::new(tools(), 2, || {});
    let id = downloads.add(request("https://example.com/fail", video(), false), temp("fail"), "", None);
    let job = wait_for(&downloads, id, |job| job.status == Status::Failed);
    assert!(job.error.as_deref().unwrap().contains("robot"), "{:?}", job.error);
    // It can be retried.
    assert!(downloads.retry(id));
    wait_for(&downloads, id, |job| job.status == Status::Failed);
}

#[test]
fn a_playlist_brings_one_file_per_video() {
    let downloads = Downloads::new(tools(), 2, || {});
    let id = downloads.add(request("https://example.com/playlist?list=9", Mode::Audio(AudioFormat::Mp3), true), temp("lista"), "Lista", None);
    let job = wait_for(&downloads, id, |job| job.status == Status::Done);
    assert_eq!(job.files.len(), 2);
    assert_eq!(job.title, "Lista");
}

#[test]
fn a_long_pause_is_noticed_and_then_goes_on() {
    let downloads = Downloads::new(tools(), 2, || {});
    let id = downloads.add(request("https://example.com/pause", video(), false), temp("pausa"), "", None);
    let paused = wait_for(&downloads, id, |job| job.phase == Phase::Waiting || job.status.finished());
    assert_eq!(paused.phase, Phase::Waiting);
    assert!(paused.long_wait_notice().unwrap().contains("42"));
    let done = wait_for(&downloads, id, |job| job.status == Status::Done);
    assert!(done.long_wait_notice().is_none());
}

#[test]
fn downloads_can_be_canceled_and_removed() {
    let downloads = Downloads::new(tools(), 1, || {});
    let folder = temp("cancelar");
    let slow = downloads.add(request("https://example.com/slow", video(), false), folder.clone(), "", None);
    // Only one at a time: the second one waits in the queue.
    let queued = downloads.add(request("https://example.com/slow?2", video(), false), folder.clone(), "", None);
    wait_for(&downloads, slow, |job| job.status == Status::Running && job.percent > 0.0);
    assert_eq!(downloads.job(queued).unwrap().status, Status::Queued);
    assert!(downloads.cancel(queued));
    assert!(downloads.cancel(slow));
    assert_eq!(downloads.job(slow).unwrap().status, Status::Canceled);
    // A running download cannot be removed until its process has ended.
    let start = Instant::now();
    while !downloads.remove(slow) {
        assert!(start.elapsed() < Duration::from_secs(10), "el proceso no terminó");
        std::thread::sleep(Duration::from_millis(20));
    }
    downloads.clear_finished();
    assert!(downloads.jobs().is_empty());
    assert_eq!(downloads.active(), 0);
}

#[test]
fn runs_at_most_the_chosen_number_at_once() {
    let downloads = Downloads::new(tools(), 2, || {});
    let folder = temp("a-la-vez");
    let ids: Vec<u64> = (0..4).map(|i| downloads.add(request(&format!("https://example.com/slow?{i}"), video(), false), folder.clone(), "", None)).collect();
    std::thread::sleep(Duration::from_millis(300));
    let running = downloads.jobs().iter().filter(|job| job.status == Status::Running).count();
    assert_eq!(running, 2);
    downloads.set_simultaneous(3);
    let running = downloads.jobs().iter().filter(|job| job.status == Status::Running).count();
    assert_eq!(running, 3);
    downloads.cancel_all();
    for id in ids {
        wait_for(&downloads, id, |job| job.status == Status::Canceled);
    }
}

#[test]
fn a_missing_engine_fails_clearly() {
    let tools = Tools { ytdlp: PathBuf::from("/no/existe/yt-dlp"), deno: None, ffmpeg_dir: None };
    let downloads = Downloads::new(tools, 2, || {});
    let id = downloads.add(request("https://example.com/v", video(), false), temp("sin-motor"), "", None);
    let job = wait_for(&downloads, id, |job| job.status == Status::Failed);
    assert!(job.error.unwrap().contains("motor"));
}

#[test]
fn the_engine_works_in_a_folder_it_can_write_to() {
    // yt-dlp writes test files to its working folder; SharkDown's own one can be
    // C:\Windows\System32, so the engine always starts in the user's temporary folder.
    let folder = temp("directorio");
    let note = folder.join("directorio.txt");
    std::env::set_var("SHARKDOWN_MOCK_DIRECTORIO", &note);
    assert!(downloads::ytdlp_version(&mock()).is_some());
    std::env::remove_var("SHARKDOWN_MOCK_DIRECTORIO");
    let started_in = std::fs::read_to_string(&note).unwrap();
    assert_eq!(std::path::Path::new(&started_in), sharkdown::process::work_dir());
    assert!(sharkdown::process::work_dir().starts_with(std::env::temp_dir()));
}
