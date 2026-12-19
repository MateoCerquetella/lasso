//! The panel UI: a black shelf that hangs from the top of the screen (the notch).
//! Launcher mode is a list; clipboard mode is a horizontal strip of cards grouped by day.

use crate::history::{self, Clip, History, Kind};
use crate::icons::{self, Icon};
use crate::{Cmd, Filter, HEADER_H, Hit, LIST_ID, LIST_PAD, Message, Mode, Echo, QUERY_ID, ROW_H};
use iced::alignment::{Horizontal, Vertical};
use iced::border::Radius;
use iced::widget::{Column, Row, Space, button, column, container, image, mouse_area, row, scrollable, text, text_input};
use iced::{Background, Border, Color, ContentFit, Element, Fill, Font, Padding, Size, gradient, window};

pub const TEXT: Color = Color::from_rgb8(0xF5, 0xF5, 0xF7);
const MUTED: Color = Color::from_rgb8(0x8E, 0x8E, 0x93);
const DIM: Color = Color::from_rgb8(0x5E, 0x5E, 0x63);
const SHELF: Color = Color::BLACK;
const CARD: Color = Color::from_rgb8(0x1C, 0x1C, 0x1E);
const CARD_HOVER: Color = Color::from_rgb8(0x26, 0x26, 0x29);
const PILL_TEXT: Color = Color::from_rgb8(0xD1, 0xD1, 0xD6);
const LINE: Color = Color::from_rgba8(255, 255, 255, 0.08);
/// macOS selection blue.
const BLUE: Color = Color::from_rgb8(0x0A, 0x84, 0xFF);
const COPPER: Color = Color::from_rgb8(0xD9, 0x83, 0x4F);
const VERDIGRIS: Color = Color::from_rgb8(0x5C, 0xC8, 0xB2);

/// Width of the curved corners joining the shelf to the screen's top edge.
pub const EAR: f32 = 14.0;
pub const CARD_W: f32 = 172.0;
pub const CARD_H: f32 = 150.0;
pub const CARD_GAP: f32 = 10.0;
pub const GROUP_GAP: f32 = 24.0;
pub const STRIP_PAD: f32 = 16.0;
const SHELF_RADIUS: f32 = 24.0;

/// The shelf's body size per mode (without ears and the menu-bar inset).
pub fn body_size(mode: Mode) -> Size {
    match mode {
        Mode::Launcher => Size::new(700.0, 440.0),
        Mode::Clipboard => Size::new(980.0, 292.0),
    }
}

/// The window size: body, plus ears, plus room for the menu bar / notch on top.
pub fn panel_size(mode: Mode, inset: f32) -> Size {
    let body = body_size(mode);
    Size::new(body.width + 2.0 * EAR, body.height + inset)
}

