//! In-app updates from the GitHub releases of this repo: check the latest release, download
//! Lasso.zip, check its signature, swap the app bundle in place and relaunch.
//! Uses macOS's own curl, ditto and codesign, so there's no HTTP stack in the binary.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const REPO: &str = "MateoCerquetella/lasso";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const BUNDLE_ID: &str = "app.lasso.Lasso";
const ASSET: &str = "Lasso.zip";

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub url: String,
}

/// "v1.2.3" → [1, 2, 3]; anything unparsable counts as 0.
fn parts(version: &str) -> Vec<u64> {
    version.trim().trim_start_matches('v').split(['.', '-', '+']).take(3).map(|p| p.parse().unwrap_or(0)).collect()
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    parts(candidate) > parts(current)
}

/// Reads the latest release from the GitHub API JSON.
pub fn parse_latest(json: &[u8]) -> Result<Release, String> {
    let value: serde_json::Value = serde_json::from_slice(json).map_err(|e| format!("unexpected reply from GitHub: {e}"))?;
    let tag = value["tag_name"].as_str().ok_or("the latest release has no version tag")?;
    let url = value["assets"]
        .as_array()
        .and_then(|assets| assets.iter().find(|a| a["name"] == ASSET))
        .and_then(|a| a["browser_download_url"].as_str())
        .ok_or("the latest release has no Lasso.zip")?;
    Ok(Release { version: tag.trim_start_matches('v').to_string(), url: url.to_string() })
}

fn run(cmd: &mut Command) -> Result<Vec<u8>, String> {
    let name = cmd.get_program().to_string_lossy().into_owned();
    let out = cmd.stdin(Stdio::null()).output().map_err(|e| format!("{name}: {e}"))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(format!("{name} failed: {}", err.trim().lines().last().unwrap_or("unknown error")))
    }
}

fn curl() -> Command {
    let mut cmd = Command::new("/usr/bin/curl");
    cmd.args(["-fsSL", "--retry", "2", "-H", "User-Agent: Lasso-updater"]);
    cmd
}

/// The newest published release (blocking; run it off the UI thread).
pub fn latest() -> Result<Release, String> {
    let json = run(curl().args(["--max-time", "20", "-H", "Accept: application/vnd.github+json"]).arg(format!("https://api.github.com/repos/{REPO}/releases/latest")))?;
    parse_latest(&json)
}

/// The running app's bundle, when it runs from a writable Lasso.app.
pub fn current_bundle() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let bundle = exe.ancestors().nth(3).ok_or("not running from Lasso.app")?.to_path_buf();
    if bundle.extension().is_none_or(|e| e != "app") || !bundle.join("Contents/Info.plist").exists() {
        return Err("updates work from Lasso.app, not a bare binary".into());
    }
    if bundle.to_string_lossy().contains("/AppTranslocation/") {
        return Err("move Lasso.app to the Applications folder first, then update".into());
    }
    Ok(bundle)
}

/// What a signed bundle must match: its "designated requirement".
fn designated_requirement(bundle: &Path) -> Option<String> {
    let out = Command::new("/usr/bin/codesign").args(["-d", "-r-"]).arg(bundle).stdin(Stdio::null()).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    text.lines().find_map(|l| l.strip_prefix("designated => ")).map(str::to_string)
}

/// Downloads and checks `release` next to `bundle`. Returns the staging folder and the new app in it.
fn stage(release: &Release, bundle: &Path) -> Result<(PathBuf, PathBuf), String> {
    let parent = bundle.parent().ok_or("the app has no parent folder")?;
    let staging = parent.join(format!(".lasso-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| format!("can't write to {}: {e}", parent.display()))?;
    let zip = staging.join(ASSET);
    run(curl().args(["--max-time", "600", "-o"]).arg(&zip).arg(&release.url))?;
    run(Command::new("/usr/bin/ditto").args(["-x", "-k"]).arg(&zip).arg(&staging))?;
    let app = staging.join("Lasso.app");
    let info = plist::Value::from_file(app.join("Contents/Info.plist")).map_err(|e| format!("the download isn't Lasso.app: {e}"))?;
    let id = info.as_dictionary().and_then(|d| d.get("CFBundleIdentifier")).and_then(|v| v.as_string()).unwrap_or("");
    if id != BUNDLE_ID {
        return Err(format!("the download is {id:?}, not Lasso"));
    }
    run(Command::new("/usr/bin/codesign").args(["--verify", "--deep", "--strict"]).arg(&app))?;
    // Once Lasso is signed with its certificate, only accept updates signed the same way.
    // (Ad-hoc builds only have a per-build hash, so there's nothing stable to compare then.)
    if let Some(requirement) = designated_requirement(bundle).filter(|r| r.contains("certificate")) {
        run(Command::new("/usr/bin/codesign").arg("--verify").arg(format!("-R={requirement}")).arg(&app))
            .map_err(|_| "the update isn't signed with Lasso's certificate".to_string())?;
    }
    Ok((staging, app))
}

/// Downloads, checks and swaps in `release`. The running process keeps working from the old
/// files until it exits; call [`relaunch`] next.
pub fn install(release: &Release) -> Result<PathBuf, String> {
    let bundle = current_bundle()?;
    let (staging, app) = stage(release, &bundle)?;
    let parent = bundle.parent().ok_or("the app has no parent folder")?;
    let old = parent.join(format!(".Lasso-old-{}.app", std::process::id()));
    std::fs::rename(&bundle, &old).map_err(|e| format!("can't replace {}: {e}", bundle.display()))?;
    if let Err(e) = std::fs::rename(&app, &bundle) {
        let _ = std::fs::rename(&old, &bundle);
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("can't move the update into place: {e}"));
    }
    let _ = std::fs::remove_dir_all(&old);
    let _ = std::fs::remove_dir_all(&staging);
    Ok(bundle)
}

/// Downloads and checks the latest release without installing it (`--update-dry-run`, CI).
pub fn dry_run(release: &Release) -> Result<(), String> {
    let bundle = current_bundle()?;
    let (staging, _) = stage(release, &bundle)?;
    let _ = std::fs::remove_dir_all(&staging);
    Ok(())
}

/// Opens `bundle` again once this process has exited.
pub fn relaunch(bundle: &Path) {
    let script = "while /bin/kill -0 \"$1\" 2>/dev/null; do /bin/sleep 0.1; done; /usr/bin/open \"$2\"";
    let _ = Command::new("/bin/sh")
        .args(["-c", script, "lasso-relaunch"])
        .arg(std::process::id().to_string())
        .arg(bundle)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(is_newer("v0.6.0", "0.5.0"));
        assert!(is_newer("0.10.0", "0.9.3"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(!is_newer("v0.5.0", "0.5.0"));
        assert!(!is_newer("0.4.9", "0.5.0"));
    }

    #[test]
    fn release_json() {
        let json = br#"{"tag_name":"v0.6.0","assets":[{"name":"other.txt","browser_download_url":"https://x/other"},{"name":"Lasso.zip","browser_download_url":"https://github.com/o/r/releases/download/v0.6.0/Lasso.zip"}]}"#;
        let release = parse_latest(json).unwrap();
        assert_eq!(release.version, "0.6.0");
        assert!(release.url.ends_with("/v0.6.0/Lasso.zip"));
        assert!(parse_latest(br#"{"tag_name":"v1","assets":[]}"#).is_err());
    }
}
