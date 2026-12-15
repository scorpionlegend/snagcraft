//! GitHub integration: update checks (Releases API via curl) and
//! "publish to GitHub" share links (via the `gh` CLI when installed).
//!
//! Replace `DEFAULT_REPO` with your own `owner/repo` once hosted.

pub const DEFAULT_REPO: &str = "scorpionlegend/snagcraft";

/// Fetch the latest release tag for `owner/repo` from the GitHub API.
pub fn latest_release_tag(repo: &str) -> Result<String, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let mut resp = ureq::get(&url)
        .header("User-Agent", "SnagCraft")
        .call()
        .map_err(|e| format!("could not reach the GitHub API: {e}"))?;
    let v: serde_json::Value = resp
        .body_mut()
        .read_json()
        .map_err(|e| format!("unexpected reply from GitHub: {e}"))?;
    v.get("tag_name")
        .and_then(|t| t.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "no releases found for that repository (yet)".to_string())
}

/// Total downloads of the latest release's assets.
pub fn latest_downloads(repo: &str) -> Option<u64> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let mut resp = ureq::get(&url).header("User-Agent", "SnagCraft").call().ok()?;
    let v: serde_json::Value = resp.body_mut().read_json().ok()?;
    let assets = v.get("assets")?.as_array()?;
    let total: u64 = assets
        .iter()
        .filter_map(|a| a.get("download_count").and_then(|n| n.as_u64()))
        .sum();
    Some(total)
}

/// Compare a release tag like "v0.2.0" with this build's version.
pub fn update_available(latest_tag: &str) -> bool {
    let latest = latest_tag.trim_start_matches('v');
    latest != env!("CARGO_PKG_VERSION") && version_newer(latest, env!("CARGO_PKG_VERSION"))
}

fn version_newer(a: &str, b: &str) -> bool {
    let pa: Vec<u64> = a.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    let pb: Vec<u64> = b.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    pa.iter().zip(pb.iter()).any(|(x, y)| x > y) && pa.iter().zip(pb.iter()).all(|(x, y)| x >= y)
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
