//! The panel UI: header, result list, clipboard preview, footer.

use crate::history::{self, Clip, History, Kind};
use crate::{Cmd, Filter, HEADER_H, Hit, LIST_ID, LIST_PAD, Message, Mode, Patina, QUERY_ID, ROW_H};
use iced::alignment::{Horizontal, Vertical};
use iced::widget::{Column, Space, button, column, container, image, mouse_area, row, scrollable, text, text_input};
use iced::{Background, Border, Color, ContentFit, Element, Fill, Font, gradient, window};

pub const TEXT: Color = Color::from_rgb8(0xEC, 0xED, 0xEE);
pub const MUTED: Color = Color::from_rgb8(0x8E, 0x94, 0x9C);
const DIM: Color = Color::from_rgba8(255, 255, 255, 0.36);
const PANEL: Color = Color::from_rgba8(21, 22, 25, 0.97);
const LINE: Color = Color::from_rgba8(255, 255, 255, 0.07);
const CHIP: Color = Color::from_rgba8(255, 255, 255, 0.07);
/// Verdigris, the green of weathered copper.
pub const ACCENT: Color = Color::from_rgb8(0x5C, 0xC8, 0xB2);
const COPPER: Color = Color::from_rgb8(0xD9, 0x83, 0x4F);
const SELECTED: Color = Color::from_rgba8(92, 200, 178, 0.14);

pub fn window_settings(visible: bool) -> window::Settings {
    window::Settings {
        size: iced::Size::new(crate::WIDTH, crate::HEIGHT),
        position: window::Position::Centered,
        visible,
        resizable: false,
        minimizable: false,
        decorations: false,
        transparent: true,
        level: window::Level::AlwaysOnTop,
        exit_on_close_request: false,
        #[cfg(target_os = "macos")]
        platform_specific: window::settings::PlatformSpecific {
            title_hidden: true,
            titlebar_transparent: true,
            fullsize_content_view: true,
        },
        ..window::Settings::default()
    }
}

