//! The window: the link and its options on top, the list of downloads below,
//! and the settings behind the cog.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, vec2, Align, Color32, Layout, RichText, Ui, ViewportCommand};

use sharkdown::clip::Clip;
use sharkdown::downloads::{self, Downloads};
use sharkdown::i18n::{self, tr, trf};
use sharkdown::info::Info;
use sharkdown::job::{Job, Phase, Status};
use sharkdown::request::{self, AudioFormat, Container, Mode, Quality, Request, RESOLUTIONS};
use sharkdown::settings::{self, LanguageChoice, Settings, MAX_SIMULTANEOUS};
use sharkdown::net::Http;
use sharkdown::tools::{self, Missing, Tools};
use sharkdown::update::{self, Release, Server, YtdlpUpdate};

use crate::shell::{self, Signals};
use crate::theme;
use crate::thumbnails::Thumbnails;
use crate::widgets::{self, ButtonKind};

const WEB: &str = "https://kyosharkcode.github.io/SharkDown/";
const REPOSITORY: &str = "https://github.com/KyoSharkCode/SharkDown";
const PRIVACY: &str = "https://github.com/KyoSharkCode/SharkDown/blob/main/PRIVACIDAD.md";
const LICENSES: &str = "https://github.com/KyoSharkCode/SharkDown/blob/main/licenses/LEEME.md";
const ISSUES: &str = "https://github.com/KyoSharkCode/SharkDown/issues";

/// The information of a link is looked up once the user stops typing for this long.
const TYPING_PAUSE: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Main,
    Settings,
}

/// What is known about the link being written.
enum Lookup {
    /// No link, or not a web link.
    Empty,
    /// Waiting for the user to stop typing.
    Waiting(Instant),
    Loading,
    Ready(Info),
    Failed(String),
}

type InfoInbox = Arc<Mutex<Option<(u64, Result<Info, String>)>>>;

/// yt-dlp: its version and its last update check.
#[derive(Default)]
struct Engine {
    /// `None` while it is being asked; `Some(None)` when it did not answer.
    version: Option<Option<String>>,
    checking: bool,
    /// What the last check found.
    outcome: Option<Result<YtdlpUpdate, String>>,
    /// A new yt-dlp is in place: the downloads should use it.
    changed: bool,
}

/// SharkDown's own update, once the user asks for it.
#[derive(Clone, Debug, Default)]
enum SelfUpdate {
    #[default]
    Idle,
    /// Bytes received and total.
    Downloading(u64, u64),
    /// The installer, downloaded and checked: it runs once no download is going on.
    Ready(PathBuf),
    Failed(String),
}

/// The last look for a new SharkDown: on opening, and with «Buscar versión nueva».
#[derive(Clone, Debug, Default)]
enum NewsCheck {
    #[default]
    Idle,
    Checking,
    UpToDate,
    /// This version is out: the notice with «Actualizar» is on the main page.
    Found(String),
    Failed(String),
}

/// Looks for a new SharkDown in the background; a new one goes to `news`.
fn check_news(news: Arc<Mutex<Option<Release>>>, check: Arc<Mutex<NewsCheck>>, ctx: egui::Context) {
    if let Ok(mut check) = check.lock() {
        *check = NewsCheck::Checking;
    }
    std::thread::spawn(move || {
        let outcome = match update::sharkdown_update(&Http::new(), &Server::from_env()) {
            Ok(Some(release)) => {
                let version = release.version.clone();
                if let Ok(mut news) = news.lock() {
                    *news = Some(release);
                }
                NewsCheck::Found(version)
            }
            Ok(None) => NewsCheck::UpToDate,
            Err(error) => NewsCheck::Failed(error),
        };
        if let Ok(mut check) = check.lock() {
            *check = outcome;
        }
        ctx.request_repaint();
    });
}

/// Where the installer of a new SharkDown is downloaded.
fn update_folder() -> Option<PathBuf> {
    sharkdown::paths::data_dir().map(|dir| dir.join("actualizacion"))
}

pub struct SharkDownApp {
    settings: Settings,
    /// Why the settings could not be saved, if they could not.
    settings_error: Option<String>,
    tools: Tools,
    downloads: Downloads,
    engine: Arc<Mutex<Engine>>,
    /// A newer SharkDown, once it is known, and whether the user put the notice away.
    news: Arc<Mutex<Option<Release>>>,
    news_dismissed: bool,
    news_check: Arc<Mutex<NewsCheck>>,
    /// This copy was installed with the installer, so it can update itself; a
    /// portable copy sends the user to the web instead.
    installed: bool,
    self_update: Arc<Mutex<SelfUpdate>>,
    signals: Arc<Signals>,
    _instance: shell::Instance,
    thumbnails: Thumbnails,
    page: Page,

    link: String,
    lookup: Lookup,
    /// Each new lookup has its own number; answers to older ones are ignored.
    generation: u64,
    inbox: InfoInbox,
    audio: bool,
    quality: Quality,
    container: Container,
    h264: bool,
    audio_format: AudioFormat,
    clip_start: String,
    clip_end: String,
    playlist: bool,

    /// Asking whether to close while downloads are running.
    confirm_close: bool,
    closing: bool,
    /// Downloads that were running in the last frame: when they all end, the taskbar
    /// button flashes if the window is not in front.
    was_active: usize,
}

impl SharkDownApp {
    pub fn new(cc: &eframe::CreationContext<'_>, instance: shell::Instance) -> Self {
        let ctx = cc.egui_ctx.clone();
        theme::install(&ctx);
        egui_extras::install_image_loaders(&ctx);

        let settings = Settings::load();
        i18n::set_language(settings.language.language());
        // A yt-dlp downloaded while the previous one was in use takes its place now.
        if let Some(updated) = tools::updated_ytdlp() {
            update::apply_pending(&updated);
        }
        let tools = Tools::locate();
        // The installer of the last update is not needed any more.
        if let Some(folder) = update_folder() {
            let _ = std::fs::remove_dir_all(folder);
        }
        let installed = std::env::current_exe().is_ok_and(|exe| update::installed_copy(&exe));
        let wake = ctx.clone();
        let downloads = Downloads::new(tools.clone(), settings.simultaneous, move || wake.request_repaint());

        let engine = Arc::new(Mutex::new(Engine::default()));
        check_engine(engine.clone(), tools.clone(), ctx.clone());
        // A new SharkDown is looked for on opening, and again with «Buscar versión nueva».
        let news = Arc::new(Mutex::new(None));
        let news_check = Arc::new(Mutex::new(NewsCheck::Idle));
        check_news(news.clone(), news_check.clone(), ctx.clone());

        let signals = Arc::new(Signals::default());
        instance.listen(signals.clone(), ctx.clone());
        let options = settings.options;

        SharkDownApp {
            settings,
            settings_error: None,
            tools,
            downloads,
            engine,
            news,
            news_dismissed: false,
            news_check,
            installed,
            self_update: Arc::default(),
            signals,
            _instance: instance,
            thumbnails: Thumbnails::new(ctx),
            page: Page::Main,
            link: String::new(),
            lookup: Lookup::Empty,
            generation: 0,
            inbox: Arc::default(),
            audio: options.audio,
            quality: options.quality,
            container: options.container,
            h264: options.h264,
            audio_format: options.audio_format,
            clip_start: String::new(),
            clip_end: String::new(),
            playlist: false,
            confirm_close: false,
            closing: false,
            was_active: 0,
        }
    }

