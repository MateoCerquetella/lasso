//! The panel UI: a black shelf that hangs from the top of the screen (the notch).
//! Launcher mode is a list; clipboard mode is a horizontal strip of full-bleed cards grouped by day.
//! Dragging the shelf's bottom edge down turns the strip into a tall grid of every clip.
//! Both only build the cards near the visible part, so a long history costs nothing extra.

use crate::history::{self, Clip, History, Kind};
use crate::icons::{self, Icon};
use crate::{Cmd, Lasso, Filter, HEADER_H, Hit, LIST_ID, LIST_PAD, Message, Mode, QUERY_ID, ROW_H};
use iced::alignment::{Horizontal, Vertical};
use iced::border::Radius;
use iced::font::Weight;
use iced::widget::{Column, Row, Space, button, column, container, image, mouse_area, row, scrollable, stack, text, text_input};
use iced::{Background, Border, Color, ContentFit, Element, Fill, Font, Padding, Size, gradient, mouse, window};

/// Inter, bundled: the closest open font to the macOS system font, in three weights.
pub const FONT: Font = Font::with_name("Inter");
const MEDIUM: Font = Font { weight: Weight::Medium, ..FONT };
const SEMIBOLD: Font = Font { weight: Weight::Semibold, ..FONT };
pub const FONTS: [&[u8]; 3] = [
    include_bytes!("../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../assets/fonts/Inter-Medium.ttf"),
    include_bytes!("../assets/fonts/Inter-SemiBold.ttf"),
];

/// Dark or light appearance for the whole panel. Saved in `ui.json`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

impl Theme {
    pub fn toggled(self) -> Self {
        match self {
            Theme::Dark => Theme::Light,
            Theme::Light => Theme::Dark,
        }
    }

    pub fn palette(self) -> &'static Palette {
        match self {
            Theme::Dark => &DARK,
            Theme::Light => &LIGHT,
        }
    }

    pub fn iced(self) -> iced::Theme {
        match self {
            Theme::Dark => iced::Theme::Dark,
            Theme::Light => iced::Theme::Light,
        }
    }
}

/// Every color the panel draws with. Keep the semantic names here: the views pick from
/// the palette, so changing the theme never touches layout.
#[derive(Clone, Copy)]
pub struct Palette {
    /// Primary text.
    pub text: Color,
    /// Secondary text and most icons.
    pub secondary: Color,
    /// Subtitles, labels and placeholders.
    pub muted: Color,
    /// The quietest text, like shortcut numbers.
    pub dim: Color,
    /// The shelf behind everything.
    pub shelf: Color,
    /// Cards, pills and icon buttons at rest.
    pub raised: Color,
    /// Their hover state and the small chips inside cards.
    pub raised_hover: Color,
    /// Hairline dividers.
    pub line: Color,
    pub blue: Color,
    pub blue_hover: Color,
    pub orange: Color,
    pub green: Color,
    pub purple: Color,
    pub yellow: Color,
    /// Text selection in the search field.
    pub selection: Color,
    /// Highlight behind the selected launcher row.
    pub row_selected: Color,
    /// Thin scrollbar thumb.
    pub scrollbar: Color,
    /// Outline around a color swatch tile.
    pub swatch_border: Color,
    /// Round pin and delete buttons on the selected card.
    pub action_bg: Color,
    /// Text on a solid (active) pill.
    pub on_active: Color,
    /// Counts on a solid (active) pill.
    pub on_active_muted: Color,
}

/// macOS selection blue.
const DARK: Palette = Palette {
    text: Color::from_rgb8(0xF5, 0xF5, 0xF7),
    secondary: Color::from_rgb8(0xD1, 0xD1, 0xD6),
    muted: Color::from_rgb8(0x8E, 0x8E, 0x93),
    dim: Color::from_rgb8(0x63, 0x63, 0x66),
    shelf: Color::BLACK,
    raised: Color::from_rgb8(0x1C, 0x1C, 0x1E),
    raised_hover: Color::from_rgb8(0x2C, 0x2C, 0x2E),
    line: Color::from_rgba8(255, 255, 255, 0.08),
    blue: Color::from_rgb8(0x0A, 0x84, 0xFF),
    blue_hover: Color::from_rgb8(0x40, 0x9C, 0xFF),
    orange: Color::from_rgb8(0xFF, 0x9F, 0x0A),
    green: Color::from_rgb8(0x30, 0xD1, 0x58),
    purple: Color::from_rgb8(0xBF, 0x5A, 0xF2),
    yellow: Color::from_rgb8(0xFF, 0xD6, 0x0A),
    selection: Color::from_rgba8(0x0A, 0x84, 0xFF, 0.45),
    row_selected: Color::from_rgba8(255, 255, 255, 0.10),
    scrollbar: Color::from_rgba8(255, 255, 255, 0.16),
    swatch_border: Color::from_rgba8(255, 255, 255, 0.20),
    action_bg: Color::from_rgb8(0x3A, 0x3A, 0x3C),
    on_active: Color::BLACK,
    on_active_muted: Color::from_rgb8(0x6E, 0x6E, 0x73),
};

const LIGHT: Palette = Palette {
    text: Color::from_rgb8(0x1C, 0x1C, 0x1E),
    secondary: Color::from_rgb8(0x3A, 0x3A, 0x3C),
    muted: Color::from_rgb8(0x6E, 0x6E, 0x73),
    dim: Color::from_rgb8(0x9A, 0x9A, 0xA1),
    shelf: Color::from_rgb8(0xF2, 0xF2, 0xF4),
    raised: Color::from_rgb8(0xFF, 0xFF, 0xFF),
    raised_hover: Color::from_rgb8(0xE6, 0xE6, 0xEB),
    line: Color::from_rgba8(0, 0, 0, 0.10),
    blue: Color::from_rgb8(0x00, 0x7A, 0xFF),
    blue_hover: Color::from_rgb8(0x00, 0x66, 0xE0),
    orange: Color::from_rgb8(0xB4, 0x53, 0x09),
    green: Color::from_rgb8(0x1A, 0x7F, 0x37),
    purple: Color::from_rgb8(0x89, 0x44, 0xAB),
    yellow: Color::from_rgb8(0xA1, 0x62, 0x07),
    selection: Color::from_rgba8(0x00, 0x7A, 0xFF, 0.30),
    row_selected: Color::from_rgba8(0, 0, 0, 0.06),
    scrollbar: Color::from_rgba8(0, 0, 0, 0.18),
    swatch_border: Color::from_rgba8(0, 0, 0, 0.14),
    action_bg: Color::from_rgb8(0x8E, 0x8E, 0x93),
    on_active: Color::WHITE,
    on_active_muted: Color::from_rgb8(0xB4, 0xB4, 0xBA),
};