impl Patina {
    pub fn view(&self, _window: window::Id) -> Element<'_, Message> {
        let body: Element<'_, Message> = match self.mode {
            Mode::Launcher => self.list(),
            Mode::Clipboard => column![
                self.chips(),
                divider(),
                row![container(self.list()).width(330), vdivider(), self.preview()].height(Fill),
            ]
            .into(),
        };
        let panel = column![self.header(), divider(), container(body).height(Fill), divider(), self.footer()];
        container(panel)
            .width(Fill)
            .height(Fill)
            .style(|_| container::Style {
                background: Some(PANEL.into()),
                border: Border { color: Color::from_rgba8(255, 255, 255, 0.12), width: 1.0, radius: 14.0.into() },
                text_color: Some(TEXT),
                ..container::Style::default()
            })
            .into()
    }

    fn header(&self) -> Element<'_, Message> {
        let placeholder = match self.mode {
            Mode::Launcher => "Search apps, files and clipboard, or type math",
            Mode::Clipboard => "Search clipboard history",
        };
        let input = text_input(placeholder, &self.query)
            .id(QUERY_ID)
            .on_input(Message::Query)
            .size(20)
            .padding(0)
            .style(|_, _| text_input::Style {
                background: Background::Color(Color::TRANSPARENT),
                border: Border::default(),
                icon: MUTED,
                placeholder: DIM,
                value: TEXT,
                selection: Color { a: 0.35, ..ACCENT },
            });
        let tab = |label: &'static str, mode: Mode| {
            let active = self.mode == mode;
            button(text(label).size(12))
                .padding([4, 10])
                .on_press(Message::SetMode(mode))
                .style(move |_, status| button::Style {
                    background: active.then(|| Background::Color(Color::from_rgba8(255, 255, 255, 0.10))),
                    text_color: if active || status == button::Status::Hovered { TEXT } else { MUTED },
                    border: Border { radius: 6.0.into(), ..Border::default() },
                    ..button::Style::default()
                })
        };
        let tabs = container(row![tab("Launcher", Mode::Launcher), tab("Clipboard", Mode::Clipboard)].spacing(2))
            .padding(2)
            .style(|_| container::Style {
                background: Some(CHIP.into()),
                border: Border { radius: 8.0.into(), ..Border::default() },
                ..container::Style::default()
            });
        row![mark(20.0), input, tabs].spacing(14).align_y(Vertical::Center).padding([0, 18]).height(60).into()
    }

    fn chips(&self) -> Element<'_, Message> {
        let chips = Filter::ALL.into_iter().map(|filter| {
            let count = self.history.clips.iter().filter(|c| filter.accepts(c)).count();
            let active = self.filter == filter;
            let label = if filter == Filter::All { filter.label().to_string() } else { format!("{} {count}", filter.label()) };
            button(text(label).size(12))
                .padding([3, 10])
                .on_press(Message::SetFilter(filter))
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if active {
                        SELECTED
                    } else if status == button::Status::Hovered {
                        CHIP
                    } else {
                        Color::TRANSPARENT
                    })),
                    text_color: if active { ACCENT } else { MUTED },
                    border: Border { radius: 12.0.into(), ..Border::default() },
                    ..button::Style::default()
                })
                .into()
        });
        row(chips).spacing(4).padding([0, 14]).height(38).align_y(Vertical::Center).into()
    }

    fn list(&self) -> Element<'_, Message> {
        if self.sections.is_empty() {
            let (title, detail) = match (self.mode, self.query.is_empty() && self.filter == Filter::All) {
                (Mode::Clipboard, true) => ("Nothing copied yet", "Copy text, links, images, files or colors. They stay on this Mac."),
                _ => ("No matches", "Try fewer or different words."),
            };
            return container(column![text(title).size(15), text(detail).size(12.5).color(MUTED)].spacing(6).align_x(Horizontal::Center))
                .center(Fill)
                .padding(24)
                .into();
        }
        let mut list = Column::new().padding([LIST_PAD, 8.0]);
        let mut index = 0;
        for (title, hits) in &self.sections {
            list = list.push(
                container(text(title.to_uppercase()).size(10.5).color(DIM))
                    .height(HEADER_H)
                    .padding(iced::Padding { left: 10.0, bottom: 6.0, ..iced::Padding::ZERO })
                    .align_y(Vertical::Bottom),
            );
            for hit in hits {
                list = list.push(self.row(index, hit));
                index += 1;
            }
        }
        scrollable(list)
            .id(LIST_ID)
            .on_scroll(Message::Scrolled)
            .height(Fill)
            .direction(scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(4).scroller_width(4).margin(2)))
            .style(|theme, status| {
                let mut style = scrollable::default(theme, status);
                style.vertical_rail.background = None;
                style.vertical_rail.border = Border::default();
                style.vertical_rail.scroller.background = Background::Color(Color::from_rgba8(255, 255, 255, 0.16));
                style.vertical_rail.scroller.border = Border { radius: 2.0.into(), ..Border::default() };
                style
            })
            .into()
    }

    fn row<'a>(&'a self, index: usize, hit: &'a Hit) -> Element<'a, Message> {
        let selected = index == self.selected;
        let compact = self.mode == Mode::Clipboard;
        let limit = if compact { 30 } else { 70 };
        let (icon, title, subtitle) = self.describe(hit);
        let accessory: Element<'a, Message> = if selected && !compact {
            text(format!("{} ↵", primary_action(self, hit))).size(11.5).color(MUTED).into()
        } else if index < 9 {
            text(format!("⌘{}", index + 1)).size(11).color(DIM).into()
        } else {
            Space::new().into()
        };
        let content = row![
            icon,
            column![
                text(truncate(&title, limit)).size(14).wrapping(text::Wrapping::None),
                text(truncate(&subtitle, limit + 12)).size(11.5).color(MUTED).wrapping(text::Wrapping::None),
            ]
            .spacing(2)
            .width(Fill),
            accessory,
        ]
        .spacing(12)
        .align_y(Vertical::Center)
        .padding([0, 10]);
        let body = container(content).height(ROW_H).width(Fill).align_y(Vertical::Center).clip(true).style(move |_| container::Style {
            background: selected.then(|| Background::Color(SELECTED)),
            border: Border { radius: 8.0.into(), ..Border::default() },
            ..container::Style::default()
        });
        let area = mouse_area(body);
        if compact {
            area.on_press(Message::Select(index)).on_double_click(Message::Activate(index)).into()
        } else {
            area.on_press(Message::Activate(index)).into()
        }
    }

    fn describe<'a>(&'a self, hit: &'a Hit) -> (Element<'a, Message>, String, String) {
        match hit {
            Hit::Calc { expr, value } => (glyph("=", ACCENT), value.clone(), format!("{expr}  ·  ↵ copies the result")),
            Hit::App(i) => {
                let app = &self.apps[*i];
                let icon = match &app.icon {
                    Some(path) => image(image::Handle::from_path(path)).width(28).height(28).into(),
                    None => letter(&app.name),
                };
                (icon, app.name.clone(), "Application".into())
            }
            Hit::Command(cmd) => (glyph("›", COPPER), command_title(self, *cmd), command_subtitle(self, *cmd)),
            Hit::Clip(id) => match self.history.get(*id) {
                Some(clip) => (clip_icon(&self.history, clip), clip.title(), clip_subtitle(clip)),
                None => (glyph("?", MUTED), "Missing".into(), String::new()),
            },
            Hit::File(path) => {
                let name = path.rsplit('/').next().unwrap_or(path).to_string();
                (glyph("◰", MUTED), name, tilde(path.rsplit_once('/').map_or(path, |(dir, _)| dir)))
            }
            Hit::Web(query) => {
                let site = self.config.search_url.split('/').nth(2).unwrap_or("the web").trim_start_matches("www.").to_string();
                (glyph("↗", MUTED), format!("Search for “{query}”"), site)
            }
        }
    }

    fn preview(&self) -> Element<'_, Message> {
        let clip = match self.hit(self.selected) {
            Some(Hit::Clip(id)) => self.history.get(*id),
            _ => None,
        };
        let Some(clip) = clip else {
            return container(text("Select a clip to preview it").size(12.5).color(MUTED)).center(Fill).into();
        };
        let content: Element<'_, Message> = match clip.kind {
            Kind::Image => match &clip.image {
                Some(key) => image(image::Handle::from_path(self.history.thumb_path(key))).content_fit(ContentFit::Contain).width(Fill).height(Fill).into(),
                None => Space::new().into(),
            },
            Kind::Color => {
                let [r, g, b, a] = clip.color().unwrap_or([0, 0, 0, 255]);
                let swatch = Color::from_rgba8(r, g, b, a as f32 / 255.0);
                column![
                    container(Space::new()).width(Fill).height(96).style(move |_| container::Style {
                        background: Some(swatch.into()),
                        border: Border { color: LINE, width: 1.0, radius: 12.0.into() },
                        ..container::Style::default()
                    }),
                    text(clip.text.clone()).size(20),
                    text(format!("rgb({r}, {g}, {b})   #{r:02X}{g:02X}{b:02X}   alpha {:.0}%", a as f32 / 2.55)).size(12).color(MUTED),
                ]
                .spacing(10)
                .into()
            }
            Kind::Files => scrollable(column(clip.text.lines().map(|p| text(tilde(p)).size(12.5).into())).spacing(6)).height(Fill).into(),
            Kind::Text | Kind::Link => {
                let shown: String = clip.text.chars().take(6000).collect();
                let font = if looks_like_code(&clip.text) { Font::MONOSPACE } else { Font::DEFAULT };
                scrollable(text(shown).size(13).font(font).color(if clip.kind == Kind::Link { ACCENT } else { TEXT })).height(Fill).into()
            }
        };
        let size = match clip.kind {
            Kind::Image => clip.size.map_or(String::new(), |(w, h)| format!("{w} × {h}")),
            Kind::Color => clip.color().map_or(String::new(), |[r, g, b, _]| format!("#{r:02X}{g:02X}{b:02X}")),
            Kind::Files => format!("{} item{}", clip.text.lines().count(), if clip.text.lines().count() == 1 { "" } else { "s" }),
            _ => {
                let words = clip.text.split_whitespace().count();
                format!("{} characters · {words} word{}", clip.text.chars().count(), if words == 1 { "" } else { "s" })
            }
        };
        let meta = column![
            fact("Source", clip.app.clone().unwrap_or_else(|| "Unknown".into())),
            fact("Copied", ago(clip.used)),
            fact("Times copied", clip.count.max(1).to_string()),
            fact("Size", size),
        ]
        .spacing(5);
        let paste = if self.config.paste_on_enter { "Paste" } else { "Copy" };
        let actions = row![
            action(paste, "↵", Message::Activate(self.selected), true),
            action("Copy", "⌘↵", Message::Copy(clip.id), false),
            action(if clip.pinned { "Unpin" } else { "Pin" }, "⌘P", Message::Pin(clip.id), false),
            action("Delete", "⌃X", Message::Delete(clip.id), false),
        ]
        .spacing(6);
        column![
            container(content).height(Fill).width(Fill).padding(16),
            divider(),
            container(column![meta, actions].spacing(12)).padding(14),
        ]
        .width(Fill)
        .into()
    }

    fn footer(&self) -> Element<'_, Message> {
        let left: Element<'_, Message> = match &self.toast {
            Some((message, _)) => text(message.clone()).size(12).color(ACCENT).into(),
            None => {
                let mut hints = vec![];
                if let Some(hit) = self.hit(self.selected) {
                    hints.push(key_hint("↵", primary_action(self, hit)));
                    if let Some(alt) = alternate_action(hit) {
                        hints.push(key_hint("⌘↵", alt));
                    }
                }
                hints.push(key_hint("⇥", if self.mode == Mode::Launcher { "Clipboard" } else { "Launcher" }));
                hints.push(key_hint("esc", "Close"));
                row(hints).spacing(16).into()
            }
        };
        let mut right = row![].spacing(8).align_y(Vertical::Center);
        if self.paused {
            right = right.push(text("Capture paused").size(11.5).color(COPPER));
        }
        right = right.push(mark(10.0)).push(text("Patina").size(11.5).color(MUTED));
        row![left, Space::new().width(Fill), right].align_y(Vertical::Center).padding([0, 16]).height(36).into()
    }
}

