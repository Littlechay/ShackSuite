//! Choosing, and on Windows installing, the Hamlib `rigctld` that the server runs.
//!
//! Hamlib publishes Windows builds with each release on GitHub (`hamlib-w64-4.7.2.zip`). The
//! server can list the releases, download the one chosen, check it against the checksum GitHub
//! gives, and unpack it into its own data folder (`…\ShackSuite\data\hamlib\4.7.2`), leaving
//! any Hamlib installed some other way alone. It then uses that `rigctld`.
//!
//! It also finds the `rigctld` programs already on the computer: on the PATH, in Hamlib's usual
//! install folder, and the copy WSJT-X and WS carry (`rigctld-wsjtx.exe`), each with its
//! version, so the operator can choose one.
//!
//! Hamlib publishes no ready-built programs for Linux or macOS: there, it comes from the
//! system's packages (`apt install libhamlib-utils`, `brew install hamlib`).

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::process::Command as Process;
use utoipa::ToSchema;

use crate::rig::{Rig, find_rigctld, get_settings, hamlib_version};

/// GitHub's list of Hamlib releases.
pub const RELEASES_URL: &str = "https://api.github.com/repos/Hamlib/Hamlib/releases?per_page=15";
/// The largest download accepted.
const MAX_DOWNLOAD: usize = 200 * 1024 * 1024;

/// Where Hamlib releases come from, and where they are installed.
#[derive(Debug, Clone)]
pub struct HamlibSource {
    pub releases_url: String,
    /// The folder releases are unpacked into, one folder per version. `None` if there is no
    /// data folder (installing is then off).
    pub dir: Option<PathBuf>,
    /// The start of the release file for this computer (`hamlib-w64-`), or `None` where Hamlib
    /// publishes no build (Linux, macOS).
    pub asset_prefix: Option<String>,
}

impl Default for HamlibSource {
    fn default() -> Self {
        let dir = std::env::var_os("SHACK_HAMLIB_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                directories::ProjectDirs::from("", "", "ShackSuite")
                    .map(|d| d.data_dir().join("hamlib"))
            });
        let asset_prefix = if cfg!(all(windows, target_pointer_width = "64")) {
            Some("hamlib-w64-".to_owned())
        } else if cfg!(windows) {
            Some("hamlib-w32-".to_owned())
        } else {
            None
        };
        Self {
            releases_url: RELEASES_URL.to_owned(),
            dir,
            asset_prefix,
        }
    }
}

/// Where a `rigctld` was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RigctldSource {
    /// The path given in the radio settings.
    Configured,
    /// Installed by the Shack Suite.
    Installed,
    /// On the PATH.
    Path,
    /// In Hamlib's own install folder.
    Hamlib,
    /// The copy carried by WSJT-X or WS.
    Wsjtx,
}

/// A `rigctld` on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct RigctldInfo {
    pub path: String,
    /// Hamlib's version, from `rigctld --version`: `4.7.2`.
    pub version: Option<String>,
    pub source: RigctldSource,
    /// The server uses this one.
    pub in_use: bool,
}

/// The `rigctld` programs on this computer, and whether Hamlib can be installed here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct HamlibInfo {
    /// The one the server uses (or would use, with rig control off).
    pub in_use: Option<RigctldInfo>,
    /// Every one found, the one in use included.
    pub found: Vec<RigctldInfo>,
    /// Where Hamlib releases are installed.
    pub install_dir: Option<String>,
    /// Hamlib publishes builds for this computer, so the server can install one.
    pub can_install: bool,
    /// How to get Hamlib where it can't be installed from here.
    pub note: Option<String>,
}

/// A downloadable Hamlib build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct HamlibAsset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// The SHA-256 checksum GitHub gives, in hex, where it gives one.
    pub sha256: Option<String>,
}

/// A Hamlib release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct HamlibRelease {
    pub version: String,
    /// When it was published, ISO 8601.
    pub published: Option<String>,
    pub prerelease: bool,
    /// Already installed by the Shack Suite.
    pub installed: bool,
    /// The build for this computer, if Hamlib publishes one.
    pub download: Option<HamlibAsset>,
}

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    }
}

/// A version as numbers, for ordering: `4.7.2` → [4, 7, 2]; anything after the numbers
/// (`~rc1`) is ignored.
fn version_key(v: &str) -> Vec<u32> {
    v.split(['.', '-', '~'])
        .map_while(|p| p.parse().ok())
        .collect()
}

