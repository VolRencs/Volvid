//! Upstream version discovery for the dependency manager.

use anyhow::{Context, Result, bail};
use semver::Version;
use serde::{Deserialize, Serialize};
use volvid_core::CheckDepsResult;

use crate::deps::ytrust_version_supported;
use crate::http::{fetch_json_limited, fetch_text_limited};
use crate::install::{
    FFMPEG_META_FILE, FFMPEG_RELEASES, NODE_BASE, YTRUST_RELEASES, platform_info,
};
use crate::paths::AppPaths;

const META_LIMIT: usize = 1024 * 1024;

#[derive(Clone, Debug, Default)]
pub struct LatestInfo {
    pub version: String,
    pub build: String,
    pub checksum: String,
    pub url: String,
    pub error: String,
}

#[derive(Clone, Debug, Default)]
pub struct LatestVersions {
    pub ytrust: LatestInfo,
    pub ffmpeg: LatestInfo,
    pub node: LatestInfo,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FfmpegMeta {
    pub version: String,
    pub build: String,
}

pub async fn fetch_latest_versions(client: &reqwest::Client) -> LatestVersions {
    let (ytrust, node, ffmpeg) = tokio::join!(
        latest_ytrust(client),
        latest_node(client),
        latest_ffmpeg(client)
    );
    LatestVersions {
        ytrust: ytrust.unwrap_or_else(|err| LatestInfo {
            error: format!("{err:#}"),
            ..LatestInfo::default()
        }),
        node: node.unwrap_or_else(|err| LatestInfo {
            error: format!("{err:#}"),
            ..LatestInfo::default()
        }),
        ffmpeg: ffmpeg.unwrap_or_else(|err| LatestInfo {
            error: format!("{err:#}"),
            ..LatestInfo::default()
        }),
    }
}

async fn latest_ytrust(client: &reqwest::Client) -> Result<LatestInfo> {
    let release = fetch_json_limited(client, YTRUST_RELEASES, META_LIMIT).await?;
    let tag = release
        .get("tag_name")
        .and_then(serde_json::Value::as_str)
        .context("ytrust release has no tag")?;
    let version = tag.trim().trim_start_matches('v').to_owned();
    if Version::parse(&version).is_err() {
        bail!("invalid ytrust release tag {tag}");
    }
    Ok(LatestInfo {
        version,
        ..LatestInfo::default()
    })
}

async fn latest_node(client: &reqwest::Client) -> Result<LatestInfo> {
    let manifest =
        fetch_text_limited(client, &format!("{NODE_BASE}SHASUMS256.txt"), META_LIMIT).await?;
    for line in manifest.lines() {
        let Some(name) = line.split_whitespace().last() else {
            continue;
        };
        let Some(rest) = name.strip_prefix("node-v") else {
            continue;
        };
        let Some(version) = rest.split('-').next() else {
            continue;
        };
        if Version::parse(version).is_ok() {
            return Ok(LatestInfo {
                version: version.to_owned(),
                ..LatestInfo::default()
            });
        }
    }
    bail!("node version not found in release manifest")
}

pub(crate) async fn latest_ffmpeg(client: &reqwest::Client) -> Result<LatestInfo> {
    let release = fetch_json_limited(client, FFMPEG_RELEASES, META_LIMIT).await?;
    let suffix = platform_info()?.ffmpeg_asset_suffix;
    let assets = release
        .get("assets")
        .and_then(serde_json::Value::as_array)
        .context("FFmpeg release has no assets")?;
    let asset = assets
        .iter()
        .find(|asset| {
            asset
                .get("name")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|name| name.ends_with(suffix))
        })
        .context("FFmpeg release asset not found")?;
    let url = asset
        .get("browser_download_url")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let checksum = asset
        .get("digest")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .strip_prefix("sha256:")
        .unwrap_or_default()
        .to_owned();
    let published = release
        .get("published_at")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let build = if checksum.is_empty() {
        published.to_owned()
    } else {
        format!("{published} ({})", &checksum[..checksum.len().min(12)])
    };
    Ok(LatestInfo {
        version: String::new(),
        build,
        checksum,
        url,
        ..LatestInfo::default()
    })
}

