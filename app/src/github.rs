//! GitHub integration: self-updates (Releases API) and "publish to GitHub"
//! share links (via the `gh` CLI when installed).
//!
//! Replace `DEFAULT_REPO` with your own `owner/repo` once hosted.

use std::path::Path;

pub const DEFAULT_REPO: &str = "scorpionlegend/snagcraft";

/// One downloadable file attached to a release.
#[derive(Clone, Debug)]
pub struct ReleaseAsset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

/// A GitHub release with its downloadable assets.
#[derive(Clone, Debug)]
pub struct ReleaseInfo {
    pub tag: String,
    pub assets: Vec<ReleaseAsset>,
}

/// Fetch the latest release (tag + assets) for `owner/repo` from the GitHub API.
pub fn latest_release(repo: &str) -> Result<ReleaseInfo, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let mut resp = ureq::get(&url)
        .header("User-Agent", "SnagCraft")
        .call()
        .map_err(|e| format!("could not reach the GitHub API: {e}"))?;
    let v: serde_json::Value = resp
        .body_mut()
        .read_json()
        .map_err(|e| format!("unexpected reply from GitHub: {e}"))?;
    let tag = v
        .get("tag_name")
        .and_then(|t| t.as_str())
        .ok_or_else(|| "no releases found for that repository (yet)".to_string())?
        .to_string();
    let assets = v
        .get("assets")
        .and_then(|a| a.as_array())
        .map(|list| {
            list.iter()
                .filter_map(|a| {
                    Some(ReleaseAsset {
                        name: a.get("name")?.as_str()?.to_string(),
                        url: a.get("browser_download_url")?.as_str()?.to_string(),
                        size: a.get("size").and_then(|s| s.as_u64()).unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(ReleaseInfo { tag, assets })
}

/// The standalone SnagCraft binary attached to `release` for this OS.
pub fn platform_binary_asset(release: &ReleaseInfo) -> Option<&ReleaseAsset> {
    let suffix = if cfg!(target_os = "windows") {
        "-Windows-snagcraft.exe"
    } else if cfg!(target_os = "macos") {
        "-macOS-snagcraft"
    } else {
        "-Linux-snagcraft"
    };
    release.assets.iter().find(|a| a.name.ends_with(suffix))
}

/// Download `url` to `dest`, reporting (bytes done, total bytes) as it goes.
pub fn download(url: &str, dest: &Path, mut progress: impl FnMut(u64, u64)) -> Result<(), String> {
    use std::io::{Read, Write};

    let mut resp = ureq::get(url)
        .header("User-Agent", "SnagCraft")
        .call()
        .map_err(|e| format!("download failed: {e}"))?;
    let total: u64 = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("could not create {}: {e}", parent.display()))?;
    }
    let mut file = std::fs::File::create(dest)
        .map_err(|e| format!("could not write {}: {e}", dest.display()))?;
    let mut reader = resp.body_mut().as_reader();
    let mut buf = [0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("could not save the update: {e}"))?;
        done += n as u64;
        progress(done, total);
    }
    if total > 0 && done != total {
        return Err(format!("download incomplete ({done} of {total} bytes)"));
    }
    Ok(())
}

/// Replace the running executable with `fresh`. Returns the path to relaunch.
pub fn install_update(fresh: &Path) -> Result<std::path::PathBuf, String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("could not find the SnagCraft executable: {e}"))?;
    replace_executable(&exe, fresh)?;
    Ok(exe)
}

/// Replace `target` with `fresh`. On Windows the running executable cannot be
/// overwritten in place, so the old one is renamed aside first.
pub fn replace_executable(target: &Path, fresh: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let old = target.with_extension("old.exe");
        // May be locked by a previous run; that is fine, it is cleaned on start.
        let _ = std::fs::remove_file(&old);
        std::fs::rename(target, &old).map_err(|e| {
            format!("could not move the old SnagCraft aside (is another SnagCraft running?): {e}")
        })?;
        match std::fs::copy(fresh, target) {
            Ok(_) => {
                let _ = std::fs::remove_file(&old);
                Ok(())
            }
            Err(e) => {
                let _ = std::fs::rename(&old, target);
                Err(format!("could not install the update: {e}"))
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        // Stage next to the target so the swap is one atomic rename.
        let staged = target.with_extension("new");
        std::fs::copy(fresh, &staged).map_err(|e| {
            format!(
                "could not write the update next to {} (read-only install? use GitHub Releases or your package manager): {e}",
                target.display()
            )
        })?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(target)
                .map(|m| m.permissions().mode())
                .unwrap_or(0o755);
            std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(mode))
                .map_err(|e| format!("could not set update permissions: {e}"))?;
        }
        std::fs::rename(&staged, target).map_err(|e| {
            let _ = std::fs::remove_file(&staged);
            format!("could not install the update: {e}")
        })
    }
}

