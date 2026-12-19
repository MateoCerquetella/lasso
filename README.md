<p align="center"><img src="assets/icon.png" width="128" alt="Echo icon"></p>

# Echo

A fast launcher and clipboard history for macOS, written in Rust.

A black shelf that hangs from the top of your screen (around the notch), with two modes:

- **Launcher** (`⌘Space`): open apps, find files (Spotlight index), do math, run commands, search the web, and reach recent clips.
- **Clipboard** (tap `⌘⌥`: press Command and Option together and let go): everything you copied (text, links, images, files and colors) as a strip of cards grouped by day, with the source app's icon on each. Searchable, filterable, with pins and one-key paste back into the app you came from.

<p align="center"><img src="assets/screens/clipboard.png" width="620" alt="Clipboard history with preview"></p>
<p align="center"><img src="assets/screens/launcher.png" width="620" alt="Launcher: apps, clipboard and Spotlight files"></p>

<sub>Rendered by the app on macOS 15 in CI, shown on a mock desktop.</sub>

## Features

- **Clipboard history**: text, links, images and screenshots, Finder files, and colors (`#hex`, `rgb()`) shown as swatches. Copying the same thing again moves it to the top instead of duplicating it.
- **Paste where you were**: `↵` puts the clip back on the clipboard, returns to the previous app and presses `⌘V` for you. `⌘↵` only copies.
- **Search and filter**: type to filter (all words must match the text or the source app), or use the chips (Pinned, Text, Links, Images, Files, Colors). `⌘[` / `⌘]` cycles them.
- **Pins**: `⌘P` keeps a clip forever. The history limit only drops unpinned clips.
- **Privacy**: everything stays in `~/Library/Application Support/Echo`, with nothing uploaded. Copies that password managers mark as concealed or transient ([nspasteboard.org](http://nspasteboard.org) types) are never stored. You can list apps to ignore and pause capture from the menu bar.
- **Launcher**: fuzzy app search that learns which apps you open most, Spotlight file results, a calculator (`(12+30)*2.5`, `sqrt(2)`, `2^10`), commands (pause capture, clear history, launch at login, sleep display, settings) and a web search fallback.
- **Notch shelf**: drops from the top of the screen under your mouse, works over full-screen apps and on every Space, and hides when you click away. It's a menu-bar app with no Dock icon.
- **Keyboard first**: `←→` through cards, `↑↓` (or `⌃N`/`⌃P`) through rows, `⌘1`–`⌘9` to pick one, `⇥` to switch modes, `⌃X` to delete a clip, `⌘,` for settings, `esc` to clear the query and then close.

## Install

1. Download `Echo.zip` from the [latest release](../../releases) (universal: Apple silicon and Intel, macOS 11+), unzip it and move `Echo.app` to Applications.
2. Echo is not notarized, so the first time right-click it and choose **Open**. Alternatively, run `xattr -dr com.apple.quarantine /Applications/Echo.app`.
3. Give `⌘Space` to Echo: System Settings → Keyboard → Keyboard Shortcuts → Spotlight → turn off **Show Spotlight search**.
4. Allow **Accessibility** when macOS asks (System Settings → Privacy & Security → Accessibility). Echo uses it to notice the `⌘⌥` tap in other apps and to press `⌘V` for you. Without it, `↵` copies and you paste yourself.

Updating from Patina (the old name)? Your history and settings move over automatically on first launch.

Ad-hoc signed builds get a new identity each time, so after installing a new build, toggle Echo off and on again in the Accessibility list.

## Settings

Run **Open Settings** from the launcher (or `⌘,`) to edit `config.toml`, then **Reload Settings**:

```toml
launcher_hotkey = "cmd+Space"      # any combo, e.g. "alt+Space"
clipboard_hotkey = "cmd+alt"       # modifiers alone = tap them; or a combo like "cmd+shift+KeyV"
max_history = 500
capture_images = true
max_image_mb = 25
paste_on_enter = true
file_search = true
search_url = "https://www.google.com/search?q={query}"
ignore_apps = ["com.apple.keychainaccess", "com.1password.1password"]
```

## Build from source

Needs Rust (via [rustup](https://rustup.rs)) and the Xcode command line tools.

```sh
tools/bundle.sh                                   # universal dist/Echo.app + dist/Echo.zip
TARGETS=x86_64-apple-darwin tools/bundle.sh       # Intel only (faster)
cargo run -- --show                               # run unbundled, open the launcher right away
ECHO_DEBUG=1 cargo run                          # log panel and focus events
```

`cargo test` runs the unit tests (calculator, history, ranking, config). CI builds the universal app on every push, runs it on a real macOS runner and uploads screenshots. On Linux the UI and clipboard logic also run, for development: `tools/e2e-linux.sh` drives the app headlessly in Xvfb.

## How it works

| Piece | Crate / API |
| --- | --- |
| UI | [iced](https://iced.rs) 0.14 (wgpu, Metal) |
| Global hotkeys | `global-hotkey` (Carbon hot keys); modifier taps via `NSEvent` monitors |
| Menu bar | `tray-icon` |
| Clipboard | `NSPasteboard` via `objc2-app-kit`, polled on `changeCount` |
| Paste | `CGEvent` ⌘V after re-activating the previous app |
| Fuzzy matching | `nucleo-matcher` |
| Files | `mdfind` (the Spotlight index) |
| App icons | `sips` from each bundle's `.icns`, cached as PNG |

## License

MIT
