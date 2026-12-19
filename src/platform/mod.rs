//! OS glue. macOS is the real target; the fallback lets the UI and the
//! clipboard logic run on Linux for development.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(not(target_os = "macos"))]
mod fallback;
#[cfg(not(target_os = "macos"))]
pub use fallback::*;

/// What a copy put on the clipboard.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Content {
    Text(String),
    /// Encoded image bytes (PNG or TIFF).
    Image(Vec<u8>),
    Files(Vec<String>),
}

pub struct Copied {
    pub content: Content,
    pub app_name: Option<String>,
    pub app_id: Option<String>,
    /// Marked as a password or one-time copy (nspasteboard.org conventions).
    pub concealed: bool,
}

/// The app that was in front when Lasso opened, so focus and pastes go back to it.
#[derive(Clone, Debug)]
pub struct Frontmost {
    pub name: String,
    pub pid: i32,
}

/// A modifier-only hotkey: these keys pressed together and released, nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Mods {
    pub cmd: bool,
    pub alt: bool,
    pub ctrl: bool,
    pub shift: bool,
}

impl Mods {
    /// Parses specs like "cmd+alt". Returns None if any part is a normal key.
    pub fn parse(spec: &str) -> Option<Mods> {
        let mut m = Mods::default();
        for part in spec.split('+').map(|p| p.trim().to_lowercase()) {
            match part.as_str() {
                "cmd" | "command" | "super" | "meta" => m.cmd = true,
                "alt" | "option" => m.alt = true,
                "ctrl" | "control" => m.ctrl = true,
                "shift" => m.shift = true,
                _ => return None,
            }
        }
        (m != Mods::default()).then_some(m)
    }
}

pub fn open(target: &str) {
    let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let _ = std::process::Command::new(opener).arg(target).spawn();
}

/// Where the shelf goes on screen, in window coordinates (top-left origin).
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub x: f32,
    pub y: f32,
    /// Menu bar / notch height to pad the content by.
    pub inset: f32,
    /// Height available from the top of the screen down to the Dock.
    pub room: f32,
}
