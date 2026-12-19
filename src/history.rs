//! Clipboard history: an in-memory list persisted to history.json,
//! with images stored as PNG files next to it.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_TEXT: usize = 512 * 1024;
/// Thumbnails are about twice a card's width, enough for Retina screens.
const THUMB: u32 = 400;
/// How much of a clip search looks at.
const SEARCH_CHARS: usize = 20_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Text,
    Link,
    Color,
    Image,
    Files,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Clip {
    pub id: u64,
    pub kind: Kind,
    /// Text, URL or color; file paths one per line; a label for images.
    pub text: String,
    /// Image key: images/<key>.png and thumbs/<key>.png.
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub size: Option<(u32, u32)>,
    #[serde(default)]
    pub app: Option<String>,
    pub created: u64,
    pub used: u64,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub count: u32,
    /// Lowercased text and app name, built once so search never re-lowercases.
    #[serde(skip)]
    pub hay: String,
}

impl Clip {
    /// The first line of the content, trimmed, for list rows.
    pub fn title(&self) -> String {
        match self.kind {
            Kind::Files => {
                let paths: Vec<&str> = self.text.lines().collect();
                let first = Path::new(paths[0]).file_name().map_or(paths[0].into(), |n| n.to_string_lossy());
                if paths.len() > 1 { format!("{first} + {} more", paths.len() - 1) } else { first.into_owned() }
            }
            _ => {
                let line = self.text.trim().lines().next().unwrap_or("").trim();
                if line.chars().count() > 120 { line.chars().take(120).collect::<String>() + "…" } else { line.to_string() }
            }
        }
    }

    pub fn color(&self) -> Option<[u8; 4]> {
        (self.kind == Kind::Color).then(|| parse_color(&self.text)).flatten()
    }

    fn index(&mut self) {
        let mut hay: String = self.text.chars().take(SEARCH_CHARS).collect();
        hay.push(' ');
        hay.push_str(self.app.as_deref().unwrap_or(""));
        self.hay = hay.to_lowercase();
    }
}

#[derive(Serialize)]
struct SavedRef<'a> {
    next_id: u64,
    clips: &'a [Clip],
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    next_id: u64,
    clips: Vec<Clip>,
}

pub struct History {
    pub clips: Vec<Clip>,
    next_id: u64,
    pub dir: PathBuf,
    pub max: usize,
    /// Changed since the last write; [`History::flush`] writes it in the background.
    dirty: bool,
}

/// Writes files on a background thread, in order, so the UI never waits on the disk.
pub fn write_in_background(path: PathBuf, bytes: Vec<u8>) {
    use std::sync::mpsc::{Sender, channel};
    use std::sync::{Mutex, OnceLock};
    type Job = (PathBuf, Vec<u8>);
    static WRITER: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();
    let writer = WRITER.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        std::thread::Builder::new()
            .name("lasso-writer".into())
            .spawn(move || {
                while let Ok((path, bytes)) = rx.recv() {
                    write_atomic(&path, &bytes);
                }
            })
            .expect("writer thread");
        Mutex::new(tx)
    });
    if let Ok(tx) = writer.lock() {
        let _ = tx.send((path, bytes));
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) {
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, bytes).is_ok() {
        let _ = std::fs::rename(tmp, path);
    }
}

/// Unix time of the most recent local midnight.
pub fn local_midnight(now: u64) -> u64 {
    #[cfg(unix)]
    {
        let t = now as libc::time_t;
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        if !unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
            let since = tm.tm_hour as u64 * 3600 + tm.tm_min as u64 * 60 + tm.tm_sec as u64;
            return now.saturating_sub(since);
        }
    }
    now - now % 86_400
}

/// "Today", "Yesterday", "Wed, Dec 17", or "Dec 17, 2025" for other years.
pub fn day_label(day: u64, today: u64) -> String {
    if day >= today {
        return "Today".into();
    }
    if day >= today.saturating_sub(86_400) {
        return "Yesterday".into();
    }
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let (Some(d), Some(t)) = (local_tm(day + 43_200), local_tm(today + 43_200)) else { return "Earlier".into() };
    let (wday, month) = (DAYS[d.tm_wday.rem_euclid(7) as usize], MONTHS[d.tm_mon.rem_euclid(12) as usize]);
    if d.tm_year == t.tm_year { format!("{wday}, {month} {}", d.tm_mday) } else { format!("{month} {}, {}", d.tm_mday, d.tm_year + 1900) }
}