/// Remove the leftover executable from an earlier Windows update, if any.
pub fn clean_old_update() {
    #[cfg(target_os = "windows")]
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(exe.with_extension("old.exe"));
    }
}

/// Start the freshly installed executable again.
pub fn restart(exe: &Path) -> Result<(), String> {
    std::process::Command::new(exe)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("could not restart SnagCraft: {e}"))
}

/// Compare a release tag like "v0.2.0" with this build's version.
pub fn update_available(latest_tag: &str) -> bool {
    let latest = latest_tag.trim_start_matches('v');
    latest != env!("CARGO_PKG_VERSION") && version_newer(latest, env!("CARGO_PKG_VERSION"))
}

fn version_newer(a: &str, b: &str) -> bool {
    let pa: Vec<u64> = a.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    let pb: Vec<u64> = b.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    for i in 0..pa.len().max(pb.len()) {
        let (x, y) = (
            pa.get(i).copied().unwrap_or(0),
            pb.get(i).copied().unwrap_or(0),
        );
        if x != y {
            return x > y;
        }
    }
    false
}

/// True when the GitHub CLI (`gh`) is installed.
pub fn gh_available() -> bool {
    std::process::Command::new("gh")
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Publish an image to `owner/repo` at `path_in_repo` (creating or updating
/// the file in one commit) and return its raw download URL — a share link
/// that works for anyone. Requires `gh` to be installed and authenticated.
pub fn publish_image(
    repo: &str,
    branch: &str,
    path_in_repo: &str,
    png_bytes: &[u8],
    message: &str,
) -> Result<String, String> {
    if !repo.contains('/') {
        return Err(format!(
            "Set the repository to your own owner/repo first (currently '{repo}')."
        ));
    }
    if !gh_available() {
        return Err(
            "The GitHub CLI (gh) was not found. Install it from https://cli.github.com and run `gh auth login`."
                .into(),
        );
    }
    let content = crate::app::base64_encode(png_bytes);
    let endpoint = format!("/repos/{repo}/contents/{path_in_repo}");
    let out = std::process::Command::new("gh")
        .args([
            "api",
            "-X",
            "PUT",
            &endpoint,
            "-f",
            &format!("message={message}"),
            "-f",
            &format!("content={content}"),
            "-f",
            &format!("branch={branch}"),
            "--jq",
            ".content.download_url",
        ])
        .output()
        .map_err(|e| format!("gh failed to run: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let msg = err.lines().find(|l| !l.trim().is_empty()).unwrap_or("unknown error");
        return Err(format!("GitHub publish failed: {msg}"));
    }
    let url = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if url.starts_with("http") {
        Ok(url)
    } else {
        Err("GitHub did not return a download URL".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(update_available("v99.0.0"));
        assert!(!update_available(&format!("v{}", env!("CARGO_PKG_VERSION"))));
        assert!(!version_newer("0.1.0", "0.1.7"));
        assert!(version_newer("0.2.0", "0.1.7"));
        assert!(version_newer("1.0", "0.9.9"));
        assert!(!version_newer("0.1", "0.1.0"));
    }

    #[test]
    fn picks_the_binary_for_this_os() {
        let release = ReleaseInfo {
            tag: "v99.0.0".into(),
            assets: [
                "snagcraft-99.0.0-Windows-snagcraft.exe",
                "snagcraft-macOS-snagcraft",
                "snagcraft-Linux-snagcraft",
                "SnagCraft-99.0.0.dmg",
            ]
            .iter()
            .map(|name| ReleaseAsset {
                name: name.to_string(),
                url: String::new(),
                size: 0,
            })
            .collect(),
        };
        let picked = platform_binary_asset(&release).expect("an asset for this OS");
        let expected = if cfg!(target_os = "windows") {
            "snagcraft-99.0.0-Windows-snagcraft.exe"
        } else if cfg!(target_os = "macos") {
            "snagcraft-macOS-snagcraft"
        } else {
            "snagcraft-Linux-snagcraft"
        };
        assert_eq!(picked.name, expected);
    }

    #[test]
    fn replaces_an_executable_file() {
        let dir =
            std::env::temp_dir().join(format!("snagcraft-update-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("app.exe");
        let fresh = dir.join("fresh.exe");
        std::fs::write(&target, b"old").unwrap();
        std::fs::write(&fresh, b"new!").unwrap();
        replace_executable(&target, &fresh).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"new!");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
