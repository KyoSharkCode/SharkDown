//! Where yt-dlp, Deno and ffmpeg are.
//!
//! The installer puts the three in the `herramientas` folder next to
//! `SharkDown.exe`. yt-dlp has to keep up with the changes of the sites, so its
//! newer copies go to SharkDown's data folder (writable even when SharkDown is
//! installed for every user); when there is one, it is used instead.

use std::path::{Path, PathBuf};

use crate::paths;

/// Points SharkDown to another folder with the tools (tests and development).
pub const TOOLS_DIR_VAR: &str = "SHARKDOWN_HERRAMIENTAS";
/// Name of the tools folder, next to the executable and in the data folder.
pub const TOOLS_DIR: &str = "herramientas";

const EXE: &str = std::env::consts::EXE_SUFFIX;

#[derive(Clone, Debug, PartialEq)]
pub struct Tools {
    pub ytdlp: PathBuf,
    /// JavaScript engine that YouTube requires; `None` lets yt-dlp look for one.
    pub deno: Option<PathBuf>,
    /// Folder with `ffmpeg` and `ffprobe`; `None` lets yt-dlp look for them.
    pub ffmpeg_dir: Option<PathBuf>,
}

/// What is missing for SharkDown to work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    Ytdlp,
    Deno,
    Ffmpeg,
}

fn exists(file: &Path) -> bool {
    file.metadata().is_ok_and(|meta| meta.is_file() && meta.len() > 0)
}

/// The tools folder installed with SharkDown.
pub fn bundled_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(TOOLS_DIR_VAR).filter(|dir| !dir.is_empty()) {
        // Absolute: yt-dlp runs in another working folder (see `process::work_dir`).
        let dir = PathBuf::from(dir);
        return Some(std::path::absolute(&dir).unwrap_or(dir));
    }
    Some(std::env::current_exe().ok()?.parent()?.join(TOOLS_DIR))
}

/// Where SharkDown keeps the yt-dlp it updated itself.
pub fn updated_ytdlp() -> Option<PathBuf> {
    Some(paths::data_dir()?.join(TOOLS_DIR).join(format!("yt-dlp{EXE}")))
}

impl Tools {
    /// The tools SharkDown uses now.
    pub fn locate() -> Tools {
        let bundled = bundled_dir().unwrap_or_default();
        Tools::in_folders(&bundled, updated_ytdlp().as_deref())
    }

    /// The tools in `bundled`, with `updated` as the preferred yt-dlp when it exists.
    pub fn in_folders(bundled: &Path, updated: Option<&Path>) -> Tools {
        let ytdlp = updated.filter(|file| exists(file)).map(Path::to_path_buf).unwrap_or_else(|| bundled.join(format!("yt-dlp{EXE}")));
        Tools { ytdlp, deno: Some(bundled.join(format!("deno{EXE}"))), ffmpeg_dir: Some(bundled.to_path_buf()) }
    }

    /// What is not where it should be. Empty when SharkDown can download.
    pub fn missing(&self) -> Vec<Missing> {
        let mut missing = Vec::new();
        if !exists(&self.ytdlp) {
            missing.push(Missing::Ytdlp);
        }
        if self.deno.as_ref().is_some_and(|deno| !exists(deno)) {
            missing.push(Missing::Deno);
        }
        if let Some(dir) = &self.ffmpeg_dir {
            if !exists(&dir.join(format!("ffmpeg{EXE}"))) || !exists(&dir.join(format!("ffprobe{EXE}"))) {
                missing.push(Missing::Ffmpeg);
            }
        }
        missing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sharkdown-tools-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn finds_what_is_missing() {
        let dir = temp("missing");
        let tools = Tools::in_folders(&dir, None);
        assert_eq!(tools.missing(), [Missing::Ytdlp, Missing::Deno, Missing::Ffmpeg]);
        for name in ["yt-dlp", "deno", "ffmpeg"] {
            std::fs::write(dir.join(format!("{name}{EXE}")), "x").unwrap();
        }
        assert_eq!(tools.missing(), [Missing::Ffmpeg]);
        std::fs::write(dir.join(format!("ffprobe{EXE}")), "x").unwrap();
        assert!(tools.missing().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn prefers_the_updated_ytdlp_when_it_exists() {
        let dir = temp("updated");
        let updated = dir.join("nuevo").join(format!("yt-dlp{EXE}"));
        assert_eq!(Tools::in_folders(&dir, Some(&updated)).ytdlp, dir.join(format!("yt-dlp{EXE}")));
        std::fs::create_dir_all(updated.parent().unwrap()).unwrap();
        std::fs::write(&updated, "x").unwrap();
        assert_eq!(Tools::in_folders(&dir, Some(&updated)).ytdlp, updated);
        let _ = std::fs::remove_dir_all(dir);
    }
}
