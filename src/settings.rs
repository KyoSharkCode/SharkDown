//! Preferences kept between sessions.
//!
//! Stored as `clave=valor` lines in `ajustes.txt` inside SharkDown's data folder,
//! like SharkTools does.

use std::path::{Path, PathBuf};

use crate::i18n::{self, Language};
use crate::paths;
use crate::request::{AudioFormat, Container, Quality, RESOLUTIONS};

/// Downloads that can run at the same time, at most.
pub const MAX_SIMULTANEOUS: usize = 3;
/// Downloads that run at the same time unless the user changes it.
pub const DEFAULT_SIMULTANEOUS: usize = 2;
/// Folders the user can keep at hand, at most.
pub const MAX_SAVED_FOLDERS: usize = 10;

/// The language the user chose for the interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LanguageChoice {
    /// The one of the system.
    #[default]
    Auto,
    Spanish,
    English,
}

impl LanguageChoice {
    pub fn language(self) -> Language {
        match self {
            LanguageChoice::Auto => i18n::system_language(),
            LanguageChoice::Spanish => Language::Spanish,
            LanguageChoice::English => Language::English,
        }
    }

    fn code(self) -> &'static str {
        match self {
            LanguageChoice::Auto => "auto",
            LanguageChoice::Spanish => "es",
            LanguageChoice::English => "en",
        }
    }
}

/// The download options last chosen, so SharkDown opens with them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub audio: bool,
    /// The preferred quality; a video that does not have it downloads at the best one.
    pub quality: Quality,
    pub container: Container,
    pub h264: bool,
    pub audio_format: AudioFormat,
}

impl Default for Options {
    fn default() -> Self {
        Options { audio: false, quality: Quality::Best, container: Container::Mp4, h264: false, audio_format: AudioFormat::Mp3 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub language: LanguageChoice,
    /// Where the downloads are saved. Always an absolute path.
    pub folder: PathBuf,
    /// Folders kept at hand to switch to, in the order they were saved (at most
    /// [`MAX_SAVED_FOLDERS`]). Absolute paths, without repeats.
    pub saved_folders: Vec<PathBuf>,
    /// Downloads that run at the same time, from 1 to [`MAX_SIMULTANEOUS`].
    pub simultaneous: usize,
    pub options: Options,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: LanguageChoice::Auto,
            folder: paths::default_download_dir(),
            saved_folders: Vec::new(),
            simultaneous: DEFAULT_SIMULTANEOUS,
            options: Options::default(),
        }
    }
}

impl Settings {
    pub fn to_text(&self) -> String {
        let options = &self.options;
        let mut text = format!(
            "idioma={}\ncarpeta={}\na_la_vez={}\nmodo={}\ncalidad={}\nformato={}\nh264={}\naudio={}\n",
            self.language.code(),
            self.folder.display(),
            self.simultaneous,
            if options.audio { "audio" } else { "video" },
            match options.quality {
                Quality::Best => "mejor".to_string(),
                Quality::UpTo(resolution) => resolution.to_string(),
            },
            match options.container {
                Container::Mp4 => "mp4",
                Container::Mkv => "mkv",
            },
            if options.h264 { "si" } else { "no" },
            options.audio_format.code(),
        );
        for folder in &self.saved_folders {
            text += &format!("carpeta_guardada={}\n", folder.display());
        }
        text
    }

    /// Keeps `folder` at hand, if it is valid, not kept yet and there is room.
    pub fn save_folder(&mut self, folder: &Path) -> bool {
        let Some(folder) = valid_folder(folder) else { return false };
        if self.saved_folders.contains(&folder) || self.saved_folders.len() >= MAX_SAVED_FOLDERS {
            return false;
        }
        self.saved_folders.push(folder);
        true
    }

    pub fn forget_folder(&mut self, folder: &Path) {
        self.saved_folders.retain(|saved| saved != folder);
    }