    fn open_url(ui: &Ui, url: &str) {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }

    fn save_settings(&mut self) {
        self.settings_error = self.settings.save().err().map(|error| {
            trf("No se pudieron guardar los ajustes: {}", "The settings could not be saved: {}", &[&error.to_string()])
        });
    }

    fn change_folder(&mut self) {
        let title = tr("Elige dónde guardar las descargas", "Choose where to save the downloads");
        let Some(folder) = shell::pick_folder(&self.settings.folder, title) else { return };
        if let Some(folder) = settings::valid_folder(&folder) {
            self.settings.folder = folder;
            self.save_settings();
        }
    }

    fn use_folder(&mut self, folder: PathBuf) {
        if self.settings.folder != folder {
            self.settings.folder = folder;
            self.save_settings();
        }
    }

    /// The options on screen, kept so SharkDown opens with them next time.
    fn remember_options(&mut self) {
        let options = settings::Options {
            audio: self.audio,
            quality: self.quality,
            container: self.container,
            h264: self.h264,
            audio_format: self.audio_format,
        };
        if options != self.settings.options {
            self.settings.options = options;
            self.save_settings();
        }
    }

    // ---- The link and what it holds ----

    /// The link changed: forget what was known and look it up after a pause.
    fn link_changed(&mut self) {
        self.generation += 1;
        self.playlist = false;
        self.lookup = if request::is_web_link(self.link.trim()) { Lookup::Waiting(Instant::now()) } else { Lookup::Empty };
    }

    /// Looks the link up again at once (the playlist switch changed).
    fn look_up_again(&mut self) {
        if request::is_web_link(self.link.trim()) {
            self.generation += 1;
            self.lookup = Lookup::Waiting(Instant::now() - TYPING_PAUSE);
        }
    }

    fn update_lookup(&mut self, ctx: &egui::Context) {
        let answer = self.inbox.lock().ok().and_then(|mut inbox| inbox.take());
        if let Some((generation, result)) = answer {
            if generation == self.generation {
                self.lookup = match result {
                    Ok(info) => {
                        self.adapt_to(&info);
                        Lookup::Ready(info)
                    }
                    Err(message) => Lookup::Failed(message),
                };
            }
        }
        if let Lookup::Waiting(since) = self.lookup {
            let waited = since.elapsed();
            if waited < TYPING_PAUSE {
                ctx.request_repaint_after(TYPING_PAUSE - waited);
                return;
            }
            self.lookup = Lookup::Loading;
            let (tools, url, playlist, generation) = (self.tools.clone(), self.link.trim().to_string(), self.playlist, self.generation);
            let (inbox, wake) = (self.inbox.clone(), ctx.clone());
            std::thread::spawn(move || {
                let result = downloads::fetch_info(&tools, &url, playlist);
                if let Ok(mut inbox) = inbox.lock() {
                    *inbox = Some((generation, result));
                }
                wake.request_repaint();
            });
        }
    }

    /// The options follow what the link holds: a list turns the playlist switch on.
    fn adapt_to(&mut self, info: &Info) {
        if let Info::Playlist { .. } = info {
            self.playlist = true;
        }
    }

    /// The quality to download: the preferred one, or the best when the video does not
    /// have it (the preference stays for the next link).
    fn chosen_quality(&self) -> Quality {
        match self.quality {
            Quality::UpTo(resolution) if !self.resolutions().contains(&resolution) => Quality::Best,
            quality => quality,
        }
    }

    /// The qualities to offer: the ones the video reaches, or all while it is not known.
    fn resolutions(&self) -> Vec<u32> {
        let max = match &self.lookup {
            Lookup::Ready(Info::Video { resolutions, .. }) => resolutions.first().copied(),
            _ => None,
        };
        RESOLUTIONS.iter().copied().filter(|resolution| max.is_none_or(|max| *resolution <= max + 8)).collect()
    }

    fn shows_playlist_switch(&self) -> bool {
        let link = self.link.to_ascii_lowercase();
        matches!(self.lookup, Lookup::Ready(Info::Playlist { .. })) || link.contains("?list=") || link.contains("&list=")
    }

    fn mode(&self) -> Mode {
        if self.audio {
            Mode::Audio(self.audio_format)
        } else {
            let container = if self.h264 { Container::Mp4 } else { self.container };
            Mode::Video { quality: self.chosen_quality(), container, h264: self.h264 }
        }
    }

    /// The download as asked, or why it cannot be asked yet.
    fn request(&self) -> Result<Request, String> {
        let clip = Clip::parse(&self.clip_start, &self.clip_end)?;
        let playlist = self.playlist && self.shows_playlist_switch();
        Request::new(&self.link, self.mode(), playlist, clip)
    }

    fn start_download(&mut self) {
        let Ok(request) = self.request() else { return };
        let (title, thumbnail) = match &self.lookup {
            Lookup::Ready(Info::Video { title, thumbnail, .. } | Info::Playlist { title, thumbnail, .. }) => {
                (title.clone(), thumbnail.clone())
            }
            _ => (String::new(), None),
        };
        self.downloads.add(request, self.settings.folder.clone(), &title, thumbnail.as_deref());
        // Ready for the next link.
        self.link.clear();
        self.clip_start.clear();
        self.clip_end.clear();
        self.link_changed();
    }

