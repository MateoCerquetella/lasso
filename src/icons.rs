//! Small stroke icons, drawn as SVG and tinted at render time.
//! Handles are built once and reused, so the renderer's SVG cache always hits.

use crate::Message;
use iced::widget::svg;
use iced::{Color, Element};
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug)]
pub enum Icon {
    Search,
    Text,
    Link,
    Image,
    File,
    Code,
    Command,
    Equals,
    Globe,
    Clipboard,
    Pause,
    Play,
    Star,
    StarFill,
    Trash,
    Gear,
    Sun,
    Moon,
}

const ALL: [Icon; 18] = [
    Icon::Search,
    Icon::Text,
    Icon::Link,
    Icon::Image,
    Icon::File,
    Icon::Code,
    Icon::Command,
    Icon::Equals,
    Icon::Globe,
    Icon::Clipboard,
    Icon::Pause,
    Icon::Play,
    Icon::Star,
    Icon::StarFill,
    Icon::Trash,
    Icon::Gear,
    Icon::Sun,
    Icon::Moon,
];

const STAR: &str = "M12 3.6l2.6 5.3 5.8.8-4.2 4.1 1 5.8L12 16.9l-5.2 2.7 1-5.8-4.2-4.1 5.8-.8z";

fn body(icon: Icon) -> String {
    match icon {
        Icon::Search => r#"<circle cx="11" cy="11" r="6.5"/><path d="M20 20l-4.2-4.2"/>"#.into(),
        Icon::Text => r#"<path d="M5 6.5h14M5 12h14M5 17.5h9"/>"#.into(),
        Icon::Link => r#"<path d="M10 14a4 4 0 0 0 5.6 0l3-3a4 4 0 0 0-5.6-5.6l-1 1"/><path d="M14 10a4 4 0 0 0-5.6 0l-3 3a4 4 0 0 0 5.6 5.6l1-1"/>"#.into(),
        Icon::Image => r#"<rect x="3.5" y="4.5" width="17" height="15" rx="3"/><circle cx="9" cy="10" r="1.6"/><path d="M20.5 16l-5-5-9.5 8.5"/>"#.into(),
        Icon::File => r#"<path d="M6.5 3.5h7.5l4.5 4.5v12.5h-12z"/><path d="M14 3.5v4.5h4.5"/>"#.into(),
        Icon::Code => r#"<path d="M8.5 7l-5 5 5 5M15.5 7l5 5-5 5"/>"#.into(),
        Icon::Command => r#"<path d="M5 7l5 5-5 5M12.5 17h6.5"/>"#.into(),
        Icon::Equals => r#"<path d="M6 9.5h12M6 14.5h12"/>"#.into(),
        Icon::Globe => r#"<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.8 3 2.8 14 0 17M12 3.5c-2.8 3-2.8 14 0 17"/>"#.into(),
        Icon::Clipboard => r#"<rect x="5" y="4.5" width="14" height="16" rx="2.5"/><path d="M9 4.5h6v3H9z"/>"#.into(),
        Icon::Pause => r#"<path d="M9 6.5v11M15 6.5v11"/>"#.into(),
        Icon::Play => r##"<path d="M8 5.5v13l10.5-6.5z" fill="#fff"/>"##.into(),
        Icon::Star => format!(r#"<path d="{STAR}"/>"#),
        Icon::StarFill => format!(r##"<path d="{STAR}" fill="#fff"/>"##),
        Icon::Trash => r#"<path d="M4.5 7h15M9.5 7V4.5h5V7M6.5 7l1 12.5h9l1-12.5M10.5 11v5M13.5 11v5"/>"#.into(),
        Icon::Gear => r#"<circle cx="12" cy="12" r="3"/><path d="M12 3.5v2.2M12 18.3v2.2M20.5 12h-2.2M5.7 12H3.5M18 6l-1.6 1.6M7.6 16.4L6 18M18 18l-1.6-1.6M7.6 7.6L6 6"/>"#.into(),
        Icon::Sun => r#"<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2.2M12 19.3v2.2M4.2 4.2l1.6 1.6M18.2 18.2l1.6 1.6M2.5 12h2.2M19.3 12h2.2M4.2 19.8l1.6-1.6M18.2 5.8l1.6-1.6"/>"#.into(),
        Icon::Moon => r#"<path d="M20.5 14.6A8.7 8.7 0 0 1 9.4 3.5a8.7 8.7 0 1 0 11.1 11.1z"/>"#.into(),
    }
}

static HANDLES: LazyLock<Vec<svg::Handle>> = LazyLock::new(|| {
    ALL.iter()
        .map(|&icon| {
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{}</svg>"##,
                body(icon)
            );
            svg::Handle::from_memory(svg.into_bytes())
        })
        .collect()
});

pub fn handle(icon: Icon) -> svg::Handle {
    HANDLES[icon as usize].clone()
}

pub fn icon<'a>(icon: Icon, size: f32, color: Color) -> Element<'a, Message> {
    svg(handle(icon)).width(size).height(size).style(move |_, _| svg::Style { color: Some(color) }).into()
}

static EARS: LazyLock<[svg::Handle; 2]> = LazyLock::new(|| {
    ["M0 0H24V24A24 24 0 0 0 0 0Z", "M24 0H0V24A24 24 0 0 1 24 0Z"].map(|path| {
        let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{path}" fill="#fff"/></svg>"##);
        svg::Handle::from_memory(svg.into_bytes())
    })
});

/// The notch "ear": fills the corner between the screen's top edge and the shelf's side,
/// so the shelf reads as hanging from the top of the screen.
pub fn ear<'a>(size: f32, left: bool, color: Color) -> Element<'a, Message> {
    svg(EARS[usize::from(!left)].clone()).width(size).height(size).style(move |_, _| svg::Style { color: Some(color) }).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_line_up_with_icons() {
        for (i, icon) in ALL.iter().enumerate() {
            assert_eq!(*icon as usize, i);
        }
    }
}
