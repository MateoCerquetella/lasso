//! Development fallback (Linux): text and image polling via arboard, no paste injection.

use super::{Content, Copied, Frontmost};

pub struct Clipboard {
    cb: Option<arboard::Clipboard>,
    last: u64,
}

fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}

impl Clipboard {
    pub fn new() -> Self {
        let mut me = Self { cb: arboard::Clipboard::new().ok(), last: 0 };
        // Don't record whatever was on the clipboard before launch.
        me.poll();
        me
    }

    pub fn poll(&mut self) -> Option<Copied> {
        let cb = self.cb.as_mut()?;
        let content = match cb.get_text() {
            Ok(t) if !t.is_empty() => Content::Text(t),
            _ => {
                let img = cb.get_image().ok()?;
                let rgba = image::RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned())?;
                let mut png = Vec::new();
                image::DynamicImage::ImageRgba8(rgba).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
                Content::Image(png)
            }
        };
        let h = match &content {
            Content::Text(t) => hash(t.as_bytes()),
            Content::Image(b) => hash(b),
            Content::Files(f) => hash(f.join("\n").as_bytes()),
        };
        if std::mem::replace(&mut self.last, h) == h {
            return None;
        }
        Some(Copied { content, app_name: None, app_id: None, concealed: false })
    }

    pub fn write_text(&mut self, text: &str) {
        if let Some(cb) = &mut self.cb {
            let _ = cb.set_text(text);
        }
        self.last = hash(text.as_bytes());
    }

    pub fn write_image(&mut self, png: &[u8]) {
        let Ok(img) = image::load_from_memory(png) else { return };
        let rgba = img.to_rgba8();
        if let Some(cb) = &mut self.cb {
            let (width, height) = rgba.dimensions();
            let _ = cb.set_image(arboard::ImageData { width: width as usize, height: height as usize, bytes: rgba.into_raw().into() });
        }
        self.poll();
    }

    pub fn write_files(&mut self, paths: &[String]) {
        self.write_text(&paths.join("\n"));
    }
}

pub fn frontmost() -> Option<Frontmost> {
    None
}
pub fn init_app() {}
pub fn watch_modifier_taps(_taps: Vec<super::Mods>, _on_tap: impl Fn(usize) + 'static) {}
pub fn panel_origin(_width: f32) -> Option<super::Placement> {
    None
}

pub fn set_panel_height(_handle: iced::window::raw_window_handle::RawWindowHandle, _height: f32) {}
pub fn activate_self() {}
pub fn restore_focus(_to: Option<&Frontmost>) {}
pub fn accessibility_trusted(_prompt: bool) -> bool {
    false
}
pub fn post_paste() {}
pub fn tune_window(_handle: iced::window::raw_window_handle::RawWindowHandle) {}
pub fn reveal(path: &str) {
    super::open(&std::path::Path::new(path).parent().map_or(path.into(), |p| p.to_string_lossy().into_owned()));
}
pub fn edit_text_file(path: &str) {
    super::open(path);
}
pub fn launch_app(app: &crate::apps::App) {
    if let Some(exec) = &app.exec {
        let _ = std::process::Command::new("sh").arg("-c").arg(format!("{exec} &")).spawn();
    }
}
pub fn find_files(_query: &str) -> Vec<String> {
    Vec::new()
}
pub fn sleep_display() {}
pub fn launch_at_login(_on: bool) -> bool {
    false
}
pub fn migrate_login_item() {}

pub fn launches_at_login() -> bool {
    false
}