    /// Ctrl+V anywhere in the window puts the link in its box.
    fn paste_anywhere(&mut self, ctx: &egui::Context) {
        if self.page != Page::Main || self.confirm_close || ctx.memory(|memory| memory.focused().is_some()) {
            return;
        }
        let pasted = ctx.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Paste(text) => Some(text.trim().to_string()),
                _ => None,
            })
        });
        if let Some(text) = pasted.filter(|text| !text.is_empty()) {
            self.link = text;
            self.link_changed();
        }
    }

    // ---- Top and bottom bars ----

    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.add(egui::Image::new(egui::include_image!("../assets/icons/sharkdown.png")).fit_to_exact_size(vec2(44.0, 44.0)));
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("SharkDown").font(theme::bold(22.0)).color(theme::TEXTO));
                let version = trf("Versión {}", "Version {}", &[env!("CARGO_PKG_VERSION")]);
                ui.label(small(version, theme::TEXTO_SECUNDARIO));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let open = self.page == Page::Settings;
                let hint = if open { tr("Volver a las descargas", "Back to the downloads") } else { tr("Ajustes", "Settings") };
                if widgets::gear_button(ui, open).on_hover_text(hint).clicked() {
                    self.page = if open { Page::Main } else { Page::Settings };
                }
            });
        });
    }

    fn footer(&mut self, ui: &mut Ui) {
        ui.label(small("© 2026 KyoSumiVT", theme::TEXTO_SECUNDARIO));
    }

    // ---- Main page ----

    fn main_page(&mut self, ui: &mut Ui, jobs: &[Job]) {
        egui::ScrollArea::vertical().id_salt("principal").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width() - 8.0);
            self.news_banner(ui);
            self.missing_tools(ui);
            card(ui, |ui| self.form(ui));
            ui.add_space(18.0);
            self.queue(ui, jobs);
            ui.add_space(8.0);
        });
    }

    /// A newer SharkDown is out: where to get it, without insisting.
    fn news_banner(&mut self, ui: &mut Ui) {
        if self.news_dismissed {
            return;
        }
        let Some(release) = self.news.lock().ok().and_then(|news| news.clone()) else { return };
        let state = self.self_update.lock().map(|state| state.clone()).unwrap_or_default();
        egui::Frame::new()
            .fill(theme::PANEL)
            .stroke(egui::Stroke::new(1.0, theme::ACENTO))
            .corner_radius(theme::RADIO)
            .inner_margin(14.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        let title = trf("SharkDown {} ya está disponible", "SharkDown {} is out", &[&release.version]);
                        ui.label(RichText::new(title).font(theme::bold(theme::TAM_TEXTO)).color(theme::TEXTO));
                        let (hint, color) = match &state {
                            _ if !self.installed => (
                                tr("Descárgala desde su página; tus ajustes se mantienen.", "Get it from its page; your settings stay.").to_string(),
                                theme::TEXTO_SECUNDARIO,
                            ),
                            SelfUpdate::Idle => (
                                tr(
                                    "Se descarga, se instala y SharkDown vuelve a abrirse. Tus ajustes se quedan.",
                                    "It downloads, installs and SharkDown opens again. Your settings stay.",
                                )
                                .to_string(),
                                theme::TEXTO_SECUNDARIO,
                            ),
                            SelfUpdate::Downloading(received, total) => {
                                let percent = if *total > 0 { received * 100 / total } else { 0 };
                                (
                                    trf("Descargando la actualización… {} %", "Downloading the update… {} %", &[&percent.to_string()]),
                                    theme::TEXTO_SECUNDARIO,
                                )
                            }
                            SelfUpdate::Ready(_) => (
                                tr(
                                    "Lista: se instalará en cuanto terminen tus descargas.",
                                    "Ready: it will install as soon as your downloads finish.",
                                )
                                .to_string(),
                                theme::TEXTO_SECUNDARIO,
                            ),
                            SelfUpdate::Failed(error) => (error.clone(), theme::ERROR),
                        };
                        ui.add(egui::Label::new(small(hint, color)).wrap());
                        if let SelfUpdate::Downloading(received, total) = state {
                            let fraction = (total > 0).then_some(received as f32 / total as f32);
                            ui.add_space(4.0);
                            widgets::progress(ui, 260.0, fraction, theme::ACENTO);
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let busy = matches!(state, SelfUpdate::Downloading(..) | SelfUpdate::Ready(_));
                        if !busy && widgets::text_button(ui, tr("Ahora no", "Not now"), theme::TEXTO_SECUNDARIO).clicked() {
                            self.news_dismissed = true;
                        }
                        if !release.page.is_empty() && widgets::button(ui, tr("Novedades", "What's new"), ButtonKind::Plain, true).clicked() {
                            Self::open_url(ui, &release.page);
                        }
                        if !self.installed {
                            if widgets::button(ui, tr("Descargar", "Download"), ButtonKind::Primary, true).clicked() {
                                Self::open_url(ui, WEB);
                            }
                        } else if !busy && widgets::button(ui, tr("Actualizar", "Update"), ButtonKind::Primary, true).clicked() {
                            self.start_self_update(ui.ctx(), release.clone());
                        }
                    });
                });
            });
        ui.add_space(12.0);
    }

    /// Downloads and checks the installer of `release` in the background.
    fn start_self_update(&self, ctx: &egui::Context, release: Release) {
        let Some(folder) = update_folder() else {
            if let Ok(mut state) = self.self_update.lock() {
                *state = SelfUpdate::Failed(tr("No hay carpeta donde guardar la actualización.", "There is no folder to save the update in.").into());
            }
            return;
        };
        if let Ok(mut state) = self.self_update.lock() {
            *state = SelfUpdate::Downloading(0, 0);
        }
        let (shared, wake) = (self.self_update.clone(), ctx.clone());
        std::thread::spawn(move || {
            let report = |state: SelfUpdate| {
                if let Ok(mut shared) = shared.lock() {
                    *shared = state;
                }
                wake.request_repaint();
            };
            let mut last = 0;
            let result = update::download_installer(&Http::new(), &Server::from_env(), &release, &folder, |received, total| {
                // About a hundred steps, so the bar moves without repainting for every piece.
                if received == total || received - last >= (total / 100).max(1) {
                    last = received;
                    report(SelfUpdate::Downloading(received, total));
                }
            });
            report(match result {
                Ok(file) => SelfUpdate::Ready(file),
                Err(error) => SelfUpdate::Failed(error),
            });
        });
    }

    /// Once the installer is ready and no download is going on, it takes over:
    /// SharkDown closes and the installer opens it again when it finishes.
    fn finish_self_update(&mut self, ctx: &egui::Context) {
        if self.downloads.active() > 0 {
            return;
        }
        let Ok(mut state) = self.self_update.lock() else { return };
        let SelfUpdate::Ready(installer) = &*state else { return };
        match update::start_installer(installer) {
            Ok(()) => {
                drop(state);
                self.closing = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Err(error) => *state = SelfUpdate::Failed(error),
        }
    }

    fn missing_tools(&self, ui: &mut Ui) {
        let missing = self.tools.missing();
        if missing.is_empty() {
            return;
        }
        let names: Vec<&str> = missing.iter().map(|missing| part_name(*missing)).collect();
        egui::Frame::new()
            .fill(theme::PANEL)
            .stroke(egui::Stroke::new(1.0, theme::ERROR))
            .corner_radius(theme::RADIO)
            .inner_margin(14.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(tr("Faltan componentes de SharkDown", "Some parts of SharkDown are missing")).font(theme::bold(theme::TAM_TEXTO)).color(theme::ERROR));
                let text = trf(
                    "No se encuentra {}. Vuelve a instalar SharkDown para recuperarlo.",
                    "Not found: {}. Install SharkDown again to get it back.",
                    &[&names.join(", ")],
                );
                ui.add(egui::Label::new(RichText::new(text).color(theme::TEXTO_SECUNDARIO)).wrap());
            });
        ui.add_space(12.0);
    }

    fn form(&mut self, ui: &mut Ui) {
        ui.label(field_label(tr("ENLACE DEL VIDEO", "VIDEO LINK")));
        ui.horizontal(|ui| {
            let paste_width = 90.0;
            let width = ui.available_width() - paste_width - ui.spacing().item_spacing.x;
            let edit = egui::TextEdit::singleline(&mut self.link)
                .hint_text(tr("Pega aquí el enlace del video o de la lista", "Paste the link of the video or playlist here"))
                .font(theme::body(theme::TAM_TEXTO))
                .margin(egui::Margin::symmetric(10, 6))
                .desired_width(width);
            if ui.add(edit).changed() {
                self.link_changed();
            }
            let paste = widgets::sized_button(ui, tr("Pegar", "Paste"), ButtonKind::Plain, true, paste_width, theme::ALTO_BOTON);
            if paste.clicked() {
                if let Some(text) = shell::clipboard_text() {
                    self.link = text.trim().to_string();
                    self.link_changed();
                }
            }
        });
        self.link_status(ui);
        self.preview(ui);

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if widgets::tab(ui, tr("Video", "Video"), !self.audio).clicked() {
                self.audio = false;
            }
            if widgets::tab(ui, tr("Solo audio", "Audio only"), self.audio).clicked() {
                self.audio = true;
            }
        });
        ui.add_space(8.0);
        if self.audio {
            self.audio_options(ui);
        } else {
            self.video_options(ui);
        }
        ui.add_space(6.0);
        self.clip_options(ui);
        if self.shows_playlist_switch() {
            self.playlist_option(ui);
        }
        ui.add_space(10.0);
        self.destination(ui);
        ui.add_space(14.0);

        let ready = self.request().is_ok() && !self.tools.missing().contains(&Missing::Ytdlp);
        let width = ui.available_width();
        if widgets::sized_button(ui, tr("Descargar", "Download"), ButtonKind::Primary, ready, width, theme::ALTO_BOTON).clicked() {
            self.start_download();
        }
        ui.add_space(8.0);
        let notice = tr(
            "Descarga solo contenido propio, con licencia libre o con permiso de su autor, y respeta las condiciones de cada sitio.",
            "Only download your own content, freely licensed content or content you have permission for, and respect each site's terms.",
        );
        ui.add(egui::Label::new(small(notice, theme::TEXTO_SECUNDARIO)).wrap());
    }

    fn link_status(&self, ui: &mut Ui) {
        let link = self.link.trim();
        match &self.lookup {
            Lookup::Empty if !link.is_empty() => {
                ui.add_space(4.0);
                let text = tr("Pega un enlace que empiece por http:// o https://", "Paste a link that starts with http:// or https://");
                ui.label(small(text, theme::AVISO));
            }
            Lookup::Waiting(_) | Lookup::Loading => {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(12.0).color(theme::ACENTO));
                    ui.label(small(tr("Buscando la información del enlace…", "Looking up the link…"), theme::TEXTO_SECUNDARIO));
                });
            }
            Lookup::Failed(message) => {
                ui.add_space(4.0);
                ui.add(egui::Label::new(RichText::new(message).color(theme::ERROR)).wrap());
                let hint = tr("Aun así puedes intentar la descarga.", "You can still try the download.");
                ui.label(small(hint, theme::TEXTO_SECUNDARIO));
            }
            _ => {}
        }
    }

    fn preview(&mut self, ui: &mut Ui) {
        let Lookup::Ready(info) = &self.lookup else { return };
        let (title, channel, thumbnail) = match info {
            Info::Video { title, channel, thumbnail, .. } | Info::Playlist { title, channel, thumbnail, .. } => {
                (title.clone(), channel.clone(), thumbnail.clone())
            }
        };
        let mut meta = channel;
        let mut chips: Vec<(String, Color32)> = Vec::new();
        match info {
            Info::Video { duration, resolutions, live, .. } => {
                if let Some(duration) = duration {
                    if !meta.is_empty() {
                        meta += " · ";
                    }
                    meta += &clock(*duration);
                }
                if let Some(resolution) = resolutions.first() {
                    chips.push((trf("Hasta {}p", "Up to {}p", &[&resolution.to_string()]), theme::ACENTO));
                }
                if *live {
                    chips.push((tr("En directo", "Live").into(), theme::ERROR));
                }
            }
            Info::Playlist { count, .. } => {
                chips.push((trf("Lista · {} videos", "Playlist · {} videos", &[&count.to_string()]), theme::LISTA));
            }
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            thumbnail_box(ui, &mut self.thumbnails, thumbnail.as_deref(), vec2(160.0, 90.0));
            ui.vertical(|ui| {
                ui.add(egui::Label::new(RichText::new(title).font(theme::bold(theme::TAM_TEXTO)).color(theme::TEXTO)).wrap());
                if !meta.is_empty() {
                    ui.label(RichText::new(meta).color(theme::TEXTO_SECUNDARIO));
                }
                ui.horizontal(|ui| {
                    for (text, color) in &chips {
                        widgets::chip(ui, text, *color);
                    }
                });
            });
        });
    }

    fn video_options(&mut self, ui: &mut Ui) {
        let resolutions = self.resolutions();
        let mut quality = self.chosen_quality();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(small(tr("Calidad", "Quality"), theme::TEXTO_SECUNDARIO));
                egui::ComboBox::from_id_salt("calidad").width(200.0).selected_text(quality_name(quality)).show_ui(ui, |ui| {
                    ui.selectable_value(&mut quality, Quality::Best, quality_name(Quality::Best));
                    for resolution in &resolutions {
                        let option = Quality::UpTo(*resolution);
                        ui.selectable_value(&mut quality, option, quality_name(option));
                    }
                });
            });
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.label(small(tr("Formato", "Format"), theme::TEXTO_SECUNDARIO));
                let container = if self.h264 { Container::Mp4 } else { self.container };
                ui.add_enabled_ui(!self.h264, |ui| {
                    egui::ComboBox::from_id_salt("formato").width(240.0).selected_text(container_name(container)).show_ui(ui, |ui| {
                        for option in [Container::Mp4, Container::Mkv] {
                            ui.selectable_value(&mut self.container, option, container_name(option));
                        }
                    });
                });
            });
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            widgets::switch(ui, &mut self.h264, true);
            ui.label(tr("Convertir a H.264 para editores", "Convert to H.264 for video editors"));
            ui.label(small(tr("más lento; para editores que no abren 1440p o 4K", "slower; for editors that cannot open 1440p or 4K"), theme::TEXTO_SECUNDARIO));
        });
        if quality != self.chosen_quality() {
            self.quality = quality;
        }
        let high = match quality {
            Quality::Best => true,
            Quality::UpTo(resolution) => resolution > 1080,
        };
        if high && !self.h264 && self.container == Container::Mp4 {
            let hint = tr(
                "Por encima de 1080p, YouTube solo ofrece VP9 o AV1 (no H.264). Si tu editor no lo abre bien, activa «Convertir a H.264 para editores».",
                "Above 1080p, YouTube only offers VP9 or AV1 (not H.264). If your editor does not open it well, turn on «Convert to H.264 for video editors».",
            );
            ui.add(egui::Label::new(small(hint, theme::AVISO)).wrap());
        }
    }

    fn audio_options(&mut self, ui: &mut Ui) {
        ui.label(small(tr("Formato de audio", "Audio format"), theme::TEXTO_SECUNDARIO));
        egui::ComboBox::from_id_salt("formato-audio").width(240.0).selected_text(audio_name(self.audio_format)).show_ui(ui, |ui| {
            for format in AudioFormat::ALL {
                ui.selectable_value(&mut self.audio_format, format, audio_name(format));
            }
        });
    }

    fn clip_options(&mut self, ui: &mut Ui) {
        let title = tr("Recortar solo un fragmento (opcional)", "Cut out just a part (optional)");
        egui::CollapsingHeader::new(RichText::new(title).color(theme::TEXTO)).id_salt("recortar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("Desde", "From"));
                ui.add(egui::TextEdit::singleline(&mut self.clip_start).hint_text("0:00").desired_width(80.0).char_limit(11));
                ui.add_space(8.0);
                ui.label(tr("Hasta", "To"));
                ui.add(egui::TextEdit::singleline(&mut self.clip_end).hint_text("1:30").desired_width(80.0).char_limit(11));
            });
            match Clip::parse(&self.clip_start, &self.clip_end) {
                Err(message) => {
                    ui.label(small(message, theme::ERROR));
                }
                Ok(_) => {
                    let hint = tr(
                        "Minutos y segundos (1:30) u horas (1:02:03). Deja uno vacío para ir desde el principio o hasta el final.",
                        "Minutes and seconds (1:30) or hours (1:02:03). Leave one empty to go from the start or to the end.",
                    );
                    ui.add(egui::Label::new(small(hint, theme::TEXTO_SECUNDARIO)).wrap());
                }
            }
        });
    }

    fn playlist_option(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if widgets::switch(ui, &mut self.playlist, true).changed() {
                self.look_up_again();
            }
            ui.label(tr("Descargar la lista completa", "Download the whole playlist"));
            if let Lookup::Ready(Info::Playlist { count, .. }) = &self.lookup {
                ui.label(small(trf("({} videos)", "({} videos)", &[&count.to_string()]), theme::TEXTO_SECUNDARIO));
            }
        });
    }

    fn destination(&mut self, ui: &mut Ui) {
        ui.label(field_label(tr("GUARDAR EN", "SAVE TO")));
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.folder_row(ui));
        });
    }

    /// The download folder with its buttons, laid out right to left. With saved
    /// folders, the folder is a list to switch between them.
    fn folder_row(&mut self, ui: &mut Ui) {
        if widgets::button(ui, tr("Abrir", "Open"), ButtonKind::Plain, true).clicked() {
            let _ = std::fs::create_dir_all(&self.settings.folder);
            shell::open_folder(&self.settings.folder);
        }
        if widgets::button(ui, tr("Cambiar", "Change"), ButtonKind::Plain, true).clicked() {
            self.change_folder();
        }
        let current = self.settings.folder.clone();
        if self.settings.saved_folders.contains(&current) {
            let hint = tr("Quitar esta carpeta de tus carpetas guardadas", "Remove this folder from your saved folders");
            if widgets::button(ui, tr("Quitar", "Remove"), ButtonKind::Plain, true).on_hover_text(hint).clicked() {
                self.settings.forget_folder(&current);
                self.save_settings();
            }
        } else {
            let room = self.settings.saved_folders.len() < settings::MAX_SAVED_FOLDERS;
            let hint = if room {
                tr("Guárdala para elegirla de la lista la próxima vez", "Keep it to pick it from the list next time")
            } else {
                tr("Ya tienes 10 carpetas guardadas: quita alguna primero", "You already have 10 saved folders: remove one first")
            };
            if widgets::button(ui, tr("Guardar", "Save"), ButtonKind::Plain, room).on_hover_text(hint).clicked() {
                self.settings.save_folder(&current);
                self.save_settings();
            }
        }
        let text = current.display().to_string();
        let size = vec2(ui.available_width(), theme::ALTO_BOTON);
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            if self.settings.saved_folders.is_empty() {
                ui.add(egui::Label::new(RichText::new(&text).color(theme::TEXTO)).truncate()).on_hover_text(&text);
                return;
            }
            let mut chosen = None;
            egui::ComboBox::from_id_salt("carpetas")
                .width(ui.available_width())
                .truncate()
                .selected_text(RichText::new(&text).color(theme::TEXTO))
                .show_ui(ui, |ui| {
                    let mut folders = self.settings.saved_folders.clone();
                    if !folders.contains(&current) {
                        folders.insert(0, current.clone());
                    }
                    for folder in folders {
                        if ui.selectable_label(folder == current, folder.display().to_string()).clicked() {
                            chosen = Some(folder);
                        }
                    }
                })
                .response
                .on_hover_text(&text);
            if let Some(folder) = chosen {
                self.use_folder(folder);
            }
        });
    }

    // ---- The list of downloads ----

    fn queue(&mut self, ui: &mut Ui, jobs: &[Job]) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Tus descargas", "Your downloads")).font(theme::bold(theme::TAM_TITULO)).color(theme::TEXTO));
            if !jobs.is_empty() {
                let active = jobs.iter().filter(|job| !job.status.finished()).count();
                if active > 0 {
                    ui.label(small(trf("{} en curso", "{} in progress", &[&active.to_string()]), theme::TEXTO_SECUNDARIO));
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if jobs.iter().any(|job| job.status.finished())
                    && widgets::text_button(ui, tr("Limpiar terminadas", "Clear finished"), theme::ACENTO).clicked()
                {
                    self.downloads.clear_finished();
                }
            });
        });
        ui.add_space(6.0);
        if jobs.is_empty() {
            card(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(10.0);
                    ui.label(RichText::new(tr("Aún no hay nada en la cola.", "Nothing in the queue yet.")).color(theme::TEXTO));
                    ui.label(small(tr("Pega un enlace arriba para empezar.", "Paste a link above to start."), theme::TEXTO_SECUNDARIO));
                    ui.add_space(10.0);
                });
            });
            return;
        }
        // Newest first.
        for job in jobs.iter().rev() {
            self.job_row(ui, job);
            ui.add_space(8.0);
        }
    }

    fn job_row(&mut self, ui: &mut Ui, job: &Job) {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                thumbnail_box(ui, &mut self.thumbnails, job.thumbnail.as_deref(), vec2(112.0, 63.0));
                ui.vertical(|ui| {
                    let buttons_width = 200.0;
                    let text_width = (ui.available_width() - buttons_width).max(120.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(text_width);
                            ui.add(egui::Label::new(RichText::new(&job.title).font(theme::bold(theme::TAM_TEXTO)).color(theme::TEXTO)).truncate())
                                .on_hover_text(&job.title);
                            ui.horizontal(|ui| {
                                widgets::chip(ui, &job.request.label(), theme::TEXTO_SECUNDARIO);
                                if job.request.playlist {
                                    widgets::chip(ui, tr("Lista", "Playlist"), theme::LISTA);
                                }
                                if let Some(clip) = &job.request.clip {
                                    widgets::chip(ui, &clip_name(clip), theme::AVISO);
                                }
                            });
                        });
                        ui.with_layout(Layout::right_to_left(Align::TOP), |ui| self.job_actions(ui, job));
                    });
                    ui.add_space(6.0);
                    let error = job.error.as_deref().filter(|_| job.status == Status::Failed);
                    if !matches!(job.status, Status::Failed | Status::Canceled) {
                        let (fraction, color) = bar(job);
                        widgets::progress(ui, ui.available_width(), fraction, color);
                        ui.add_space(2.0);
                    }
                    match error {
                        // The message says it all.
                        Some(error) => {
                            ui.add(egui::Label::new(RichText::new(error).color(theme::ERROR)).wrap());
                        }
                        None => {
                            ui.label(small(status_line(job), status_color(job)));
                        }
                    }
                    if let Some(notice) = job.long_wait_notice() {
                        ui.add(egui::Label::new(small(notice, theme::AVISO)).wrap());
                    }
                });
            });
        });
    }

    /// The buttons of a download, laid out right to left.
    fn job_actions(&mut self, ui: &mut Ui, job: &Job) {
        match job.status {
            Status::Queued | Status::Running => {
                if widgets::button(ui, tr("Cancelar", "Cancel"), ButtonKind::Plain, true).clicked() {
                    self.downloads.cancel(job.id);
                }
            }
            Status::Done => {
                if widgets::button(ui, tr("Quitar", "Remove"), ButtonKind::Plain, true).clicked() {
                    self.downloads.remove(job.id);
                }
                // A playlist goes to its own folder: show that one.
                let (text, target) = match (job.request.playlist, job.file()) {
                    (false, Some(file)) => (tr("Mostrar archivo", "Show file"), Some(file.to_path_buf())),
                    (true, Some(file)) => (tr("Abrir carpeta", "Open folder"), file.parent().map(|folder| folder.to_path_buf())),
                    (_, None) => (tr("Abrir carpeta", "Open folder"), Some(job.folder.clone())),
                };
                if widgets::button(ui, text, ButtonKind::Primary, true).clicked() {
                    match target {
                        Some(file) if !job.request.playlist && file.is_file() => shell::reveal(&file),
                        Some(folder) => shell::open_folder(&folder),
                        None => shell::open_folder(&job.folder),
                    }
                }
            }
            Status::Failed | Status::Canceled => {
                if widgets::button(ui, tr("Quitar", "Remove"), ButtonKind::Plain, true).clicked() {
                    self.downloads.remove(job.id);
                }
                if widgets::button(ui, tr("Reintentar", "Retry"), ButtonKind::Primary, true).clicked() {
                    self.downloads.retry(job.id);
                }
            }
        }
    }

    // ---- Settings ----

    /// The saved folders, each with its button to remove it.
    fn saved_folders(&mut self, ui: &mut Ui) {
        if self.settings.saved_folders.is_empty() {
            let text = tr(
                "¿Guardas tus descargas en varias carpetas? Pulsa «Guardar» junto a cada una y cámbiala desde la lista, sin buscarla cada vez.",
                "Do you keep your downloads in several folders? Click «Save» next to each one and switch from the list, without looking for it every time.",
            );
            ui.add(egui::Label::new(small(text, theme::TEXTO_SECUNDARIO)).wrap());
            return;
        }
        ui.label(small(tr("Carpetas guardadas", "Saved folders"), theme::TEXTO_SECUNDARIO));
        let mut forget = None;
        for folder in &self.settings.saved_folders {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::text_button(ui, tr("Quitar", "Remove"), theme::ACENTO).clicked() {
                        forget = Some(folder.clone());
                    }
                    let text = folder.display().to_string();
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(&text).color(theme::TEXTO)).truncate()).on_hover_text(&text);
                    });
                });
            });
        }
        if let Some(folder) = forget {
            self.settings.forget_folder(&folder);
            self.save_settings();
        }
    }

    fn settings_page(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().id_salt("ajustes").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width() - 8.0);
            ui.label(RichText::new(tr("Ajustes", "Settings")).font(theme::bold(theme::TAM_TITULO)).color(theme::TEXTO));
            ui.add_space(10.0);
            if let Some(error) = &self.settings_error {
                ui.add(egui::Label::new(RichText::new(error).color(theme::ERROR)).wrap());
                ui.add_space(6.0);
            }

            card(ui, |ui| {
                section(ui, tr("Idioma", "Language"));
                ui.horizontal(|ui| {
                    let choices = [
                        (LanguageChoice::Auto, tr("Automático", "Automatic")),
                        (LanguageChoice::Spanish, "Español"),
                        (LanguageChoice::English, "English"),
                    ];
                    for (choice, name) in choices {
                        if widgets::tab(ui, name, self.settings.language == choice).clicked() && self.settings.language != choice {
                            self.settings.language = choice;
                            i18n::set_language(choice.language());
                            self.save_settings();
                        }
                    }
                });
                let hint = tr("Automático usa el idioma de Windows.", "Automatic follows the language of Windows.");
                ui.label(small(hint, theme::TEXTO_SECUNDARIO));
            });
            ui.add_space(10.0);

            card(ui, |ui| {
                section(ui, tr("Carpeta de descargas", "Download folder"));
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.folder_row(ui));
                });
                ui.add_space(6.0);
                self.saved_folders(ui);
            });
            ui.add_space(10.0);

            card(ui, |ui| {
                section(ui, tr("Descargas a la vez", "Downloads at once"));
                ui.horizontal(|ui| {
                    for count in 1..=MAX_SIMULTANEOUS {
                        let selected = self.settings.simultaneous == count;
                        if widgets::tab(ui, &count.to_string(), selected).clicked() && !selected {
                            self.settings.simultaneous = count;
                            self.downloads.set_simultaneous(count);
                            self.save_settings();
                        }
                    }
                });
                let hint = tr(
                    "Las demás esperan en la cola. Más descargas a la vez no van más rápido y hacen que el sitio pida pausas más a menudo.",
                    "The rest wait in the queue. More downloads at once are not faster and make the site ask for pauses more often.",
                );
                ui.add(egui::Label::new(small(hint, theme::TEXTO_SECUNDARIO)).wrap());
            });
            ui.add_space(10.0);

            card(ui, |ui| {
                section(ui, tr("Motor de descargas", "Download engine"));
                self.engine_status(ui);
                let missing = self.tools.missing();
                for part in [Missing::Deno, Missing::Ffmpeg] {
                    let name = capitalized(part_name(part));
                    let (text, color) = if missing.contains(&part) {
                        (trf("{}: no encontrado", "{}: not found", &[&name]), theme::ERROR)
                    } else {
                        (trf("{}: incluido", "{}: included", &[&name]), theme::TEXTO_SECUNDARIO)
                    };
                    ui.label(RichText::new(text).color(color));
                }
            });
            ui.add_space(10.0);

            card(ui, |ui| {
                section(ui, tr("Acerca de", "About"));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("SharkDown").font(theme::bold(22.0)).color(theme::TEXTO));
                    let line = trf("Versión {} · © 2026 KyoSumiVT", "Version {} · © 2026 KyoSumiVT", &[env!("CARGO_PKG_VERSION")]);
                    ui.label(small(line, theme::TEXTO_SECUNDARIO));
                });
                self.news_status(ui);
                let texts = [
                    tr(
                        "Software libre bajo la licencia GPL 3.0. El nombre, el logotipo y el icono son una marca de KyoSumiVT y no entran en la GPL.",
                        "Free software under the GPL 3.0 licence. The name, the logo and the icon are a trademark of KyoSumiVT and are not covered by the GPL.",
                    ),
                    tr(
                        "No usa cuentas ni cookies, no lee nada de tu navegador y no recoge datos. Por eso no puede descargar videos privados ni con restricción de edad.",
                        "It uses no accounts or cookies, reads nothing from your browser and collects no data. That is why it cannot download private or age-restricted videos.",
                    ),
                    tr(
                        "Hecha con programas libres de otros autores, cada uno con su licencia: yt-dlp para leer los enlaces y descargar, FFmpeg para unir, convertir y recortar, y Deno para YouTube.",
                        "Made with free programs by other authors, each with its own licence: yt-dlp to read the links and download, FFmpeg to join, convert and cut, and Deno for YouTube.",
                    ),
                ];
                for text in texts {
                    ui.add(egui::Label::new(RichText::new(text).color(theme::TEXTO_SECUNDARIO)).wrap());
                }
                ui.add_space(4.0);
                ui.label(RichText::new(tr("¿Quién es KyoSumi?", "Who is KyoSumi?")).font(theme::bold(theme::TAM_TEXTO)).color(theme::TEXTO));
                ui.add(
                    egui::Label::new(
                        RichText::new(tr(
                            "Soy Kyo Sumi, VTuber (KyoSumiVT en Twitch, Kick, YouTube y TikTok) y creadora de SharkTools, \
                             una suite de apps pensadas para hacerle la vida más fácil a quien crea contenido. No soy \
                             desarrolladora: las ideo, las diseño y las pruebo, y están hechas con inteligencia artificial, \
                             con la ayuda de Zoe (Claude, de Anthropic). Puedes bajar cada app por separado o la suite \
                             completa. ¡Gracias por estar aquí!",
                            "I am Kyo Sumi, a VTuber (KyoSumiVT on Twitch, Kick, YouTube and TikTok) and the creator of \
                             SharkTools, a suite of apps made to make life easier for people who create content. I am not \
                             a developer: I come up with them, design them and test them, and they are made with \
                             artificial intelligence, with the help of Zoe (Claude, by Anthropic). You can get each app \
                             on its own or the whole suite. Thank you for being here!",
                        ))
                        .color(theme::TEXTO_SECUNDARIO),
                    )
                    .wrap(),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    let links = [
                        (tr("Política de privacidad", "Privacy policy"), PRIVACY),
                        (tr("Código fuente", "Source code"), REPOSITORY),
                        (tr("Licencias", "Licenses"), LICENSES),
                        (tr("Informar de un problema", "Report a problem"), ISSUES),
                    ];
                    for (text, url) in links {
                        if widgets::text_button(ui, text, theme::ACENTO).clicked() {
                            Self::open_url(ui, url);
                        }
                    }
                });
            });
            ui.add_space(14.0);
            if widgets::button(ui, tr("Volver", "Back"), ButtonKind::Plain, true).clicked() {
                self.page = Page::Main;
            }
            ui.add_space(8.0);
        });
    }

    /// «Buscar versión nueva» and what the last look found.
    fn news_status(&mut self, ui: &mut Ui) {
        let check = self.news_check.lock().map(|check| check.clone()).unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            let checking = matches!(check, NewsCheck::Checking);
            if widgets::button(ui, tr("Buscar versión nueva", "Check for a new version"), ButtonKind::Plain, !checking).clicked() {
                // A notice put away with «Ahora no» comes back if there is a new version.
                self.news_dismissed = false;
                check_news(self.news.clone(), self.news_check.clone(), ui.ctx().clone());
            }
            let (text, color) = match check {
                NewsCheck::Idle => return,
                NewsCheck::Checking => (tr("Buscando una versión nueva…", "Looking for a new version…").to_string(), theme::TEXTO_SECUNDARIO),
                NewsCheck::UpToDate => (tr("Tienes la última versión.", "You have the latest version.").to_string(), theme::OK),
                NewsCheck::Found(version) => (
                    trf(
                        "SharkDown {} ya está disponible: pulsa «Actualizar» en el aviso de la página principal.",
                        "SharkDown {} is out: click «Update» in the notice on the main page.",
                        &[&version],
                    ),
                    theme::ACENTO,
                ),
                NewsCheck::Failed(error) => (trf("No se pudo buscar: {}", "Could not check: {}", &[&error]), theme::AVISO),
            };
            ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
        });
    }

    fn engine_status(&mut self, ui: &mut Ui) {
        let (version, checking, outcome) = match self.engine.lock() {
            Ok(engine) => (engine.version.clone(), engine.checking, engine.outcome.clone()),
            Err(_) => return,
        };
        let (text, color) = match version {
            None => (tr("Comprobando la versión…", "Checking the version…").to_string(), theme::TEXTO_SECUNDARIO),
            Some(Some(version)) => (trf("Versión {}", "Version {}", &[&version]), theme::TEXTO),
            Some(None) => (tr("El motor de descargas no responde.", "The download engine is not answering.").to_string(), theme::ERROR),
        };
        ui.label(RichText::new(text).color(color));
        let (text, color) = match (checking, outcome) {
            (true, _) => (tr("Buscando una versión nueva…", "Looking for a new version…").to_string(), theme::TEXTO_SECUNDARIO),
            (false, Some(Ok(YtdlpUpdate::UpToDate(_)))) => (tr("Está al día.", "It is up to date.").to_string(), theme::OK),
            (false, Some(Ok(YtdlpUpdate::Updated(version)))) => (trf("Actualizado a la versión {}.", "Updated to version {}.", &[&version]), theme::OK),
            (false, Some(Ok(YtdlpUpdate::Pending(version)))) => (
                trf("La versión {} se usará la próxima vez que abras SharkDown.", "Version {} will be used the next time you open SharkDown.", &[&version]),
                theme::AVISO,
            ),
            (false, Some(Err(error))) => (trf("No se pudo buscar una versión nueva: {}", "Could not look for a new version: {}", &[&error]), theme::AVISO),
            (false, None) => (String::new(), theme::TEXTO_SECUNDARIO),
        };
        if !text.is_empty() {
            ui.add(egui::Label::new(small(text, color)).wrap());
        }
        let hint = tr(
            "Los sitios cambian a menudo, así que SharkDown pone su motor de descargas al día solo cada vez que lo abres.",
            "Sites change often, so SharkDown updates its download engine by itself every time you open it.",
        );
        ui.add(egui::Label::new(small(hint, theme::TEXTO_SECUNDARIO)).wrap());
        ui.add_space(4.0);
        if widgets::button(ui, tr("Buscar ahora", "Check now"), ButtonKind::Plain, !checking).clicked() {
            check_engine(self.engine.clone(), self.tools.clone(), ui.ctx().clone());
        }
        ui.add_space(6.0);
    }

    // ---- Closing ----

    fn close_dialog(&mut self, ctx: &egui::Context) {
        if !self.confirm_close {
            return;
        }
        let active = self.downloads.active();
        if active == 0 {
            self.confirm_close = false;
            return;
        }
        let frame = egui::Frame::window(&ctx.global_style()).inner_margin(22.0);
        let response = egui::Modal::new(egui::Id::unique("cerrar")).frame(frame).backdrop_color(theme::VELO).show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.label(RichText::new(tr("¿Cerrar SharkDown?", "Close SharkDown?")).font(theme::bold(theme::TAM_TITULO)).color(theme::TEXTO));
            ui.add_space(6.0);
            let text = trf(
                "Hay {} descargas sin terminar. Si cierras, se cancelan.",
                "There are {} unfinished downloads. If you close, they are canceled.",
                &[&active.to_string()],
            );
            ui.add(egui::Label::new(RichText::new(text).color(theme::TEXTO_SECUNDARIO)).wrap());
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if widgets::button(ui, tr("Seguir descargando", "Keep downloading"), ButtonKind::Primary, true).clicked() {
                    self.confirm_close = false;
                }
                if widgets::button(ui, tr("Cerrar y cancelar", "Close and cancel"), ButtonKind::Plain, true).clicked() {
                    self.downloads.cancel_all();
                    self.closing = true;
                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                }
            });
        });
        if response.should_close() {
            self.confirm_close = false;
        }
    }
}

