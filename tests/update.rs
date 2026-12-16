//! Updates against a small local server that answers like GitHub: no internet needed.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use sharkdown::net::{self, Http};
use sharkdown::update::{self, Server, YtdlpUpdate, YTDLP_ASSET};

type Routes = Arc<Mutex<HashMap<String, Vec<u8>>>>;

/// Serves the bodies in `routes` by path; anything else is a 404.
fn serve() -> (String, Routes) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let routes: Routes = Arc::default();
    let shared = routes.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut request = Vec::new();
            let mut byte = [0u8; 1];
            while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                request.push(byte[0]);
            }
            let request = String::from_utf8_lossy(&request);
            let path = request.split_whitespace().nth(1).unwrap_or("/").to_string();
            let body = shared.lock().unwrap().get(&path).cloned();
            let (status, body) = match body {
                Some(body) => ("200 OK", body),
                None => ("404 Not Found", b"no".to_vec()),
            };
            let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    (address, routes)
}

fn release(server: &str, repo: &str, tag: &str, assets: &[(&str, usize)]) -> Vec<u8> {
    let assets: Vec<String> = assets
        .iter()
        .map(|(name, size)| {
            format!(r#"{{"name":"{name}","size":{size},"browser_download_url":"{server}/{repo}/releases/download/{tag}/{name}"}}"#)
        })
        .collect();
    format!(r#"{{"tag_name":"{tag}","html_url":"{server}/{repo}/releases/tag/{tag}","assets":[{}]}}"#, assets.join(",")).into_bytes()
}

/// Publishes SharkDown 99.0.0 with `installer`, for which GitHub gives `digest`.
fn publish_sharkdown(address: &str, routes: &Routes, installer: &[u8], digest: Option<&str>, host: &str) {
    let name = "SharkDown-99.0.0-Setup.exe";
    let digest = digest.map(|hash| format!(r#","digest":"sha256:{hash}""#)).unwrap_or_default();
    let json = format!(
        r#"{{"tag_name":"v99.0.0","html_url":"{address}/KyoSharkCode/SharkDown/releases/tag/v99.0.0","assets":[{{"name":"{name}","size":{}{digest},"browser_download_url":"{host}/KyoSharkCode/SharkDown/releases/download/v99.0.0/{name}"}}]}}"#,
        installer.len()
    );
    let mut routes = routes.lock().unwrap();
    routes.insert("/repos/KyoSharkCode/SharkDown/releases/latest".into(), json.into_bytes());
    routes.insert(format!("/KyoSharkCode/SharkDown/releases/download/v99.0.0/{name}"), installer.to_vec());
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sharkdown-update-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Publishes yt-dlp 2099.01.01 with `program`, and checksums that say `announced`.
fn publish_ytdlp(address: &str, routes: &Routes, program: &[u8], announced: &str) {
    let tag = "2099.01.01";
    let sums = format!("{announced}  {YTDLP_ASSET}\n").into_bytes();
    let mut routes = routes.lock().unwrap();
    routes.insert(
        "/repos/yt-dlp/yt-dlp/releases/latest".into(),
        release(address, "yt-dlp/yt-dlp", tag, &[(YTDLP_ASSET, program.len()), ("SHA2-256SUMS", sums.len())]),
    );
    routes.insert(format!("/yt-dlp/yt-dlp/releases/download/{tag}/{YTDLP_ASSET}"), program.to_vec());
    routes.insert(format!("/yt-dlp/yt-dlp/releases/download/{tag}/SHA2-256SUMS"), sums);
}

#[test]
fn brings_a_newer_ytdlp_and_checks_it() {
    let (address, routes) = serve();
    let server = Server::single(&address);
    let http = Http::new();
    let program = b"yt-dlp nuevo".to_vec();
    publish_ytdlp(&address, &routes, &program, &net::sha256(&program));

    let destination = temp("ok").join(YTDLP_ASSET);
    std::fs::write(&destination, "viejo").unwrap();
    let outcome = update::update_ytdlp(&http, &server, Some("2026.12.06"), &destination).unwrap();
    assert_eq!(outcome, YtdlpUpdate::Updated("2099.01.01".into()));
    assert_eq!(std::fs::read(&destination).unwrap(), program);

    // Nothing to do when it is already the latest.
    let outcome = update::update_ytdlp(&http, &server, Some("2099.01.01"), &destination).unwrap();
    assert_eq!(outcome, YtdlpUpdate::UpToDate("2099.01.01".into()));
}

#[test]
fn a_ytdlp_that_does_not_match_its_checksum_is_refused() {
    let (address, routes) = serve();
    let server = Server::single(&address);
    publish_ytdlp(&address, &routes, b"alterado", &net::sha256(b"original"));

    let destination = temp("mal").join(YTDLP_ASSET);
    std::fs::write(&destination, "viejo").unwrap();
    let error = update::update_ytdlp(&Http::new(), &server, Some("2026.12.06"), &destination).unwrap_err();
    assert!(error.contains("huella"), "{error}");
    assert_eq!(std::fs::read_to_string(&destination).unwrap(), "viejo");
    let leftovers = std::fs::read_dir(destination.parent().unwrap()).unwrap().count();
    assert_eq!(leftovers, 1, "no deben quedar archivos a medias");
}

#[test]
fn files_from_elsewhere_are_not_downloaded() {
    let (address, routes) = serve();
    let server = Server::single(&address);
    let json = release("https://otro.example", "yt-dlp/yt-dlp", "2099.01.01", &[(YTDLP_ASSET, 5), ("SHA2-256SUMS", 5)]);
    routes.lock().unwrap().insert("/repos/yt-dlp/yt-dlp/releases/latest".into(), json);
    let destination = temp("fuera").join(YTDLP_ASSET);
    assert!(update::update_ytdlp(&Http::new(), &server, None, &destination).is_err());
    assert!(!destination.exists());
}

#[test]
fn tells_about_a_new_version_of_sharkdown() {
    let (address, routes) = serve();
    let server = Server::single(&address);
    let http = Http::new();
    let path = "/repos/KyoSharkCode/SharkDown/releases/latest".to_string();
    routes.lock().unwrap().insert(path.clone(), release(&address, "KyoSharkCode/SharkDown", "v99.0.0", &[]));
    let found = update::sharkdown_update(&http, &server).unwrap().expect("hay una versión nueva");
    assert_eq!(found.version, "99.0.0");

    let current = format!("v{}", env!("CARGO_PKG_VERSION"));
    routes.lock().unwrap().insert(path, release(&address, "KyoSharkCode/SharkDown", &current, &[]));
    assert_eq!(update::sharkdown_update(&http, &server).unwrap(), None);

    // No release yet: GitHub answers 404.
    routes.lock().unwrap().clear();
    assert!(update::sharkdown_update(&http, &server).is_err());
}

#[test]
fn downloads_the_installer_of_a_new_sharkdown_and_checks_it() {
    let (address, routes) = serve();
    let server = Server::single(&address);
    let http = Http::new();
    let installer = vec![7u8; 300_000];
    publish_sharkdown(&address, &routes, &installer, Some(&net::sha256(&installer)), &address);
    let release = update::sharkdown_update(&http, &server).unwrap().unwrap();
    let folder = temp("instalador");
    let mut seen = Vec::new();
    let file = update::download_installer(&http, &server, &release, &folder, |received, total| seen.push((received, total))).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), installer);
    assert_eq!(seen.first(), Some(&(0, 300_000)));
    assert_eq!(seen.last(), Some(&(300_000, 300_000)));

    // Already downloaded and correct: it is not asked for again.
    routes.lock().unwrap().retain(|path, _| path.starts_with("/repos/"));
    assert_eq!(update::download_installer(&http, &server, &release, &folder, |_, _| {}).unwrap(), file);
}

#[test]
fn an_installer_that_cannot_be_checked_is_not_used() {
    let (address, routes) = serve();
    let server = Server::single(&address);
    let http = Http::new();
    let installer = b"instalador".to_vec();
    let folder = temp("instalador-malo");

    // Its fingerprint does not match.
    publish_sharkdown(&address, &routes, &installer, Some(&"0".repeat(64)), &address);
    let release = update::sharkdown_update(&http, &server).unwrap().unwrap();
    assert!(update::download_installer(&http, &server, &release, &folder, |_, _| {}).is_err());
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0, "nothing is left behind");

    // GitHub gives no fingerprint.
    publish_sharkdown(&address, &routes, &installer, None, &address);
    let release = update::sharkdown_update(&http, &server).unwrap().unwrap();
    assert!(update::download_installer(&http, &server, &release, &folder, |_, _| {}).is_err());

    // It comes from somewhere else.
    publish_sharkdown(&address, &routes, &installer, Some(&net::sha256(&installer)), "http://127.0.0.1:9");
    let release = update::sharkdown_update(&http, &server).unwrap().unwrap();
    assert!(update::download_installer(&http, &server, &release, &folder, |_, _| {}).is_err());
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
}
