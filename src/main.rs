//! Lasso: a launcher and clipboard history for macOS.

mod apps;
#[cfg(test)]
mod bench;
mod calc;
mod config;
mod history;
mod icons;
mod platform;
mod search;
mod update;
mod view;

use apps::App;
use config::Config;
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use history::{History, Kind};
use iced::futures::SinkExt;
use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{operation, scrollable};
use iced::{Event, Point, Size, Subscription, Task, event, mouse, window};
use platform::{Content, Frontmost};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub const ROW_H: f32 = 44.0;
pub const HEADER_H: f32 = 28.0;
pub const LIST_PAD: f32 = 6.0;
pub const QUERY_ID: &str = "query";
pub const LIST_ID: &str = "list";

/// `LASSO_DEBUG=1 lasso` logs panel and focus events to stderr.
fn debug(what: impl FnOnce() -> String) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ON.get_or_init(|| std::env::var_os("LASSO_DEBUG").is_some()) {
        eprintln!("lasso: {}", what());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Launcher,
    Clipboard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    All,
    Pinned,
    Text,
    Links,
    Images,
    Files,
    Colors,
}

impl Filter {
    pub const ALL: [Filter; 7] = [Filter::All, Filter::Pinned, Filter::Text, Filter::Links, Filter::Images, Filter::Files, Filter::Colors];

    pub fn label(self) -> &'static str {
        match self {
            Filter::All => "All",
            Filter::Pinned => "Pinned",
            Filter::Text => "Text",
            Filter::Links => "Links",
            Filter::Images => "Images",
            Filter::Files => "Files",
            Filter::Colors => "Colors",
        }
    }

    pub fn accepts(self, clip: &history::Clip) -> bool {
        match self {
            Filter::All => true,
            Filter::Pinned => clip.pinned,
            Filter::Text => clip.kind == Kind::Text,
            Filter::Links => clip.kind == Kind::Link,
            Filter::Images => clip.kind == Kind::Image,
            Filter::Files => clip.kind == Kind::Files,
            Filter::Colors => clip.kind == Kind::Color,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    ClipboardHistory,
    TogglePause,
    ClearHistory,
    LaunchAtLogin,
    ToggleTheme,
    OpenSettings,
    ReloadSettings,
    SleepDisplay,
    Update,
    Quit,
}

impl Cmd {
    const ALL: [Cmd; 10] = [
        Cmd::ClipboardHistory,
        Cmd::TogglePause,
        Cmd::ClearHistory,
        Cmd::LaunchAtLogin,
        Cmd::ToggleTheme,
        Cmd::OpenSettings,
        Cmd::ReloadSettings,
        Cmd::SleepDisplay,
        Cmd::Update,
        Cmd::Quit,
    ];

    /// Extra words the command should match.
    fn keywords(self) -> &'static str {
        match self {
            Cmd::ClipboardHistory => "paste copy",
            Cmd::TogglePause => "stop start capture privacy",
            Cmd::ClearHistory => "delete wipe erase",
            Cmd::LaunchAtLogin => "startup boot open",
            Cmd::ToggleTheme => "theme toggle light dark appearance mode color scheme",
            Cmd::OpenSettings => "preferences config hotkey",
            Cmd::ReloadSettings => "preferences config refresh",
            Cmd::SleepDisplay => "screen lock",
            Cmd::Update => "upgrade new version release install",
            Cmd::Quit => "exit close",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    Calc { expr: String, value: String },
    App(usize),
    Command(Cmd),
    Clip(u64),
    File(String),
    Web(String),
}

#[derive(Debug, Clone)]
pub enum Message {
    Started,
    HotKey(u32),
    /// A modifier-only hotkey fired; the index points into `Lasso::taps`.
    Tap(usize),
    Menu(String),
    /// A command from a header button.
    Run(Cmd),
    Poll,
    Query(String),
    Key(Key, Modifiers),
    Focused(window::Id),
    Unfocused(window::Id),
    Select(usize),
    Activate(usize),
    SetMode(Mode),
    SetFilter(Filter),
    Scrolled(scrollable::Viewport),
    SearchFiles(u64),
    Files(u64, Vec<String>),
    Apps(Vec<App>),
    Icons(Vec<(PathBuf, PathBuf)>),
    ImageStored(Option<(String, (u32, u32))>, Option<String>),
    /// Waiting for the previous app to be in front again: (attempt, its pid).
    Paste(u8, Option<i32>),
    PasteNow,
    Pin(u64),
    Delete(u64),
    Copy(u64),
    Shoot,
    Shot(window::Screenshot),
    /// The shelf's bottom edge was grabbed; `DragTo` follows the pointer until `DragEnd`.
    DragStart,
    DragTo(f32),
    DragEnd,
    /// A finished update check, and whether someone asked for it.
    UpdateChecked(Result<update::Release, String>, bool),
    UpdateInstalled(Result<PathBuf, String>),
    Noop,
}

/// A drag on the shelf's bottom edge: the shelf height when it was grabbed, and whether it moved yet.
#[derive(Clone, Copy, Debug)]
pub struct Drag {
    start: f32,
    moved: bool,
}

/// Window state worth keeping between launches (`ui.json`).
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct UiState {
    shelf_height: f32,
    tall_height: f32,
    theme: view::Theme,
}

impl Default for UiState {
    fn default() -> Self {
        Self { shelf_height: view::COMPACT_H, tall_height: view::TALL_H, theme: view::Theme::Dark }
    }
}


/// Command-line options, mostly for development and CI screenshots.
#[derive(Default)]
struct Args {
    show: Option<Mode>,
    query: String,
    screenshot: Option<PathBuf>,
    delay_ms: u64,
    demo: bool,
}

fn args() -> Args {
    let mut out = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--show" => out.show = Some(Mode::Launcher),
            "--clipboard" => out.show = Some(Mode::Clipboard),
            "--query" => out.query = it.next().unwrap_or_default(),
            "--screenshot" => out.screenshot = it.next().map(PathBuf::from),
            "--demo" => out.demo = true,
            "--delay" => out.delay_ms = it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            _ => {}
        }
    }
    out
}

