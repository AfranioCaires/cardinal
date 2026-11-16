use std::path::PathBuf;
#[cfg(not(target_family = "wasm"))]
use std::time::Duration;

use gpui::{Context, Window};
use semver::Version;

use crate::workspace::Workspace;

/// Looking up the latest GitHub release and downloading its assets with the system `curl`.
#[cfg(not(target_family = "wasm"))]
pub(crate) mod github;
/// Checksum verification and swapping the running executable for the new one.
#[cfg(not(target_family = "wasm"))]
mod install;

#[cfg(not(target_family = "wasm"))]
pub use install::clean_up;

/// A published build newer than the running one.
#[derive(Clone, Debug)]
#[cfg_attr(target_family = "wasm", allow(dead_code))]
pub struct Release {
    pub version: Version,
    /// Download address of the executable for this platform.
    pub url: String,
    /// Size in bytes of the executable, for the progress bar.
    pub size: u64,
    /// Download address of the executable's SHA-256 digest.
    pub checksum_url: String,
}

/// Where the update flow stands.
#[derive(Clone, Debug, Default)]
#[cfg_attr(target_family = "wasm", allow(dead_code))]
pub enum State {
    #[default]
    Idle,
    Checking,
    /// The running build is the newest.
    Current,
    Available(Release),
    /// `done` bytes of the release have been written so far.
    Downloading {
        release: Release,
        done: u64,
    },
    /// Downloaded and verified at `path`, waiting for the user to restart.
    Ready {
        release: Release,
        path: PathBuf,
    },
    Failed(String),
}

/// The running version.
#[cfg(not(target_family = "wasm"))]
fn current() -> Version {
    Version::parse(crate::panels::about::VERSION).unwrap_or_else(|_| Version::new(0, 0, 0))
}

impl Workspace {
    /// Asks GitHub for the latest release. A failed automatic check is silent; a `manual` one reports the error.
    #[cfg(not(target_family = "wasm"))]
    pub fn check_updates(&mut self, manual: bool, cx: &mut Context<Self>) {
        if matches!(self.update, State::Checking | State::Downloading { .. }) {
            return;
        }
        self.update = State::Checking;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { github::latest(&current()) })
                .await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    this.update = match found {
                        Ok(Some(release)) => State::Available(release),
                        Ok(None) => State::Current,
                        Err(error) if manual => State::Failed(format!("{error:#}")),
                        Err(_) => State::Idle,
                    };
                    cx.notify();
                });
            }
        })
        .detach();
    }

    #[cfg(target_family = "wasm")]
    pub fn check_updates(&mut self, _manual: bool, _cx: &mut Context<Self>) {}

    /// Downloads the available release and verifies its checksum, reporting progress as the file grows.
    #[cfg(not(target_family = "wasm"))]
    pub fn download_update(&mut self, cx: &mut Context<Self>) {
        let State::Available(release) = self.update.clone() else {
            return;
        };
        let dir = dirs::cache_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("cardinal")
            .join("update");
        let path = dir.join(github::asset_name());
        self.update = State::Downloading {
            release: release.clone(),
            done: 0,
        };
        cx.notify();
        let watched = path.clone();
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            let done = std::fs::metadata(&watched).map_or(0, |m| m.len());
            let still = this.update(cx, |this, cx| match &mut this.update {
                State::Downloading { done: current, .. } => {
                    *current = done;
                    cx.notify();
                    true
                }
                _ => false,
            });
            if !still.unwrap_or(false) {
                break;
            }
        })
        .detach();
        let target = path.clone();
        let remote = release.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    std::fs::create_dir_all(&dir)?;
                    let expected = github::checksum(&remote.checksum_url)?;
                    github::download(&remote.url, &target)?;
                    install::verify(&target, &expected)
                })
                .await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    this.update = match result {
                        Ok(()) => State::Ready { release, path },
                        Err(error) => State::Failed(format!("{error:#}")),
                    };
                    cx.notify();
                });
            }
        })
        .detach();
    }

    #[cfg(target_family = "wasm")]
    pub fn download_update(&mut self, _cx: &mut Context<Self>) {}

    /// Replaces the running build with the downloaded one, starts it and quits.
    #[cfg(not(target_family = "wasm"))]
    pub fn install_update(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let State::Ready { path, .. } = &self.update else {
            return;
        };
        match install::replace_and_restart(path) {
            Ok(()) => {
                self.on_quit();
                cx.quit();
            }
            Err(error) => {
                self.update = State::Failed(format!("{error:#}"));
                cx.notify();
            }
        }
    }

    #[cfg(target_family = "wasm")]
    pub fn install_update(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}
}
