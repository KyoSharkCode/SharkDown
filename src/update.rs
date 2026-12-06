//! Keeping up to date: yt-dlp, which has to follow the changes of the sites, and
//! the notice of a new version of SharkDown.
//!
//! Both are looked up in GitHub Releases. The new yt-dlp is checked against the
//! SHA-256 its release publishes (`SHA2-256SUMS`) and saved in SharkDown's data
//! folder, where [`crate::tools`] prefers it to the one installed.

use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::i18n::tr;
use crate::net::{self, Http};
use crate::version;

pub const YTDLP_REPO: &str = "yt-dlp/yt-dlp";
pub const SHARKDOWN_REPO: &str = "KyoSharkCode/SharkDown";
/// Points SharkDown to another server that answers like GitHub (tests and trials).
pub const SERVER_VAR: &str = "SHARKDOWN_SERVIDOR";

/// Name of yt-dlp's executable in its releases.
pub const YTDLP_ASSET: &str = if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" };
const SUMS_ASSET: &str = "SHA2-256SUMS";
/// yt-dlp for Windows is about 18 MB: anything far bigger is not it.
const YTDLP_LIMIT: u64 = 128 * 1024 * 1024;
const TEXT_LIMIT: u64 = 1024 * 1024;

/// Where releases are looked up and where their files may come from.
#[derive(Clone, Debug, PartialEq)]
pub struct Server {
    /// Releases API: `{api}/repos/{owner}/{repo}/releases/latest`.
    pub api: String,
    /// Files are only downloaded from addresses that start with `{downloads}/{owner}/{repo}/`.
    pub downloads: String,
}

impl Default for Server {
    fn default() -> Self {
        Server { api: "https://api.github.com".into(), downloads: "https://github.com".into() }
    }
}

impl Server {
    /// GitHub, unless [`SERVER_VAR`] names another server.
    pub fn from_env() -> Server {
        match std::env::var(SERVER_VAR) {
            Ok(server) if !server.trim().is_empty() => Server::single(server.trim()),
            _ => Server::default(),
        }
    }