impl eframe::App for SharkDownApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // A second copy of SharkDown asked for this window.
        if Signals::take(&self.signals.show) {
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        // Closing with downloads running asks first.
        if ctx.input(|input| input.viewport().close_requested()) && !self.closing && self.downloads.active() > 0 {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.confirm_close = true;
        }
        // A new yt-dlp is in place: the next downloads use it.
        let engine_changed = self.engine.lock().map(|mut engine| std::mem::take(&mut engine.changed)).unwrap_or(false);
        if engine_changed {
            self.tools = Tools::locate();
            self.downloads.set_tools(self.tools.clone());
        }
        self.thumbnails.receive();
        self.update_lookup(ctx);
        self.paste_anywhere(ctx);
        // All downloads ended while the window was behind others: flash its button.
        let active = self.downloads.active();
        if self.was_active > 0 && active == 0 && !ctx.input(|input| input.viewport().focused.unwrap_or(true)) {
            ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
        }
        self.was_active = active;
        self.finish_self_update(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let jobs = self.downloads.jobs();
        ui.painter().rect_filled(ui.max_rect(), 0.0, theme::FONDO);
        egui::Panel::top("cabecera")
            .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(16, 12)))
            .show_separator_line(false)
            .show(ui, |ui| self.header(ui));
        egui::Panel::bottom("pie")
            .frame(egui::Frame::NONE.inner_margin(egui::Margin { left: 16, right: 16, top: 8, bottom: 10 }))
            .show_separator_line(false)
            .show(ui, |ui| self.footer(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(egui::Margin { left: 16, right: 8, top: 0, bottom: 0 }))
            .show(ui, |ui| match self.page {
                Page::Main => self.main_page(ui, &jobs),
                Page::Settings => self.settings_page(ui),
            });
        self.close_dialog(ui.ctx());
        self.remember_options();

        // Bars, pauses and spinners keep moving while something is going on.
        let moving = jobs.iter().any(|job| !job.status.finished() && bar(job).0.is_none());
        if moving || matches!(self.lookup, Lookup::Waiting(_) | Lookup::Loading) {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        } else if jobs.iter().any(|job| !job.status.finished()) {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        theme::FONDO.to_normalized_gamma_f32()
    }
}

