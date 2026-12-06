//! What SharkDown asks of the system beyond its window: a single running copy,
//! choosing a folder, showing files in the file explorer and reading the
//! clipboard.
//!
//! Away from Windows the first two do little, so the rest of the program does
//! not need to know where it runs.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Set when a second copy of SharkDown asks this one to show its window. The
/// interface reads and clears it on its next frame.
#[derive(Default)]
pub struct Signals {
    pub show: AtomicBool,
}

impl Signals {
    pub fn take(flag: &AtomicBool) -> bool {
        flag.swap(false, Ordering::Relaxed)
    }
}

/// The text in the clipboard, if there is any.
pub fn clipboard_text() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}

/// Opens `folder` in the file explorer.
pub fn open_folder(folder: &Path) {
    let program = if cfg!(windows) { "explorer" } else { "xdg-open" };
    let _ = Command::new(program).arg(folder).spawn();
}

#[cfg(windows)]
mod imp {
    use super::*;
    use eframe::egui;
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
    use windows_sys::Win32::System::Threading::{
        CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE, INFINITE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    const MUTEX: &str = "Local\\KyoSumiVT.SharkDown.Instancia";
    const SHOW_EVENT: &str = "Local\\KyoSumiVT.SharkDown.Mostrar";

    /// Kept for as long as SharkDown runs: it is what a second copy finds.
    pub struct Instance {
        _mutex: HANDLE,
        show_event: HANDLE,
    }

    /// `None` when SharkDown is already running. In that case the running copy
    /// has been asked to show its window.
    pub fn single_instance() -> Option<Instance> {
        // SAFETY: plain Win32 calls with valid, NUL-terminated names.
        unsafe {
            let mutex = CreateMutexW(std::ptr::null(), 0, wide(MUTEX).as_ptr());
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let event = OpenEventW(EVENT_MODIFY_STATE, 0, wide(SHOW_EVENT).as_ptr());
                if !event.is_null() {
                    // Let the running copy take the foreground.
                    AllowSetForegroundWindow(ASFW_ANY);
                    SetEvent(event);
                }
                return None;
            }
            let show_event = CreateEventW(std::ptr::null(), 0, 0, wide(SHOW_EVENT).as_ptr());
            Some(Instance { _mutex: mutex, show_event })
        }
    }

    impl Instance {
        /// Listens for other copies asking this one to show its window.
        pub fn listen(&self, signals: Arc<Signals>, ctx: egui::Context) {
            if self.show_event.is_null() {
                return;
            }
            let event = self.show_event as usize;
            std::thread::spawn(move || loop {
                // SAFETY: the event handle lives as long as the process.
                if unsafe { WaitForSingleObject(event as HANDLE, INFINITE) } != 0 {
                    break;
                }
                signals.show.store(true, Ordering::Relaxed);
                ctx.request_repaint();
            });
        }
    }

    /// Asks for a folder with the dialog of Windows, starting at `start`.
    pub fn pick_folder(start: &Path, title: &str) -> Option<PathBuf> {
        rfd::FileDialog::new().set_title(title).set_directory(start).pick_folder()
    }

    /// Opens the file explorer with `file` selected.
    pub fn reveal(file: &Path) {
        use std::os::windows::process::CommandExt;
        // Explorer wants the quotes around the path and not around the whole argument.
        let _ = Command::new("explorer").raw_arg(format!("/select,\"{}\"", file.display())).spawn();
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    use eframe::egui;

    pub struct Instance;

    pub fn single_instance() -> Option<Instance> {
        Some(Instance)
    }

    impl Instance {
        pub fn listen(&self, _signals: Arc<Signals>, _ctx: egui::Context) {}
    }

    /// There is no folder dialog away from Windows; the folder is changed in `ajustes.txt`.
    pub fn pick_folder(_start: &Path, _title: &str) -> Option<PathBuf> {
        None
    }

    pub fn reveal(file: &Path) {
        if let Some(folder) = file.parent() {
            open_folder(folder);
        }
    }
}

pub use imp::{pick_folder, reveal, single_instance, Instance};