pub fn window_settings(visible: bool) -> window::Settings {
    window::Settings {
        size: panel_size(Mode::Launcher, 0.0),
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

fn rounded(r: f32) -> Border {
    Border { radius: r.into(), ..Border::default() }
}

impl Echo {
    pub fn view(&self, _window: window::Id) -> Element<'_, Message> {
        let body: Element<'_, Message> = match self.mode {
            Mode::Launcher => column![self.header(), divider(), container(self.list()).height(Fill), divider(), self.footer()].into(),
            Mode::Clipboard => column![self.header(), self.pills(), container(self.strip()).height(Fill)].into(),
        };
        let shelf = container(body)
            .width(Fill)
            .height(Fill)
            .padding(Padding { top: self.inset, ..Padding::ZERO })
            .style(|_| container::Style {
                background: Some(SHELF.into()),
                border: Border {
                    radius: Radius { top_left: 0.0, top_right: 0.0, bottom_right: SHELF_RADIUS, bottom_left: SHELF_RADIUS },
                    ..Border::default()
                },
                text_color: Some(TEXT),
                ..container::Style::default()
            });
        row![icons::ear(EAR, true), shelf, icons::ear(EAR, false)].into()
    }

    fn header(&self) -> Element<'_, Message> {
        let placeholder = match self.mode {
            Mode::Launcher => "Search apps, files, clipboard, or type math",
            Mode::Clipboard => "Search",
        };
        let input = text_input(placeholder, &self.query)
            .id(QUERY_ID)
            .on_input(Message::Query)
            .size(if self.mode == Mode::Launcher { 19 } else { 15 })
            .padding(0)
            .style(|_, _| text_input::Style {
                background: Background::Color(Color::TRANSPARENT),
                border: Border::default(),
                icon: MUTED,
                placeholder: MUTED,
                value: TEXT,
                selection: Color { a: 0.45, ..BLUE },
            });
        let tab = |label: &'static str, glyph: Icon, mode: Mode| {
            let active = self.mode == mode;
            let color = if active { Color::BLACK } else { MUTED };
            button(row![icons::icon(glyph, 13.0, color), text(label).size(12).color(color)].spacing(5).align_y(Vertical::Center))
                .padding([4, 10])
                .on_press(Message::SetMode(mode))
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if active {
                        TEXT
                    } else if status == button::Status::Hovered {
                        CARD_HOVER
                    } else {
                        Color::TRANSPARENT
                    })),
                    text_color: color,
                    border: rounded(14.0),
                    ..button::Style::default()
                })
        };
        let mut right = row![].spacing(4).align_y(Vertical::Center);
        if self.paused {
            right = right.push(
                container(row![icons::icon(Icon::Pause, 11.0, COPPER), text("Paused").size(11).color(COPPER)].spacing(3).align_y(Vertical::Center))
                    .padding([3, 8]),
            );
        }
        right = right.push(tab("Launcher", Icon::Search, Mode::Launcher)).push(tab("Clipboard", Icon::Clipboard, Mode::Clipboard));
        let height = if self.mode == Mode::Launcher { 54 } else { 46 };
        row![icons::icon(Icon::Search, 16.0, MUTED), input, right]
            .spacing(10)
            .align_y(Vertical::Center)
            .padding([0, 16])
            .height(height)
            .into()
    }

    fn pills(&self) -> Element<'_, Message> {
        let pills = Filter::ALL.into_iter().map(|filter| {
            let count = self.history.clips.iter().filter(|c| filter.accepts(c)).count();
            let active = self.filter == filter;
            let label = if filter == Filter::All { "History" } else { filter.label() };
            let color = if active { Color::BLACK } else { PILL_TEXT };
            let count_color = if active { Color::from_rgb8(0x6E, 0x6E, 0x73) } else { MUTED };
            button(row![text(label).size(12).color(color), text(count.to_string()).size(11).color(count_color)].spacing(5).align_y(Vertical::Center))
                .padding([4, 11])
                .on_press(Message::SetFilter(filter))
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if active {
                        TEXT
                    } else if status == button::Status::Hovered {
                        CARD_HOVER
                    } else {
                        CARD
                    })),
                    text_color: color,
                    border: rounded(14.0),
                    ..button::Style::default()
                })
                .into()
        });
        let hints = row![key_hint("↵", "Paste"), key_hint("⌘↵", "Copy"), key_hint("⌘P", "Pin"), key_hint("⇥", "Launcher")].spacing(12);
        row![Row::with_children(pills).spacing(6), Space::new().width(Fill), hints]
            .padding([0, 16])
            .height(34)
            .align_y(Vertical::Center)
            .into()
    }

    fn strip(&self) -> Element<'_, Message> {
        if self.sections.is_empty() {
            let (title, detail) = if self.query.is_empty() && self.filter == Filter::All {
                ("Nothing copied yet", "Copy text, links, images, files or colors. Everything stays on this Mac.")
            } else {
                ("No matches", "Try other words or another filter.")
            };
            return container(column![text(title).size(14), text(detail).size(12).color(MUTED)].spacing(4).align_x(Horizontal::Center))
                .center(Fill)
                .into();
        }
        let mut index = 0;
        let mut groups = Row::new().spacing(GROUP_GAP).padding(Padding { left: STRIP_PAD, right: STRIP_PAD, top: 10.0, bottom: 0.0 });
        for (title, hits) in &self.sections {
            let mut cards = Row::new().spacing(CARD_GAP);
            for hit in hits {
                if let Hit::Clip(id) = hit {
                    if let Some(clip) = self.history.get(*id) {
                        cards = cards.push(self.card(index, clip));
                    }
                }
                index += 1;
            }
            groups = groups.push(column![text(*title).size(11).color(MUTED), cards].spacing(7));
        }
        scrollable(groups)
            .id(LIST_ID)
            .on_scroll(Message::Scrolled)
            .width(Fill)
            .height(Fill)
            .direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(3).scroller_width(3).margin(4)))
            .style(thin_scrollbar)
            .into()
    }

    fn card<'a>(&'a self, index: usize, clip: &'a Clip) -> Element<'a, Message> {
        let selected = index == self.selected;
        let content: Element<'a, Message> = match clip.kind {
            Kind::Image => match &clip.image {
                Some(key) => container(image(image::Handle::from_path(self.history.thumb_path(key))).content_fit(ContentFit::Cover).width(Fill).height(Fill))
                    .clip(true)
                    .style(|_| container::Style { border: rounded(8.0), ..container::Style::default() })
                    .into(),
                None => icons::icon(Icon::Image, 22.0, MUTED),
            },
            Kind::Color => {
                let [r, g, b, a] = clip.color().unwrap_or([0, 0, 0, 255]);
                let swatch = Color::from_rgba8(r, g, b, a as f32 / 255.0);
                let light = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) > 150.0;
                container(text(clip.text.clone()).size(12).color(if light { Color::BLACK } else { Color::WHITE }))
                    .width(Fill)
                    .height(Fill)
                    .padding(8)
                    .align_y(Vertical::Bottom)
                    .style(move |_| container::Style {
                        background: Some(swatch.into()),
                        border: Border { radius: 8.0.into(), width: 1.0, color: LINE },
                        ..container::Style::default()
                    })
                    .into()
            }
            Kind::Files => {
                let first = clip.text.lines().next().unwrap_or("");
                let dir = first.rsplit_once('/').map_or("", |(d, _)| d);
                column![
                    icons::icon(Icon::File, 24.0, PILL_TEXT),
                    text(truncate(&clip.title(), 44)).size(12),
                    text(truncate(&tilde(dir), 30)).size(10.5).color(MUTED),
                ]
                .spacing(6)
                .into()
            }
            Kind::Link => {
                let rest = clip.text.split_once("://").map_or(clip.text.as_str(), |(_, r)| r);
                let (domain, path) = rest.split_once('/').unwrap_or((rest, ""));
                column![
                    row![icons::icon(Icon::Link, 12.0, BLUE), text(truncate(domain.trim_start_matches("www."), 22)).size(11).color(BLUE)]
                        .spacing(5)
                        .align_y(Vertical::Center),
                    text(truncate(&format!("/{path}"), 110)).size(11.5).color(PILL_TEXT),
                ]
                .spacing(7)
                .into()
            }
            Kind::Text => {
                let code = looks_like_code(&clip.text);
                // Code keeps its lines; prose wraps to fill the card.
                let shown = if code { snippet(&clip.text, 7, 26) } else { truncate(&snippet(&clip.text, 7, 200), 150) };
                text(shown)
                    .size(11.5)
                    .font(if code { Font::MONOSPACE } else { Font::DEFAULT })
                    .color(PILL_TEXT)
                    .into()
            }
        };
        let mut footer = row![self.app_badge(clip.app.as_deref(), 14.0), text(ago(clip.used)).size(10.5).color(MUTED)]
            .spacing(6)
            .align_y(Vertical::Center)
            .height(16);
        if clip.pinned {
            footer = footer.push(Space::new().width(Fill)).push(icons::icon(Icon::Pin, 11.0, MUTED));
        }
        let inner = column![container(content).width(Fill).height(Fill).clip(true), footer].spacing(8);
        let body = container(inner).width(CARD_W).height(CARD_H).padding(10).style(move |_| container::Style {
            background: Some(CARD.into()),
            border: Border {
                radius: 14.0.into(),
                width: if selected { 2.0 } else { 1.0 },
                color: if selected { BLUE } else { LINE },
            },
            ..container::Style::default()
        });
        mouse_area(body).on_press(Message::Select(index)).on_double_click(Message::Activate(index)).into()
    }

    /// The source app's real icon when Echo knows the app, else its initial.
    fn app_badge<'a>(&'a self, app: Option<&str>, size: f32) -> Element<'a, Message> {
        let Some(name) = app else { return icons::icon(Icon::Clipboard, size, MUTED) };
        match self.apps.iter().find(|a| a.name == name).and_then(|a| a.icon.as_ref()) {
            Some(path) => image(image::Handle::from_path(path)).width(size).height(size).into(),
            None => letter(name, size),
        }
    }

    fn list(&self) -> Element<'_, Message> {
        let mut list = Column::new().padding([LIST_PAD, 8.0]);
        let mut index = 0;
        for (title, hits) in &self.sections {
            list = list.push(
                container(text(*title).size(11).color(MUTED))
                    .height(HEADER_H)
                    .padding(Padding { left: 10.0, bottom: 6.0, ..Padding::ZERO })
                    .align_y(Vertical::Bottom),
            );
            for hit in hits {
                list = list.push(self.row(index, hit));
                index += 1;
            }
        }
        scrollable(list).id(LIST_ID).on_scroll(Message::Scrolled).height(Fill).style(thin_scrollbar).into()
    }

    fn row<'a>(&'a self, index: usize, hit: &'a Hit) -> Element<'a, Message> {
        let selected = index == self.selected;
        let (icon, title, subtitle) = self.describe(hit);
        let accessory: Element<'a, Message> = if selected {
            text(format!("{} ↵", primary_action(self, hit))).size(11.5).color(MUTED).into()
        } else if index < 9 {
            text(format!("⌘{}", index + 1)).size(11).color(DIM).into()
        } else {
            Space::new().into()
        };
        let content = row![
            icon,
            column![
                text(truncate(&title, 70)).size(14).wrapping(text::Wrapping::None),
                text(truncate(&subtitle, 82)).size(11.5).color(MUTED).wrapping(text::Wrapping::None),
            ]
            .spacing(2)
            .width(Fill),
            accessory,
        ]
        .spacing(12)
        .align_y(Vertical::Center)
        .padding([0, 10]);
        let body = container(content).height(ROW_H).width(Fill).align_y(Vertical::Center).clip(true).style(move |_| container::Style {
            background: selected.then(|| Background::Color(Color::from_rgba8(255, 255, 255, 0.11))),
            border: rounded(10.0),
            ..container::Style::default()
        });
        mouse_area(body).on_press(Message::Activate(index)).into()
    }

    fn describe<'a>(&'a self, hit: &'a Hit) -> (Element<'a, Message>, String, String) {
        match hit {
            Hit::Calc { expr, value } => (tile(Icon::Equals, BLUE), value.clone(), format!("{expr}  ·  ↵ copies the result")),
            Hit::App(i) => {
                let app = &self.apps[*i];
                let icon = match &app.icon {
                    Some(path) => image(image::Handle::from_path(path)).width(28).height(28).into(),
                    None => letter(&app.name, 28.0),
                };
                (icon, app.name.clone(), "Application".into())
            }
            Hit::Command(cmd) => (tile(Icon::Command, COPPER), command_title(self, *cmd), command_subtitle(self, *cmd)),
            Hit::Clip(id) => match self.history.get(*id) {
                Some(clip) => (self.clip_tile(clip), clip.title(), clip_subtitle(clip)),
                None => (tile(Icon::Clipboard, MUTED), "Missing".into(), String::new()),
            },
            Hit::File(path) => {
                let name = path.rsplit('/').next().unwrap_or(path).to_string();
                (tile(Icon::File, PILL_TEXT), name, tilde(path.rsplit_once('/').map_or(path, |(dir, _)| dir)))
            }
            Hit::Web(query) => {
                let site = self.config.search_url.split('/').nth(2).unwrap_or("the web").trim_start_matches("www.").to_string();
                (tile(Icon::Globe, PILL_TEXT), format!("Search for “{query}”"), site)
            }
        }
    }

    fn clip_tile<'a>(&'a self, clip: &Clip) -> Element<'a, Message> {
        match clip.kind {
            Kind::Image => match &clip.image {
                Some(key) => container(image(image::Handle::from_path(self.history.thumb_path(key))).content_fit(ContentFit::Cover).width(28).height(28))
                    .clip(true)
                    .style(|_| container::Style { border: rounded(7.0), ..container::Style::default() })
                    .into(),
                None => tile(Icon::Image, PILL_TEXT),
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
            Kind::Link => tile(Icon::Link, BLUE),
            Kind::Files => tile(Icon::File, PILL_TEXT),
            Kind::Text if looks_like_code(&clip.text) => tile(Icon::Code, COPPER),
            Kind::Text => tile(Icon::Text, PILL_TEXT),
        }
    }

    fn footer(&self) -> Element<'_, Message> {
        let left: Element<'_, Message> = match &self.toast {
            Some((message, _)) => text(message.clone()).size(12).color(VERDIGRIS).into(),
            None => {
                let mut hints = vec![];
                if let Some(hit) = self.hit(self.selected) {
                    hints.push(key_hint("↵", primary_action(self, hit)));
                    if let Some(alt) = alternate_action(hit) {
                        hints.push(key_hint("⌘↵", alt));
                    }
                }
                hints.push(key_hint("⇥", "Clipboard"));
                hints.push(key_hint("esc", "Close"));
                row(hints).spacing(16).into()
            }
        };
        let brand = row![mark(10.0), text("Echo").size(11.5).color(MUTED)].spacing(8).align_y(Vertical::Center);
        row![left, Space::new().width(Fill), brand].align_y(Vertical::Center).padding([0, 18]).height(38).into()
    }
}