#[cfg(unix)]
fn local_tm(at: u64) -> Option<libc::tm> {
    let t = at as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    (!unsafe { libc::localtime_r(&t, &mut tm) }.is_null()).then_some(tm)
}

#[cfg(not(unix))]
fn local_tm(_at: u64) -> Option<libc::tm> {
    None
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl History {
    pub fn load(dir: &Path, max: usize) -> Self {
        let saved: Saved = std::fs::read(dir.join("history.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let _ = std::fs::create_dir_all(dir.join("images"));
        let _ = std::fs::create_dir_all(dir.join("thumbs"));
        let mut clips = saved.clips;
        clips.iter_mut().for_each(Clip::index);
        Self { clips, next_id: saved.next_id.max(1), dir: dir.to_path_buf(), max, dirty: false }
    }

    /// Marks the history as changed. The next [`History::flush`] writes it.
    pub fn save(&mut self) {
        self.dirty = true;
    }

    fn json(&self) -> Option<Vec<u8>> {
        serde_json::to_vec(&SavedRef { next_id: self.next_id, clips: &self.clips }).ok()
    }

    /// Writes pending changes on the background writer.
    pub fn flush(&mut self) {
        if std::mem::take(&mut self.dirty)
            && let Some(json) = self.json()
        {
            write_in_background(self.dir.join("history.json"), json);
        }
    }

    /// Writes pending changes before returning (on quit).
    pub fn flush_now(&mut self) {
        if std::mem::take(&mut self.dirty)
            && let Some(json) = self.json()
        {
            write_atomic(&self.dir.join("history.json"), &json);
        }
    }

    pub fn image_path(&self, key: &str) -> PathBuf {
        image_path(&self.dir, key)
    }

    pub fn thumb_path(&self, key: &str) -> PathBuf {
        thumb_path(&self.dir, key)
    }

    pub fn get(&self, id: u64) -> Option<&Clip> {
        self.clips.iter().find(|c| c.id == id)
    }

    /// Records copied text. Returns false if it was empty or too big.
    pub fn add_text(&mut self, text: String, app: Option<String>) -> bool {
        if text.trim().is_empty() || text.len() > MAX_TEXT {
            return false;
        }
        let t = text.trim();
        let kind = if parse_color(t).is_some() {
            Kind::Color
        } else if is_url(t) {
            Kind::Link
        } else {
            Kind::Text
        };
        let text = if kind == Kind::Text { text } else { t.to_string() };
        self.upsert(kind, text, None, None, app);
        true
    }

    pub fn add_files(&mut self, paths: Vec<String>, app: Option<String>) -> bool {
        if paths.is_empty() {
            return false;
        }
        self.upsert(Kind::Files, paths.join("\n"), None, None, app);
        true
    }

    /// Records an image already written by [`store_image`].
    pub fn add_image(&mut self, key: String, size: (u32, u32), app: Option<String>) {
        let (w, h) = size;
        self.upsert(Kind::Image, format!("Image {w}×{h}"), Some(key), Some(size), app);
    }

    fn upsert(&mut self, kind: Kind, text: String, image: Option<String>, size: Option<(u32, u32)>, app: Option<String>) {
        let t = now();
        if let Some(pos) = self.clips.iter().position(|c| c.kind == kind && c.text == text && c.image == image) {
            let mut clip = self.clips.remove(pos);
            clip.used = t;
            clip.count += 1;
            if app.is_some() && app != clip.app {
                clip.app = app;
                clip.index();
            }
            self.clips.insert(0, clip);
        } else {
            let id = self.next_id;
            self.next_id += 1;
            let mut clip = Clip { id, kind, text, image, size, app, created: t, used: t, pinned: false, count: 1, hay: String::new() };
            clip.index();
            self.clips.insert(0, clip);
        }
        self.trim();
    }

    /// Moves a clip to the top after it was pasted.
    pub fn touch(&mut self, id: u64) {
        if let Some(pos) = self.clips.iter().position(|c| c.id == id) {
            let mut clip = self.clips.remove(pos);
            clip.used = now();
            self.clips.insert(0, clip);
        }
    }

    pub fn toggle_pin(&mut self, id: u64) {
        if let Some(c) = self.clips.iter_mut().find(|c| c.id == id) {
            c.pinned = !c.pinned;
        }
    }

    pub fn delete(&mut self, id: u64) {
        if let Some(pos) = self.clips.iter().position(|c| c.id == id) {
            let clip = self.clips.remove(pos);
            self.forget_image(&clip);
        }
    }

    /// Deletes everything except pinned clips. Returns how many were removed.
    pub fn clear_unpinned(&mut self) -> usize {
        let (keep, drop): (Vec<Clip>, Vec<Clip>) = self.clips.drain(..).partition(|c| c.pinned);
        self.clips = keep;
        for clip in &drop {
            self.forget_image(clip);
        }
        drop.len()
    }

    fn trim(&mut self) {
        while self.clips.iter().filter(|c| !c.pinned).count() > self.max {
            let Some(pos) = self.clips.iter().rposition(|c| !c.pinned) else { break };
            let clip = self.clips.remove(pos);
            self.forget_image(&clip);
        }
    }

    fn forget_image(&self, clip: &Clip) {
        if let Some(key) = &clip.image {
            if !self.clips.iter().any(|c| c.image.as_ref() == Some(key)) {
                let _ = std::fs::remove_file(self.image_path(key));
                let _ = std::fs::remove_file(self.thumb_path(key));
            }
        }
    }
}

fn image_path(dir: &Path, key: &str) -> PathBuf {
    dir.join("images").join(format!("{key}.png"))
}

fn thumb_path(dir: &Path, key: &str) -> PathBuf {
    dir.join("thumbs").join(format!("{key}.png"))
}

/// Decodes copied image bytes and saves the PNG and a thumbnail. Slow for big
/// screenshots, so call it off the UI thread. Returns the image key and size.
pub fn store_image(dir: &Path, bytes: &[u8], max_bytes: u64) -> Option<(String, (u32, u32))> {
    if bytes.len() as u64 > max_bytes {
        return None;
    }
    let key = format!("{:016x}", fnv1a(bytes));
    let path = image_path(dir, &key);
    if path.exists() {
        return image::image_dimensions(&path).ok().map(|size| (key, size));
    }
    let img = image::load_from_memory(bytes).ok()?;
    if bytes.starts_with(b"\x89PNG") {
        // Already a PNG: keep the original bytes instead of encoding it again.
        std::fs::write(&path, bytes).ok()?;
    } else {
        write_png(&img, &path)?;
    }
    let _ = write_png(&img.thumbnail(THUMB, THUMB), &thumb_path(dir, &key));
    Some((key, (img.width(), img.height())))
}

/// Fast PNG compression: a little bigger on disk, several times quicker to write.
fn write_png(img: &image::DynamicImage, path: &Path) -> Option<()> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    let file = std::io::BufWriter::new(std::fs::File::create(path).ok()?);
    img.write_with_encoder(PngEncoder::new_with_quality(file, CompressionType::Fast, FilterType::Adaptive)).ok()
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}

pub fn is_url(s: &str) -> bool {
    (s.starts_with("https://") || s.starts_with("http://")) && !s.contains(char::is_whitespace) && s.len() > 10
}

/// Parses #rgb, #rgba, #rrggbb, #rrggbbaa, rgb(r, g, b) and rgba(r, g, b, a).
pub fn parse_color(s: &str) -> Option<[u8; 4]> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix('#') {
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let d = |i: usize, n: usize| u8::from_str_radix(&hex[i..i + n], 16).ok();
        let short = |i: usize| d(i, 1).map(|v| v * 17);
        return match hex.len() {
            3 => Some([short(0)?, short(1)?, short(2)?, 255]),
            4 => Some([short(0)?, short(1)?, short(2)?, short(3)?]),
            6 => Some([d(0, 2)?, d(2, 2)?, d(4, 2)?, 255]),
            8 => Some([d(0, 2)?, d(2, 2)?, d(4, 2)?, d(6, 2)?]),
            _ => None,
        };
    }
    let lower = s.to_ascii_lowercase();
    let inner = lower.strip_prefix("rgba(").or_else(|| lower.strip_prefix("rgb("))?.strip_suffix(')')?;
    let parts: Vec<&str> = inner.split([',', ' ', '/']).filter(|p| !p.is_empty()).collect();
    if !(3..=4).contains(&parts.len()) {
        return None;
    }
    let channel = |p: &str| p.trim().parse::<f32>().ok().filter(|v| (0.0..=255.0).contains(v)).map(|v| v as u8);
    let alpha = match parts.get(3) {
        Some(a) => {
            let v: f32 = a.trim().trim_end_matches('%').parse().ok()?;
            let v = if a.ends_with('%') { v / 100.0 } else { v };
            (v.clamp(0.0, 1.0) * 255.0).round() as u8
        }
        None => 255,
    };
    Some([channel(parts[0])?, channel(parts[1])?, channel(parts[2])?, alpha])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lasso-test-{}-{}", std::process::id(), fnv1a(format!("{:?}", std::thread::current().id()).as_bytes())));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn colors() {
        assert_eq!(parse_color("#fff"), Some([255, 255, 255, 255]));
        assert_eq!(parse_color("#5FC5B0"), Some([0x5f, 0xc5, 0xb0, 255]));
        assert_eq!(parse_color("rgb(10, 20, 30)"), Some([10, 20, 30, 255]));
        assert_eq!(parse_color("rgba(10,20,30,0.5)"), Some([10, 20, 30, 128]));
        assert_eq!(parse_color("#ggg"), None);
        assert_eq!(parse_color("#12345"), None);
        assert_eq!(parse_color("hello"), None);
    }

    #[test]
    fn day_labels() {
        let today = local_midnight(now());
        assert_eq!(day_label(today, today), "Today");
        assert_eq!(day_label(today - 86_400, today), "Yesterday");
        let older = day_label(local_midnight(today - 3 * 86_400), today);
        assert!(older.contains(", "), "{older}");
    }

    #[test]
    fn kinds_dedupe_and_trim() {
        let dir = temp();
        let mut h = History::load(&dir, 3);
        assert!(h.add_text("hello world".into(), Some("Notes".into())));
        assert!(h.add_text("https://example.com/a".into(), None));
        assert!(h.add_text("#ff8800".into(), None));
        assert!(!h.add_text("   ".into(), None));
        assert_eq!(h.clips[0].kind, Kind::Color);
        assert_eq!(h.clips[1].kind, Kind::Link);
        // Copying the same text again moves it to the top instead of duplicating.
        h.add_text("hello world".into(), None);
        assert_eq!(h.clips.len(), 3);
        assert_eq!(h.clips[0].text, "hello world");
        assert_eq!(h.clips[0].count, 2);
        assert_eq!(h.clips[0].app.as_deref(), Some("Notes"));
        // Pinned clips survive the cap.
        let pinned = h.clips[2].id;
        h.toggle_pin(pinned);
        h.add_text("four".into(), None);
        h.add_text("five".into(), None);
        h.add_text("six".into(), None);
        assert!(h.get(pinned).is_some());
        assert_eq!(h.clips.iter().filter(|c| !c.pinned).count(), 3);
        // Persisted and reloaded, with search keys rebuilt.
        h.save();
        h.flush_now();
        let again = History::load(&dir, 3);
        assert_eq!(again.clips.len(), h.clips.len());
        assert!(again.clips.iter().all(|c| c.hay.contains(&c.text.to_lowercase())));
        assert_eq!(h.clear_unpinned(), 3);
        assert_eq!(h.clips.len(), 1);
    }

    #[test]
    fn images() {
        let dir = temp();
        let mut h = History::load(&dir, 10);
        let img = image::RgbaImage::from_pixel(4, 3, image::Rgba([200, 100, 50, 255]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        for _ in 0..2 {
            let (key, size) = store_image(&dir, &png, 1 << 20).unwrap();
            h.add_image(key, size, None);
        }
        assert_eq!(h.clips.len(), 1);
        let clip = h.clips[0].clone();
        assert_eq!(clip.size, Some((4, 3)));
        let key = clip.image.unwrap();
        assert!(h.image_path(&key).exists() && h.thumb_path(&key).exists());
        assert!(store_image(&dir, &png, 10).is_none(), "size limit");
        h.delete(clip.id);
        assert!(!h.image_path(&key).exists());
    }

    #[test]
    fn titles() {
        let dir = temp();
        let mut h = History::load(&dir, 10);
        h.add_files(vec!["/Users/me/a.txt".into(), "/Users/me/b.txt".into()], None);
        assert_eq!(h.clips[0].title(), "a.txt + 1 more");
        h.add_text("  first line\nsecond".into(), None);
        assert_eq!(h.clips[0].title(), "first line");
    }
}