fn primary_action(state: &Patina, hit: &Hit) -> String {
    match hit {
        Hit::Calc { .. } => "Copy".into(),
        Hit::App(_) | Hit::File(_) => "Open".into(),
        Hit::Command(_) => "Run".into(),
        Hit::Clip(_) if state.config.paste_on_enter => match &state.previous {
            Some(app) if !app.name.is_empty() => format!("Paste in {}", app.name),
            _ => "Paste".into(),
        },
        Hit::Clip(_) => "Copy".into(),
        Hit::Web(_) => "Search".into(),
    }
}

fn alternate_action(hit: &Hit) -> Option<&'static str> {
    match hit {
        Hit::App(_) | Hit::File(_) => Some(if cfg!(target_os = "macos") { "Reveal in Finder" } else { "Show folder" }),
        Hit::Clip(_) => Some("Copy only"),
        _ => None,
    }
}

pub fn command_title(state: &Patina, cmd: Cmd) -> String {
    match cmd {
        Cmd::ClipboardHistory => "Clipboard History".into(),
        Cmd::TogglePause if state.paused => "Resume Clipboard Capture".into(),
        Cmd::TogglePause => "Pause Clipboard Capture".into(),
        Cmd::ClearHistory => "Clear Clipboard History".into(),
        Cmd::LaunchAtLogin if state.at_login => "Turn Off Launch at Login".into(),
        Cmd::LaunchAtLogin => "Launch at Login".into(),
        Cmd::OpenSettings => "Open Settings".into(),
        Cmd::ReloadSettings => "Reload Settings".into(),
        Cmd::SleepDisplay => "Sleep Display".into(),
        Cmd::Quit => "Quit Patina".into(),
    }
}