fn thin_scrollbar(theme: &iced::Theme, status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    for rail in [&mut style.vertical_rail, &mut style.horizontal_rail] {
        rail.background = None;
        rail.border = Border::default();
        rail.scroller.background = Background::Color(Color::from_rgba8(255, 255, 255, 0.18));
        rail.scroller.border = rounded(2.0);
    }
    style
}

/// First lines of a text, each cut to `width` characters.
fn snippet(s: &str, lines: usize, width: usize) -> String {
    s.trim().lines().filter(|l| !l.trim().is_empty()).take(lines).map(|l| truncate(l.trim_end(), width)).collect::<Vec<_>>().join("\n")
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

/// A 28×28 dark tile with an icon.
fn tile<'a>(glyph: Icon, color: Color) -> Element<'a, Message> {
    container(icons::icon(glyph, 15.0, color))
        .width(28)
        .height(28)
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
        .style(|_| container::Style { background: Some(CARD.into()), border: rounded(7.0), ..container::Style::default() })
        .into()
}

/// App without an icon: its initial on a tinted tile.
fn letter<'a>(name: &str, size: f32) -> Element<'a, Message> {
    const TINTS: [Color; 5] = [VERDIGRIS, COPPER, Color::from_rgb8(0x7A, 0x9C, 0xF0), Color::from_rgb8(0xC0, 0x84, 0xE0), Color::from_rgb8(0xE0, 0xC0, 0x5A)];
    let tint = TINTS[name.bytes().map(usize::from).sum::<usize>() % TINTS.len()];
    let initial = name.chars().next().unwrap_or('?').to_uppercase().to_string();
    container(text(initial).size(size * 0.5).color(tint))
        .width(size)
        .height(size)
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
        .style(move |_| container::Style { background: Some(Color { a: 0.18, ..tint }.into()), border: rounded(size * 0.25), ..container::Style::default() })
        .into()
}

/// The Echo mark: a small white-to-blue dot.
fn mark<'a>(size: f32) -> Element<'a, Message> {
    container(Space::new())
        .width(size)
        .height(size)
        .style(move |_| container::Style {
            background: Some(Background::Gradient(gradient::Linear::new(std::f32::consts::FRAC_PI_4).add_stop(0.0, Color::WHITE).add_stop(1.0, BLUE).into())),
            border: rounded(size * 0.5),
            ..container::Style::default()
        })
        .into()
}

fn key_hint<'a>(key: &'a str, label: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    row![
        container(text(key).size(10.5).color(PILL_TEXT)).padding([1, 6]).style(|_| container::Style {
            background: Some(CARD.into()),
            border: rounded(5.0),
            ..container::Style::default()
        }),
        text(label).size(11).color(MUTED),
    ]
    .spacing(5)
    .align_y(Vertical::Center)
    .into()
}