/// Width of the curved corners joining the shelf to the screen's top edge.
pub const EAR: f32 = 14.0;
pub const CARD_W: f32 = 184.0;
pub const CARD_H: f32 = 140.0;
pub const CARD_GAP: f32 = 12.0;
pub const GROUP_GAP: f32 = 24.0;
pub const STRIP_PAD: f32 = 18.0;
const CARD_RADIUS: f32 = 16.0;
const SHELF_RADIUS: f32 = 26.0;
/// Cards built beyond each edge of the visible strip, so fast scrolling never shows a gap.
const OVERSCAN: f32 = 2.0;

/// The clipboard shelf's height as a strip; pulled down past `COMPACT_H + EXPAND_AT` it's a grid.
pub const COMPACT_H: f32 = 288.0;
pub const EXPAND_AT: f32 = 60.0;
/// Where a click on the bottom edge expands the shelf to, until it's dragged somewhere else.
pub const TALL_H: f32 = 640.0;
/// The grab edge at the bottom of the clipboard shelf.
pub const GRAB_H: f32 = 16.0;
/// Search bar + pills + grab edge: the shelf height that isn't cards.
pub const CHROME_H: f32 = 54.0 + 40.0 + GRAB_H;
/// The grid: columns, padding above the first day, and the day labels.
pub const COLS: usize = 4;
pub const GRID_TOP: f32 = 6.0;
pub const LABEL_H: f32 = 16.0;
pub const LABEL_GAP: f32 = 8.0;

/// The shelf's body size per mode (without ears and the menu-bar inset). The clipboard
/// shelf starts compact; [`Lasso::body`] has its dragged height.
pub fn body_size(mode: Mode) -> Size {
    match mode {
        Mode::Launcher => Size::new(680.0, 432.0),
        Mode::Clipboard => Size::new(880.0, COMPACT_H),
    }
}

/// Card width in the grid: `COLS` cards fill the shelf between its side paddings.
pub fn grid_card_w() -> f32 {
    (body_size(Mode::Clipboard).width - 2.0 * STRIP_PAD - (COLS - 1) as f32 * CARD_GAP) / COLS as f32
}

/// Each clip's (row, column) in the grid, in selection order. Rows count across day groups.
pub fn grid_cells(sections: &[(String, Vec<Hit>)]) -> Vec<(usize, usize)> {
    let mut cells = Vec::new();
    let mut row = 0;
    for (_, hits) in sections {
        cells.extend((0..hits.len()).map(|j| (row + j / COLS, j % COLS)));
        row += hits.len().div_ceil(COLS);
    }
    cells
}