fn command_subtitle(state: &Patina, cmd: Cmd) -> String {
    match cmd {
        Cmd::ClipboardHistory => {
            let n = state.history.clips.len();
            format!("{n} item{}  ·  {}", if n == 1 { "" } else { "s" }, pretty_hotkey(&state.config.clipboard_hotkey))
        }
        Cmd::TogglePause if state.paused => "New copies are not being recorded".into(),
        Cmd::TogglePause => "Stop recording new copies for a while".into(),
        Cmd::ClearHistory if state.armed_clear => {
            let n = state.history.clips.iter().filter(|c| !c.pinned).count();
            format!("Press ↵ again to delete {n} items. Pinned items stay.")
        }
        Cmd::ClearHistory => "Pinned items are kept".into(),
        Cmd::LaunchAtLogin => "Start Patina when you log in".into(),
        Cmd::OpenSettings => "Hotkeys, history size and ignored apps (config.toml)".into(),
        Cmd::ReloadSettings => "Apply changes from config.toml".into(),
        Cmd::SleepDisplay => "Turn the screen off now".into(),
        Cmd::Quit => "Stop Patina and its hotkeys".into(),
    }
}

/// "cmd+shift+KeyV" → "⇧⌘V", in macOS modifier order.
pub fn pretty_hotkey(spec: &str) -> String {
    let parts: Vec<String> = spec.split('+').map(|p| p.trim().to_lowercase()).collect();
    let mut out = String::new();
    for (names, symbol) in [
        (&["ctrl", "control"][..], "⌃"),
        (&["alt", "option"][..], "⌥"),
        (&["shift"][..], "⇧"),
        (&["cmd", "command", "super", "meta"][..], "⌘"),
    ] {
        if parts.iter().any(|p| names.contains(&p.as_str())) {
            out.push_str(symbol);
        }
    }
    if let Some(key) = spec.split('+').next_back() {
        let key = key.trim();
        out.push_str(key.strip_prefix("Key").or_else(|| key.strip_prefix("Digit")).unwrap_or(key));
    }
    out
}

