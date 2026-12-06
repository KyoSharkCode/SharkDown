//! SharkDown: downloads video and audio from a link. This crate holds everything
//! that does not draw: what is asked of yt-dlp, reading its progress, the queue of
//! downloads and the settings. The interface lives in the executable.

pub mod clip;
pub mod downloads;
pub mod errors;
pub mod i18n;
pub mod info;
pub mod job;
pub mod net;
pub mod paths;
pub mod process;
pub mod progress;
pub mod request;
pub mod settings;
pub mod tools;
pub mod update;
pub mod version;
