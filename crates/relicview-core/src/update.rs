//! App updates from the project's GitHub releases.
//!
//! On startup the GUI asks GitHub for the latest published release. When it's newer than
//! this build, the matching release file is downloaded, checked against the release's
//! `SHA256SUMS`, and installed as a clean reinstall:
//!
//! - **Windows installer:** the new `setup.exe` runs silently with `/UPDATE`. It waits
//!   for RelicView to close, runs the old version's uninstaller, installs, keeps the
//!   previous PATH and desktop shortcut choices, and starts RelicView again.
//! - **Linux `install.sh` install** (`~/.local/bin`): the new tarball's `install.sh`
//!   removes the old files, installs the new ones, and the new binary is started.
//!
//! Settings and downloaded data live in the per-user config and data folders, which
//! neither installer touches, so they carry over. Other copies (the portable Windows
//! zip, a Linux binary run from its extracted folder, a development build) aren't
//! replaced: they only get a link to the release page.

use std::cmp::Ordering;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use reqwest::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::api::http;
use crate::config::{AppDirs, UpdateConfig};

/// This build's version, e.g. "0.2.0".
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Cap for a release file (the installers are a few megabytes today).
const MAX_RELEASE_FILE_BYTES: usize = 256 * 1024 * 1024;
/// The release file listing every other file's checksum.
const CHECKSUMS_FILE: &str = "SHA256SUMS";

/// A release version like 0.2.0. Ordered numerically, so 0.10.0 is newer than 0.9.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl Version {
    /// Parse "0.2.0" or a tag like "v0.2.0". Anything after the patch number (such as
    /// "-beta") is refused, since only plain releases are installed.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().strip_prefix('v').unwrap_or(text.trim());
        let mut numbers = text.split('.').map(|n| n.parse::<u64>().ok());
        let version = Version {
            major: numbers.next()??,
            minor: numbers.next()??,
            patch: numbers.next()??,
        };
        numbers.next().is_none().then_some(version)
    }

    pub fn current() -> Self {
        Self::parse(CURRENT_VERSION).expect("Cargo.toml version is x.y.z")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// How this copy of RelicView was installed, which decides whether it can update itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallKind {
    /// Installed by `RelicView-<version>-setup.exe` (its folder holds `uninstall.exe`).
    WindowsInstaller,
    /// The portable Windows zip, unzipped anywhere.
    WindowsPortable,
    /// Installed by the Linux tarball's `install.sh` into `~/.local/bin`.
    LinuxInstallScript,
    /// Any other Linux copy, e.g. run straight from the extracted tarball.
    LinuxOther,
    /// A development build (`cargo run`) or an unsupported system.
    Development,
}

impl InstallKind {
    /// Work out how the running binary was installed.
    pub fn detect() -> Self {
        if cfg!(debug_assertions) {
            return InstallKind::Development;
        }
        let Ok(exe) = std::env::current_exe().and_then(|p| p.canonicalize()) else {
            return InstallKind::Development;
        };
        if cfg!(windows) {
            let folder = exe.parent().unwrap_or(Path::new(""));
            if folder.join("uninstall.exe").is_file() {
                InstallKind::WindowsInstaller
            } else {
                InstallKind::WindowsPortable
            }
        } else if cfg!(target_os = "linux") {
            match linux_install_path() {
                Some(installed) if installed.canonicalize().ok() == Some(exe) => {
                    InstallKind::LinuxInstallScript
                }
                _ => InstallKind::LinuxOther,
            }
        } else {
            InstallKind::Development
        }
    }

    /// Whether an update can be downloaded and installed from inside the app.
    pub fn can_self_update(&self) -> bool {
        matches!(
            self,
            InstallKind::WindowsInstaller | InstallKind::LinuxInstallScript
        )
    }

    /// One line for the Settings page.
    pub fn description(&self) -> &'static str {
        match self {
            InstallKind::WindowsInstaller => "Installed with the Windows installer.",
            InstallKind::WindowsPortable => {
                "Portable copy: updates are downloaded from the release page by hand."
            }
            InstallKind::LinuxInstallScript => "Installed with install.sh in ~/.local.",
            InstallKind::LinuxOther => {
                "Not installed with install.sh: updates are downloaded from the release \
                 page by hand."
            }
            InstallKind::Development => "Development build: updates aren't installed.",
        }
    }

    /// The release file this kind of install updates from.
    fn release_file_name(&self, version: Version) -> Option<String> {
        match self {
            InstallKind::WindowsInstaller => Some(format!("RelicView-{version}-setup.exe")),
            InstallKind::LinuxInstallScript => {
                Some(format!("RelicView-{version}-linux-x86_64.tar.gz"))
            }
            _ => None,
        }
    }
}

/// Where `install.sh` puts the app binary.
fn linux_install_path() -> Option<PathBuf> {
    let home = directories::BaseDirs::new()?.home_dir().to_path_buf();
    Some(home.join(".local/bin/relicview"))
}