fn clip_subtitle(clip: &Clip) -> String {
    let kind = match clip.kind {
        Kind::Text => "Text",
        Kind::Link => "Link",
        Kind::Color => "Color",
        Kind::Image => "Image",
        Kind::Files => "Files",
    };
    let mut parts = vec![clip.app.clone().unwrap_or_else(|| kind.into()), ago(clip.used)];
    if clip.pinned {
        parts.push("Pinned".into());
    }
    parts.join("  ·  ")
}

fn clip_icon<'a>(history: &History, clip: &Clip) -> Element<'a, Message> {
    match clip.kind {
        Kind::Image => match &clip.image {
            Some(key) => container(image(image::Handle::from_path(history.thumb_path(key))).content_fit(ContentFit::Cover).width(28).height(28))
                .clip(true)
                .style(|_| container::Style { border: Border { radius: 6.0.into(), ..Border::default() }, ..container::Style::default() })
                .into(),
            None => glyph("▣", MUTED),
        },
        Kind::Color => {
            let [r, g, b, a] = clip.color().unwrap_or([0, 0, 0, 255]);
            let swatch = Color::from_rgba8(r, g, b, a as f32 / 255.0);
            container(Space::new())
                .width(28)
                .height(28)
                .style(move |_| container::Style {
                    background: Some(swatch.into()),
                    border: Border { color: Color::from_rgba8(255, 255, 255, 0.2), width: 1.0, radius: 7.0.into() },
                    ..container::Style::default()
                })
                .into()
        }
        Kind::Link => glyph("://", ACCENT),
        Kind::Files => glyph("◰", MUTED),
        Kind::Text if looks_like_code(&clip.text) => glyph("{ }", COPPER),
        Kind::Text => glyph("Aa", MUTED),
    }
}

/// A 28×28 tile with a short symbol.
fn glyph<'a>(symbol: &'a str, color: Color) -> Element<'a, Message> {
    container(text(symbol).size(12).color(color))
        .width(28)
        .height(28)
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
        .style(move |_| container::Style {
            background: Some(Color { a: 0.12, ..color }.into()),
            border: Border { radius: 7.0.into(), ..Border::default() },
            ..container::Style::default()
        })
        .into()
}

/// App without an icon: its initial on a tinted tile.
fn letter<'a>(name: &str) -> Element<'a, Message> {
    const TINTS: [Color; 5] = [ACCENT, COPPER, Color::from_rgb8(0x7A, 0x9C, 0xF0), Color::from_rgb8(0xC0, 0x84, 0xE0), Color::from_rgb8(0xE0, 0xC0, 0x5A)];
    let tint = TINTS[name.bytes().map(usize::from).sum::<usize>() % TINTS.len()];
    let initial = name.chars().next().unwrap_or('?').to_uppercase().to_string();
    container(text(initial).size(14).color(tint))
        .width(28)
        .height(28)
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
        .style(move |_| container::Style {
            background: Some(Color { a: 0.16, ..tint }.into()),
            border: Border { radius: 7.0.into(), ..Border::default() },
            ..container::Style::default()
        })
        .into()
}

/// The Patina mark: a copper-to-verdigris tile.
fn mark<'a>(size: f32) -> Element<'a, Message> {
    container(Space::new())
        .width(size)
        .height(size)
        .style(move |_| container::Style {
            background: Some(Background::Gradient(gradient::Linear::new(std::f32::consts::FRAC_PI_4).add_stop(0.0, COPPER).add_stop(1.0, ACCENT).into())),
            border: Border { radius: (size * 0.3).into(), ..Border::default() },
            ..container::Style::default()
        })
        .into()
}