/// Asks yt-dlp its version and brings a newer one if there is one, in the background.
fn check_engine(engine: Arc<Mutex<Engine>>, tools: Tools, wake: egui::Context) {
    match engine.lock() {
        Ok(mut engine) if !engine.checking => engine.checking = true,
        _ => return,
    }
    std::thread::spawn(move || {
        let version = downloads::ytdlp_version(&tools.ytdlp);
        if let Ok(mut engine) = engine.lock() {
            engine.version = Some(version.clone());
        }
        wake.request_repaint();
        let outcome = match tools::updated_ytdlp() {
            Some(destination) => update::update_ytdlp(&Http::new(), &Server::from_env(), version.as_deref(), &destination),
            None => Err(tr("no hay carpeta de datos", "there is no data folder").into()),
        };
        if let Ok(mut engine) = engine.lock() {
            if let Ok(YtdlpUpdate::Updated(new)) = &outcome {
                engine.version = Some(Some(new.clone()));
                engine.changed = true;
            }
            engine.outcome = Some(outcome);
            engine.checking = false;
        }
        wake.request_repaint();
    });
}

// ---- Small pieces ----

fn small(text: impl Into<String>, color: Color32) -> RichText {
    RichText::new(text).size(theme::TAM_TEXTO_PEQUENO).color(color)
}