/// Where the grid row holding clip `index` starts, in the grid's scroll coordinates.
pub fn grid_row_top(sections: &[(String, Vec<Hit>)], index: usize) -> Option<f32> {
    let step = CARD_H + CARD_GAP;
    let (mut y, mut first) = (GRID_TOP, 0);
    for (_, hits) in sections {
        let n = hits.len();
        let top = y + LABEL_H + LABEL_GAP;
        if index < first + n {
            return Some(top + ((index - first) / COLS) as f32 * step);
        }
        y = top + n.div_ceil(COLS) as f32 * step - CARD_GAP + GROUP_GAP;
        first += n;
    }
    None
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

/// How a card's footer and badges are colored, given what the card shows behind them.
#[derive(Clone, Copy)]
struct Ink {
    text: Color,
    muted: Color,
    chip: Color,
    action: Color,
}

impl Ink {
    const ON_PHOTO: Ink = Ink {
        text: Color::WHITE,
        muted: Color::from_rgba8(255, 255, 255, 0.78),
        chip: Color::from_rgba8(0, 0, 0, 0.45),
        action: Color::from_rgba8(0, 0, 0, 0.5),
    };
    const ON_LIGHT: Ink = Ink {
        text: Color::from_rgba8(0, 0, 0, 0.88),
        muted: Color::from_rgba8(0, 0, 0, 0.55),
        chip: Color::from_rgba8(0, 0, 0, 0.12),
        action: Color::from_rgba8(0, 0, 0, 0.5),
    };
    const ON_COLOR: Ink = Ink {
        text: Color::WHITE,
        muted: Color::from_rgba8(255, 255, 255, 0.75),
        chip: Color::from_rgba8(0, 0, 0, 0.22),
        action: Color::from_rgba8(0, 0, 0, 0.5),
    };
}

fn card_ink(p: &Palette) -> Ink {
    Ink { text: p.text, muted: p.muted, chip: p.raised_hover, action: p.action_bg }
}

impl Lasso {
    pub fn view(&self, _window: window::Id) -> Element<'_, Message> {
        if !self.visible {
            // Nothing to draw while hidden, so idle clipboard polls cost nothing. The tiny
            // text keeps the font system loaded, so the first open doesn't pay for it.
            return text(".").size(1).color(Color::TRANSPARENT).into();
        }
        let p = *self.theme.palette();
        let body: Element<'_, Message> = match self.mode {
            Mode::Launcher => column![self.header(), divider(p), container(self.list()).height(Fill), divider(p), self.footer()].into(),
            Mode::Clipboard => {
                let cards = if self.expanded() { self.grid() } else { self.strip() };
                column![self.header(), self.pills(), container(cards).height(Fill), self.grabber()].into()
            }
        };
        let shelf = container(body)
            .width(Fill)
            .height(Fill)
            .padding(Padding { top: self.inset, ..Padding::ZERO })
            .style(move |_| container::Style {
                background: Some(p.shelf.into()),
                border: Border {
                    radius: Radius { top_left: 0.0, top_right: 0.0, bottom_right: SHELF_RADIUS, bottom_left: SHELF_RADIUS },
                    ..Border::default()
                },
                text_color: Some(p.text),
                ..container::Style::default()
            });
        row![icons::ear(EAR, true, p.shelf), shelf, icons::ear(EAR, false, p.shelf)].into()
    }

    fn header(&self) -> Element<'_, Message> {
        let p = *self.theme.palette();
        let launcher = self.mode == Mode::Launcher;
        let placeholder = if launcher { "Search apps, files, clipboard, or type math" } else { "Search" };
        let input = text_input(placeholder, &self.query)
            .id(QUERY_ID)
            .on_input(Message::Query)
            .size(if launcher { 20 } else { 16 })
            .font(FONT)
            .padding(0)
            .style(move |_, _| text_input::Style {
                background: Background::Color(Color::TRANSPARENT),
                border: Border::default(),
                icon: p.muted,
                placeholder: p.muted,
                value: p.text,
                selection: p.selection,
            });
        let mut right = row![].spacing(8).align_y(Vertical::Center);
        if let Some(release) = &self.update {
            let label = if self.updating { "Updating…".to_string() } else { format!("Update to {}", release.version) };
            right = right.push(
                button(container(text(label).size(12).font(SEMIBOLD).color(Color::WHITE)).height(32).align_y(Vertical::Center))
                    .padding([0, 14])
                    .on_press_maybe((!self.updating).then_some(Message::Run(Cmd::Update)))
                    .style(move |_, status| button::Style {
                        background: Some(Background::Color(match status {
                            button::Status::Hovered => p.blue_hover,
                            button::Status::Disabled => p.action_bg,
                            _ => p.blue,
                        })),
                        border: rounded(16.0),
                        ..button::Style::default()
                    }),
            );
        }
        if self.paused {
            right = right.push(
                container(text("Paused").size(12).font(SEMIBOLD).color(p.orange)).padding([5, 10]).style(move |_| container::Style {
                    background: Some(Color { a: 0.16, ..p.orange }.into()),
                    border: rounded(13.0),
                    ..container::Style::default()
                }),
            );
        }
        right = if launcher {
            right.push(circle(Icon::Clipboard, Message::SetMode(Mode::Clipboard), p))
        } else {
            let pause = if self.paused { Icon::Play } else { Icon::Pause };
            right.push(circle(Icon::Search, Message::SetMode(Mode::Launcher), p)).push(circle(pause, Message::Run(Cmd::TogglePause), p))
        };
        let theme_icon = if self.theme == Theme::Light { Icon::Moon } else { Icon::Sun };
        right = right.push(circle(theme_icon, Message::Run(Cmd::ToggleTheme), p));
        right = right.push(circle(Icon::Gear, Message::Run(Cmd::OpenSettings), p));
        row![icons::icon(Icon::Search, if launcher { 20.0 } else { 17.0 }, p.muted), input, right]
            .spacing(12)
            .align_y(Vertical::Center)
            .padding([0, 18])
            .height(if launcher { 60 } else { 54 })
            .into()
    }

    fn pills(&self) -> Element<'_, Message> {
        let p = *self.theme.palette();
        let starred = self.filter == Filter::Pinned;
        let star = button(container(icons::icon(if starred { Icon::StarFill } else { Icon::Star }, 15.0, if starred { p.on_active } else { p.secondary })).center(34))
            .padding(0)
            .on_press(Message::SetFilter(if starred { Filter::All } else { Filter::Pinned }))
            .style(move |_, status| pill_style(starred, status, p));
        let mut pills = Row::new().spacing(8).align_y(Vertical::Center).push(star);
        for filter in [Filter::All, Filter::Text, Filter::Links, Filter::Images, Filter::Files, Filter::Colors] {
            let count = self.counts[filter as usize];
            let active = self.filter == filter;
            if filter != Filter::All && count == 0 && !active {
                continue;
            }
            let mut label = row![text(filter.label()).size(13).font(SEMIBOLD).color(if active { p.on_active } else { p.text })]
                .spacing(6)
                .align_y(Vertical::Center);
            if filter != Filter::All {
                label = label.push(text(count.to_string()).size(12).font(MEDIUM).color(if active { p.on_active_muted } else { p.muted }));
            }
            pills = pills.push(
                button(container(label).height(34).align_y(Vertical::Center))
                    .padding([0, 15])
                    .on_press(Message::SetFilter(filter))
                    .style(move |_, status| pill_style(active, status, p)),
            );
        }
        // Status lines ("Cleared 12 items", update progress) sit at the end of the pill row.
        if let Some((message, _)) = &self.toast {
            pills = pills.push(Space::new().width(Fill)).push(text(message.clone()).size(12).font(MEDIUM).color(p.green).wrapping(text::Wrapping::None));
        }
        container(pills).padding([0, 18]).height(40).align_y(Vertical::Center).into()
    }

    fn empty(&self) -> Element<'_, Message> {
        let p = *self.theme.palette();
        let (title, detail) = if self.query.is_empty() && self.filter == Filter::All {
            ("Nothing copied yet", "Copy text, links, images, files or colors. Everything stays on this Mac.")
        } else {
            ("No matches", "Try other words or another filter.")
        };
        container(
            column![icons::icon(Icon::Clipboard, 22.0, p.dim), text(title).size(14).font(SEMIBOLD).color(p.text), text(detail).size(12).color(p.muted)]
                .spacing(6)
                .align_x(Horizontal::Center),
        )
        .center(Fill)
        .into()
    }

    /// The bottom edge: drag it to resize the shelf, click it to flip between strip and grid.
    fn grabber(&self) -> Element<'_, Message> {
        let p = *self.theme.palette();
        let color = if self.drag.is_some() { p.secondary } else { p.dim };
        let handle = container(Space::new()).width(40).height(5).style(move |_| container::Style {
            background: Some(color.into()),
            border: rounded(2.5),
            ..container::Style::default()
        });
        mouse_area(container(handle).width(Fill).height(GRAB_H).align_x(Horizontal::Center).align_y(Vertical::Center))
            .on_press(Message::DragStart)
            // A quick click can be over before the pointer listener starts; this catches it.
            .on_release(Message::DragEnd)
            .interaction(mouse::Interaction::ResizingVertically)
            .into()
    }

    fn hit_card<'a>(&'a self, index: usize, hit: &Hit, width: f32) -> Element<'a, Message> {
        match hit {
            Hit::Clip(id) => match self.history.get(*id) {
                Some(clip) => self.card(index, clip, width),
                None => Space::new().width(width).into(),
            },
            _ => Space::new().width(width).into(),
        }
    }

    /// Every clip at once: day groups of `COLS`-wide rows, scrolling down. Like the strip, only
    /// rows near the visible part are built.
    fn grid(&self) -> Element<'_, Message> {
        if self.sections.is_empty() {
            return self.empty();
        }
        let p = *self.theme.palette();
        let width = grid_card_w();
        let step = CARD_H + CARD_GAP;
        let (lo, hi) = (self.scroll_y - OVERSCAN * step, self.scroll_y + self.grid_view_h() + OVERSCAN * step);
        let mut groups = Column::new().spacing(GROUP_GAP).padding(Padding { top: GRID_TOP, bottom: 18.0, left: STRIP_PAD, right: STRIP_PAD });
        let (mut y, mut index) = (GRID_TOP, 0);
        for (title, hits) in &self.sections {
            let n = hits.len();
            let rows = n.div_ceil(COLS);
            let height = LABEL_H + LABEL_GAP + rows as f32 * step - CARD_GAP;
            if y + height < lo || y > hi {
                groups = groups.push(Space::new().width(Fill).height(height));
            } else {
                let top = y + LABEL_H + LABEL_GAP;
                let first = ((lo - top) / step).floor().max(0.0) as usize;
                let last = (((hi - top) / step).floor().max(0.0) as usize).min(rows - 1);
                let mut lines = Column::new().spacing(CARD_GAP);
                if first > 0 {
                    lines = lines.push(Space::new().height(first as f32 * step - CARD_GAP));
                }
                for r in first..=last {
                    let mut line = Row::new().spacing(CARD_GAP);
                    for (j, hit) in hits.iter().enumerate().take(((r + 1) * COLS).min(n)).skip(r * COLS) {
                        line = line.push(self.hit_card(index + j, hit, width));
                    }
                    lines = lines.push(line);
                }
                if last + 1 < rows {
                    lines = lines.push(Space::new().height((rows - 1 - last) as f32 * step - CARD_GAP));
                }
                let label = container(text(title.as_str()).size(12).font(SEMIBOLD).color(p.muted)).height(LABEL_H);
                groups = groups.push(column![label, lines].spacing(LABEL_GAP));
            }
            y += height + GROUP_GAP;
            index += n;
        }
        scrollable(groups)
            .id(LIST_ID)
            .on_scroll(Message::Scrolled)
            .width(Fill)
            .height(Fill)
            .style(move |theme, status| thin_scrollbar(theme, status, p.scrollbar))
            .into()
    }

    fn strip(&self) -> Element<'_, Message> {
        if self.sections.is_empty() {
            return self.empty();
        }
        let p = *self.theme.palette();
        // Only cards inside the visible window (plus a margin) are built; spacers of the
        // exact same width stand in for the rest, so scrolling and geometry stay identical.
        let step = CARD_W + CARD_GAP;
        let view_w = if self.view_w > 0.0 { self.view_w } else { body_size(Mode::Clipboard).width };
        let (lo, hi) = (self.scroll_x - OVERSCAN * step, self.scroll_x + view_w + OVERSCAN * step);
        let mut groups = Row::new().spacing(GROUP_GAP).padding(Padding { left: STRIP_PAD, right: STRIP_PAD, top: 6.0, bottom: 0.0 });
        let (mut x, mut index) = (STRIP_PAD, 0);
        for (title, hits) in &self.sections {
            let n = hits.len();
            let width = n as f32 * step - CARD_GAP;
            if x + width < lo || x > hi {
                groups = groups.push(Space::new().width(width).height(1));
            } else {
                let first = ((lo - x) / step).floor().max(0.0) as usize;
                let last = (((hi - x) / step).floor().max(0.0) as usize).min(n - 1);
                let mut cards = Row::new().spacing(CARD_GAP);
                if first > 0 {
                    cards = cards.push(Space::new().width(first as f32 * step - CARD_GAP));
                }
                for (j, hit) in hits.iter().enumerate().take(last + 1).skip(first) {
                    cards = cards.push(self.hit_card(index + j, hit, CARD_W));
                }
                if last + 1 < n {
                    cards = cards.push(Space::new().width((n - 1 - last) as f32 * step - CARD_GAP));
                }
                // The day label sticks to the left edge while its group is scrolled past.
                let stick = (self.scroll_x + STRIP_PAD - x).clamp(0.0, (width - CARD_W).max(0.0));
                let label = row![Space::new().width(stick), text(title.as_str()).size(12).font(SEMIBOLD).color(p.muted)];
                groups = groups.push(column![label, cards].spacing(8).width(width));
            }
            x += width + GROUP_GAP;
            index += n;
        }
        scrollable(groups)
            .id(LIST_ID)
            .on_scroll(Message::Scrolled)
            .width(Fill)
            .height(Fill)
            // No visible scrollbar, like the rest of the shelf; trackpads, wheels and arrows still scroll.
            .direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(0).scroller_width(0)))
            .into()
    }

    fn card<'a>(&'a self, index: usize, clip: &'a Clip, width: f32) -> Element<'a, Message> {
        let p = *self.theme.palette();
        let selected = index == self.selected;
        let (ink, base): (Ink, Option<Element<'a, Message>>) = match clip.kind {
            Kind::Image => match &clip.image {
                Some(key) => {
                    let photo = image(image::Handle::from_path(self.history.thumb_path(key)))
                        .content_fit(ContentFit::Cover)
                        .width(Fill)
                        .height(Fill)
                        .border_radius(CARD_RADIUS);
                    let shade = container(Space::new()).width(Fill).height(Fill).style(|_| container::Style {
                        background: Some(Background::Gradient(
                            gradient::Linear::new(std::f32::consts::PI)
                                .add_stop(0.0, Color::TRANSPARENT)
                                .add_stop(0.4, Color::TRANSPARENT)
                                .add_stop(1.0, Color::from_rgba8(0, 0, 0, 0.72))
                                .into(),
                        )),
                        border: rounded(CARD_RADIUS),
                        ..container::Style::default()
                    });
                    (Ink::ON_PHOTO, Some(stack![photo, shade].into()))
                }
                None => (card_ink(&p), None),
            },
            Kind::Color => {
                let [r, g, b, a] = clip.color().unwrap_or([0, 0, 0, 255]);
                let swatch = Color::from_rgba8(r, g, b, a as f32 / 255.0);
                let light = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) * (a as f32 / 255.0) > 160.0;
                let fill = container(Space::new()).width(Fill).height(Fill).style(move |_| container::Style {
                    background: Some(swatch.into()),
                    border: Border { radius: CARD_RADIUS.into(), width: 1.0, color: p.line },
                    ..container::Style::default()
                });
                (if light { Ink::ON_LIGHT } else { Ink::ON_COLOR }, Some(fill.into()))
            }
            _ => (card_ink(&p), None),
        };
        let code = clip.kind == Kind::Text && looks_like_code(&clip.text);
        let content: Element<'a, Message> = match clip.kind {
            Kind::Image => bottom(text(image_title(clip)).size(13).font(SEMIBOLD).color(ink.text).wrapping(text::Wrapping::None)),
            Kind::Color => bottom(text(clip.text.trim().to_string()).size(15).font(SEMIBOLD).color(ink.text).wrapping(text::Wrapping::None)),
            Kind::Files => {
                let first = clip.text.lines().next().unwrap_or("");
                let dir = first.rsplit_once('/').map_or("", |(d, _)| d);
                column![
                    text(truncate(&clip.title(), 40)).size(13).font(SEMIBOLD).color(ink.text),
                    text(truncate(&tilde(dir), 28)).size(11.5).color(ink.muted).wrapping(text::Wrapping::None),
                ]
                .spacing(3)
                .into()
            }
            Kind::Link => {
                let rest = clip.text.split_once("://").map_or(clip.text.as_str(), |(_, r)| r);
                let (domain, path) = rest.split_once('/').unwrap_or((rest, ""));
                column![
                    text(truncate(domain.trim_start_matches("www."), 24)).size(13).font(SEMIBOLD).color(ink.text).wrapping(text::Wrapping::None),
                    text(truncate(&format!("/{path}"), 60)).size(12).color(ink.muted),
                ]
                .spacing(3)
                .into()
            }
            Kind::Text if code => text(snippet(&clip.text, 3, 22)).size(11.5).font(Font::MONOSPACE).color(p.secondary).into(),
            Kind::Text => text(truncate(&snippet(&clip.text, 3, 120), 70)).size(13).font(MEDIUM).line_height(1.3).color(ink.text).into(),
        };
        let mut footer = row![self.app_badge(clip.app.as_deref(), 16.0, p), text(ago(clip.used)).size(11.5).color(ink.muted).wrapping(text::Wrapping::None)]
            .spacing(6)
            .align_y(Vertical::Center)
            .height(18)
            .push(Space::new().width(Fill));
        if clip.pinned {
            footer = footer.push(icons::icon(Icon::StarFill, 11.0, ink.muted));
        }
        if index < 9 {
            footer = footer.push(chip(format!("⌘{}", index + 1), ink));
        }
        let actions = selected.then(|| {
            let pin = if clip.pinned { Icon::StarFill } else { Icon::Star };
            row![small_circle(pin, Message::Pin(clip.id), ink, p), small_circle(Icon::Trash, Message::Delete(clip.id), ink, p)].spacing(6)
        });
        let body = container(content).width(Fill).height(Fill).clip(true);
        let mut layers = stack![].width(width).height(CARD_H);
        layers = match base {
            // Photos and swatches: label at the bottom, actions float in the top corner.
            Some(base) => {
                let mut layers = layers.push(base).push(column![body, footer].spacing(8).padding(12));
                if let Some(actions) = actions {
                    layers = layers.push(container(actions).width(Fill).align_x(Horizontal::Right).padding(8));
                }
                layers
            }
            // Flat cards: a kind badge on top, the actions beside it, content below.
            None => {
                let (glyph, tint) = match clip.kind {
                    Kind::Link => (Icon::Link, p.blue),
                    Kind::Files => (Icon::File, p.secondary),
                    Kind::Image => (Icon::Image, p.secondary),
                    _ if code => (Icon::Code, p.purple),
                    _ => (Icon::Text, p.secondary),
                };
                let badge = container(icons::icon(glyph, 13.0, tint)).center(26).style(move |_| container::Style {
                    background: Some(p.raised_hover.into()),
                    border: rounded(13.0),
                    ..container::Style::default()
                });
                let mut top = row![badge, Space::new().width(Fill)].height(26).align_y(Vertical::Center);
                if let Some(actions) = actions {
                    top = top.push(actions);
                }
                layers.push(container(column![top, body, footer].spacing(8).padding(12)).width(Fill).height(Fill).style(move |_| container::Style {
                    background: Some(p.raised.into()),
                    border: rounded(CARD_RADIUS),
                    ..container::Style::default()
                }))
            }
        };
        if selected {
            // The ring sits on top so photos and swatches can't cover it.
            layers = layers.push(container(Space::new()).width(Fill).height(Fill).style(move |_| container::Style {
                border: Border { radius: CARD_RADIUS.into(), width: 2.5, color: p.blue },
                ..container::Style::default()
            }));
        }
        mouse_area(layers).on_press(Message::Select(index)).on_double_click(Message::Activate(index)).into()
    }

    /// The source app's real icon when Lasso knows the app, else its initial.
    fn app_badge<'a>(&'a self, app: Option<&str>, size: f32, p: Palette) -> Element<'a, Message> {
        let Some(name) = app else { return icons::icon(Icon::Clipboard, size, p.muted) };
        match self.app_icons.get(name) {
            Some(path) => image(image::Handle::from_path(path)).width(size).height(size).into(),
            None => letter(name, size, p),
        }
    }

    fn list(&self) -> Element<'_, Message> {
        let p = *self.theme.palette();
        let mut list = Column::new().padding([LIST_PAD, 10.0]);
        let mut index = 0;
        for (title, hits) in &self.sections {
            list = list.push(
                container(text(title.as_str()).size(12).font(SEMIBOLD).color(p.muted))
                    .height(HEADER_H)
                    .padding(Padding { left: 10.0, bottom: 6.0, ..Padding::ZERO })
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
            .style(move |theme, status| thin_scrollbar(theme, status, p.scrollbar))
            .into()
    }

    fn row<'a>(&'a self, index: usize, hit: &'a Hit) -> Element<'a, Message> {
        let p = *self.theme.palette();
        let selected = index == self.selected;
        let (icon, title, subtitle) = self.describe(hit);
        let accessory: Element<'a, Message> = if selected {
            text(format!("{}  ↵", primary_action(self, hit))).size(12).font(MEDIUM).color(p.muted).into()
        } else if index < 9 {
            text(format!("⌘{}", index + 1)).size(12).font(MEDIUM).color(p.dim).into()
        } else {
            Space::new().into()
        };
        let content = row![
            icon,
            column![
                text(truncate(&title, 70)).size(14).font(MEDIUM).color(p.text).wrapping(text::Wrapping::None),
                text(truncate(&subtitle, 82)).size(12).color(p.muted).wrapping(text::Wrapping::None),
            ]
            .spacing(1)
            .width(Fill),
            accessory,
        ]
        .spacing(12)
        .align_y(Vertical::Center)
        .padding([0, 10]);
        let body = container(content).height(ROW_H).width(Fill).align_y(Vertical::Center).clip(true).style(move |_| container::Style {
            background: selected.then(|| Background::Color(p.row_selected)),
            border: rounded(10.0),
            ..container::Style::default()
        });
        mouse_area(body).on_press(Message::Activate(index)).into()
    }

    fn describe<'a>(&'a self, hit: &'a Hit) -> (Element<'a, Message>, String, String) {
        let p = *self.theme.palette();
        match hit {
            Hit::Calc { expr, value } => (tile(Icon::Equals, p.blue, p), value.clone(), format!("{expr}  ·  ↵ copies the result")),
            Hit::App(i) => {
                let app = &self.apps[*i];
                let icon = match &app.icon {
                    Some(path) => image(image::Handle::from_path(path)).width(30).height(30).into(),
                    None => letter(&app.name, 30.0, p),
                };
                (icon, app.name.clone(), "Application".into())
            }
            Hit::Command(cmd) => (tile(Icon::Command, p.orange, p), command_title(self, *cmd), command_subtitle(self, *cmd)),
            Hit::Clip(id) => match self.history.get(*id) {
                Some(clip) => (self.clip_tile(clip, p), clip.title(), clip_subtitle(clip)),
                None => (tile(Icon::Clipboard, p.muted, p), "Missing".into(), String::new()),
            },
            Hit::File(path) => {
                let name = path.rsplit('/').next().unwrap_or(path).to_string();
                (tile(Icon::File, p.secondary, p), name, tilde(path.rsplit_once('/').map_or(path, |(dir, _)| dir)))
            }
            Hit::Web(query) => {
                let site = self.config.search_url.split('/').nth(2).unwrap_or("the web").trim_start_matches("www.").to_string();
                (tile(Icon::Globe, p.secondary, p), format!("Search for “{query}”"), site)
            }
        }
    }

    fn clip_tile<'a>(&'a self, clip: &Clip, p: Palette) -> Element<'a, Message> {
        match clip.kind {
            Kind::Image => match &clip.image {
                Some(key) => image(image::Handle::from_path(self.history.thumb_path(key)))
                    .content_fit(ContentFit::Cover)
                    .width(30)
                    .height(30)
                    .border_radius(8)
                    .into(),
                None => tile(Icon::Image, p.secondary, p),
            },
            Kind::Color => {
                let [r, g, b, a] = clip.color().unwrap_or([0, 0, 0, 255]);
                let swatch = Color::from_rgba8(r, g, b, a as f32 / 255.0);
                container(Space::new())
                    .width(30)
                    .height(30)
                    .style(move |_| container::Style {
                        background: Some(swatch.into()),
                        border: Border { color: p.swatch_border, width: 1.0, radius: 8.0.into() },
                        ..container::Style::default()
                    })
                    .into()
            }
            Kind::Link => tile(Icon::Link, p.blue, p),
            Kind::Files => tile(Icon::File, p.secondary, p),
            Kind::Text if looks_like_code(&clip.text) => tile(Icon::Code, p.purple, p),
            Kind::Text => tile(Icon::Text, p.secondary, p),
        }
    }

    fn footer(&self) -> Element<'_, Message> {
        let p = *self.theme.palette();
        let left: Element<'_, Message> = match &self.toast {
            Some((message, _)) => text(message.clone()).size(12).font(MEDIUM).color(p.green).into(),
            None => {
                let mut hints = vec![];
                if let Some(hit) = self.hit(self.selected) {
                    hints.push(key_hint("↵", primary_action(self, hit), p));
                    if let Some(alt) = alternate_action(hit) {
                        hints.push(key_hint("⌘↵", alt, p));
                    }
                }
                hints.push(key_hint("⇥", "Clipboard", p));
                hints.push(key_hint("esc", "Close", p));
                row(hints).spacing(18).into()
            }
        };
        row![left].align_y(Vertical::Center).padding([0, 20]).height(40).into()
    }
}

