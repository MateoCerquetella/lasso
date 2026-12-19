use serde::Deserialize;
use std::path::PathBuf;

/// The default config file, written on first launch. It doubles as documentation.
const TEMPLATE: &str = r#"# Patina settings. Edit, then run "Reload Settings" from the launcher.

# Hotkeys: modifiers are cmd, alt (option), ctrl, shift. Keys: Space, KeyV, Digit1, F5...
launcher_hotkey = "alt+Space"
clipboard_hotkey = "cmd+shift+KeyV"

# How many clipboard items to keep (pinned items never expire).
max_history = 500

# Capture images and screenshots, and skip anything bigger than this.
capture_images = true
max_image_mb = 25

# Enter pastes into the app you came from. Needs Accessibility permission;
# without it Patina only copies.
paste_on_enter = true

# Show Spotlight file matches in the launcher.
file_search = true

# Used for the "Search the web" result. {query} is replaced.
search_url = "https://www.google.com/search?q={query}"

# Never record copies made in these apps (bundle identifiers).
# Password managers that mark their copies as concealed are skipped anyway.
ignore_apps = [
  "com.apple.keychainaccess",
  "com.apple.Passwords",
  "com.1password.1password",
  "com.agilebits.onepassword7",
  "com.bitwarden.desktop",
]
"#;

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Config {
    pub launcher_hotkey: String,
    pub clipboard_hotkey: String,
    pub max_history: usize,
    pub capture_images: bool,
    pub max_image_mb: u64,
    pub paste_on_enter: bool,
    pub file_search: bool,
    pub search_url: String,
    pub ignore_apps: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            launcher_hotkey: "alt+Space".into(),
            clipboard_hotkey: "cmd+shift+KeyV".into(),
            max_history: 500,
            capture_images: true,
            max_image_mb: 25,
            paste_on_enter: true,
            file_search: true,
            search_url: "https://www.google.com/search?q={query}".into(),
            ignore_apps: [
                "com.apple.keychainaccess",
                "com.apple.Passwords",
                "com.1password.1password",
                "com.agilebits.onepassword7",
                "com.bitwarden.desktop",
            ]
            .map(String::from)
            .to_vec(),
        }
    }
}

pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("PATINA_HOME") {
        return PathBuf::from(dir);
    }
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("Patina")
}

pub fn path() -> PathBuf {
    data_dir().join("config.toml")
}

/// Loads the config, creating the default file on first run.
/// A broken file falls back to defaults and returns the parse error.
pub fn load() -> (Config, Option<String>) {
    let path = path();
    match std::fs::read_to_string(&path) {
        Ok(text) => match toml::from_str(&text) {
            Ok(config) => (config, None),
            Err(err) => (Config::default(), Some(format!("config.toml: {}", err.message()))),
        },
        Err(_) => {
            let _ = std::fs::create_dir_all(data_dir());
            let _ = std::fs::write(&path, TEMPLATE);
            (Config::default(), None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_matches_defaults() {
        let parsed: Config = toml::from_str(TEMPLATE).unwrap();
        assert_eq!(format!("{parsed:?}"), format!("{:?}", Config::default()));
        // Missing keys fall back to defaults.
        let partial: Config = toml::from_str("max_history = 50").unwrap();
        assert_eq!(partial.max_history, 50);
        assert_eq!(partial.launcher_hotkey, "alt+Space");
    }
}