/// The name of a field, in small capitals, as in SharkCut.
fn field_label(text: &str) -> RichText {
    RichText::new(text).font(theme::bold(10.5)).color(theme::TEXTO_SECUNDARIO).extra_letter_spacing(1.0)
}

fn section(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(theme::bold(theme::TAM_TEXTO)).color(theme::TEXTO));
    ui.add_space(4.0);
}

/// A raised panel as wide as the space there is.
fn card(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(theme::PANEL)
        .stroke(egui::Stroke::new(1.0, theme::BORDE))
        .corner_radius(theme::RADIO)
        .inner_margin(18.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui);
        });
}

/// The thumbnail at `url`, or an empty box of the same size while there is none.
fn thumbnail_box(ui: &mut Ui, thumbnails: &mut Thumbnails, url: Option<&str>, size: egui::Vec2) {
    match url.and_then(|url| thumbnails.get(url)) {
        Some(image) => {
            ui.add(image.fit_to_exact_size(size).maintain_aspect_ratio(false).corner_radius(theme::RADIO));
        }
        None => {
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            ui.painter().rect(rect, 4.0, theme::FONDO, egui::Stroke::new(1.0, theme::BORDE), egui::StrokeKind::Inside);
        }
    }
}

/// What a part of SharkDown does, without naming the program (the credits name them).
fn part_name(part: Missing) -> &'static str {
    match part {
        Missing::Ytdlp => tr("el motor de descargas", "the download engine"),
        Missing::Deno => tr("el componente para YouTube", "the YouTube component"),
        Missing::Ffmpeg => tr("el conversor de audio y video", "the audio and video converter"),
    }
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn quality_name(quality: Quality) -> String {
    match quality {
        Quality::Best => tr("Mejor disponible", "Best available").into(),
        Quality::UpTo(2160) => "2160p (4K)".into(),
        Quality::UpTo(1440) => "1440p (2K)".into(),
        Quality::UpTo(1080) => "1080p (Full HD)".into(),
        Quality::UpTo(720) => "720p (HD)".into(),
        Quality::UpTo(resolution) => format!("{resolution}p"),
    }
}