pub struct Lasso {
    pub config: Config,
    pub history: History,
    pub apps: Vec<App>,
    /// App name → icon file, for the source-app badges on cards.
    pub app_icons: HashMap<String, PathBuf>,
    /// Apps whose icon was already attempted, so failures aren't retried on every scan.
    icons_tried: HashSet<PathBuf>,
    last_scan: Option<Instant>,
    usage: HashMap<String, u32>,
    clipboard: platform::Clipboard,
    fuzzy: search::Fuzzy,
    hotkeys: Option<GlobalHotKeyManager>,
    registered: Vec<HotKey>,
    launcher_key: Option<u32>,
    clipboard_key: Option<u32>,
    /// Modes opened by modifier-only hotkeys, by watcher index.
    taps: Vec<Mode>,
    /// Modifier taps need Accessibility; re-arm the watchers once it's granted.
    taps_need_trust: bool,
    last_trust_check: Instant,
    #[cfg(target_os = "macos")]
    tray: Option<view::Tray>,
    window: Option<window::Id>,
    pub visible: bool,
    focused: bool,
    pub mode: Mode,
    pub filter: Filter,
    pub query: String,
    pub sections: Vec<(String, Vec<Hit>)>,
    /// Clips per filter, in `Filter::ALL` order, for the pills.
    pub counts: [usize; 7],
    pub selected: usize,
    scroll_y: f32,
    view_h: f32,
    pub scroll_x: f32,
    pub view_w: f32,
    /// Top padding that keeps content below the menu bar / notch.
    pub inset: f32,
    files: Vec<String>,
    file_gen: u64,
    pub previous: Option<Frontmost>,
    pub paused: bool,
    pub armed_clear: bool,
    pub toast: Option<(String, Instant)>,
    pub at_login: bool,
    /// Dark or light panel; toggled from the header, the launcher or the menu bar.
    pub theme: view::Theme,
    /// The clipboard shelf's height, dragged by its bottom edge; `tall_h` is where a click expands it to.
    pub shelf_h: f32,
    tall_h: f32,
    /// Height from the top of the screen down to the Dock.
    room: f32,
    pub drag: Option<Drag>,
    /// A newer release than this one, once a check found it.
    pub update: Option<update::Release>,
    pub updating: bool,
    checking: bool,
    last_update_check: Option<Instant>,
    booted: Instant,
    args: Args,
}

fn main() -> iced::Result {
    if let Some(code) = update_cli() {
        std::process::exit(code);
    }
    let mut daemon = iced::daemon(Lasso::boot, Lasso::update, Lasso::view)
        .title(|_: &Lasso, _| "Lasso".to_string())
        .subscription(Lasso::subscription)
        .theme(|state: &Lasso, _| state.theme.iced())
        .style(|state: &Lasso, _| iced::theme::Style { background_color: iced::Color::TRANSPARENT, text_color: state.theme.palette().text })
        .default_font(view::FONT);
    for font in view::FONTS {
        daemon = daemon.font(font);
    }
    daemon.run()
}

/// Modifier taps are detected on the main thread and sent here, then into iced.
static TAPS: std::sync::LazyLock<(std::sync::mpsc::Sender<usize>, std::sync::Mutex<Option<std::sync::mpsc::Receiver<usize>>>)> =
    std::sync::LazyLock::new(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        (tx, std::sync::Mutex::new(Some(rx)))
    });

/// Hotkey and menu-bar events arrive on their own channels; forward them into iced.
fn external_events() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(32, async |mut out| {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        if let Some(taps) = TAPS.1.lock().ok().and_then(|mut rx| rx.take()) {
            let tx = tx.clone();
            std::thread::spawn(move || {
                while let Ok(i) = taps.recv() {
                    if tx.send(Message::Tap(i)).is_err() {
                        break;
                    }
                }
            });
        }
        let hotkeys = tx.clone();
        std::thread::spawn(move || {
            while let Ok(e) = GlobalHotKeyEvent::receiver().recv() {
                if e.state == HotKeyState::Pressed && hotkeys.send(Message::HotKey(e.id)).is_err() {
                    break;
                }
            }
        });
        #[cfg(target_os = "macos")]
        std::thread::spawn(move || {
            while let Ok(e) = tray_icon::menu::MenuEvent::receiver().recv() {
                if tx.send(Message::Menu(e.id.0)).is_err() {
                    break;
                }
            }
        });
        #[cfg(not(target_os = "macos"))]
        drop(tx);
        while let Some(message) = rx.recv().await {
            let _ = out.send(message).await;
        }
    })
}

/// `--check-update`, `--update-dry-run [url]` and `--update-from [url]`: the updater without
/// the panel, for CI. Without a URL they use the latest GitHub release.
fn update_cli() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).take(2).collect();
    let flag = args.first()?.as_str();
    let release = || match args.get(1) {
        Some(url) => Ok(update::Release { version: "local".into(), url: url.clone() }),
        None => update::latest(),
    };
    let result = match flag {
        "--check-update" => update::latest().map(|r| {
            format!("LASSO_UPDATE current={} latest={} newer={} url={}", update::CURRENT, r.version, update::is_newer(&r.version, update::CURRENT), r.url)
        }),
        "--update-dry-run" => release().and_then(|r| update::dry_run(&r).map(|()| format!("LASSO_UPDATE_OK {}", r.url))),
        "--update-from" => release().and_then(|r| update::install(&r).map(|b| format!("LASSO_UPDATED {}", b.display()))),
        _ => return None,
    };
    match result {
        Ok(line) => {
            println!("{line}");
            Some(0)
        }
        Err(e) => {
            eprintln!("lasso: update: {e}");
            Some(1)
        }
    }
}

