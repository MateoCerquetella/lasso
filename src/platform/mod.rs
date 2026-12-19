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

/// The app that was in front when Patina opened, so focus and pastes go back to it.
#[derive(Clone, Debug)]
pub struct Frontmost {
    pub name: String,
    pub pid: i32,
}

pub fn open(target: &str) {
    let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let _ = std::process::Command::new(opener).arg(target).spawn();
}