fn key_hint<'a>(key: &'a str, label: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    row![
        container(text(key).size(10.5).color(TEXT)).padding([1, 6]).style(|_| container::Style {
            background: Some(CHIP.into()),
            border: Border { radius: 4.0.into(), ..Border::default() },
            ..container::Style::default()
        }),
        text(label).size(11.5).color(MUTED),
    ]
    .spacing(6)
    .align_y(Vertical::Center)
    .into()
}

fn fact<'a>(label: &'a str, value: String) -> Element<'a, Message> {
    row![text(label).size(11.5).color(MUTED).width(96), text(value).size(11.5)].into()
}

fn action<'a>(label: &'a str, key: &'a str, message: Message, primary: bool) -> Element<'a, Message> {
    button(row![text(label).size(12), text(key).size(10.5).color(if primary { PANEL } else { DIM })].spacing(6).align_y(Vertical::Center))
        .padding([5, 10])
        .on_press(message)
        .style(move |_, status| {
            let hovered = status == button::Status::Hovered;
            button::Style {
                background: Some(Background::Color(match (primary, hovered) {
                    (true, false) => ACCENT,
                    (true, true) => Color { a: 0.85, ..ACCENT },
                    (false, false) => CHIP,
                    (false, true) => Color::from_rgba8(255, 255, 255, 0.12),
                })),
                text_color: if primary { PANEL } else { TEXT },
                border: Border { radius: 7.0.into(), ..Border::default() },
                ..button::Style::default()
            }
        })
        .into()
}

fn divider<'a>() -> Element<'a, Message> {
    container(Space::new()).width(Fill).height(1).style(|_| container::Style { background: Some(LINE.into()), ..container::Style::default() }).into()
}

fn vdivider<'a>() -> Element<'a, Message> {
    container(Space::new()).width(1).height(Fill).style(|_| container::Style { background: Some(LINE.into()), ..container::Style::default() }).into()
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() } else { s.chars().take(max.saturating_sub(1)).collect::<String>() + "…" }
}

fn tilde(path: &str) -> String {
    match dirs::home_dir() {
        Some(home) => match path.strip_prefix(&*home.to_string_lossy()) {
            Some(rest) => format!("~{rest}"),
            None => path.to_string(),
        },
        None => path.to_string(),
    }
}

pub fn ago(timestamp: u64) -> String {
    let secs = history::now().saturating_sub(timestamp);
    match secs {
        0..45 => "just now".into(),
        45..3600 => format!("{}m ago", (secs / 60).max(1)),
        3600..86_400 => format!("{}h ago", secs / 3600),
        86_400..1_209_600 => format!("{}d ago", secs / 86_400),
        _ => format!("{}w ago", secs / 604_800),
    }
}

fn looks_like_code(s: &str) -> bool {
    let lines = s.lines().count().max(1);
    let marks = s.matches(['{', '}', ';', '(', ')', '=', '<', '>']).count();
    marks >= 4 && marks * 4 >= lines || s.starts_with("fn ") || s.starts_with("import ") || s.starts_with("const ")
}

/// Sample history for screenshots (`--demo`). Only fills an empty history.
pub fn seed_demo(history: &mut History) {
    if !history.clips.is_empty() {
        return;
    }
    let mut gradient = ::image::RgbaImage::new(960, 600);
    for (x, y, px) in gradient.enumerate_pixels_mut() {
        let t = x as f32 / 960.0;
        let v = y as f32 / 600.0;
        *px = ::image::Rgba([(217.0 * (1.0 - t) + 92.0 * t) as u8, (131.0 * (1.0 - t) + 200.0 * t - 30.0 * v) as u8, (79.0 * (1.0 - t) + 178.0 * t) as u8, 255]);
    }
    let mut png = Vec::new();
    let _ = ::image::DynamicImage::ImageRgba8(gradient).write_to(&mut std::io::Cursor::new(&mut png), ::image::ImageFormat::Png);
    let home = dirs::home_dir().unwrap_or_default().to_string_lossy().into_owned();
    let samples: Vec<(&str, Option<&str>)> = vec![
        ("Quarterly numbers look good, let's ship the release on Thursday.", Some("Mail")),
        ("https://doc.rust-lang.org/std/collections/struct.HashMap.html", Some("Safari")),
        ("#5CC8B2", Some("Figma")),
        ("fn main() {\n    println!(\"hello, patina\");\n}", Some("Zed")),
        ("rgb(217, 131, 79)", Some("Figma")),
        ("ssh deploy@staging.internal -p 2222", Some("Terminal")),
        ("Meeting notes\n- launcher feels instant\n- clipboard search by app name\n- pin the snippets we reuse", Some("Notes")),
    ];
    let _ = history.add_files(vec![format!("{home}/Desktop/Invoice-2026-11.pdf"), format!("{home}/Desktop/receipt.png")], Some("Finder".into()));
    if let Some((key, size)) = history::store_image(&history.dir, &png, u64::MAX) {
        history.add_image(key, size, Some("Screenshot".into()));
    }
    for (text, app) in samples {
        history.add_text(text.into(), app.map(Into::into));
    }
    if let Some(id) = history.clips.iter().find(|c| c.text.starts_with("ssh")).map(|c| c.id) {
        history.toggle_pin(id);
    }
}