/// Bottom-aligns a card's label (photos and swatches keep the top clear).
fn bottom<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content).width(Fill).height(Fill).align_y(Vertical::Bottom).into()
}

fn image_title(clip: &Clip) -> String {
    match clip.size {
        Some((w, h)) => format!("Image  {w} × {h}"),
        None => "Image".into(),
    }
}

fn pill_style(active: bool, status: button::Status, p: Palette) -> button::Style {
    button::Style {
        background: Some(Background::Color(if active {
            p.text
        } else if status == button::Status::Hovered {
            p.raised_hover
        } else {
            p.raised
        })),
        text_color: if active { p.on_active } else { p.text },
        border: rounded(17.0),
        ..button::Style::default()
    }
}

/// A round icon button in the header.
fn circle<'a>(glyph: Icon, on_press: Message, p: Palette) -> Element<'a, Message> {
    button(container(icons::icon(glyph, 15.0, p.secondary)).center(32))
        .padding(0)
        .on_press(on_press)
        .style(move |_, status| button::Style {
            background: Some(Background::Color(if status == button::Status::Hovered { p.raised_hover } else { p.raised })),
            border: rounded(16.0),
            ..button::Style::default()
        })
        .into()
}

/// A small round action on the selected card.
fn small_circle<'a>(glyph: Icon, on_press: Message, ink: Ink, p: Palette) -> Element<'a, Message> {
    button(container(icons::icon(glyph, 13.0, Color::WHITE)).center(26))
        .padding(0)
        .on_press(on_press)
        .style(move |_, status| button::Style {
            background: Some(Background::Color(if status == button::Status::Hovered { p.blue } else { ink.action })),
            border: rounded(13.0),
            ..button::Style::default()
        })
        .into()
}

