//! The thumbnails of the videos, brought from the site's image server (HTTPS
//! only, small files only) and kept for as long as SharkDown is open.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;

/// Larger files are not thumbnails: they are not downloaded.
const LIMIT: u64 = 4 * 1024 * 1024;

enum Entry {
    Loading,
    /// The address egui knows the image by, and its bytes.
    Ready(String, Arc<[u8]>),
    Failed,
}

type Inbox = Arc<Mutex<Vec<(String, Option<Vec<u8>>)>>>;

pub struct Thumbnails {
    agent: ureq::Agent,
    entries: HashMap<String, Entry>,
    inbox: Inbox,
    wake: egui::Context,
    /// Gives each image its own address.
    count: usize,
}

impl Thumbnails {
    pub fn new(wake: egui::Context) -> Thumbnails {
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::NativeTls)
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build();
        let agent = ureq::Agent::config_builder()
            .tls_config(tls)
            .user_agent(concat!("SharkDown/", env!("CARGO_PKG_VERSION")))
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_global(Some(Duration::from_secs(30)))
            .build()
            .new_agent();
        Thumbnails { agent, entries: HashMap::new(), inbox: Arc::default(), wake, count: 0 }
    }

    /// The image at `url` to show in the window; the first time it is asked for, it
    /// starts downloading and `None` comes back until it arrives.
    pub fn get(&mut self, url: &str) -> Option<egui::Image<'static>> {
        if !url.starts_with("https://") {
            return None;
        }
        match self.entries.get(url) {
            Some(Entry::Ready(uri, bytes)) => {
                Some(egui::Image::from_bytes(uri.clone(), egui::load::Bytes::Shared(bytes.clone())))
            }
            Some(_) => None,
            None => {
                self.entries.insert(url.to_string(), Entry::Loading);
                let (agent, inbox, wake, url) = (self.agent.clone(), self.inbox.clone(), self.wake.clone(), url.to_string());
                std::thread::spawn(move || {
                    let bytes = fetch(&agent, &url);
                    if let Ok(mut inbox) = inbox.lock() {
                        inbox.push((url, bytes));
                    }
                    wake.request_repaint();
                });
                None
            }
        }
    }

    /// Takes in the thumbnails that arrived since the last frame.
    pub fn receive(&mut self) {
        let arrived: Vec<_> = match self.inbox.lock() {
            Ok(mut inbox) => inbox.drain(..).collect(),
            Err(_) => return,
        };
        for (url, bytes) in arrived {
            let entry = match bytes.and_then(|bytes| Some((extension(&bytes)?, bytes))) {
                Some((extension, bytes)) => {
                    self.count += 1;
                    let uri = format!("bytes://miniatura-{}.{extension}", self.count);
                    Entry::Ready(uri, bytes.into())
                }
                None => Entry::Failed,
            };
            self.entries.insert(url, entry);
        }
    }
}

fn fetch(agent: &ureq::Agent, url: &str) -> Option<Vec<u8>> {
    let mut response = agent.get(url).call().ok()?;
    if response.status().as_u16() != 200 {
        return None;
    }
    response.body_mut().with_config().limit(LIMIT).read_to_vec().ok()
}

/// What kind of image the bytes are, among the ones SharkDown can show.
fn extension(bytes: &[u8]) -> Option<&'static str> {
    match image::guess_format(bytes).ok()? {
        image::ImageFormat::Jpeg => Some("jpg"),
        image::ImageFormat::Png => Some("png"),
        image::ImageFormat::WebP => Some("webp"),
        _ => None,
    }
}
