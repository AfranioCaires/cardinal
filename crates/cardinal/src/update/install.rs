use std::io::Read as _;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context as _, Result};
use sha2::{Digest, Sha256};

/// Hex SHA-256 digest of the file at `path`.
pub fn sha256(path: &Path) -> Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Fails unless the file at `path` has the digest `expected`; the file is deleted when it does not.
pub fn verify(path: &Path, expected: &str) -> Result<()> {
    let actual = sha256(path)?;
    if actual == expected {
        return Ok(());
    }
    let _ = std::fs::remove_file(path);
    Err(anyhow!("checksum mismatch"))
}

/// Where the running executable is moved aside while the new one takes its place.
fn aside(exe: &Path) -> PathBuf {
    let mut p = exe.as_os_str().to_owned();
    p.push(".old");
    PathBuf::from(p)
}

/// Removes the executable a previous update moved aside, if any. Best effort.
pub fn clean_up() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(aside(&exe));
    }
}

/// Puts the downloaded build at `new` in place of the running executable and starts it.
///
/// A running executable cannot be overwritten on Windows but can be renamed, so it is moved aside first and
/// put back if the copy fails. The caller quits the app afterwards.
pub fn replace_and_restart(new: &Path) -> Result<()> {
    let exe = std::env::current_exe().context("current_exe")?;
    let old = aside(&exe);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&exe, &old).context("move the running build aside")?;
    if let Err(e) = std::fs::copy(new, &exe) {
        let _ = std::fs::rename(&old, &exe);
        return Err(e).context("copy the new build");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755));
    }
    let _ = std::fs::remove_file(new);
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
        let f = dir.join("abc");
        std::fs::write(&f, b"abc").unwrap();
        assert_eq!(
            sha256(&f).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(verify(&f, "00").is_err());
        assert!(!f.exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