/// Whether a version is safe as a folder name.
fn plain_version(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 32
        && !v.starts_with('.')
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '~' | '_'))
}

/// A `rigctld` within a folder, up to three levels down (a release unpacks into
/// `hamlib-w64-4.7.2\bin\rigctld.exe`).
fn rigctld_in(dir: &Path, depth: u32) -> Option<PathBuf> {
    for name in ["rigctld.exe", "rigctld"] {
        let p = dir.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    if depth == 0 {
        return None;
    }
    let mut subdirs: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    subdirs.sort();
    subdirs.into_iter().find_map(|d| rigctld_in(&d, depth - 1))
}

/// The releases installed under `dir`, as (version, rigctld), newest first.
pub fn installed(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|e| {
                    let version = e.file_name().to_str()?.to_owned();
                    if !plain_version(&version) || !e.path().is_dir() {
                        return None;
                    }
                    Some((version, rigctld_in(&e.path(), 3)?))
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by_key(|a| std::cmp::Reverse(version_key(&a.0)));
    out
}

/// The newest `rigctld` the Shack Suite installed.
pub fn newest_installed(dir: &Path) -> Option<PathBuf> {
    installed(dir).into_iter().next().map(|(_, p)| p)
}

/// `rigctld` programs installed other ways: on the PATH, in Hamlib's folders, and WSJT-X's
/// and WS's copies.
fn found_elsewhere() -> Vec<(PathBuf, RigctldSource)> {
    let mut out = Vec::new();
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            for name in [exe("rigctld"), exe("rigctld-wsjtx")] {
                let p = dir.join(&name);
                if p.is_file() {
                    let source = if name.starts_with("rigctld-wsjtx") {
                        RigctldSource::Wsjtx
                    } else {
                        RigctldSource::Path
                    };
                    out.push((p, source));
                }
            }
        }
    }
    if cfg!(windows) {
        let roots = ["C:\\Program Files", "C:\\Program Files (x86)", "C:\\"];
        for root in roots {
            let Ok(entries) = std::fs::read_dir(root) else {
                continue;
            };
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_ascii_lowercase();
                let path = e.path();
                if name.starts_with("hamlib") {
                    let p = path.join("bin").join("rigctld.exe");
                    if p.is_file() {
                        out.push((p, RigctldSource::Hamlib));
                    }
                } else if name.starts_with("wsjt") || name.starts_with("ws") || name == "jtdx" {
                    // WSJT-X and WS install to `C:\WSJT\wsjtx\bin` or `Program Files\…\bin`.
                    let mut dirs = vec![path.join("bin")];
                    if let Ok(inner) = std::fs::read_dir(&path) {
                        dirs.extend(inner.flatten().map(|i| i.path().join("bin")));
                    }
                    for d in dirs {
                        for n in ["rigctld-wsjtx.exe", "rigctld.exe"] {
                            let p = d.join(n);
                            if p.is_file() {
                                out.push((p, RigctldSource::Wsjtx));
                            }
                        }
                    }
                }
            }
        }
    } else {
        for dir in ["/usr/bin", "/usr/local/bin", "/opt/homebrew/bin"] {
            let p = Path::new(dir).join("rigctld");
            if p.is_file() {
                out.push((p, RigctldSource::Path));
            }
        }
    }
    out
}

#[cfg(windows)]
fn hide_window(cmd: &mut Process) {
    cmd.creation_flags(0x0800_0000);
}

#[cfg(not(windows))]
fn hide_window(_: &mut Process) {}

