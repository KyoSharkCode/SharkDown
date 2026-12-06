//! The queue of downloads: runs up to N at a time, follows their progress and
//! lets them be canceled, retried and removed.
//!
//! Every change calls the `on_change` callback (the interface repaints), always
//! outside the internal lock.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use crate::errors;
use crate::i18n::{tr, trf};
use crate::info::{self, Info};
use crate::job::{Job, Status};
use crate::process::{self, Process};
use crate::progress::{self, Event};
use crate::request::{self, Request};
use crate::settings::MAX_SIMULTANEOUS;
use crate::tools::Tools;

/// Longest wait for the information of a link.
pub const INFO_TIMEOUT: Duration = Duration::from_secs(60);
/// Characters of yt-dlp's error output kept to explain a failure.
const STDERR_TAIL: usize = 8000;

struct State {
    jobs: Vec<Job>,
    next_id: u64,
    simultaneous: usize,
    tools: Tools,
    processes: HashMap<u64, Arc<Process>>,
}

struct Shared {
    state: Mutex<State>,
    on_change: Box<dyn Fn() + Send + Sync>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        // A panic in a reader thread must not take the whole queue down.
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn changed(&self) {
        (self.on_change)();
    }
}

#[derive(Clone)]
pub struct Downloads {
    shared: Arc<Shared>,
}

impl Downloads {
    pub fn new(tools: Tools, simultaneous: usize, on_change: impl Fn() + Send + Sync + 'static) -> Downloads {
        let state = State { jobs: Vec::new(), next_id: 1, simultaneous: simultaneous.clamp(1, MAX_SIMULTANEOUS), tools, processes: HashMap::new() };
        Downloads { shared: Arc::new(Shared { state: Mutex::new(state), on_change: Box::new(on_change) }) }
    }

    /// Adds a download to the queue and starts it if there is room. Returns its id.
    pub fn add(&self, request: Request, folder: PathBuf, title: &str, thumbnail: Option<&str>) -> u64 {
        let id = {
            let mut state = self.shared.lock();
            let id = state.next_id;
            state.next_id += 1;
            state.jobs.push(Job::new(id, request, folder, title, thumbnail));
            id
        };
        self.shared.changed();
        pump(&self.shared);
        id
    }

    /// A copy of every download, oldest first.
    pub fn jobs(&self) -> Vec<Job> {
        self.shared.lock().jobs.clone()
    }

    pub fn job(&self, id: u64) -> Option<Job> {
        self.shared.lock().jobs.iter().find(|job| job.id == id).cloned()
    }

    /// Downloads queued or running.
    pub fn active(&self) -> usize {
        self.shared.lock().jobs.iter().filter(|job| !job.status.finished()).count()
    }

    pub fn cancel(&self, id: u64) -> bool {
        let process = {
            let mut state = self.shared.lock();
            let Some(job) = state.jobs.iter_mut().find(|job| job.id == id) else { return false };
            if job.status.finished() {
                return false;
            }
            job.cancel();
            state.processes.get(&id).cloned()
        };
        // The slot frees up when the process ends (see `run`).
        if let Some(process) = process {
            process.kill();
        }
        self.shared.changed();
        true
    }

    pub fn cancel_all(&self) {
        let ids: Vec<u64> = self.shared.lock().jobs.iter().filter(|job| !job.status.finished()).map(|job| job.id).collect();
        for id in ids {
            self.cancel(id);
        }
    }

    /// Puts a failed or canceled download back in the queue.
    pub fn retry(&self, id: u64) -> bool {
        {
            let mut state = self.shared.lock();
            let busy = state.processes.contains_key(&id);
            let Some(job) = state.jobs.iter_mut().find(|job| job.id == id) else { return false };
            if busy || !matches!(job.status, Status::Failed | Status::Canceled) {
                return false;
            }
            job.reset();
        }
        self.shared.changed();
        pump(&self.shared);
        true
    }

    /// Takes a finished download off the list (the files stay).
    pub fn remove(&self, id: u64) -> bool {
        {
            let mut state = self.shared.lock();
            if state.processes.contains_key(&id) {
                return false;
            }
            let before = state.jobs.len();
            state.jobs.retain(|job| job.id != id || !job.status.finished());
            if state.jobs.len() == before {
                return false;
            }
        }
        self.shared.changed();
        true
    }

    pub fn clear_finished(&self) {
        {
            let mut state = self.shared.lock();
            let State { jobs, processes, .. } = &mut *state;
            jobs.retain(|job| !job.status.finished() || processes.contains_key(&job.id));
        }
        self.shared.changed();
    }

    pub fn set_simultaneous(&self, count: usize) {
        self.shared.lock().simultaneous = count.clamp(1, MAX_SIMULTANEOUS);
        pump(&self.shared);
    }

    /// The tools for the next downloads (after updating yt-dlp).
    pub fn set_tools(&self, tools: Tools) {
        self.shared.lock().tools = tools;
    }
}

