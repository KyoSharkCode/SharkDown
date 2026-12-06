//! The folders SharkDown uses.
//!
//! Its own data (settings, the updated copy of yt-dlp) lives in
//! `%APPDATA%\KyoSumiVT\SharkDown`, like the rest of the Shark applications. The
//! downloads go by default to `Videos\SharkDown`.

use std::path::PathBuf;

/// Points SharkDown's data folder somewhere else (tests and trying things out).
pub const DATA_DIR_VAR: &str = "SHARKDOWN_DATOS";

/// SharkDown's data folder. It is not created here.
pub fn data_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(DATA_DIR_VAR).filter(|dir| !dir.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
            .or_else(|| home().map(|home| home.join(".config")))
    };
    Some(base?.join("KyoSumiVT").join("SharkDown"))
}

fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// The user's Videos folder (the real one on Windows, even if it was moved).
pub fn videos_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    if let Some(dir) = known_videos_folder() {
        return Some(dir);
    }
    home().map(|home| home.join("Videos"))
}

/// Where downloads go until the user picks another folder.
pub fn default_download_dir() -> PathBuf {
    videos_dir().unwrap_or_else(std::env::temp_dir).join("SharkDown")
}

#[cfg(windows)]
fn known_videos_folder() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Videos, SHGetKnownFolderPath};

    let mut raw: windows_sys::core::PWSTR = std::ptr::null_mut();
    // SAFETY: the known-folder id is a constant; on success Windows hands over a
    // null-terminated string that is freed below with CoTaskMemFree.
    let result = unsafe { SHGetKnownFolderPath(&FOLDERID_Videos, 0, std::ptr::null_mut(), &mut raw) };
    if raw.is_null() {
        return None;
    }
    let path = if result == 0 {
        // SAFETY: `raw` is a valid null-terminated wide string (see above).
        let len = unsafe { (0..).take_while(|&i| *raw.add(i) != 0).count() };
        // SAFETY: the `len` characters before the terminator are readable.
        let wide = unsafe { std::slice::from_raw_parts(raw, len) };
        Some(PathBuf::from(std::ffi::OsString::from_wide(wide)))
    } else {
        None
    };
    // SAFETY: the string was allocated by SHGetKnownFolderPath.
    unsafe { CoTaskMemFree(raw as *const _) };
    path
}
