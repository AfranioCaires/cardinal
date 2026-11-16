use std::io::Read as _;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context as _, Result};
use sha2::{Digest, Sha256};

/// Hex SHA-256 digest of the file at `path`.
pub fn sha256(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut core_wrapper = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let count = file.read(&mut buf)?;
        if count == 0 {
            break;
        }
        core_wrapper.update(&buf[..count]);
    }
    Ok(core_wrapper
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Fails unless the file at `path` has the digest `expected`; the file is deleted when it does not.
pub fn verify(path: &Path, expected: &str) -> Result<()> {
    let actual = sha256(path)?;
    if actual == expected {
        return Ok(());
    }
    // The mismatch is the error to report; a bad download left behind is only disk space.
    std::fs::remove_file(path).ok();
    Err(anyhow!("checksum mismatch"))
}

/// Where the running executable is moved aside while the new one takes its place.
fn aside(exe: &Path) -> PathBuf {
    let mut os_string = exe.as_os_str().to_owned();
    os_string.push(".old");
    PathBuf::from(os_string)
}

/// Removes the executable a previous update moved aside, if any. Best effort.
pub fn clean_up() {
    if let Ok(exe) = std::env::current_exe() {
        // Usually there is none; one left behind is only disk space.
        std::fs::remove_file(aside(&exe)).ok();
    }
}

/// Puts the downloaded build at `new` in place of the running executable and starts it.
///
/// A running executable cannot be overwritten on Windows but can be renamed, so it is moved aside first and
/// put back if the copy fails. The caller quits the app afterwards.
pub fn replace_and_restart(new: &Path) -> Result<()> {
    let exe = std::env::current_exe().context("current_exe")?;
    let old = aside(&exe);
    // A stale build moved aside earlier may or may not be there; the rename below reports what matters.
    std::fs::remove_file(&old).ok();
    std::fs::rename(&exe, &old).context("move the running build aside")?;
    if let Err(error) = std::fs::copy(new, &exe) {
        // Putting the old build back is a best-effort rollback; the copy error is the one to report.
        std::fs::rename(&old, &exe).ok();
        return Err(error).context("copy the new build");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // A build that cannot be made executable fails to start below, and that error is reported.
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).ok();
    }
    // The download is no longer needed; one left behind is only disk space.
    std::fs::remove_file(new).ok();
    std::process::Command::new(&exe)
        .spawn()
        .context("start the new build")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digest_of_known_content() {
        let dir = std::env::temp_dir().join(format!("cardinal-sha-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("abc");
        std::fs::write(&path, b"abc").unwrap();
        assert_eq!(
            sha256(&path).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(verify(&path, "00").is_err());
        assert!(!path.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