/// A published release newer than this build.
#[derive(Debug, Clone)]
pub struct Release {
    pub version: Version,
    /// The release description (Markdown), shown as release notes.
    pub notes: String,
    /// The release's page on GitHub.
    pub page_url: String,
    files: Vec<ReleaseFile>,
}

#[derive(Debug, Clone, Deserialize)]
struct ReleaseFile {
    name: String,
    browser_download_url: String,
}

/// What GitHub's "latest release" endpoint returns (only the fields used here).
#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<ReleaseFile>,
}

/// An installed update, ready to take over: run [`Restart::run`], then close the app.
#[derive(Debug)]
pub struct Restart {
    command: PathBuf,
    args: Vec<String>,
}

impl Restart {
    /// Start the new version (Linux) or the installer that replaces this one (Windows).
    /// It runs on its own after this app exits.
    pub fn run(self) -> Result<()> {
        Command::new(&self.command)
            .args(&self.args)
            .spawn()
            .with_context(|| format!("couldn't start {}", self.command.display()))?;
        Ok(())
    }
}

/// Checks for and installs new releases.
#[derive(Clone)]
pub struct Updater {
    http: Client,
    config: UpdateConfig,
    /// Downloads go here; it's emptied before each download and on startup.
    download_dir: PathBuf,
    pub install_kind: InstallKind,
}

impl Updater {
    pub fn new(config: &UpdateConfig, dirs: &AppDirs) -> Result<Self> {
        Ok(Self {
            http: http::client(config.timeout_secs)?,
            config: config.clone(),
            download_dir: dirs.data_dir.join("updates"),
            install_kind: InstallKind::detect(),
        })
    }

    /// Remove files left from an earlier update (the installer has finished with them
    /// by the time the new version starts).
    pub async fn clean_up(&self) {
        if tokio::fs::try_exists(&self.download_dir)
            .await
            .unwrap_or(false)
            && let Err(e) = tokio::fs::remove_dir_all(&self.download_dir).await
        {
            tracing::debug!("couldn't remove old update files: {e}");
        }
    }

    /// The latest release, if it's newer than this build.
    pub async fn check(&self) -> Result<Option<Release>> {
        let latest: GitHubRelease = http::get_json(
            &self.http,
            &self.config.latest_release_url,
            http::MAX_SMALL_BYTES,
        )
        .await
        .context("couldn't check for a new version")?;
        // The endpoint only returns published, non-prerelease releases; checked anyway.
        if latest.draft || latest.prerelease {
            return Ok(None);
        }
        let Some(version) = Version::parse(&latest.tag_name) else {
            tracing::warn!("latest release tag {:?} isn't a version", latest.tag_name);
            return Ok(None);
        };
        if version.cmp(&Version::current()) != Ordering::Greater {
            return Ok(None);
        }
        Ok(Some(Release {
            version,
            notes: latest.body.unwrap_or_default(),
            page_url: latest.html_url,
            files: latest.assets,
        }))
    }

    /// Download `release`, check it, and install it. Returns what to start once the app
    /// has closed. On Windows the installer does the installing after the app exits.
    pub async fn install(&self, release: &Release) -> Result<Restart> {
        let file_name = self
            .install_kind
            .release_file_name(release.version)
            .context("this copy of RelicView can't update itself")?;
        let file = self.download_checked(release, &file_name).await?;
        match self.install_kind {
            InstallKind::WindowsInstaller => Ok(Restart {
                command: file,
                // /S: silent. /UPDATE: wait for RelicView to close, then start it again.
                args: vec!["/S".into(), "/UPDATE".into()],
            }),
            InstallKind::LinuxInstallScript => {
                let installed = self.run_install_script(&file).await?;
                Ok(Restart {
                    command: installed,
                    args: Vec::new(),
                })
            }
            _ => unreachable!("release_file_name only names files for self-updating kinds"),
        }
    }

    /// Download `file_name` from `release` into the download folder and check it against
    /// the release's SHA256SUMS.
    async fn download_checked(&self, release: &Release, file_name: &str) -> Result<PathBuf> {
        let sums_text = String::from_utf8(
            self.download(release, CHECKSUMS_FILE, http::MAX_SMALL_BYTES)
                .await?,
        )
        .context("SHA256SUMS isn't text")?;
        let expected = checksum_for(&sums_text, file_name)
            .with_context(|| format!("SHA256SUMS has no checksum for {file_name}"))?;

        let bytes = self
            .download(release, file_name, MAX_RELEASE_FILE_BYTES)
            .await?;
        let actual = sha256_hex(&bytes);
        if actual != expected {
            bail!("{file_name} doesn't match its checksum (download damaged?)");
        }

        self.clean_up().await;
        tokio::fs::create_dir_all(&self.download_dir).await?;
        let path = self.download_dir.join(file_name);
        tokio::fs::write(&path, &bytes)
            .await
            .with_context(|| format!("couldn't save {}", path.display()))?;
        Ok(path)
    }

