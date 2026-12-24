//! Starting yt-dlp and stopping it with everything it started.
//!
//! On Windows each process goes into its own job object: canceling ends yt-dlp
//! together with the ffmpeg it launched, and if SharkDown closes, Windows ends
//! them too. No console window opens.

use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The folder the programs SharkDown starts work in: one of the user's own, where
/// they can always write. yt-dlp leaves files in its working folder (it tries some
/// YouTube formats by writing a little of them to a temporary file there), and the
/// folder SharkDown itself was started in can be one nobody may write to, such as
/// `C:\Windows\System32` or `C:\Program Files\SharkDown`.
pub fn work_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("SharkDown");
    match std::fs::create_dir_all(&dir) {
        Ok(()) => dir,
        Err(_) => std::env::temp_dir(),
    }
}

/// A running program.
pub struct Process {
    child: Mutex<Child>,
    #[cfg(windows)]
    job: Option<win::JobObject>,
}

/// The output of a program run to the end.
pub struct Output {
    /// `None` when it took too long and was stopped.
    pub status: Option<ExitStatus>,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

impl Process {
    /// Starts `program` with `args`, with its output piped.
    pub fn spawn(program: &Path, args: &[String]) -> io::Result<(Process, ChildStdout, ChildStderr)> {
        // Absolute, as it is looked up from the new working folder.
        let program = std::path::absolute(program).unwrap_or_else(|_| program.to_path_buf());
        let mut command = Command::new(program);
        command.args(args).current_dir(work_dir()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command.spawn()?;
        let stdout = child.stdout.take().ok_or_else(|| io::Error::other("sin salida"))?;
        let stderr = child.stderr.take().ok_or_else(|| io::Error::other("sin salida de errores"))?;
        #[cfg(windows)]
        let job = win::JobObject::for_child(&child);
        let process = Process {
            child: Mutex::new(child),
            #[cfg(windows)]
            job,
        };
        Ok((process, stdout, stderr))
    }

    /// Ends the program and whatever it started.
    pub fn kill(&self) {
        #[cfg(windows)]
        if let Some(job) = &self.job {
            job.terminate();
            return;
        }
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
        }
    }

    pub fn try_wait(&self) -> io::Result<Option<ExitStatus>> {
        self.child.lock().map_err(|_| io::Error::other("proceso envenenado"))?.try_wait()
    }

    /// Waits for the end, checking now and then so [`Process::kill`] can step in.
    pub fn wait(&self) -> io::Result<ExitStatus> {
        loop {
            if let Some(status) = self.try_wait()? {
                return Ok(status);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// Runs `program` to the end, or stops it after `timeout`.
pub fn run(program: &Path, args: &[String], timeout: Duration) -> io::Result<Output> {
    let (process, mut stdout, mut stderr) = Process::spawn(program, args)?;
    let out = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.read_to_end(&mut bytes);
        bytes
    });
    let err = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        if let Some(status) = process.try_wait()? {
            break Some(status);
        }
        if Instant::now() >= deadline {
            process.kill();
            let _ = process.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let stdout = out.join().unwrap_or_default();
    let stderr = err.join().unwrap_or_default();
    Ok(Output { status, stdout, stderr })
}

#[cfg(windows)]
mod win {
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    /// A Windows job object that ends its processes when it is closed.
    pub struct JobObject(HANDLE);

    // SAFETY: a job handle can be used from any thread.
    unsafe impl Send for JobObject {}
    unsafe impl Sync for JobObject {}

    impl JobObject {
        pub fn for_child(child: &Child) -> Option<JobObject> {
            // SAFETY: no security attributes and no name: a new anonymous job.
            let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if handle.is_null() {
                return None;
            }
            let job = JobObject(handle);
            // SAFETY: an all-zero structure is a valid «no limits» value.
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            // SAFETY: the pointer and size describe `limits`, which outlives the call.
            let set = unsafe {
                SetInformationJobObject(
                    job.0,
                    JobObjectExtendedLimitInformation,
                    &limits as *const _ as *const core::ffi::c_void,
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            };
            // SAFETY: both handles are valid; the child's lives as long as `child`.
            let assigned = unsafe { AssignProcessToJobObject(job.0, child.as_raw_handle() as HANDLE) };
            (set != 0 && assigned != 0).then_some(job)
        }

        pub fn terminate(&self) {
            // SAFETY: the handle is valid until drop.
            unsafe { TerminateJobObject(self.0, 1) };
        }
    }

    impl Drop for JobObject {
        fn drop(&mut self) {
            // SAFETY: the handle is owned and closed once. Closing it ends whatever is
            // still running inside (KILL_ON_JOB_CLOSE).
            unsafe { CloseHandle(self.0) };
        }
    }
}