pub fn apply_latest_versions(
    deps: &mut CheckDepsResult,
    latest: &LatestVersions,
    paths: &AppPaths,
) {
    let checked = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);

    apply_semver(
        &mut deps.ytrust,
        &latest.ytrust,
        checked,
        ytrust_version_supported,
    );
    apply_semver(&mut deps.node, &latest.node, checked, |_| true);

    let ffmpeg = &mut deps.ffmpeg;
    ffmpeg.latest_build = latest.ffmpeg.build.clone();
    ffmpeg.latest_version = latest.ffmpeg.version.clone();
    ffmpeg.last_checked = checked;
    ffmpeg.check_error = latest.ffmpeg.error.clone();
    if latest.ffmpeg.error.is_empty() && ffmpeg.source == volvid_core::DependencySource::Managed {
        let installed = read_ffmpeg_meta(paths);
        ffmpeg.update_available = match installed {
            Some(meta) => !latest.ffmpeg.build.is_empty() && meta.build != latest.ffmpeg.build,
            None => ffmpeg.available,
        };
    } else {
        ffmpeg.update_available = false;
    }
}

fn apply_semver<F>(
    dep: &mut volvid_core::DependencyInfo,
    latest: &LatestInfo,
    checked: u64,
    supported: F,
) where
    F: Fn(&str) -> bool,
{
    dep.latest_version = latest.version.clone();
    dep.latest_build.clear();
    dep.last_checked = checked;
    dep.check_error = latest.error.clone();
    if !latest.error.is_empty() || latest.version.is_empty() {
        dep.update_available = false;
        return;
    }
    if !supported(&latest.version) {
        dep.update_available = false;
        dep.check_error = format!("latest release {} is not supported", latest.version);
        return;
    }
    let current = Version::parse(dep.version.trim().trim_start_matches('v')).ok();
    let remote = Version::parse(latest.version.trim().trim_start_matches('v')).ok();
    dep.update_available = match (current, remote) {
        (Some(current), Some(remote)) => current < remote,
        _ => dep.available && dep.version != latest.version,
    };
}

pub fn read_ffmpeg_meta(paths: &AppPaths) -> Option<FfmpegMeta> {
    let text = std::fs::read_to_string(paths.deps_dir.join(FFMPEG_META_FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn write_ffmpeg_meta(paths: &AppPaths, meta: &FfmpegMeta) -> Result<()> {
    std::fs::create_dir_all(&paths.deps_dir)?;
    let data = serde_json::to_vec_pretty(meta)?;
    crate::paths::write_atomic(&paths.deps_dir.join(FFMPEG_META_FILE), &data)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_for_updates() {
        let mut dep = volvid_core::DependencyInfo {
            key: "ytrust".to_owned(),
            available: true,
            version: "1.6.0".to_owned(),
            ..Default::default()
        };
        let latest = LatestInfo {
            version: "1.6.1".to_owned(),
            ..Default::default()
        };
        apply_semver(&mut dep, &latest, 1, ytrust_version_supported);
        assert!(dep.update_available);

        let latest = LatestInfo {
            version: "1.6.0".to_owned(),
            ..Default::default()
        };
        apply_semver(&mut dep, &latest, 1, ytrust_version_supported);
        assert!(!dep.update_available);
    }

    #[test]
    fn ignores_unsupported_major() {
        let mut dep = volvid_core::DependencyInfo {
            available: true,
            version: "1.6.0".to_owned(),
            ..Default::default()
        };
        let latest = LatestInfo {
            version: "2.0.0".to_owned(),
            ..Default::default()
        };
        apply_semver(&mut dep, &latest, 1, ytrust_version_supported);
        assert!(!dep.update_available);
        assert!(dep.check_error.contains("not supported"));
    }
}