fn divider<'a>() -> Element<'a, Message> {
    container(Space::new()).width(Fill).height(1).style(|_| container::Style { background: Some(LINE.into()), ..container::Style::default() }).into()
}

fn primary_action(state: &Echo, hit: &Hit) -> String {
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


pub fn command_title(state: &Echo, cmd: Cmd) -> String {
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
        Cmd::Quit => "Quit Echo".into(),
    }
}

fn command_subtitle(state: &Echo, cmd: Cmd) -> String {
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
        Cmd::LaunchAtLogin => "Start Echo when you log in".into(),
        Cmd::OpenSettings => "Hotkeys, history size and ignored apps (config.toml)".into(),
        Cmd::ReloadSettings => "Apply changes from config.toml".into(),
        Cmd::SleepDisplay => "Turn the screen off now".into(),
        Cmd::Quit => "Stop Echo and its hotkeys".into(),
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
    if crate::platform::Mods::parse(spec).is_some() {
        return format!("tap {out}");
    }
    if let Some(key) = spec.split('+').next_back() {
        let key = key.trim();
        out.push_str(key.strip_prefix("Key").or_else(|| key.strip_prefix("Digit")).unwrap_or(key));
    }
    out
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
        ("fn main() {\n    println!(\"hello, echo\");\n}", Some("Zed")),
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
    // Spread the samples over a few days so the day groups show up.
    let ages = [120, 900, 3_000, 7_000, 30_000, 95_000, 110_000, 200_000, 400_000, 900_000];
    let now = history::now();
    for (clip, age) in history.clips.iter_mut().zip(ages) {
        clip.used = now.saturating_sub(age);
        clip.created = clip.used;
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
        &MenuItem::with_id("quit", "Quit Echo", true, None),
    ])
    .ok()?;
    let tray = tray_icon::TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_icon_templated(tray_glyph())
        .with_tooltip("Echo")
        .build()
        .map_err(|e| eprintln!("echo: menu bar icon failed: {e}"))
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
        assert_eq!(pretty_hotkey("cmd+Space"), "⌘Space");
        assert_eq!(pretty_hotkey("cmd+alt"), "tap ⌥⌘");
        assert_eq!(pretty_hotkey("cmd+shift+KeyV"), "⇧⌘V");
        assert_eq!(pretty_hotkey("ctrl+alt+Digit1"), "⌃⌥1");
    }

    #[test]
    fn default_hotkeys_parse() {
        let c = crate::config::Config::default();
        c.launcher_hotkey.parse::<global_hotkey::hotkey::HotKey>().unwrap();
        assert_eq!(
            crate::platform::Mods::parse(&c.clipboard_hotkey),
            Some(crate::platform::Mods { cmd: true, alt: true, ..Default::default() })
        );
        assert_eq!(crate::platform::Mods::parse("cmd+KeyV"), None);
    }

    #[test]
    fn code_detection() {
        assert!(looks_like_code("fn main() {\n    println!(\"hi\");\n}"));
        assert!(!looks_like_code("Quarterly numbers look good, let's ship."));
    }
}
