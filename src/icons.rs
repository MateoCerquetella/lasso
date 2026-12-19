//! Small stroke icons, drawn as SVG and tinted at render time.

use crate::Message;
use iced::widget::svg;
use iced::{Color, Element};

#[derive(Clone, Copy, Debug)]
pub enum Icon {
    Search,
    Text,
    Link,
    Image,
    File,
    Code,
    Pin,
    Command,
    Equals,
    Globe,
    Clipboard,
    Pause,
}

fn body(icon: Icon) -> &'static str {
    match icon {
        Icon::Search => r#"<circle cx="11" cy="11" r="6.5"/><path d="M20 20l-4.2-4.2"/>"#,
        Icon::Text => r#"<path d="M5 6.5h14M5 12h14M5 17.5h9"/>"#,
        Icon::Link => r#"<path d="M10 14a4 4 0 0 0 5.6 0l3-3a4 4 0 0 0-5.6-5.6l-1 1"/><path d="M14 10a4 4 0 0 0-5.6 0l-3 3a4 4 0 0 0 5.6 5.6l1-1"/>"#,
        Icon::Image => r#"<rect x="3.5" y="4.5" width="17" height="15" rx="3"/><circle cx="9" cy="10" r="1.6"/><path d="M20.5 16l-5-5-9.5 8.5"/>"#,
        Icon::File => r#"<path d="M6.5 3.5h7.5l4.5 4.5v12.5h-12z"/><path d="M14 3.5v4.5h4.5"/>"#,
        Icon::Code => r#"<path d="M8.5 7l-5 5 5 5M15.5 7l5 5-5 5"/>"#,
        Icon::Pin => r#"<path d="M9 3.5h6l-1 6 3.5 3.5h-11L10 9.5z"/><path d="M12 13v7.5"/>"#,
        Icon::Command => r#"<path d="M5 7l5 5-5 5M12.5 17h6.5"/>"#,
        Icon::Equals => r#"<path d="M6 9.5h12M6 14.5h12"/>"#,
        Icon::Globe => r#"<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.8 3 2.8 14 0 17M12 3.5c-2.8 3-2.8 14 0 17"/>"#,
        Icon::Clipboard => r#"<rect x="5" y="4.5" width="14" height="16" rx="2.5"/><path d="M9 4.5h6v3H9z"/>"#,
        Icon::Pause => r#"<path d="M9 6v12M15 6v12"/>"#,
    }
}

pub fn handle(icon: Icon) -> svg::Handle {
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{}</svg>"##,
        body(icon)
    );
    svg::Handle::from_memory(svg.into_bytes())
}

pub fn icon<'a>(icon: Icon, size: f32, color: Color) -> Element<'a, Message> {
    svg(handle(icon)).width(size).height(size).style(move |_, _| svg::Style { color: Some(color) }).into()
}

/// The notch "ear": fills the corner between the screen's top edge and the shelf's side,
/// so the shelf reads as hanging from the top of the screen.
pub fn ear<'a>(size: f32, left: bool) -> Element<'a, Message> {
    let path = if left {
        "M0 0H24V24A24 24 0 0 0 0 0Z"
    } else {
        "M24 0H0V24A24 24 0 0 1 24 0Z"
    };
    let svg_text = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{path}" fill="#000"/></svg>"##);
    svg(svg::Handle::from_memory(svg_text.into_bytes())).width(size).height(size).into()
}