/// The ⌘1–⌘9 shortcut badge in a card's corner.
fn chip<'a>(label: String, ink: Ink) -> Element<'a, Message> {
    container(text(label).size(11).font(SEMIBOLD).color(ink.text))
        .padding([1, 6])
        .style(move |_| container::Style { background: Some(ink.chip.into()), border: rounded(6.0), ..container::Style::default() })
        .into()
}

fn thin_scrollbar(theme: &iced::Theme, status: scrollable::Status, scroller: Color) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    for rail in [&mut style.vertical_rail, &mut style.horizontal_rail] {
        rail.background = None;
        rail.border = Border::default();
        rail.scroller.background = Background::Color(scroller);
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

/// A 30×30 tile with an icon.
fn tile<'a>(glyph: Icon, color: Color, p: Palette) -> Element<'a, Message> {
    container(icons::icon(glyph, 16.0, color))
        .center(30)
        .style(move |_| container::Style { background: Some(p.raised_hover.into()), border: rounded(8.0), ..container::Style::default() })
        .into()
}

/// App without an icon: its initial on a tinted tile.
fn letter<'a>(name: &str, size: f32, p: Palette) -> Element<'a, Message> {
    let tints = [p.green, p.orange, p.blue, p.purple, p.yellow];
    let tint = tints[name.bytes().map(usize::from).sum::<usize>() % tints.len()];
    let initial = name.chars().next().unwrap_or('?').to_uppercase().to_string();
    container(text(initial).size(size * 0.55).font(SEMIBOLD).color(tint))
        .center(size)
        .style(move |_| container::Style { background: Some(Color { a: 0.2, ..tint }.into()), border: rounded(size * 0.26), ..container::Style::default() })
        .into()
}

fn key_hint<'a>(key: &'a str, label: impl text::IntoFragment<'a>, p: Palette) -> Element<'a, Message> {
    row![
        container(text(key).size(11).font(SEMIBOLD).color(p.secondary)).padding([1, 6]).style(move |_| container::Style {
            background: Some(p.raised_hover.into()),
            border: rounded(5.0),
            ..container::Style::default()
        }),
        text(label).size(12).color(p.muted),
    ]
    .spacing(6)
    .align_y(Vertical::Center)
    .into()
}

fn divider<'a>(p: Palette) -> Element<'a, Message> {
    container(Space::new()).width(Fill).height(1).style(move |_| container::Style { background: Some(p.line.into()), ..container::Style::default() }).into()
}

fn primary_action(state: &Lasso, hit: &Hit) -> String {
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

pub fn command_title(state: &Lasso, cmd: Cmd) -> String {
    match cmd {
        Cmd::ClipboardHistory => "Clipboard History".into(),
        Cmd::TogglePause if state.paused => "Resume Clipboard Capture".into(),
        Cmd::TogglePause => "Pause Clipboard Capture".into(),
        Cmd::ClearHistory => "Clear Clipboard History".into(),
        Cmd::LaunchAtLogin if state.at_login => "Turn Off Launch at Login".into(),
        Cmd::LaunchAtLogin => "Launch at Login".into(),
        Cmd::ToggleTheme if state.theme == Theme::Light => "Switch to Dark Theme".into(),
        Cmd::ToggleTheme => "Switch to Light Theme".into(),
        Cmd::OpenSettings => "Open Settings".into(),
        Cmd::ReloadSettings => "Reload Settings".into(),
        Cmd::SleepDisplay => "Sleep Display".into(),
        Cmd::Update => match &state.update {
            Some(release) => format!("Update to Lasso {}", release.version),
            None => "Check for Updates".into(),
        },
        Cmd::Quit => "Quit Lasso".into(),
    }
}

fn command_subtitle(state: &Lasso, cmd: Cmd) -> String {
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
        Cmd::LaunchAtLogin => "Start Lasso when you log in".into(),
        Cmd::ToggleTheme => "Switch the panel between dark and light".into(),
        Cmd::OpenSettings => "Hotkeys, history size and ignored apps (config.toml)".into(),
        Cmd::ReloadSettings => "Apply changes from config.toml".into(),
        Cmd::SleepDisplay => "Turn the screen off now".into(),
        Cmd::Update if state.updating => "Downloading…".into(),
        Cmd::Update if state.update.is_some() => "Downloads it, checks its signature and restarts Lasso".into(),
        Cmd::Update => format!("You have Lasso {}", crate::update::CURRENT),
        Cmd::Quit => "Stop Lasso and its hotkeys".into(),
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
    let plural = |n: u64, unit: &str| format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" });
    match secs {
        0..45 => "just now".into(),
        45..3600 => format!("{} min ago", (secs / 60).max(1)),
        3600..86_400 => format!("{} hr ago", secs / 3600),
        86_400..1_209_600 => plural(secs / 86_400, "day"),
        _ => format!("{} wk ago", secs / 604_800),
    }
}

fn looks_like_code(s: &str) -> bool {
    let lines = s.lines().count().max(1);
    let marks = s.matches(['{', '}', ';', '(', ')', '=', '<', '>']).count();
    marks >= 4 && marks * 4 >= lines || s.starts_with("fn ") || s.starts_with("import ") || s.starts_with("const ")
}

/// A procedural landscape for demo screenshots: sky, sun glow and two hills.
fn demo_landscape(w: u32, h: u32, warm: bool) -> Vec<u8> {
    let mut img = ::image::RgbaImage::new(w, h);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    for (x, y, px) in img.enumerate_pixels_mut() {
        let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
        let (top, bottom) = if warm { ([64.0, 120.0, 196.0], [250.0, 214.0, 150.0]) } else { ([18.0, 28.0, 64.0], [226.0, 120.0, 92.0]) };
        let mut c = [lerp(top[0], bottom[0], v), lerp(top[1], bottom[1], v), lerp(top[2], bottom[2], v)];
        let glow = (1.0 - ((u - 0.7).powi(2) + (v - 0.55).powi(2)).sqrt() * 2.2).max(0.0);
        c = [c[0] + 60.0 * glow, c[1] + 45.0 * glow, c[2] + 20.0 * glow];
        let far = 0.62 + 0.06 * (u * 5.0 + 1.0).sin();
        let near = 0.74 + 0.08 * (u * 3.2 + 2.4).sin();
        if v > near {
            let t = (v - near) * 3.0;
            c = [lerp(98.0, 52.0, t), lerp(150.0, 104.0, t), lerp(52.0, 34.0, t)];
        } else if v > far {
            c = [lerp(c[0], 120.0, 0.7), lerp(c[1], 160.0, 0.7), lerp(c[2], 90.0, 0.7)];
        }
        *px = ::image::Rgba([c[0].clamp(0.0, 255.0) as u8, c[1].clamp(0.0, 255.0) as u8, c[2].clamp(0.0, 255.0) as u8, 255]);
    }
    let mut png = Vec::new();
    let _ = ::image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut png), ::image::ImageFormat::Png);
    png
}

