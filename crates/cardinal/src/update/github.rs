use std::path::Path;
use std::process::Command;

use anyhow::{anyhow, Context as _, Result};
use semver::Version;
use serde::Deserialize;

use super::Release;

/// GitHub repository the releases are published to, as `owner/name`, taken from the workspace `Cargo.toml`.
fn repo() -> &'static str {
    env!("CARGO_PKG_REPOSITORY").trim_start_matches("https://github.com/")
}

/// Name of the release asset built for this platform, such as `cardinal-windows-x86_64.exe`.
///
/// Its checksum is published beside it with `.sha256` appended, holding the hex digest first.
pub fn asset_name() -> String {
    let os = match std::env::consts::OS {
        "macos" => "macos",
        "windows" => "windows",
        _ => "linux",
    };
    format!(
        "cardinal-{os}-{}{}",
        std::env::consts::ARCH,
        std::env::consts::EXE_SUFFIX
    )
}

/// A command that runs without flashing a console window on Windows.
pub(crate) fn quiet(program: &str) -> Command {
    let command = Command::new(program);
    #[cfg(target_os = "windows")]
    let command = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut command = command;
        command.creation_flags(CREATE_NO_WINDOW);
        command
    };
    command
}

/// `curl` with the options every request shares: follow redirects, fail on HTTP errors, stay silent.
fn curl() -> Command {
    let mut command = quiet("curl");
    command.args(["-sSfL", "--max-time", "600", "-A", "Cardinal-updater"]);
    command
}

/// Body of a GET request to `url`.
fn get(url: &str) -> Result<String> {
    let out = curl()
        .args(["-H", "Accept: application/vnd.github+json", url])
        .output()
        .context("curl")?;
    if !out.status.success() {
        return Err(anyhow!("{}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct Latest {
    tag_name: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

/// The newest published release, or `None` when it is not newer than `current` or has no build for this platform.
pub fn latest(current: &Version) -> Result<Option<Release>> {
    let body = get(&format!(
        "https://api.github.com/repos/{}/releases/latest",
        repo()
    ))?;
    pick(&body, current, &asset_name())
}

/// Reads a `releases/latest` response and keeps it when it is newer than `current` and ships `asset` with its checksum.
fn pick(body: &str, current: &Version, asset: &str) -> Result<Option<Release>> {
    let latest: Latest = serde_json::from_str(body)?;
    let version = Version::parse(latest.tag_name.trim_start_matches('v'))?;
    if version <= *current {
        return Ok(None);
    }
    let find = |name: &str| latest.assets.iter().find(|a| a.name == name);
    let (Some(exe), Some(sum)) = (find(asset), find(&format!("{asset}.sha256"))) else {
        return Ok(None);
    };
    Ok(Some(Release {
        version,
        url: exe.browser_download_url.clone(),
        size: exe.size,
        checksum_url: sum.browser_download_url.clone(),
    }))
}

/// Downloads `url` into `to`, replacing it. Blocks until the transfer ends.
pub fn download(url: &str, to: &Path) -> Result<()> {
    let out = curl().arg("-o").arg(to).arg(url).output().context("curl")?;
    if !out.status.success() {
        return Err(anyhow!("{}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(())
}

/// The hex digest published at `url`: the first word of the file.
pub fn checksum(url: &str) -> Result<String> {
    let body = get(url)?;
    body.split_whitespace()
        .next()
        .map(str::to_lowercase)
        .ok_or_else(|| anyhow!("empty checksum"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = r#"{"tag_name":"v4.1.0","assets":[
        {"name":"cardinal-windows-x86_64.exe","size":42,"browser_download_url":"https://x/exe"},
        {"name":"cardinal-windows-x86_64.exe.sha256","size":64,"browser_download_url":"https://x/sum"}]}"#;

    #[test]
    fn newer_release_with_both_assets_is_picked() {
        let current = Version::parse("4.0.0-alpha.1").unwrap();
        let release = pick(BODY, &current, "cardinal-windows-x86_64.exe")
            .unwrap()
            .unwrap();
        assert_eq!(release.version.to_string(), "4.1.0");
        assert_eq!((release.url.as_str(), release.size), ("https://x/exe", 42));
        assert_eq!(release.checksum_url, "https://x/sum");
    }

    #[test]
    fn same_version_or_missing_build_is_ignored() {
        let same = Version::parse("4.1.0").unwrap();
        assert!(pick(BODY, &same, "cardinal-windows-x86_64.exe")
            .unwrap()
            .is_none());
        let old = Version::parse("4.0.0").unwrap();
        assert!(pick(BODY, &old, "cardinal-linux-x86_64").unwrap().is_none());
    }
}