#[cfg(target_os = "macos")]
pub fn make_tray(config: &crate::config::Config) -> Option<(tray_icon::TrayIcon, tray_icon::menu::CheckMenuItem)> {
    use tray_icon::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
    let pause = CheckMenuItem::with_id("pause", "Pause Capture", true, false, None);
    let menu = Menu::new();
    menu.append_items(&[
        &MenuItem::with_id("launcher", format!("Open Launcher  {}", pretty_hotkey(&config.launcher_hotkey)), true, None),
        &MenuItem::with_id("clipboard", format!("Clipboard History  {}", pretty_hotkey(&config.clipboard_hotkey)), true, None),
        &PredefinedMenuItem::separator(),
        &pause,
        &MenuItem::with_id("settings", "Settings…", true, None),
        &PredefinedMenuItem::separator(),
        &MenuItem::with_id("quit", "Quit Patina", true, None),
    ])
    .ok()?;
    let tray = tray_icon::TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_icon_templated(tray_glyph())
        .with_tooltip("Patina")
        .build()
        .map_err(|e| eprintln!("patina: menu bar icon failed: {e}"))
        .ok()?;
    Some((tray, pause))
}

/// A clipboard outline drawn in code, used as a template image in the menu bar.
#[cfg(target_os = "macos")]
fn tray_glyph() -> tray_icon::Icon {
    let (w, h) = (36u32, 36u32);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    // Signed distance to a rounded rectangle centered at (cx, cy).
    let rounded = |x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32| {
        let dx = (x - cx).abs() - (hw - r);
        let dy = (y - cy).abs() - (hh - r);
        (dx.max(0.0).hypot(dy.max(0.0))) + dx.max(dy).min(0.0) - r
    };
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let board = rounded(fx, fy, 18.0, 19.5, 11.0, 13.5, 3.5).abs() - 1.4;
            let clip = rounded(fx, fy, 18.0, 6.5, 5.0, 2.6, 1.6);
            let lines = [15.5f32, 20.5, 25.5]
                .iter()
                .map(|&ly| rounded(fx, fy, if ly > 24.0 { 15.5 } else { 18.0 }, ly, if ly > 24.0 { 4.5 } else { 7.0 }, 1.0, 1.0))
                .fold(f32::MAX, f32::min);
            let d = board.min(clip).min(lines);
            let alpha = (0.5 - d).clamp(0.0, 1.0);
            let i = ((y * w + x) * 4) as usize;
            rgba[i + 3] = (alpha * 255.0) as u8;
        }
    }
    tray_icon::Icon::from_rgba(rgba, w, h).expect("valid tray icon")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_labels() {
        assert_eq!(pretty_hotkey("alt+Space"), "⌥Space");
        assert_eq!(pretty_hotkey("cmd+shift+KeyV"), "⇧⌘V");
        assert_eq!(pretty_hotkey("ctrl+alt+Digit1"), "⌃⌥1");
    }

    #[test]
    fn default_hotkeys_parse() {
        let c = crate::config::Config::default();
        for spec in [&c.launcher_hotkey, &c.clipboard_hotkey] {
            spec.parse::<global_hotkey::hotkey::HotKey>().unwrap_or_else(|e| panic!("{spec}: {e}"));
        }
    }

    #[test]
    fn code_detection() {
        assert!(looks_like_code("fn main() {\n    println!(\"hi\");\n}"));
        assert!(!looks_like_code("Quarterly numbers look good, let's ship."));
    }
}
