//! Preferences kept between sessions.
//!
//! Stored as `clave=valor` lines in `ajustes.txt` inside SharkDown's data folder,
//! like SharkTools does.

use std::path::{Path, PathBuf};

use crate::i18n::{self, Language};
use crate::paths;

/// Downloads that can run at the same time, at most.
pub const MAX_SIMULTANEOUS: usize = 3;
/// Downloads that run at the same time unless the user changes it.
pub const DEFAULT_SIMULTANEOUS: usize = 2;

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

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub language: LanguageChoice,
    /// Where the downloads are saved. Always an absolute path.
    pub folder: PathBuf,
    /// Downloads that run at the same time, from 1 to [`MAX_SIMULTANEOUS`].
    pub simultaneous: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { language: LanguageChoice::Auto, folder: paths::default_download_dir(), simultaneous: DEFAULT_SIMULTANEOUS }
    }
}

impl Settings {
    pub fn to_text(&self) -> String {
        format!(
            "idioma={}\ncarpeta={}\na_la_vez={}\n",
            self.language.code(),
            self.folder.display(),
            self.simultaneous
        )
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
        let settings = Settings { language: LanguageChoice::English, folder: absolute("Descargas de Kyo"), simultaneous: 3 };
        assert_eq!(Settings::from_text(&settings.to_text()), settings);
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