/// Sample history for screenshots (`--demo`). Only fills an empty history.
pub fn seed_demo(history: &mut History) {
    if !history.clips.is_empty() {
        return;
    }
    let home = dirs::home_dir().unwrap_or_default().to_string_lossy().into_owned();
    // Oldest first: every add goes to the top.
    let _ = history.add_files(vec![format!("{home}/Desktop/Invoice-2026-11.pdf"), format!("{home}/Desktop/receipt.png")], Some("Finder".into()));
    for (text, app) in [
        ("ssh deploy@staging.internal -p 2222", "Terminal"),
        ("#30D158", "Figma"),
        ("fn main() {\n    println!(\"hello, lasso\");\n}", "Zed"),
    ] {
        history.add_text(text.into(), Some(app.into()));
    }
    if let Some((key, size)) = history::store_image(&history.dir, &demo_landscape(1200, 800, false), u64::MAX) {
        history.add_image(key, size, Some("Preview".into()));
    }
    for (text, app) in [
        ("Meeting notes: launcher feels instant, clipboard search by app name, pin the snippets we reuse.", "Notes"),
        ("https://doc.rust-lang.org/std/collections/struct.HashMap.html", "Safari"),
        ("#7A5AF8", "Figma"),
    ] {
        history.add_text(text.into(), Some(app.into()));
    }
    if let Some((key, size)) = history::store_image(&history.dir, &demo_landscape(1600, 1000, true), u64::MAX) {
        history.add_image(key, size, Some("Screenshot".into()));
    }
    history.add_text("Quarterly numbers look good, let's ship the release on Thursday.".into(), Some("Mail".into()));
    if let Some(id) = history.clips.iter().find(|c| c.text.starts_with("ssh")).map(|c| c.id) {
        history.toggle_pin(id);
    }
    // Spread the samples over a few days so the day groups show up.
    let ages = [90, 600, 2_400, 5_000, 9_000, 95_000, 120_000, 200_000, 290_000, 400_000];
    let now = history::now();
    for (clip, age) in history.clips.iter_mut().zip(ages) {
        clip.used = now.saturating_sub(age);
        clip.created = clip.used;
    }
}

