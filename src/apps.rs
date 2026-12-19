//! Finds installed applications and caches their icons as PNGs.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct App {
    pub name: String,
    pub path: PathBuf,
    pub icon: Option<PathBuf>,
    /// Linux only: the command from the .desktop file.
    pub exec: Option<String>,
}

pub fn icon_cache(dir: &Path) -> PathBuf {
    dir.join("icons")
}

fn icon_file(cache: &Path, app_path: &Path) -> PathBuf {
    let key = app_path.to_string_lossy().bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    cache.join(format!("{key:016x}.png"))
}

/// Lists apps quickly; icons already in the cache are attached.
pub fn scan(data_dir: &Path) -> Vec<App> {
    let cache = icon_cache(data_dir);
    let mut apps = platform_scan();
    for app in &mut apps {
        let icon = icon_file(&cache, &app.path);
        if icon.exists() {
            app.icon = Some(icon);
        }
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps.dedup_by(|a, b| a.name == b.name);
    apps
}

/// Creates missing icons. Slow (spawns `sips`), so run it off the UI thread.
pub fn build_icons(apps: Vec<App>, data_dir: PathBuf) -> Vec<(PathBuf, PathBuf)> {
    let cache = icon_cache(&data_dir);
    let _ = std::fs::create_dir_all(&cache);
    apps.into_iter()
        .filter(|a| a.icon.is_none())
        .filter_map(|a| {
            let out = icon_file(&cache, &a.path);
            render_icon(&a.path, &out).then_some((a.path, out))
        })
        .collect()
}

#[cfg(target_os = "macos")]
fn platform_scan() -> Vec<App> {
    let home = dirs::home_dir().unwrap_or_default();
    let roots = [
        PathBuf::from("/Applications"),
        PathBuf::from("/System/Applications"),
        PathBuf::from("/System/Library/CoreServices/Applications"),
        home.join("Applications"),
    ];
    let mut apps = Vec::new();
    for root in roots {
        walk(&root, 0, &mut apps);
    }
    for extra in ["/System/Library/CoreServices/Finder.app"] {
        walk_one(Path::new(extra), &mut apps);
    }
    apps
}

#[cfg(target_os = "macos")]
fn walk(dir: &Path, depth: u8, apps: &mut Vec<App>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "app") {
            walk_one(&path, apps);
        } else if depth < 2 && path.is_dir() && !path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) {
            walk(&path, depth + 1, apps);
        }
    }
}

#[cfg(target_os = "macos")]
fn walk_one(path: &Path, apps: &mut Vec<App>) {
    if let Some(name) = path.file_stem() {
        apps.push(App { name: name.to_string_lossy().into(), path: path.to_path_buf(), icon: None, exec: None });
    }
}

#[cfg(target_os = "macos")]
fn render_icon(app: &Path, out: &Path) -> bool {
    use std::process::{Command, Stdio};
    let sips = |input: &Path| {
        Command::new("/usr/bin/sips")
            .args(["-s", "format", "png", "-Z", "64"])
            .arg(input)
            .arg("--out")
            .arg(out)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    };
    // The bundle's .icns file is the fast path.
    let icns = plist::Value::from_file(app.join("Contents/Info.plist")).ok().and_then(|info| {
        let name = info.as_dictionary()?.get("CFBundleIconFile")?.as_string()?.to_string();
        let name = if name.ends_with(".icns") { name } else { format!("{name}.icns") };
        Some(app.join("Contents/Resources").join(name))
    });
    if let Some(icns) = icns.filter(|p| p.exists()) {
        if sips(&icns) {
            return true;
        }
    }
    // Apps with only an asset catalog: ask AppKit for the icon.
    let tiff = out.with_extension("tiff");
    if crate::platform::write_icon_tiff(app, &tiff) {
        let ok = sips(&tiff);
        let _ = std::fs::remove_file(&tiff);
        return ok;
    }
    false
}

#[cfg(not(target_os = "macos"))]
fn platform_scan() -> Vec<App> {
    let home = dirs::home_dir().unwrap_or_default();
    let dirs = [
        PathBuf::from("/usr/share/applications"),
        home.join(".local/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
    ];
    let mut apps = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for path in entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "desktop")) {
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let entry = text.split("\n[").next().unwrap_or("");
            let field = |k: &str| entry.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(str::trim);
            if field("NoDisplay") == Some("true") || field("Type") != Some("Application") {
                continue;
            }
            let (Some(name), Some(exec)) = (field("Name"), field("Exec")) else { continue };
            let exec = exec.split_whitespace().filter(|a| !a.starts_with('%')).collect::<Vec<_>>().join(" ");
            apps.push(App { name: name.into(), path, icon: None, exec: Some(exec) });
        }
    }
    apps
}

#[cfg(not(target_os = "macos"))]
fn render_icon(_app: &Path, _out: &Path) -> bool {
    false
}