fn load_ui(dir: &std::path::Path) -> UiState {
    std::fs::read(dir.join("ui.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn load_usage(dir: &std::path::Path) -> HashMap<String, u32> {
    std::fs::read(dir.join("usage.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

impl Lasso {
    fn boot() -> (Self, Task<Message>) {
        config::migrate_legacy();
        let (config, error) = config::load();
        let dir = config::data_dir();
        let args = args();
        let mut history = History::load(&dir, config.max_history);
        if args.demo {
            view::seed_demo(&mut history);
        }
        let ui = load_ui(&dir);
        let state = Self {
            // Scanned in the background right after start, so launch never waits on the disk.
            apps: Vec::new(),
            app_icons: HashMap::new(),
            icons_tried: HashSet::new(),
            last_scan: None,
            usage: load_usage(&dir),
            history,
            clipboard: platform::Clipboard::new(),
            fuzzy: search::Fuzzy::new(),
            hotkeys: None,
            registered: Vec::new(),
            launcher_key: None,
            clipboard_key: None,
            taps: Vec::new(),
            taps_need_trust: false,
            last_trust_check: Instant::now(),
            #[cfg(target_os = "macos")]
            tray: None,
            window: None,
            visible: false,
            focused: false,
            mode: Mode::Launcher,
            filter: Filter::All,
            query: String::new(),
            sections: Vec::new(),
            counts: [0; 7],
            selected: 0,
            scroll_y: 0.0,
            view_h: 0.0,
            scroll_x: 0.0,
            view_w: 0.0,
            inset: 0.0,
            files: Vec::new(),
            file_gen: 0,
            previous: None,
            paused: false,
            armed_clear: false,
            toast: error.map(|e| (e, Instant::now() + Duration::from_secs(8))),
            at_login: platform::launches_at_login(),
            theme: ui.theme,
            shelf_h: ui.shelf_height.max(view::COMPACT_H),
            tall_h: ui.tall_height.max(view::COMPACT_H + view::EXPAND_AT),
            room: 0.0,
            drag: None,
            update: None,
            updating: false,
            checking: false,
            last_update_check: None,
            booted: Instant::now(),
            config,
            args,
        };
        (state, Task::done(Message::Started))
    }

    fn subscription(&self) -> Subscription<Message> {
        // Pointer moves are only listened to while the shelf's edge is being dragged.
        let drag = match self.drag {
            Some(_) => event::listen_with(|event, _status, _id| match event {
                Event::Mouse(mouse::Event::CursorMoved { position }) => Some(Message::DragTo(position.y)),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Message::DragEnd),
                _ => None,
            }),
            None => Subscription::none(),
        };
        Subscription::batch([
            drag,
            Subscription::run(external_events),
            iced::time::every(Duration::from_millis(400)).map(|_| Message::Poll),
            event::listen_with(|event, _status, id| match event {
                Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) => Some(Message::Key(key, modifiers)),
                Event::Window(window::Event::Focused) => Some(Message::Focused(id)),
                Event::Window(window::Event::Unfocused) => Some(Message::Unfocused(id)),
                _ => None,
            }),
        ])
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        // Never log keystrokes or queries.
        if !matches!(message, Message::Poll | Message::Scrolled(_) | Message::Key(..) | Message::Query(_) | Message::DragTo(_)) {
            debug(|| format!("{message:?}").chars().take(160).collect());
        }
        match message {
            Message::Started => self.start(),
            Message::HotKey(id) if Some(id) == self.launcher_key => self.toggle(Mode::Launcher),
            Message::HotKey(id) if Some(id) == self.clipboard_key => self.toggle(Mode::Clipboard),
            Message::HotKey(_) => Task::none(),
            Message::Tap(i) => match self.taps.get(i).copied() {
                Some(mode) => self.toggle(mode),
                None => Task::none(),
            },
            Message::Menu(id) => match id.as_str() {
                "launcher" => self.show(Mode::Launcher),
                "clipboard" => self.show(Mode::Clipboard),
                "pause" => {
                    self.set_paused(!self.paused);
                    Task::none()
                }
                "settings" => self.run_command(Cmd::OpenSettings),
                "theme" => self.run_command(Cmd::ToggleTheme),
                // Open the launcher too, so the check's result and the download show somewhere.
                "update" => {
                    let show = if self.visible { Task::none() } else { self.show(Mode::Launcher) };
                    show.chain(self.run_command(Cmd::Update))
                }
                "quit" => self.run_command(Cmd::Quit),
                _ => Task::none(),
            },
            Message::Run(cmd) => self.run_command(cmd),
            Message::Poll => self.poll(),
            Message::Query(query) => {
                self.query = query;
                self.selected = 0;
                self.armed_clear = false;
                self.files.clear();
                self.refresh();
                let scroll = self.scroll_to_start();
                if self.mode == Mode::Launcher && self.config.file_search && self.query.trim().chars().count() >= 2 {
                    self.file_gen += 1;
                    let generation = self.file_gen;
                    let wait = Task::perform(tokio::time::sleep(Duration::from_millis(160)), move |_| Message::SearchFiles(generation));
                    return Task::batch([scroll, wait]);
                }
                scroll
            }
            Message::SearchFiles(generation) if generation == self.file_gen => {
                let query = self.query.trim().to_string();
                Task::perform(tokio::task::spawn_blocking(move || platform::find_files(&query)), move |found| {
                    Message::Files(generation, found.unwrap_or_default())
                })
            }
            Message::SearchFiles(_) => Task::none(),
            Message::Files(generation, found) => {
                if generation == self.file_gen && self.visible {
                    self.files = search::rank_files(found, self.query.trim(), 5);
                    self.refresh();
                }
                Task::none()
            }
            Message::Key(key, modifiers) => self.key(key, modifiers),
            Message::Focused(_) => {
                self.focused = self.visible;
                Task::none()
            }
            // Hide when the panel loses focus, but only after it really had it: some window
            // systems report "unfocused" while the window is still being shown.
            Message::Unfocused(id) if Some(id) == self.window && self.focused && self.args.screenshot.is_none() => self.hide(false),
            Message::Unfocused(_) => Task::none(),
            Message::Select(i) => {
                self.selected = i;
                self.armed_clear = false;
                Task::none()
            }
            Message::Activate(i) => self.activate(i, false),
            Message::SetMode(mode) => self.switch_mode(mode),
            Message::SetFilter(filter) => {
                self.filter = filter;
                self.selected = 0;
                self.refresh();
                self.scroll_to_start()
            }
            Message::Scrolled(viewport) => {
                let offset = viewport.absolute_offset();
                (self.scroll_x, self.scroll_y) = (offset.x, offset.y);
                (self.view_w, self.view_h) = (viewport.bounds().width, viewport.bounds().height);
                Task::none()
            }
            Message::Apps(apps) => {
                self.apps = apps;
                self.last_scan = Some(Instant::now());
                self.index_app_icons();
                // Sections hold indices into `apps`.
                self.refresh();
                let missing: Vec<App> = self.apps.iter().filter(|a| a.icon.is_none() && !self.icons_tried.contains(&a.path)).cloned().collect();
                if missing.is_empty() {
                    return Task::none();
                }
                self.icons_tried.extend(missing.iter().map(|a| a.path.clone()));
                let dir = self.history.dir.clone();
                Task::perform(tokio::task::spawn_blocking(move || apps::build_icons(missing, dir)), |r| Message::Icons(r.unwrap_or_default()))
            }
            Message::Icons(icons) => {
                let icons: HashMap<PathBuf, PathBuf> = icons.into_iter().collect();
                for app in &mut self.apps {
                    if let Some(icon) = icons.get(&app.path) {
                        app.icon = Some(icon.clone());
                    }
                }
                self.index_app_icons();
                Task::none()
            }
            Message::ImageStored(Some((key, size)), app) => {
                self.history.add_image(key, size, app);
                self.history.save();
                self.refresh();
                Task::none()
            }
            Message::ImageStored(None, _) => Task::none(),
            Message::Paste(attempt, pid) => {
                // Paste as soon as the previous app is in front again (usually a few ms),
                // instead of always waiting a fixed delay. Gives up waiting after ~250 ms.
                let front = platform::frontmost().map(|f| f.pid);
                let ready = match pid {
                    Some(pid) => front == Some(pid),
                    None => front.is_some(),
                };
                if ready || attempt >= 25 {
                    // One short beat for its window to take keyboard focus.
                    let settle = if ready { 15 } else { 0 };
                    return Task::perform(tokio::time::sleep(Duration::from_millis(settle)), |_| Message::PasteNow);
                }
                Task::perform(tokio::time::sleep(Duration::from_millis(10)), move |_| Message::Paste(attempt + 1, pid))
            }
            Message::PasteNow => {
                platform::post_paste();
                Task::none()
            }
            Message::Pin(id) => {
                self.history.toggle_pin(id);
                self.history.save();
                self.refresh();
                Task::none()
            }
            Message::Delete(id) => {
                self.history.delete(id);
                self.history.save();
                self.refresh();
                Task::none()
            }
            Message::Copy(id) => self.use_clip(id, true),
            Message::Shoot => match self.window {
                Some(id) => window::screenshot(id).map(Message::Shot),
                None => iced::exit(),
            },
            Message::Shot(shot) => {
                if let Some(path) = &self.args.screenshot {
                    let (w, h) = (shot.size.width, shot.size.height);
                    if let Some(img) = image::RgbaImage::from_raw(w, h, shot.rgba.to_vec()) {
                        let _ = img.save(path);
                        println!("LASSO_SHOT {} {w}x{h}", path.display());
                    }
                }
                iced::exit()
            }
            Message::DragStart => {
                self.drag = Some(Drag { start: self.shelf_h, moved: false });
                Task::none()
            }
            Message::DragTo(y) => {
                let Some(drag) = &mut self.drag else { return Task::none() };
                // The window's top stays put, so the pointer's y says where the bottom edge goes
                // (the edge was grabbed about halfway down its height).
                let height = (y - self.inset + view::GRAB_H / 2.0).round();
                if !drag.moved {
                    if (height - drag.start).abs() < 6.0 {
                        return Task::none();
                    }
                    drag.moved = true;
                }
                if (height - self.shelf_h).abs() < 1.0 { Task::none() } else { self.set_shelf(height) }
            }
            Message::DragEnd => {
                let Some(drag) = self.drag.take() else { return Task::none() };
                let task = if !drag.moved {
                    // A click on the edge flips between the strip and the tall grid.
                    self.toggle_shelf()
                } else if self.expanded() {
                    self.tall_h = self.shelf_h;
                    Task::none()
                } else {
                    // Let go between the two: settle back on the strip.
                    self.set_shelf(view::COMPACT_H)
                };
                self.save_ui();
                task
            }
            Message::UpdateChecked(result, manual) => {
                self.checking = false;
                let say = |me: &mut Self, text: String| {
                    if manual {
                        me.toast = Some((text, Instant::now() + Duration::from_secs(6)));
                    }
                };
                match result {
                    Ok(release) if update::is_newer(&release.version, update::CURRENT) => {
                        say(self, format!("Lasso {} is out: click Update to install it", release.version));
                        #[cfg(target_os = "macos")]
                        if let Some(tray) = &self.tray {
                            tray.update.set_text(format!("Install Lasso {}…", release.version));
                        }
                        self.update = Some(release);
                        self.refresh();
                    }
                    Ok(_) => say(self, format!("Lasso {} is up to date", update::CURRENT)),
                    Err(e) => {
                        debug(|| format!("update check failed: {e}"));
                        say(self, format!("Couldn't check for updates: {e}"));
                    }
                }
                Task::none()
            }
            Message::UpdateInstalled(Ok(bundle)) => {
                self.history.flush_now();
                self.save_ui();
                update::relaunch(&bundle);
                iced::exit()
            }
            Message::UpdateInstalled(Err(e)) => {
                self.updating = false;
                self.toast = Some((format!("Update failed: {e}"), Instant::now() + Duration::from_secs(10)));
                Task::none()
            }
            Message::Noop => Task::none(),
        }
    }

    /// Whether the clipboard shelf is pulled down into the tall grid.
    pub fn expanded(&self) -> bool {
        self.mode == Mode::Clipboard && self.shelf_h >= view::COMPACT_H + view::EXPAND_AT
    }

    /// The panel body for the current mode; the clipboard shelf's height is the dragged one.
    pub fn body(&self) -> Size {
        let size = view::body_size(self.mode);
        match self.mode {
            Mode::Launcher => size,
            Mode::Clipboard => Size::new(size.width, self.shelf_h),
        }
    }

    fn max_shelf(&self) -> f32 {
        let room = if self.room > 0.0 { self.room } else { 820.0 };
        (room - self.inset - 12.0).max(view::COMPACT_H)
    }

    /// Resizes the clipboard shelf, keeping its top edge on the screen's top.
    fn set_shelf(&mut self, height: f32) -> Task<Message> {
        let was = self.expanded();
        self.shelf_h = height.clamp(view::COMPACT_H, self.max_shelf());
        let resize = match self.window {
            Some(id) if self.visible && self.mode == Mode::Clipboard => {
                let size = Size::new(self.body().width + 2.0 * view::EAR, self.shelf_h + self.inset);
                if cfg!(target_os = "macos") {
                    // winit's resize keeps the bottom edge still on macOS; AppKit's own setFrame doesn't.
                    window::run(id, move |w| {
                        if let Ok(handle) = w.window_handle() {
                            platform::set_panel_height(handle.as_raw(), size.height);
                        }
                    })
                    .discard()
                } else {
                    window::resize(id, size)
                }
            }
            _ => Task::none(),
        };
        if was == self.expanded() {
            return resize;
        }
        // The strip scrolls sideways and the grid down: start the new one at the top, then
        // bring the selection into view.
        let snap = self.scroll_to_start();
        Task::batch([resize, snap.chain(self.scroll_into_view())])
    }

    fn toggle_shelf(&mut self) -> Task<Message> {
        if self.expanded() {
            self.tall_h = self.shelf_h;
            self.set_shelf(view::COMPACT_H)
        } else {
            self.set_shelf(self.tall_h.max(view::COMPACT_H + view::EXPAND_AT))
        }
    }

    fn save_ui(&self) {
        let state = UiState { shelf_height: self.shelf_h, tall_height: self.tall_h, theme: self.theme };
        if let Ok(json) = serde_json::to_vec(&state) {
            history::write_in_background(self.history.dir.join("ui.json"), json);
        }
    }

    fn set_theme(&mut self, theme: view::Theme) {
        if self.theme == theme {
            return;
        }
        self.theme = theme;
        #[cfg(target_os = "macos")]
        if let Some(tray) = &self.tray {
            tray.light_theme.set_checked(theme == view::Theme::Light);
        }
        self.save_ui();
    }

    /// Asks GitHub for the latest release in the background.
    fn check_updates(&mut self, manual: bool) -> Task<Message> {
        self.checking = true;
        self.last_update_check = Some(Instant::now());
        Task::perform(tokio::task::spawn_blocking(update::latest), move |r| {
            Message::UpdateChecked(r.unwrap_or_else(|e| Err(e.to_string())), manual)
        })
    }

    fn start(&mut self) -> Task<Message> {
        platform::init_app();
        platform::migrate_login_item();
        self.at_login = platform::launches_at_login();
        self.register_hotkeys();
        #[cfg(target_os = "macos")]
        {
            self.tray = view::make_tray(&self.config, self.theme);
        }
        let icons = self.scan_apps();
        // Create the panel hidden now so the first hotkey press is instant.
        let (id, open) = window::open(view::window_settings(false));
        self.window = Some(id);
        let tune = window::run(id, |w| {
            if let Ok(handle) = w.window_handle() {
                platform::tune_window(handle.as_raw());
            }
        })
        .discard();
        let mut setup = open.discard().chain(tune);
        if let Some(mode) = self.args.show {
            let query = self.args.query.clone();
            setup = setup.chain(self.show(mode)).chain(Task::done(Message::Query(query)));
            if self.args.screenshot.is_some() {
                setup = setup.chain(Task::perform(tokio::time::sleep(Duration::from_millis(self.args.delay_ms.max(2500))), |_| Message::Shoot));
            }
        }
        Task::batch([icons, setup])
    }

    fn register_hotkeys(&mut self) {
        if self.hotkeys.is_none() {
            self.hotkeys = GlobalHotKeyManager::new().map_err(|e| eprintln!("lasso: global hotkeys unavailable: {e}")).ok();
        }
        let Some(manager) = &self.hotkeys else { return };
        let _ = manager.unregister_all(&self.registered);
        self.registered.clear();
        let mut errors = Vec::new();
        let mut taps = Vec::new();
        self.taps.clear();
        for (spec, slot, mode) in [
            (&self.config.launcher_hotkey, &mut self.launcher_key, Mode::Launcher),
            (&self.config.clipboard_hotkey, &mut self.clipboard_key, Mode::Clipboard),
        ] {
            *slot = None;
            if let Some(mods) = platform::Mods::parse(spec) {
                taps.push(mods);
                self.taps.push(mode);
                continue;
            }
            match spec.parse::<HotKey>() {
                Ok(hotkey) => match manager.register(hotkey) {
                    Ok(()) => {
                        *slot = Some(hotkey.id());
                        self.registered.push(hotkey);
                    }
                    Err(e) => errors.push(format!("{spec}: {e}")),
                },
                Err(e) => errors.push(format!("{spec}: {e}")),
            }
        }
        self.taps_need_trust = !taps.is_empty() && !platform::accessibility_trusted(false);
        if self.taps_need_trust {
            // Seeing modifier taps in other apps needs Accessibility: ask once now.
            platform::accessibility_trusted(true);
        }
        platform::watch_modifier_taps(taps, |i| {
            let _ = TAPS.0.send(i);
        });
        if !errors.is_empty() {
            let text = format!("Hotkey problem: {}", errors.join("; "));
            eprintln!("lasso: {text}");
            self.toast = Some((text, Instant::now() + Duration::from_secs(8)));
        }
    }

    fn scan_apps(&self) -> Task<Message> {
        let dir = self.history.dir.clone();
        Task::perform(tokio::task::spawn_blocking(move || apps::scan(&dir)), |r| Message::Apps(r.unwrap_or_default()))
    }

    fn index_app_icons(&mut self) {
        self.app_icons = self.apps.iter().filter_map(|a| Some((a.name.clone(), a.icon.clone()?))).collect();
    }

    /// Scrolls the list or strip back to the start, and says so to the virtualized strip right away.
    fn scroll_to_start(&mut self) -> Task<Message> {
        (self.scroll_x, self.scroll_y) = (0.0, 0.0);
        operation::snap_to(LIST_ID, scrollable::RelativeOffset::START)
    }

    fn poll(&mut self) -> Task<Message> {
        // Changes are written at most once per tick, off the UI thread.
        self.history.flush();
        if self.toast.as_ref().is_some_and(|(_, until)| Instant::now() > *until) {
            self.toast = None;
        }
        // Look for a new version a little after launch, then every 6 hours.
        let due = match self.last_update_check {
            Some(at) => at.elapsed() > Duration::from_secs(6 * 3600),
            None => self.booted.elapsed() > Duration::from_secs(8),
        };
        if due && self.config.check_updates && !self.checking && self.update.is_none() {
            if updates_supported() {
                return self.check_updates(false);
            }
            self.last_update_check = Some(Instant::now());
        }
        // Once Accessibility is granted, re-arm the modifier-tap watchers so they see other apps.
        if self.taps_need_trust && self.last_trust_check.elapsed() > Duration::from_secs(2) {
            self.last_trust_check = Instant::now();
            if platform::accessibility_trusted(false) {
                self.register_hotkeys();
            }
        }
        let Some(copied) = self.clipboard.poll() else { return Task::none() };
        let ignored = copied.app_id.as_ref().is_some_and(|id| self.config.ignore_apps.iter().any(|x| x == id));
        if self.paused || copied.concealed || ignored {
            return Task::none();
        }
        let app = copied.app_name;
        let changed = match copied.content {
            Content::Text(text) => self.history.add_text(text, app),
            Content::Files(paths) => self.history.add_files(paths, app),
            Content::Image(bytes) => {
                if !self.config.capture_images {
                    return Task::none();
                }
                let dir = self.history.dir.clone();
                let max = self.config.max_image_mb * 1024 * 1024;
                return Task::perform(tokio::task::spawn_blocking(move || history::store_image(&dir, &bytes, max)), move |r| {
                    Message::ImageStored(r.ok().flatten(), app.clone())
                });
            }
        };
        if changed {
            self.history.save();
            self.refresh();
        }
        Task::none()
    }

    fn toggle(&mut self, mode: Mode) -> Task<Message> {
        if self.visible && self.mode == mode { self.hide(true) } else { self.show(mode) }
    }

    fn show(&mut self, mode: Mode) -> Task<Message> {
        let Some(id) = self.window else { return Task::none() };
        if !self.visible {
            self.previous = platform::frontmost();
            self.query.clear();
            self.toast = self.toast.take().filter(|(_, until)| Instant::now() < *until);
        }
        self.visible = true;
        self.mode = mode;
        self.filter = Filter::All;
        self.selected = 0;
        self.armed_clear = false;
        self.files.clear();
        self.at_login = platform::launches_at_login();
        self.refresh();
        platform::activate_self();
        // Pick up newly installed apps now and then, without making this open wait.
        let rescan = if mode == Mode::Launcher && self.last_scan.is_some_and(|t| t.elapsed() > Duration::from_secs(120)) {
            self.last_scan = Some(Instant::now());
            self.scan_apps()
        } else {
            Task::none()
        };
        let snap = self.scroll_to_start();
        let open = self.place(id)
            .chain(window::set_mode(id, window::Mode::Windowed))
            .chain(window::gain_focus(id))
            .chain(operation::focus(QUERY_ID))
            .chain(snap);
        Task::batch([open, rescan])
    }

    /// Hides the panel. `restore` hands focus back to the previous app (Escape, paste).
    fn hide(&mut self, restore: bool) -> Task<Message> {
        debug(|| format!("hide restore={restore} visible={}", self.visible));
        if !self.visible {
            return Task::none();
        }
        self.visible = false;
        self.focused = false;
        self.armed_clear = false;
        self.drag = None;
        let previous = self.previous.take();
        if restore {
            platform::restore_focus(previous.as_ref());
        }
        match self.window {
            Some(id) => window::set_mode(id, window::Mode::Hidden),
            None => Task::none(),
        }
    }

    fn switch_mode(&mut self, mode: Mode) -> Task<Message> {
        self.mode = mode;
        self.filter = Filter::All;
        self.selected = 0;
        self.refresh();
        let place = match self.window {
            Some(id) if self.visible => self.place(id),
            _ => Task::none(),
        };
        let snap = self.scroll_to_start();
        place.chain(Task::batch([operation::focus(QUERY_ID), snap]))
    }

    /// Sizes the window for the current mode and hangs it from the top of the screen under the mouse.
    fn place(&mut self, id: window::Id) -> Task<Message> {
        let width = self.body().width + 2.0 * view::EAR;
        let origin = platform::panel_origin(width);
        self.inset = origin.map_or(0.0, |p| p.inset);
        self.room = origin.map_or(0.0, |p| p.room);
        // A shelf dragged tall on a big screen still has to fit this one.
        self.shelf_h = self.shelf_h.clamp(view::COMPACT_H, self.max_shelf());
        let resize = window::resize(id, Size::new(width, self.body().height + self.inset));
        match origin {
            Some(p) => resize.chain(window::move_to(id, Point::new(p.x, p.y))),
            None => resize,
        }
    }

    fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        #[cfg(target_os = "macos")]
        if let Some(tray) = &self.tray {
            tray.pause.set_checked(paused);
        }
    }

    pub fn hits(&self) -> impl Iterator<Item = &Hit> {
        self.sections.iter().flat_map(|(_, hits)| hits.iter())
    }

    pub fn hit(&self, i: usize) -> Option<&Hit> {
        self.hits().nth(i)
    }

    fn refresh(&mut self) {
        self.sections = match self.mode {
            Mode::Launcher => self.launcher_results(),
            Mode::Clipboard => self.clipboard_results(),
        };
        self.sections.retain(|(_, hits)| !hits.is_empty());
        let count = self.hits().count();
        self.selected = self.selected.min(count.saturating_sub(1));
        let mut counts = [0; 7];
        for clip in &self.history.clips {
            for filter in Filter::ALL {
                counts[filter as usize] += usize::from(filter.accepts(clip));
            }
        }
        self.counts = counts;
    }

    fn launcher_results(&mut self) -> Vec<(String, Vec<Hit>)> {
        let query = self.query.trim().to_string();
        if query.is_empty() {
            let mut used: Vec<usize> = (0..self.apps.len()).filter(|&i| self.uses(i) > 0).collect();
            used.sort_by_key(|&i| std::cmp::Reverse(self.uses(i)));
            let mut suggestions: Vec<Hit> = used.into_iter().take(5).map(Hit::App).collect();
            suggestions.push(Hit::Command(Cmd::ClipboardHistory));
            let recent = self.history.clips.iter().take(4).map(|c| Hit::Clip(c.id)).collect();
            return vec![("Suggestions".into(), suggestions), ("Recent Clipboard".into(), recent)];
        }
        let mut sections = Vec::new();
        if let Some(value) = calc::eval(&query) {
            sections.push(("Calculator".into(), vec![Hit::Calc { expr: query.clone(), value: calc::format(value) }]));
        }
        let apps = search::apps(&mut self.fuzzy, &self.apps, &self.usage, &query, 8);
        sections.push(("Applications".into(), apps.into_iter().map(Hit::App).collect()));
        // Commands match on word prefixes ("clip hist", "set"), not loose fuzzy subsequences.
        let words = search::words(&query);
        let commands: Vec<Hit> = Cmd::ALL
            .into_iter()
            .filter(|c| cfg!(target_os = "macos") || !matches!(c, Cmd::LaunchAtLogin | Cmd::SleepDisplay | Cmd::Update))
            .filter(|c| {
                let hay = format!("{} {}", view::command_title(self, *c), c.keywords()).to_lowercase();
                words.iter().all(|w| hay.split_whitespace().any(|h| h.starts_with(w.as_str())))
            })
            .take(3)
            .map(Hit::Command)
            .collect();
        sections.push(("Commands".into(), commands));
        let clips = if query.chars().count() >= 2 {
            self.history.clips.iter().filter(|c| search::clip_matches(c, &words)).take(4).map(|c| Hit::Clip(c.id)).collect()
        } else {
            Vec::new()
        };
        sections.push(("Clipboard".into(), clips));
        sections.push(("Files".into(), self.files.iter().cloned().map(Hit::File).collect()));
        sections.push(("Web".into(), vec![Hit::Web(query)]));
        sections
    }

    /// Pinned first, then one group per day: Today, Yesterday, "Wed, Dec 17"…
    fn clipboard_results(&self) -> Vec<(String, Vec<Hit>)> {
        let words = search::words(&self.query);
        let today = history::local_midnight(history::now());
        let mut pinned = Vec::new();
        let mut days: Vec<(u64, Vec<Hit>)> = Vec::new();
        for clip in self.history.clips.iter().filter(|c| self.filter.accepts(c) && search::clip_matches(c, &words)) {
            if clip.pinned {
                pinned.push(Hit::Clip(clip.id));
                continue;
            }
            let day = if clip.used >= today { today } else { history::local_midnight(clip.used) };
            match days.iter_mut().find(|(d, _)| *d == day) {
                Some((_, hits)) => hits.push(Hit::Clip(clip.id)),
                None => days.push((day, vec![Hit::Clip(clip.id)])),
            }
        }
        let mut groups = vec![("Pinned".to_string(), pinned)];
        groups.extend(days.into_iter().map(|(day, hits)| (history::day_label(day, today), hits)));
        groups
    }

    fn uses(&self, app: usize) -> u32 {
        self.usage.get(&*self.apps[app].path.to_string_lossy()).copied().unwrap_or(0)
    }

    fn key(&mut self, key: Key, mods: Modifiers) -> Task<Message> {
        if !self.visible {
            return Task::none();
        }
        let count = self.hits().count();
        let step = |me: &mut Self, delta: isize| {
            if count > 0 {
                me.selected = (me.selected as isize + delta).clamp(0, count as isize - 1) as usize;
                me.armed_clear = false;
            }
            me.scroll_into_view()
        };
        let char_key = match &key {
            Key::Character(c) => Some(c.to_lowercase()),
            _ => None,
        };
        match (key, char_key.as_deref()) {
            (Key::Named(Named::Escape), _) => {
                if self.query.is_empty() {
                    self.hide(true)
                } else {
                    self.update(Message::Query(String::new()))
                }
            }
            // ⌘↓ pulls the shelf down into the tall grid, ⌘↑ folds it back into the strip.
            (Key::Named(Named::ArrowDown), _) if mods.command() && self.mode == Mode::Clipboard && !self.expanded() => {
                let task = self.toggle_shelf();
                self.save_ui();
                task
            }
            (Key::Named(Named::ArrowUp), _) if mods.command() && self.expanded() => {
                let task = self.toggle_shelf();
                self.save_ui();
                task
            }
            (Key::Named(Named::ArrowDown), _) if self.expanded() => self.grid_step(true),
            (Key::Named(Named::ArrowUp), _) if self.expanded() => self.grid_step(false),
            (Key::Named(Named::ArrowDown), _) => step(self, 1),
            (Key::Named(Named::ArrowUp), _) => step(self, -1),
            (Key::Named(Named::ArrowRight), _) if self.mode == Mode::Clipboard => step(self, 1),
            (Key::Named(Named::ArrowLeft), _) if self.mode == Mode::Clipboard => step(self, -1),
            (Key::Named(Named::PageDown), _) => step(self, 8),
            (Key::Named(Named::PageUp), _) => step(self, -8),
            (_, Some("n" | "j")) if mods.control() => step(self, 1),
            (_, Some("p" | "k")) if mods.control() => step(self, -1),
            (Key::Named(Named::Enter), _) => self.activate(self.selected, mods.command()),
            (Key::Named(Named::Tab), _) => {
                let other = if self.mode == Mode::Launcher { Mode::Clipboard } else { Mode::Launcher };
                self.switch_mode(other)
            }
            (_, Some(d)) if mods.command() && d.len() == 1 && ("1"..="9").contains(&d) => {
                let index = d.parse::<usize>().unwrap() - 1;
                self.activate(index, false)
            }
            (_, Some("p")) if mods.command() => match self.hit(self.selected) {
                Some(Hit::Clip(id)) => self.update(Message::Pin(*id)),
                _ => Task::none(),
            },
            (_, Some("x")) if mods.control() => match self.hit(self.selected) {
                Some(Hit::Clip(id)) => self.update(Message::Delete(*id)),
                _ => Task::none(),
            },
            (_, Some(",")) if mods.command() => self.run_command(Cmd::OpenSettings),
            (_, Some("[" | "]")) if mods.command() && self.mode == Mode::Clipboard => {
                let i = Filter::ALL.iter().position(|f| *f == self.filter).unwrap_or(0) as isize;
                let delta = if char_key.as_deref() == Some("]") { 1 } else { -1 };
                let next = Filter::ALL[(i + delta).rem_euclid(Filter::ALL.len() as isize) as usize];
                self.update(Message::SetFilter(next))
            }
            _ => Task::none(),
        }
    }

    /// Up or down one row in the tall grid, to the card nearest the same column.
    fn grid_step(&mut self, down: bool) -> Task<Message> {
        let cells = view::grid_cells(&self.sections);
        let Some(&(row, col)) = cells.get(self.selected) else { return Task::none() };
        let target = if down { row + 1 } else { row.wrapping_sub(1) };
        if let Some((i, _)) = cells.iter().enumerate().filter(|(_, (r, _))| *r == target).min_by_key(|(_, (_, c))| c.abs_diff(col)) {
            self.selected = i;
            self.armed_clear = false;
        }
        self.scroll_into_view()
    }

    /// Keeps the selection inside the scrolled viewport: rows in the launcher, cards in the shelf.
    fn scroll_into_view(&mut self) -> Task<Message> {
        if self.expanded() {
            let Some(top) = view::grid_row_top(&self.sections, self.selected) else { return Task::none() };
            let height = self.grid_view_h();
            let target = if top - view::GRID_TOP < self.scroll_y {
                // Show the day label too when it's the group's first row.
                Some((top - view::GRID_TOP - view::LABEL_H - view::LABEL_GAP).max(0.0))
            } else if top + view::CARD_H > self.scroll_y + height - view::GRID_TOP {
                Some(top + view::CARD_H - height + view::GRID_TOP * 2.0)
            } else {
                None
            };
            return match target {
                Some(y) => {
                    self.scroll_y = y;
                    operation::scroll_to(LIST_ID, scrollable::AbsoluteOffset { x: 0.0, y })
                }
                None => Task::none(),
            };
        }
        if self.mode == Mode::Clipboard {
            let mut x = view::STRIP_PAD;
            let mut index = 0;
            for (_, hits) in &self.sections {
                for _ in hits {
                    if index == self.selected {
                        let width = if self.view_w > 0.0 { self.view_w } else { view::body_size(Mode::Clipboard).width };
                        let (left, right) = (x, x + view::CARD_W);
                        let target = if left < self.scroll_x + view::STRIP_PAD {
                            Some((left - view::STRIP_PAD).max(0.0))
                        } else if right > self.scroll_x + width - view::STRIP_PAD {
                            Some(right - width + view::STRIP_PAD)
                        } else {
                            None
                        };
                        return match target {
                            Some(x) => {
                                self.scroll_x = x;
                                operation::scroll_to(LIST_ID, scrollable::AbsoluteOffset { x, y: 0.0 })
                            }
                            None => Task::none(),
                        };
                    }
                    x += view::CARD_W + view::CARD_GAP;
                    index += 1;
                }
                if !hits.is_empty() {
                    x += view::GROUP_GAP - view::CARD_GAP;
                }
            }
            return Task::none();
        }
        let mut y = LIST_PAD;
        let mut index = 0;
        for (_, hits) in &self.sections {
            y += HEADER_H;
            for _ in hits {
                if index == self.selected {
                    let (top, bottom) = (y, y + ROW_H);
                    let height = if self.view_h > 0.0 { self.view_h } else { view::body_size(Mode::Launcher).height - 94.0 };
                    let target = if top - HEADER_H < self.scroll_y {
                        Some((top - HEADER_H - LIST_PAD).max(0.0))
                    } else if bottom > self.scroll_y + height {
                        Some(bottom - height + LIST_PAD)
                    } else {
                        None
                    };
                    return match target {
                        Some(y) => {
                            self.scroll_y = y;
                            operation::scroll_to(LIST_ID, scrollable::AbsoluteOffset { x: 0.0, y })
                        }
                        None => Task::none(),
                    };
                }
                y += ROW_H;
                index += 1;
            }
        }
        Task::none()
    }

    fn activate(&mut self, index: usize, alternate: bool) -> Task<Message> {
        let Some(hit) = self.hit(index).cloned() else { return Task::none() };
        self.selected = index;
        match hit {
            Hit::Calc { value, .. } => {
                self.clipboard.write_text(&value);
                self.history.add_text(value, Some("Lasso".into()));
                self.history.save();
                self.hide(true)
            }
            Hit::App(i) => {
                let app = &self.apps[i];
                if alternate {
                    platform::reveal(&app.path.to_string_lossy());
                } else {
                    platform::launch_app(app);
                    *self.usage.entry(app.path.to_string_lossy().into_owned()).or_default() += 1;
                    if let Ok(json) = serde_json::to_vec(&self.usage) {
                        history::write_in_background(self.history.dir.join("usage.json"), json);
                    }
                }
                self.hide(false)
            }
            Hit::Command(cmd) => self.run_command(cmd),
            Hit::Clip(id) => self.use_clip(id, alternate),
            Hit::File(path) => {
                if alternate { platform::reveal(&path) } else { platform::open(&path) }
                self.hide(false)
            }
            Hit::Web(query) => {
                let encoded: String = query
                    .bytes()
                    .map(|b| match b {
                        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
                        b' ' => "+".to_string(),
                        _ => format!("%{b:02X}"),
                    })
                    .collect();
                platform::open(&self.config.search_url.replace("{query}", &encoded));
                self.hide(false)
            }
        }
    }

    /// Puts a clip on the clipboard and, unless `copy_only`, pastes it into the previous app.
    fn use_clip(&mut self, id: u64, copy_only: bool) -> Task<Message> {
        let Some(clip) = self.history.get(id).cloned() else { return Task::none() };
        match clip.kind {
            Kind::Image => {
                let Some(bytes) = clip.image.as_ref().and_then(|k| std::fs::read(self.history.image_path(k)).ok()) else {
                    self.toast = Some(("That image file is gone".into(), Instant::now() + Duration::from_secs(3)));
                    return Task::none();
                };
                self.clipboard.write_image(&bytes);
            }
            Kind::Files => self.clipboard.write_files(&clip.text.lines().map(String::from).collect::<Vec<_>>()),
            _ => self.clipboard.write_text(&clip.text),
        }
        self.history.touch(id);
        self.history.save();
        let pid = self.previous.as_ref().map(|p| p.pid);
        let hide = self.hide(true);
        if copy_only || !self.config.paste_on_enter {
            return hide;
        }
        if !platform::accessibility_trusted(false) {
            // Shows macOS's permission prompt once; the clip is already copied meanwhile.
            platform::accessibility_trusted(true);
            return hide;
        }
        hide.chain(Task::done(Message::Paste(0, pid)))
    }

    fn run_command(&mut self, cmd: Cmd) -> Task<Message> {
        match cmd {
            Cmd::ClipboardHistory => {
                self.query.clear();
                if self.visible { self.switch_mode(Mode::Clipboard) } else { self.show(Mode::Clipboard) }
            }
            Cmd::TogglePause => {
                self.set_paused(!self.paused);
                self.refresh();
                Task::none()
            }
            Cmd::ClearHistory => {
                if !self.armed_clear {
                    self.armed_clear = true;
                    return Task::none();
                }
                self.armed_clear = false;
                let removed = self.history.clear_unpinned();
                self.history.save();
                self.toast = Some((format!("Cleared {removed} items"), Instant::now() + Duration::from_secs(3)));
                self.refresh();
                Task::none()
            }
            Cmd::LaunchAtLogin => {
                platform::launch_at_login(!self.at_login);
                self.at_login = platform::launches_at_login();
                self.refresh();
                Task::none()
            }
            Cmd::ToggleTheme => {
                self.set_theme(self.theme.toggled());
                Task::none()
            }
            Cmd::OpenSettings => {
                platform::edit_text_file(&config::path().to_string_lossy());
                self.hide(false)
            }
            Cmd::ReloadSettings => {
                let (config, error) = config::load();
                self.config = config;
                self.history.max = self.config.max_history;
                self.toast = Some((error.unwrap_or_else(|| "Settings reloaded".into()), Instant::now() + Duration::from_secs(4)));
                self.register_hotkeys();
                self.refresh();
                Task::none()
            }
            Cmd::SleepDisplay => {
                let hide = self.hide(true);
                platform::sleep_display();
                hide
            }
            Cmd::Update => {
                if self.updating || self.checking {
                    return Task::none();
                }
                if !updates_supported() {
                    let why = update::current_bundle().err().unwrap_or_else(|| "updates are for the macOS app".into());
                    self.toast = Some((format!("Can't update here: {why}"), Instant::now() + Duration::from_secs(6)));
                    return Task::none();
                }
                let Some(release) = self.update.clone() else {
                    self.toast = Some(("Checking for updates…".into(), Instant::now() + Duration::from_secs(25)));
                    return self.check_updates(true);
                };
                self.updating = true;
                self.toast = Some((format!("Downloading Lasso {}…", release.version), Instant::now() + Duration::from_secs(900)));
                Task::perform(tokio::task::spawn_blocking(move || update::install(&release)), |r| {
                    Message::UpdateInstalled(r.unwrap_or_else(|e| Err(e.to_string())))
                })
            }
            Cmd::Quit => {
                self.history.flush_now();
                self.save_ui();
                iced::exit()
            }
        }
    }

    /// The tall grid's visible height: the shelf minus its search bar, pills and grab edge.
    pub fn grid_view_h(&self) -> f32 {
        self.shelf_h - view::CHROME_H
    }
}

/// Updates swap the macOS app bundle; other builds are run from source.
fn updates_supported() -> bool {
    cfg!(target_os = "macos") && update::current_bundle().is_ok()
}