/// The menu bar icon and the menu items that change while Lasso runs.
#[cfg(target_os = "macos")]
pub struct Tray {
    _icon: tray_icon::TrayIcon,
    pub pause: tray_icon::menu::CheckMenuItem,
    pub light_theme: tray_icon::menu::CheckMenuItem,
    pub update: tray_icon::menu::MenuItem,
}

#[cfg(target_os = "macos")]
pub fn make_tray(config: &crate::config::Config, theme: Theme) -> Option<Tray> {
    use tray_icon::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
    let pause = CheckMenuItem::with_id("pause", "Pause Capture", true, false, None);
    let light_theme = CheckMenuItem::with_id("theme", "Light Theme", true, theme == Theme::Light, None);
    let update = MenuItem::with_id("update", "Check for Updates…", true, None);
    let menu = Menu::new();
    menu.append_items(&[
        &MenuItem::with_id("launcher", format!("Open Launcher  {}", pretty_hotkey(&config.launcher_hotkey)), true, None),
        &MenuItem::with_id("clipboard", format!("Clipboard History  {}", pretty_hotkey(&config.clipboard_hotkey)), true, None),
        &PredefinedMenuItem::separator(),
        &pause,
        &light_theme,
        &MenuItem::with_id("settings", "Settings…", true, None),
        &PredefinedMenuItem::separator(),
        &MenuItem::new(format!("Lasso {}", crate::update::CURRENT), false, None),
        &update,
        &MenuItem::with_id("quit", "Quit Lasso", true, None),
    ])
    .ok()?;
    let tray = tray_icon::TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_icon_templated(tray_glyph())
        .with_tooltip("Lasso")
        .build()
        .map_err(|e| eprintln!("lasso: menu bar icon failed: {e}"))
        .ok()?;
    Some(Tray { _icon: tray, pause, light_theme, update })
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
    fn theme_toggles_and_round_trips() {
        assert_eq!(Theme::Dark.toggled(), Theme::Light);
        assert_eq!(Theme::Light.toggled(), Theme::Dark);
        assert_ne!(Theme::Dark.palette().shelf, Theme::Light.palette().shelf);
        assert_ne!(Theme::Dark.palette().text, Theme::Light.palette().text);
        assert!(Theme::Dark.palette().shelf.relative_luminance() < 0.1);
        assert!(Theme::Light.palette().shelf.relative_luminance() > 0.8);
        // ui.json from before themes existed still loads, defaulting to dark.
        assert_eq!(serde_json::from_str::<Theme>("\"light\"").unwrap(), Theme::Light);
        assert_eq!(serde_json::from_str::<crate::UiState>("{\"shelf_height\":640}").unwrap().theme, Theme::Dark);
        assert_eq!(serde_json::to_string(&Theme::Light).unwrap(), "\"light\"");
    }

    #[test]
    fn code_detection() {
        assert!(looks_like_code("fn main() {\n    println!(\"hi\");\n}"));
        assert!(!looks_like_code("Quarterly numbers look good, let's ship."));
    }

    #[test]
    fn grid_layout() {
        let sections = vec![("Pinned".to_string(), (0..2).map(Hit::Clip).collect()), ("Today".to_string(), (2..11).map(Hit::Clip).collect())];
        let cells = grid_cells(&sections);
        assert_eq!(cells.len(), 11);
        assert_eq!(cells[1], (0, 1));
        // A new day starts a new row.
        assert_eq!(cells[2], (1, 0));
        assert_eq!(cells[10], (3, 0));
        let step = CARD_H + CARD_GAP;
        let today = GRID_TOP + LABEL_H + LABEL_GAP + CARD_H + GROUP_GAP + LABEL_H + LABEL_GAP;
        assert_eq!(grid_row_top(&sections, 0), Some(GRID_TOP + LABEL_H + LABEL_GAP));
        assert_eq!(grid_row_top(&sections, 2), Some(today));
        assert_eq!(grid_row_top(&sections, 7), Some(today + step));
        assert_eq!(grid_row_top(&sections, 11), None);
        assert!(grid_card_w() > CARD_W);
    }

    #[test]
    fn ago_labels() {
        let now = history::now();
        assert_eq!(ago(now), "just now");
        assert_eq!(ago(now - 120), "2 min ago");
        assert_eq!(ago(now - 86_400), "1 day ago");
        assert_eq!(ago(now - 3 * 86_400), "3 days ago");
    }
}