/// Hamlib's version, from `rigctld --version`.
pub async fn rigctld_version(path: &Path) -> Option<String> {
    let mut cmd = Process::new(path);
    cmd.arg("--version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    hide_window(&mut cmd);
    let out = tokio::time::timeout(Duration::from_secs(5), cmd.output())
        .await
        .ok()?
        .ok()?;
    hamlib_version(&String::from_utf8_lossy(&out.stdout))
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// The `rigctld` programs on this computer and the one in use.
pub async fn info(rig: &Rig) -> Result<HamlibInfo, String> {
    let settings = get_settings_for(rig).await?;
    let source = rig.hamlib_source();
    let using = rig.rigctld_for(&settings);
    let mut candidates: Vec<(PathBuf, RigctldSource)> = Vec::new();
    if !settings.rigctld_path.trim().is_empty()
        && let Some(p) = find_rigctld(&settings.rigctld_path)
    {
        candidates.push((p, RigctldSource::Configured));
    }
    if let Some(dir) = &source.dir {
        candidates.extend(
            installed(dir)
                .into_iter()
                .map(|(_, p)| (p, RigctldSource::Installed)),
        );
    }
    candidates.extend(found_elsewhere());
    let mut found: Vec<RigctldInfo> = Vec::new();
    for (path, source) in candidates {
        if found.iter().any(|f| same_file(Path::new(&f.path), &path)) {
            continue;
        }
        found.push(RigctldInfo {
            path: path.display().to_string(),
            version: rigctld_version(&path).await,
            source,
            in_use: using.as_deref().is_some_and(|u| same_file(u, &path)),
        });
    }
    let can_install = source.asset_prefix.is_some() && source.dir.is_some();
    let note = (!can_install).then(|| {
        if cfg!(target_os = "macos") {
            "Hamlib publishes no ready-built programs for macOS: install it with Homebrew \
             (brew install hamlib)."
        } else if cfg!(windows) {
            "There is no data folder to install Hamlib into."
        } else {
            "Hamlib publishes no ready-built programs for Linux: install your system's package \
             (Debian, Ubuntu and Raspberry Pi OS: sudo apt install libhamlib-utils), or build \
             a newer one from the source at hamlib.github.io."
        }
        .to_owned()
    });
    Ok(HamlibInfo {
        in_use: found.iter().find(|f| f.in_use).cloned(),
        found,
        install_dir: source.dir.map(|d| d.display().to_string()),
        can_install,
        note,
    })
}

async fn get_settings_for(rig: &Rig) -> Result<shackcore::rig::RigSettings, String> {
    get_settings(rig.db()).await.map_err(|e| e.to_string())
}

fn http() -> Result<reqwest::Client, String> {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .timeout(Duration::from_secs(180))
        .user_agent(concat!("ShackSuite/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())
}

/// Reads GitHub's release list.
pub fn parse_releases(
    json: &Value,
    asset_prefix: Option<&str>,
    dir: Option<&Path>,
) -> Vec<HamlibRelease> {
    let installed: Vec<String> = dir
        .map(installed)
        .unwrap_or_default()
        .into_iter()
        .map(|(v, _)| v)
        .collect();
    json.as_array()
        .map(|list| {
            list.iter()
                .filter_map(|r| {
                    let tag = r.get("tag_name")?.as_str()?;
                    let version = tag.trim_start_matches(['v', 'V']).to_owned();
                    if !plain_version(&version)
                        || r.get("draft").and_then(Value::as_bool) == Some(true)
                    {
                        return None;
                    }
                    let download = asset_prefix.and_then(|prefix| {
                        let want = format!("{prefix}{version}.zip");
                        r.get("assets")?.as_array()?.iter().find_map(|a| {
                            let name = a.get("name")?.as_str()?;
                            (name == want).then(|| HamlibAsset {
                                name: name.to_owned(),
                                url: a
                                    .get("browser_download_url")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                                    .to_owned(),
                                size: a.get("size").and_then(Value::as_u64).unwrap_or(0),
                                sha256: a
                                    .get("digest")
                                    .and_then(Value::as_str)
                                    .and_then(|d| d.strip_prefix("sha256:"))
                                    .map(str::to_ascii_lowercase),
                            })
                        })
                    });
                    Some(HamlibRelease {
                        installed: installed.contains(&version),
                        version,
                        published: r
                            .get("published_at")
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                        prerelease: r
                            .get("prerelease")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                        download,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Hamlib's releases, newest first, with the build for this computer where there is one.
pub async fn releases(rig: &Rig) -> Result<Vec<HamlibRelease>, String> {
    let source = rig.hamlib_source();
    let response = http()?
        .get(&source.releases_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("couldn't reach GitHub for Hamlib's releases: {e}"))?;
    let status = response.status();
    let text = response.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("GitHub answered {status} for Hamlib's releases"));
    }
    let json: Value = serde_json::from_str(&text)
        .map_err(|e| format!("couldn't read Hamlib's release list: {e}"))?;
    Ok(parse_releases(
        &json,
        source.asset_prefix.as_deref(),
        source.dir.as_deref(),
    ))
}

/// Downloads and unpacks a Hamlib release, and returns its `rigctld`.
pub async fn install(rig: &Rig, version: &str) -> Result<PathBuf, String> {
    let version = version.trim().trim_start_matches(['v', 'V']);
    if !plain_version(version) {
        return Err("give a Hamlib version, such as 4.7.2".into());
    }
    let source = rig.hamlib_source();
    let dir = source
        .dir
        .clone()
        .ok_or("there is no data folder to install Hamlib into")?;
    if source.asset_prefix.is_none() {
        return Err(
            "Hamlib publishes no ready-built programs for this computer: install it from your \
             system's packages"
                .into(),
        );
    }
    let release = releases(rig)
        .await?
        .into_iter()
        .find(|r| r.version == version)
        .ok_or_else(|| format!("there is no Hamlib release {version}"))?;
    let asset = release
        .download
        .ok_or_else(|| format!("Hamlib {version} has no build for this computer"))?;
    let response = http()?
        .get(&asset.url)
        .send()
        .await
        .map_err(|e| format!("couldn't download {}: {e}", asset.name))?;
    if !response.status().is_success() {
        return Err(format!(
            "downloading {} failed: {}",
            asset.name,
            response.status()
        ));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("the download of {} broke off: {e}", asset.name))?;
    if bytes.len() > MAX_DOWNLOAD {
        return Err(format!("{} is unexpectedly large", asset.name));
    }
    if let Some(want) = &asset.sha256 {
        let got = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        if &got != want {
            return Err(format!(
                "{} didn't match its published checksum, so it wasn't installed",
                asset.name
            ));
        }
    }
    let target = dir.join(version);
    let bytes = bytes.to_vec();
    tokio::task::spawn_blocking(move || unpack(&bytes, &target))
        .await
        .map_err(|e| e.to_string())?
}

/// Unpacks a release into `target` (replacing what was there) and finds its `rigctld`.
fn unpack(zip_bytes: &[u8], target: &Path) -> Result<PathBuf, String> {
    let parent = target.parent().ok_or("no folder to install into")?;
    std::fs::create_dir_all(parent)
        .map_err(|e| format!("couldn't create {}: {e}", parent.display()))?;
    let staging = parent.join(format!(
        ".unpacking-{}",
        target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("hamlib")
    ));
    let _ = std::fs::remove_dir_all(&staging);
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes))
        .map_err(|e| format!("the download isn't a usable zip file: {e}"))?;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
        // Names that would land outside the folder are skipped.
        let Some(relative) = file.enclosed_name() else {
            continue;
        };
        let out = staging.join(relative);
        if file.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut writer = std::fs::File::create(&out)
            .map_err(|e| format!("couldn't write {}: {e}", out.display()))?;
        std::io::copy(&mut file, &mut writer).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        if let Some(mode) = file.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&out, std::fs::Permissions::from_mode(mode));
        }
    }
    if rigctld_in(&staging, 3).is_none() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err("the download has no rigctld in it".into());
    }
    let _ = std::fs::remove_dir_all(target);
    std::fs::rename(&staging, target)
        .map_err(|e| format!("couldn't move Hamlib into {}: {e}", target.display()))?;
    rigctld_in(target, 3).ok_or_else(|| "the download has no rigctld in it".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_order_and_are_checked() {
        assert!(version_key("4.7.2") > version_key("4.6.5"));
        assert!(version_key("4.10") > version_key("4.7.2"));
        assert!(plain_version("4.7.2") && plain_version("4.7~rc1"));
        assert!(!plain_version("../evil") && !plain_version("4.7/2") && !plain_version(""));
    }

    #[test]
    fn reads_the_release_list() {
        let json = serde_json::json!([
            {"tag_name": "4.7.2", "prerelease": false, "published_at": "2026-06-21T10:00:00Z",
             "assets": [
                {"name": "hamlib-w32-4.7.2.zip", "browser_download_url": "https://x/w32.zip", "size": 1},
                {"name": "hamlib-w64-4.7.2.zip", "browser_download_url": "https://x/w64.zip",
                 "size": 9000, "digest": "sha256:ABCD"},
                {"name": "hamlib-w64-4.7.2.exe", "browser_download_url": "https://x/w64.exe", "size": 2}
             ]},
            {"tag_name": "4.7.1", "prerelease": true, "assets": []},
            {"tag_name": "../x", "assets": []}
        ]);
        let list = parse_releases(&json, Some("hamlib-w64-"), None);
        assert_eq!(list.len(), 2);
        let a = list[0].download.as_ref().unwrap();
        assert_eq!((a.url.as_str(), a.size), ("https://x/w64.zip", 9000));
        assert_eq!(a.sha256.as_deref(), Some("abcd"));
        assert!(list[1].prerelease && list[1].download.is_none());
        assert!(parse_releases(&json, None, None)[0].download.is_none());
    }
}