/// Starts queued downloads while there is room.
fn pump(shared: &Arc<Shared>) {
    let mut started = false;
    {
        let mut state = shared.lock();
        loop {
            let running = state.jobs.iter().filter(|job| job.status == Status::Running).count();
            if running >= state.simultaneous {
                break;
            }
            let Some(index) = state.jobs.iter().position(|job| job.status == Status::Queued) else { break };
            start(shared, &mut state, index);
            started = true;
        }
    }
    if started {
        shared.changed();
    }
}

fn start(shared: &Arc<Shared>, state: &mut State, index: usize) {
    let tools = state.tools.clone();
    let job = &mut state.jobs[index];
    let id = job.id;
    job.started();
    if let Err(error) = std::fs::create_dir_all(&job.folder) {
        job.fail(trf("No se pudo crear la carpeta de descargas: {}", "Could not create the downloads folder: {}", &[&error.to_string()]));
        return;
    }
    let args = request::download_args(&job.request, &tools, &job.folder);
    match Process::spawn(&tools.ytdlp, &args) {
        Ok((process, stdout, stderr)) => {
            let process = Arc::new(process);
            state.processes.insert(id, process.clone());
            let shared = shared.clone();
            std::thread::spawn(move || run(shared, id, process, stdout, stderr));
        }
        Err(error) => job.fail(trf(
            "No se pudo iniciar el motor de descargas: {}",
            "Could not start the download engine: {}",
            &[&error.to_string()],
        )),
    }
}

/// Lines of a stream as text, whatever the line ending and even with invalid UTF-8.
fn for_each_line(reader: impl Read, mut each: impl FnMut(&str)) {
    let mut reader = BufReader::new(reader);
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        match reader.read_until(b'\n', &mut bytes) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let text = String::from_utf8_lossy(&bytes);
                for line in text.split(['\r', '\n']).filter(|line| !line.trim().is_empty()) {
                    each(line);
                }
            }
        }
    }
}

fn apply(shared: &Shared, id: u64, event: Event) {
    {
        let mut state = shared.lock();
        let Some(job) = state.jobs.iter_mut().find(|job| job.id == id) else { return };
        job.apply(event);
    }
    shared.changed();
}

/// Follows one running download until its process ends.
fn run(shared: Arc<Shared>, id: u64, process: Arc<Process>, stdout: impl Read, stderr: impl Read + Send + 'static) {
    let errors_reader = {
        let shared = shared.clone();
        std::thread::spawn(move || {
            let mut tail = String::new();
            for_each_line(stderr, |line| {
                // Retries and their pauses are reported here too.
                if let Some(event @ Event::Sleep(_)) = progress::parse_line(line) {
                    apply(&shared, id, event);
                }
                tail.push_str(line);
                tail.push('\n');
                if tail.len() > STDERR_TAIL * 2 {
                    let cut = tail.len() - STDERR_TAIL;
                    let cut = (cut..tail.len()).find(|&i| tail.is_char_boundary(i)).unwrap_or(0);
                    tail.drain(..cut);
                }
            });
            tail
        })
    };
    for_each_line(stdout, |line| {
        if let Some(event) = progress::parse_line(line) {
            apply(&shared, id, event);
        }
    });
    let stderr = errors_reader.join().unwrap_or_default();
    let status = process.wait();
    {
        let mut state = shared.lock();
        state.processes.remove(&id);
        if let Some(job) = state.jobs.iter_mut().find(|job| job.id == id) {
            if job.status == Status::Running {
                match status {
                    Ok(status) if status.success() => job.finish(),
                    Ok(_) => job.fail(errors::friendly(&stderr)),
                    Err(error) => job.fail(error.to_string()),
                }
            }
        }
    }
    shared.changed();
    pump(&shared);
}

/// Reads what `url` holds (title, thumbnail, qualities) without downloading it.
pub fn fetch_info(tools: &Tools, url: &str, playlist: bool) -> Result<Info, String> {
    let url = url.trim();
    if !request::is_web_link(url) {
        return Err(tr("Pega un enlace que empiece por http:// o https://", "Paste a link that starts with http:// or https://").into());
    }
    let output = process::run(&tools.ytdlp, &request::info_args(url, playlist, tools), INFO_TIMEOUT).map_err(|error| {
        trf("No se pudo iniciar el motor de descargas: {}", "Could not start the download engine: {}", &[&error.to_string()])
    })?;
    match output.status {
        None => Err(tr("El sitio tardó demasiado en responder. Vuelve a intentarlo.", "The site took too long to answer. Try again.").into()),
        Some(status) if !status.success() => Err(errors::friendly(&output.stderr)),
        Some(_) => info::parse(&String::from_utf8_lossy(&output.stdout)),
    }
}

/// The version of the yt-dlp in use, such as «2026.12.06».
pub fn ytdlp_version(ytdlp: &Path) -> Option<String> {
    let output = process::run(ytdlp, &["--version".to_string()], Duration::from_secs(30)).ok()?;
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (output.status?.success() && !version.is_empty()).then_some(version)
}
