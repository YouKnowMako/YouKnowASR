//! GitHub Releases update check and installer download for the desktop app.
//! Network access happens only when the user (or the app's auto-check) asks.
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const RELEASES_URL: &str =
    "https://api.github.com/repos/YouKnowMako/YouKnowASR/releases?per_page=20";

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub tag: String,
    pub name: String,
    pub notes: String,
    pub url: String,
    pub published_at: String,
    pub prerelease: bool,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub asset_size: u64,
}

fn client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent("YouKnowASR-Updater")
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("update client: {e}"))
}

fn parse_version(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

fn preferred_asset(assets: &[GhAsset]) -> Option<&GhAsset> {
    assets
        .iter()
        .find(|a| a.name.ends_with("-setup.exe") || a.name.ends_with(".exe"))
        .or_else(|| assets.iter().find(|a| a.name.ends_with(".msi")))
}

/// Check GitHub Releases for a newer version on `channel` ("stable" or "canary").
pub fn check_for_update(
    channel: &str,
    current_version: &str,
) -> Result<Option<UpdateInfo>, String> {
    let canary = channel.eq_ignore_ascii_case("canary");
    let resp = client()?
        .get(RELEASES_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("check updates: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GitHub Releases returned {}", resp.status()));
    }
    let body = resp.text().map_err(|e| format!("read releases: {e}"))?;
    let releases: Vec<GhRelease> =
        serde_json::from_str(&body).map_err(|e| format!("parse releases: {e}"))?;
    let Some(release) = releases
        .into_iter()
        .find(|r| !r.draft && (canary || !r.prerelease))
    else {
        return Ok(None);
    };
    if !is_newer(&release.tag_name, current_version) {
        return Ok(None);
    }
    let asset = preferred_asset(&release.assets);
    Ok(Some(UpdateInfo {
        version: release.tag_name.trim_start_matches(['v', 'V']).to_string(),
        tag: release.tag_name.clone(),
        name: release.name.unwrap_or_else(|| release.tag_name.clone()),
        notes: release.body.unwrap_or_default(),
        url: release.html_url,
        published_at: release.published_at.unwrap_or_default(),
        prerelease: release.prerelease,
        asset_name: asset.map(|a| a.name.clone()),
        asset_url: asset.map(|a| a.browser_download_url.clone()),
        asset_size: asset.map(|a| a.size).unwrap_or(0),
    }))
}

/// Download an installer to `dest_dir/filename` and report progress.
pub fn download_update(
    url: &str,
    dest_dir: &Path,
    filename: &str,
    mut on_progress: impl FnMut(u64, u64),
) -> Result<PathBuf, String> {
    let safe: String = filename
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if safe.is_empty() || !safe.contains('.') {
        return Err("invalid update filename".into());
    }
    std::fs::create_dir_all(dest_dir).map_err(|e| format!("create update dir: {e}"))?;
    let dest = dest_dir.join(&safe);
    let mut resp = client()?
        .get(url)
        .send()
        .map_err(|e| format!("download update: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("update download returned {}", resp.status()));
    }
    let total = resp.content_length().unwrap_or(0);
    let mut file = File::create(&dest).map_err(|e| format!("create update file: {e}"))?;
    let mut buf = [0u8; 64 * 1024];
    let mut downloaded: u64 = 0;
    loop {
        let n = resp.read(&mut buf).map_err(|e| format!("read update: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("write update: {e}"))?;
        downloaded += n as u64;
        on_progress(downloaded, total);
    }
    file.flush().map_err(|e| format!("flush update: {e}"))?;
    Ok(dest)
}