    /// Download one of the release's files. Only files on this repository's GitHub
    /// release pages are accepted.
    async fn download(&self, release: &Release, name: &str, max: usize) -> Result<Vec<u8>> {
        let file = release
            .files
            .iter()
            .find(|f| f.name == name)
            .with_context(|| format!("release {} has no {name}", release.version))?;
        if !file
            .browser_download_url
            .starts_with(&self.config.download_url_prefix)
        {
            bail!("unexpected download address for {name}");
        }
        tracing::info!("downloading {}", file.browser_download_url);
        http::get(&self.http, &file.browser_download_url, max)
            .await
            .with_context(|| format!("couldn't download {name}"))
    }

    /// Unpack the Linux tarball next to itself and run its `install.sh`, which removes
    /// the old install first. Returns the installed binary.
    async fn run_install_script(&self, tarball: &Path) -> Result<PathBuf> {
        let unpack_dir = self.download_dir.join("unpacked");
        tokio::fs::create_dir_all(&unpack_dir).await?;
        run(Command::new("tar")
            .arg("--no-same-owner")
            .arg("-xzf")
            .arg(tarball)
            .arg("-C")
            .arg(&unpack_dir))
        .await
        .context("couldn't unpack the update")?;

        // The tarball holds one folder, RelicView-<version>-linux-x86_64.
        let mut folders = std::fs::read_dir(&unpack_dir)?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_dir());
        let folder = folders.next().context("the update archive is empty")?;
        let script = folder.join("install.sh");
        anyhow::ensure!(script.is_file(), "the update has no install.sh");

        run(Command::new("bash").arg(&script))
            .await
            .context("install.sh failed")?;
        linux_install_path().context("no home directory found")
    }
}

/// Run a command to completion off the async threads, failing on a non-zero exit.
async fn run(command: &mut Command) -> Result<()> {
    let program = command.get_program().to_string_lossy().into_owned();
    let output = {
        let mut command = std::mem::replace(command, Command::new(""));
        tokio::task::spawn_blocking(move || command.output()).await??
    };
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("{program} exited with {}: {}", output.status, stderr.trim());
    }
    Ok(())
}

/// Find `file_name`'s checksum in `sha256sum` output ("<hex>  <name>" per line; a `*`
/// before the name marks binary mode).
fn checksum_for(sums: &str, file_name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, name) = line.split_once(char::is_whitespace)?;
        let name = name.trim_start().trim_start_matches('*');
        (name == file_name && hash.len() == 64).then(|| hash.to_ascii_lowercase())
    })
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_versions_and_tags() {
        let v = |major, minor, patch| Version {
            major,
            minor,
            patch,
        };
        assert_eq!(Version::parse("0.2.0"), Some(v(0, 2, 0)));
        assert_eq!(Version::parse("v1.10.3"), Some(v(1, 10, 3)));
        assert_eq!(Version::parse("v1.2"), None);
        assert_eq!(Version::parse("v1.2.3-beta"), None);
        assert_eq!(Version::parse("1.2.3.4"), None);
        assert!(Version::parse("0.10.0") > Version::parse("0.9.9"));
        assert_eq!(Version::current().to_string(), CURRENT_VERSION);
    }

    #[test]
    fn finds_checksums() {
        let a = "a".repeat(64);
        let b = "B".repeat(64);
        let sums = format!("{a}  RelicView-0.3.0-setup.exe\n{b} *RelicView-0.3.0.tar.gz\n");
        assert_eq!(
            checksum_for(&sums, "RelicView-0.3.0-setup.exe"),
            Some(a.clone())
        );
        assert_eq!(
            checksum_for(&sums, "RelicView-0.3.0.tar.gz"),
            Some(b.to_ascii_lowercase())
        );
        assert_eq!(checksum_for(&sums, "setup.exe"), None);
        assert_eq!(
            checksum_for(
                "short  RelicView-0.3.0-setup.exe",
                "RelicView-0.3.0-setup.exe"
            ),
            None
        );
    }

    #[test]
    fn hashes_like_sha256sum() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn only_installed_copies_update_themselves() {
        let v = Version::parse("0.3.0").unwrap();
        assert_eq!(
            InstallKind::WindowsInstaller
                .release_file_name(v)
                .as_deref(),
            Some("RelicView-0.3.0-setup.exe")
        );
        assert_eq!(
            InstallKind::LinuxInstallScript
                .release_file_name(v)
                .as_deref(),
            Some("RelicView-0.3.0-linux-x86_64.tar.gz")
        );
        assert_eq!(InstallKind::WindowsPortable.release_file_name(v), None);
        assert!(!InstallKind::Development.can_self_update());
    }
}