    /// Reads settings, ignoring lines and values it does not understand.
    pub fn from_text(text: &str) -> Settings {
        let mut settings = Settings::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            match key.trim() {
                "idioma" => {
                    settings.language = match value {
                        "es" => LanguageChoice::Spanish,
                        "en" => LanguageChoice::English,
                        _ => LanguageChoice::Auto,
                    }
                }
                "carpeta" => {
                    if let Some(folder) = valid_folder(Path::new(value)) {
                        settings.folder = folder;
                    }
                }
                "a_la_vez" => {
                    if let Some(count) = value.parse().ok().filter(|count| (1..=MAX_SIMULTANEOUS).contains(count)) {
                        settings.simultaneous = count;
                    }
                }
                "carpeta_guardada" => {
                    settings.save_folder(Path::new(value));
                }
                "modo" => settings.options.audio = value == "audio",
                "calidad" => {
                    settings.options.quality = match value.parse() {
                        Ok(resolution) if RESOLUTIONS.contains(&resolution) => Quality::UpTo(resolution),
                        _ => Quality::Best,
                    }
                }
                "formato" => settings.options.container = if value == "mkv" { Container::Mkv } else { Container::Mp4 },
                "h264" => settings.options.h264 = value == "si",
                "audio" => {
                    if let Some(format) = AudioFormat::ALL.into_iter().find(|format| format.code() == value) {
                        settings.options.audio_format = format;
                    }
                }
                _ => {}
            }
        }
        settings
    }

    pub fn load() -> Settings {
        paths::data_dir()
            .and_then(|dir| std::fs::read_to_string(dir.join("ajustes.txt")).ok())
            .map(|text| Settings::from_text(&text))
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let dir = paths::data_dir().ok_or_else(|| std::io::Error::other("sin carpeta de datos"))?;
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("ajustes.txt"), self.to_text())
    }
}

/// A folder the downloads can be sent to: an absolute path without line breaks.
pub fn valid_folder(folder: &Path) -> Option<PathBuf> {
    let text = folder.to_str()?;
    if text.trim().is_empty() || text.contains(['\n', '\r']) || !folder.is_absolute() {
        return None;
    }
    Some(folder.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn absolute(name: &str) -> PathBuf {
        std::env::temp_dir().join(name)
    }

    #[test]
    fn settings_survive_a_round_trip() {
        let settings = Settings {
            language: LanguageChoice::English,
            folder: absolute("Descargas de Kyo"),
            saved_folders: vec![absolute("Clips"), absolute("Música = audio")],
            simultaneous: 3,
            options: Options {
                audio: true,
                quality: Quality::UpTo(1440),
                container: Container::Mkv,
                h264: true,
                audio_format: AudioFormat::Opus,
            },
        };
        assert_eq!(Settings::from_text(&settings.to_text()), settings);
        assert_eq!(Settings::from_text(&Settings::default().to_text()), Settings::default());
    }

    #[test]
    fn unknown_options_fall_back_to_the_defaults() {
        let settings = Settings::from_text("modo=radio\ncalidad=999\nformato=avi\nh264=quizas\naudio=flac");
        assert_eq!(settings.options, Options::default());
    }

    #[test]
    fn saved_folders_are_absolute_unique_and_limited() {
        let mut settings = Settings::default();
        assert!(settings.save_folder(&absolute("A")));
        assert!(!settings.save_folder(&absolute("A")), "no repeats");
        assert!(!settings.save_folder(Path::new("relativa")));
        for i in 0..20 {
            settings.save_folder(&absolute(&format!("B{i}")));
        }
        assert_eq!(settings.saved_folders.len(), MAX_SAVED_FOLDERS);
        settings.forget_folder(&absolute("A"));
        assert!(!settings.saved_folders.contains(&absolute("A")));
        let read = Settings::from_text("carpeta_guardada=relativa\ncarpeta_guardada=");
        assert!(read.saved_folders.is_empty());
    }

    #[test]
    fn invalid_values_keep_the_defaults() {
        let settings = Settings::from_text("otra=1\na_la_vez=99\ncarpeta=relativa/ruta\nidioma=xx\nsin igual");
        assert_eq!(settings, Settings::default());
        assert_eq!(Settings::from_text("a_la_vez=0").simultaneous, DEFAULT_SIMULTANEOUS);
        assert_eq!(Settings::from_text("a_la_vez=1").simultaneous, 1);
    }

    #[test]
    fn the_default_is_two_at_a_time_and_at_most_three() {
        assert_eq!(Settings::default().simultaneous, 2);
        assert_eq!(Settings::from_text("a_la_vez=4").simultaneous, 2);
        assert!(Settings::default().folder.ends_with("SharkDown"));
    }
}