fn container_name(container: Container) -> &'static str {
    match container {
        Container::Mp4 => tr("MP4 (el más compatible)", "MP4 (the most compatible)"),
        Container::Mkv => tr("MKV (el formato original)", "MKV (the original format)"),
    }
}

fn audio_name(format: AudioFormat) -> &'static str {
    match format {
        AudioFormat::Mp3 => "MP3",
        AudioFormat::M4a => "M4A (AAC)",
        AudioFormat::Wav => tr("WAV (sin compresión)", "WAV (uncompressed)"),
        AudioFormat::Opus => "OPUS",
    }
}

fn clip_name(clip: &Clip) -> String {
    let start = clip.start.as_ref().map_or("0:00", |time| time.text.as_str());
    let end = clip.end.as_ref().map_or(tr("final", "end"), |time| time.text.as_str());
    format!("{start}–{end}")
}

/// «75» → «1:15»; «3725» → «1:02:05».
fn clock(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// «2400000» → «2.3 MB/s».
fn speed(bytes_per_second: f64) -> String {
    let kib = bytes_per_second / 1024.0;
    if kib >= 1024.0 {
        format!("{:.1} MB/s", kib / 1024.0)
    } else {
        format!("{kib:.0} KB/s")
    }
}

/// The fill of the bar (`None` moves from side to side) and its colour.
fn bar(job: &Job) -> (Option<f32>, Color32) {
    let fraction = Some(job.percent / 100.0);
    match job.status {
        Status::Done => (Some(1.0), theme::OK),
        Status::Failed | Status::Canceled | Status::Queued => (fraction, theme::ACENTO),
        Status::Running => match job.phase {
            Phase::Waiting => (fraction, theme::AVISO),
            Phase::Connecting | Phase::Merging | Phase::ExtractingAudio | Phase::Converting | Phase::Processing => {
                (None, theme::ACENTO)
            }
            _ => (fraction, theme::ACENTO),
        },
    }
}

fn status_line(job: &Job) -> String {
    let mut parts = vec![job.phase_text()];
    if job.status == Status::Running && job.phase == Phase::Downloading {
        parts.push(format!("{:.1} %", job.percent));
        if let Some(rate) = job.speed.filter(|rate| *rate > 0.0) {
            parts.push(speed(rate));
        }
        if let Some(eta) = job.eta.filter(|eta| *eta >= 0.0) {
            parts.push(trf("quedan {}", "{} left", &[&clock(eta)]));
        }
    }
    if job.status == Status::Done && job.files.len() > 1 {
        parts.push(trf("{} archivos", "{} files", &[&job.files.len().to_string()]));
    }
    parts.join(" · ")
}

fn status_color(job: &Job) -> Color32 {
    match job.status {
        Status::Done => theme::OK,
        Status::Failed => theme::ERROR,
        _ if job.phase == Phase::Waiting => theme::AVISO,
        _ => theme::TEXTO_SECUNDARIO,
    }
}
