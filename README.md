<p align="center"><img src="assets/icon.png" width="128" alt="Lasso icon"></p>

# Lasso

A fast launcher and clipboard history for macOS, written in Rust.

A black shelf that hangs from the top of your screen (around the notch), with two modes:

- **Launcher** (`⌘Space`): open apps, find files (Spotlight index), do math, run commands, search the web, and reach recent clips.
- **Clipboard** (tap `⌘⌥`: press Command and Option together and let go): everything you copied (text, links, images, files and colors) as a strip of full-bleed cards grouped by day, with the source app's icon on each. Searchable, filterable, with pins and one-key paste back into the app you came from.

<p align="center"><img src="assets/screens/clipboard.png" width="620" alt="Clipboard history with preview"></p>
<p align="center"><img src="assets/screens/clipboard-grid.png" width="620" alt="The clipboard shelf dragged tall: every clip in a grid"></p>
<p align="center"><img src="assets/screens/launcher.png" width="620" alt="Launcher: apps, clipboard and Spotlight files"></p>

<sub>Rendered by the app on macOS 15 in CI, shown on a mock desktop.</sub>

## Features

- **Clipboard history**: text, links, images and screenshots, Finder files, and colors (`#hex`, `rgb()`) shown as swatches. Copying the same thing again moves it to the top instead of duplicating it.
- **Paste where you were**: `↵` puts the clip back on the clipboard, returns to the previous app and presses `⌘V` for you. `⌘↵` only copies.
- **Search and filter**: type to filter (all words must match the text or the source app), or use the pills (★ pinned, All, Text, Links, Images, Files, Colors; empty ones hide). `⌘[` / `⌘]` cycles them.
- **Pull it down to see everything**: drag the shelf's bottom edge down and the strip becomes a grid of every clip, grouped by day and scrolling down. Click the edge (or `⌘↓` / `⌘↑`) to flip between the two. Lasso remembers the size.
- **Pins**: `⌘P` keeps a clip forever. The history limit only drops unpinned clips.
- **Privacy**: everything stays in `~/Library/Application Support/Lasso`, with nothing uploaded. Copies that password managers mark as concealed or transient ([nspasteboard.org](http://nspasteboard.org) types) are never stored. You can list apps to ignore and pause capture from the menu bar.
- **Launcher**: fuzzy app search that learns which apps you open most, Spotlight file results, a calculator (`(12+30)*2.5`, `sqrt(2)`, `2^10`), commands (pause capture, clear history, launch at login, sleep display, settings) and a web search fallback.
- **Notch shelf**: drops from the top of the screen under your mouse, works over full-screen apps and on every Space, and hides when you click away. It's a menu-bar app with no Dock icon.
- **Fast**: the strip only builds the cards you can see, search runs on text prepared once, the history is written in the background, and paste fires as soon as your app is back in front. See [Speed](#speed).
- **Updates in one click**: Lasso checks GitHub for a new version now and then. When there is one, an **Update** button shows up in the panel (and in the menu bar). It downloads the release, checks it's signed by Lasso's certificate, swaps the app and restarts it, with no Terminal involved.
- **Light and dark**: toggle the panel between dark and light from the moon/sun button in the header, by typing "theme" or "toggle" in the launcher, or from the menu bar. Lasso remembers the choice.
- **Keyboard first**: `←→` through cards, `↑↓` (or `⌃N`/`⌃P`) through rows, `⌘1`–`⌘9` to pick one, `⇥` to switch modes, `⌃X` to delete a clip, `⌘,` for settings, `esc` to clear the query and then close.

## Install

1. Download `Lasso.zip` from the [latest release](../../releases) (universal: Apple silicon and Intel, macOS 11+), unzip it and move `Lasso.app` to Applications.
2. Lasso is not notarized, so the first time right-click it and choose **Open**. Alternatively, run `xattr -dr com.apple.quarantine /Applications/Lasso.app`.
3. Give `⌘Space` to Lasso: System Settings → Keyboard → Keyboard Shortcuts → Spotlight → turn off **Show Spotlight search**.
4. Allow **Accessibility** when macOS asks (System Settings → Privacy & Security → Accessibility). Lasso uses it to notice the `⌘⌥` tap in other apps and to press `⌘V` for you. Without it, `↵` copies and you paste yourself.

Coming from Echo or Patina (the old names)? Delete the old app. Lasso moves your history, settings and launch-at-login over on first launch; allow Lasso in Accessibility again.

**Updating**: from 0.6 on, click **Update** in the panel or **Check for Updates…** in the menu bar. Releases are signed with Lasso's own certificate, so macOS sees each update as the same app and the Accessibility permission stays. (Coming from 0.5 or earlier, install 0.6 by hand once and allow Accessibility one last time. Those builds had a new ad-hoc identity each time.)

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
check_updates = true               # look for new versions on GitHub; installing is one click
ignore_apps = ["com.apple.keychainaccess", "com.1password.1password"]
```

## Build from source

Needs Rust (via [rustup](https://rustup.rs)) and the Xcode command line tools.

```sh
tools/bundle.sh                                   # universal dist/Lasso.app + dist/Lasso.zip
TARGETS=x86_64-apple-darwin tools/bundle.sh       # Intel only (faster)
cargo run -- --show                               # run unbundled, open the launcher right away
LASSO_DEBUG=1 cargo run                          # log panel and focus events
```

`cargo test` runs the unit tests (calculator, history, ranking, config, labels). CI builds the universal app on every push, runs it on a real macOS runner and uploads screenshots. On Linux the UI and clipboard logic also run, for development: `tools/e2e-linux.sh` drives the app headlessly in Xvfb.

## Speed

`cargo test --release frame_cost -- --ignored --nocapture` builds, lays out and draws the panel the way the UI runtime does after every event, with 500 clips in the history. On a Ryzen 7 7840HS:

| With 500 clips | v0.3 | v0.4 |
| --- | --- | --- |
| Open the clipboard shelf (first frame) | 16.3 ms | 0.5 ms |
| Slowest keystroke while searching (search + frame) | 15.5 ms | 0.5 ms |
| Redraw when the selection moves | 1.8 ms | 0.04 ms |
| Background work per clipboard check while hidden | 1.4 ms | ~0 ms |
| Saving the history | on the UI thread | background writer |

The tall grid (v0.6) redraws in 0.26 ms with the same 500 clips, since it only builds the rows on screen.

Paste waits for the previous app to be in front again (usually a few ms) instead of a fixed 120 ms.

## How it works

| Piece | Crate / API |
| --- | --- |
| UI | [iced](https://iced.rs) 0.14 (wgpu, Metal) |
| Type | [Inter](https://rsms.me/inter/) (bundled, SIL Open Font License) |
| Global hotkeys | `global-hotkey` (Carbon hot keys); modifier taps via `NSEvent` monitors |
| Menu bar | `tray-icon` |
| Clipboard | `NSPasteboard` via `objc2-app-kit`, polled on `changeCount` |
| Paste | `CGEvent` ⌘V after re-activating the previous app |
| Fuzzy matching | `nucleo-matcher` |
| Files | `mdfind` (the Spotlight index) |
| App icons | `sips` from each bundle's `.icns`, cached as PNG |
| Updates | GitHub releases API via macOS's `curl`, `ditto` to unpack, `codesign` to check the signature against the running app's |

## License

MIT. The bundled Inter font is under the SIL Open Font License 1.1 (`assets/fonts/LICENSE-Inter.txt`).