    /// One server playing both roles, as the tests use.
    pub fn single(server: &str) -> Server {
        let server = server.trim_end_matches('/').to_string();
        Server { api: server.clone(), downloads: server }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    /// Without the leading `v`.
    pub version: String,
    /// The page of the release on GitHub.
    pub page: String,
    pub assets: Vec<Asset>,
}

impl Release {
    pub fn asset(&self, name: &str) -> Option<&Asset> {
        self.assets.iter().find(|asset| asset.name == name)
    }
}

/// Reads the JSON of a GitHub release.
pub fn parse_release(json: &str) -> Result<Release, String> {
    let unreadable = || tr("GitHub respondió algo que SharkDown no entiende.", "GitHub answered something SharkDown does not understand.").to_string();
    let value: Value = serde_json::from_str(json).map_err(|_| unreadable())?;
    let tag = value.get("tag_name").and_then(Value::as_str).ok_or_else(unreadable)?;
    let assets = value
        .get("assets")
        .and_then(Value::as_array)
        .map(|assets| {
            assets
                .iter()
                .filter_map(|asset| {
                    Some(Asset {
                        name: asset.get("name")?.as_str()?.to_string(),
                        url: asset.get("browser_download_url")?.as_str()?.to_string(),
                        size: asset.get("size")?.as_u64()?,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Release {
        version: version::display(tag).to_string(),
        page: value.get("html_url").and_then(Value::as_str).unwrap_or_default().to_string(),
        assets,
    })
}

/// The SHA-256 of `name` in a list of checksums («<hash>  <name>», one per line).
pub fn checksum(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, file) = line.trim().split_once(char::is_whitespace)?;
        let file = file.trim_start().trim_start_matches('*');
        (file == name && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then(|| hash.to_ascii_lowercase())
    })
}

/// The latest published release of `repo` («owner/name»).
pub fn latest(http: &Http, server: &Server, repo: &str) -> Result<Release, String> {
    let json = http.get_text(&format!("{}/repos/{repo}/releases/latest", server.api), TEXT_LIMIT)?;
    parse_release(&json)
}

/// The new version of SharkDown, if there is one.
pub fn sharkdown_update(http: &Http, server: &Server) -> Result<Option<Release>, String> {
    let release = latest(http, server, SHARKDOWN_REPO)?;
    Ok(version::is_newer(&release.version, env!("CARGO_PKG_VERSION")).then_some(release))
}

#[derive(Clone, Debug, PartialEq)]
pub enum YtdlpUpdate {
    /// Already the latest version.
    UpToDate(String),
    /// This version was downloaded and is in use from now on.
    Updated(String),
    /// This version was downloaded; it is used the next time SharkDown opens (the
    /// file could not be replaced while a download was using it).
    Pending(String),
}

/// Brings the latest yt-dlp to `destination` if it is newer than `current` (the
/// version in use; `None` when it is not known).
pub fn update_ytdlp(http: &Http, server: &Server, current: Option<&str>, destination: &Path) -> Result<YtdlpUpdate, String> {
    let release = latest(http, server, YTDLP_REPO)?;
    if let Some(current) = current.filter(|current| !version::is_newer(&release.version, current)) {
        return Ok(YtdlpUpdate::UpToDate(current.to_string()));
    }
    let missing = || tr("La versión nueva de yt-dlp no trae lo que SharkDown necesita.", "The new version of yt-dlp lacks what SharkDown needs.").to_string();
    let (program, sums) = (release.asset(YTDLP_ASSET).ok_or_else(missing)?, release.asset(SUMS_ASSET).ok_or_else(missing)?);
    let allowed = format!("{}/{YTDLP_REPO}/releases/download/", server.downloads);
    if !program.url.starts_with(&allowed) || !sums.url.starts_with(&allowed) {
        return Err(missing());
    }
    let sums = http.get_text(&sums.url, TEXT_LIMIT)?;
    let sha256 = checksum(&sums, YTDLP_ASSET).ok_or_else(missing)?;
    if program.size == 0 || program.size > YTDLP_LIMIT {
        return Err(missing());
    }
    let downloaded = net::with_suffix(destination, ".descargado");
    http.download(&program.url, &downloaded, program.size, &sha256)?;
    executable(&downloaded);
    let installed = install(&downloaded, destination).map_err(|error| error.to_string())?;
    Ok(if installed { YtdlpUpdate::Updated(release.version) } else { YtdlpUpdate::Pending(release.version) })
}

/// Puts `downloaded` in place of `destination`. If `destination` is in use (Windows
/// does not let a running program be replaced), it waits next to it as
/// `<destination>.nuevo` for [`apply_pending`] and `Ok(false)` comes back.
pub fn install(downloaded: &Path, destination: &Path) -> std::io::Result<bool> {
    let pending = net::with_suffix(destination, ".nuevo");
    let _ = fs::remove_file(&pending);
    let replaced = match fs::remove_file(destination) {
        Ok(()) => true,
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    };
    if replaced && fs::rename(downloaded, destination).is_ok() {
        return Ok(true);
    }
    fs::rename(downloaded, &pending)?;
    Ok(false)
}

/// Puts in place a yt-dlp left waiting by [`install`]. Call it before anything
/// uses `destination`.
pub fn apply_pending(destination: &Path) {
    let pending = net::with_suffix(destination, ".nuevo");
    if pending.is_file() {
        let _ = fs::remove_file(destination);
        let _ = fs::rename(&pending, destination);
    }
}

#[cfg(unix)]
fn executable(file: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(file, fs::Permissions::from_mode(0o755));
}

#[cfg(not(unix))]
fn executable(_file: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    const RELEASE: &str = r#"{
        "tag_name": "v0.2.0",
        "html_url": "https://github.com/KyoSharkCode/SharkDown/releases/tag/v0.2.0",
        "assets": [
            {"name": "SharkDown-0.2.0-Setup.exe", "browser_download_url": "https://github.com/x/SharkDown-0.2.0-Setup.exe", "size": 1234},
            {"name": "roto"}
        ]
    }"#;

    #[test]
    fn reads_a_release() {
        let release = parse_release(RELEASE).unwrap();
        assert_eq!(release.version, "0.2.0");
        assert!(release.page.ends_with("/v0.2.0"));
        assert_eq!(release.assets.len(), 1);
        assert_eq!(release.asset("SharkDown-0.2.0-Setup.exe").unwrap().size, 1234);
        assert!(parse_release("{}").is_err());
        assert!(parse_release("<html>").is_err());
    }

    #[test]
    fn finds_a_checksum() {
        let hash = "a".repeat(64);
        let sums = format!("{}  yt-dlp\n{hash}  yt-dlp.exe\n{}  yt-dlp_x86.exe\n", "b".repeat(64), "c".repeat(64));
        assert_eq!(checksum(&sums, "yt-dlp.exe"), Some(hash));
        assert_eq!(checksum(&sums, "yt-dlp"), Some("b".repeat(64)));
        assert_eq!(checksum(&format!("{}  *otro.exe", "d".repeat(64)), "otro.exe"), Some("d".repeat(64)));
        assert_eq!(checksum("corto  yt-dlp.exe", "yt-dlp.exe"), None);
        assert_eq!(checksum(&sums, "nada"), None);
    }

    #[test]
    fn installs_or_leaves_it_waiting() {
        let dir = std::env::temp_dir().join(format!("sharkdown-instalar-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let destination = dir.join("yt-dlp.exe");
        fs::write(&destination, "viejo").unwrap();
        let downloaded = dir.join("descargado");
        fs::write(&downloaded, "nuevo").unwrap();
        assert!(install(&downloaded, &destination).unwrap());
        assert_eq!(fs::read_to_string(&destination).unwrap(), "nuevo");

        // A version left waiting takes its place on the next start.
        fs::write(net::with_suffix(&destination, ".nuevo"), "más nuevo").unwrap();
        apply_pending(&destination);
        assert_eq!(fs::read_to_string(&destination).unwrap(), "más nuevo");
        assert!(!net::with_suffix(&destination, ".nuevo").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
