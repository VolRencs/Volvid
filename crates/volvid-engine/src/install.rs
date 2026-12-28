use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use semver::Version;
use serde_json::Value;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use volvid_core::{FileProgress, Locale};

use crate::deps::{
    MIN_NODE_MAJOR, YTRUST_MAX_MAJOR, YTRUST_MIN_VERSION, node_major, probe_version,
    ytrust_version_supported,
};
use crate::hash::verify_sha256;
use crate::http::{download_file, fetch_json_limited, fetch_text_limited};
use crate::paths::{AppPaths, binary_name, replace_file};

pub(crate) const YTRUST_RELEASES: &str =
    "https://api.github.com/repos/VolRencs/ytrust/releases/latest";
const YTRUST_RELEASES_LIST: &str =
    "https://api.github.com/repos/VolRencs/ytrust/releases?per_page=50";
const YTRUST_RELEASE_TAG_BASE: &str = "https://api.github.com/repos/VolRencs/ytrust/releases/tags";
pub(crate) const NODE_BASE: &str = "https://nodejs.org/download/release/latest/";
pub(crate) const FFMPEG_RELEASES: &str =
    "https://api.github.com/repos/BtbN/FFmpeg-Builds/releases/latest";
pub(crate) const FFMPEG_META_FILE: &str = "ffmpeg.json";
const MAX_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_EXTRACTED_BYTES: u64 = 1024 * 1024 * 1024;
const MAX_MANIFEST_BYTES: usize = 1024 * 1024;

pub async fn install_dependency(
    paths: &AppPaths,
    client: &reqwest::Client,
    key: &str,
    locale: Locale,
    cancel: Option<CancellationToken>,
    progress: mpsc::UnboundedSender<FileProgress>,
) -> Result<()> {
    let result = match key.trim() {
        "ytrust" => install_ytrust(paths, client, locale, cancel, progress.clone()).await,
        "ffmpeg" => install_ffmpeg(paths, client, locale, cancel, progress.clone()).await,
        "node" => install_node(paths, client, locale, cancel, progress.clone()).await,
        other => bail!("unsupported dependency: {other}"),
    };
    if result.is_err() {
        let _ = progress.send(FileProgress::failed());
    }
    result
}

async fn install_ytrust(
    paths: &AppPaths,
    client: &reqwest::Client,
    locale: Locale,
    cancel: Option<CancellationToken>,
    progress: mpsc::UnboundedSender<FileProgress>,
) -> Result<()> {
    let platform = platform_info()?;
    std::fs::create_dir_all(&paths.deps_dir)?;
    let release = fetch_ytrust_release(client).await?;
    let version = release_version(&release)?;
    if version.major > YTRUST_MAX_MAJOR {
        bail!(
            "ytrust {version} is newer than the supported {YTRUST_MAX_MAJOR}.x series; update Volvid"
        );
    }
    if version < Version::parse(YTRUST_MIN_VERSION)? {
        bail!("ytrust {YTRUST_MIN_VERSION} or newer is required, latest is {version}");
    }

    let (asset_name, asset_url) = release_asset(&release, platform.ytrust_suffix)?;
    let (_, checksums_url) = release_asset(&release, "SHA256SUMS")?;
    let manifest =
        crate::http::fetch_text_limited(client, checksums_url, MAX_MANIFEST_BYTES).await?;
    let checksum = checksum_from_manifest(&manifest, asset_name)?;

    let staging = tempfile::tempdir_in(&paths.deps_dir)?;
    let archive_name = safe_asset_name(asset_name)?;
    let archive = staging.path().join(archive_name);
    download_file(
        client,
        asset_url,
        &archive,
        MAX_ARCHIVE_BYTES,
        locale,
        Some(&progress),
        cancel.clone(),
    )
    .await?;

    let staged = staging.path().join(binary_name("ytrust"));
    prepare_binaries(
        archive.clone(),
        checksum,
        vec![(binary_name("ytrust"), staged.clone())],
    )
    .await?;
    let installed = probe_version(&staged.to_string_lossy(), &["--version"], cancel).await;
    if installed.is_empty() {
        bail!("downloaded ytrust does not run");
    }
    if !ytrust_version_supported(&installed) {
        bail!("downloaded ytrust {installed} is older than {YTRUST_MIN_VERSION}");
    }
    replace_file(&staged, &paths.ytrust_bin())?;
    Ok(())
}

fn release_version(release: &Value) -> Result<Version> {
    let tag = release
        .get("tag_name")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow::anyhow!("ytrust release has no tag"))?;
    let version_text = tag.trim_start_matches('v');
    Version::parse(version_text)
        .with_context(|| format!("invalid ytrust release version {version_text}"))
}

/// Picks the newest release in the supported 1.x series. GitHub's `latest`
/// endpoint can point at a newer, unsupported major release.
fn pick_supported_release(releases: &[Value]) -> Option<Value> {
    releases
        .iter()
        .filter_map(|release| {
            let version = release_version(release).ok()?;
            ytrust_version_supported(&version.to_string()).then_some((version, release))
        })
        .max_by(|(left, _), (right, _)| left.cmp(right))
        .map(|(_, release)| release.clone())
}

/// Prefer the latest release, then the newest supported 1.x release, and
/// finally the minimum supported tag when the release API is incomplete.
async fn fetch_ytrust_release(client: &reqwest::Client) -> Result<Value> {
    if let Ok(latest) = fetch_json_limited(client, YTRUST_RELEASES, MAX_MANIFEST_BYTES).await
        && let Ok(version) = release_version(&latest)
        && ytrust_version_supported(&version.to_string())
    {
        return Ok(latest);
    }

    if let Ok(list) = fetch_json_limited(client, YTRUST_RELEASES_LIST, 4 * MAX_MANIFEST_BYTES).await
        && let Some(releases) = list.as_array()
        && let Some(release) = pick_supported_release(releases)
    {
        return Ok(release);
    }

    let tag = format!("v{YTRUST_MIN_VERSION}");
    let url = format!("{YTRUST_RELEASE_TAG_BASE}/{tag}");
    fetch_json_limited(client, &url, MAX_MANIFEST_BYTES)
        .await
        .with_context(|| format!("fetch ytrust {tag} release metadata"))
}

fn release_asset<'a>(release: &'a Value, suffix: &str) -> Result<(&'a str, &'a str)> {
    let assets = release
        .get("assets")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow::anyhow!("ytrust release has no assets"))?;
    for asset in assets {
        let Some(name) = asset.get("name").and_then(Value::as_str) else {
            continue;
        };
        if !name.ends_with(suffix) {
            continue;
        }
        let url = asset
            .get("browser_download_url")
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow::anyhow!("asset {name} has no download URL"))?;
        return Ok((name, url));
    }
    bail!("ytrust release asset with suffix {suffix} not found")
}

async fn install_ffmpeg(
    paths: &AppPaths,
    client: &reqwest::Client,
    locale: Locale,
    cancel: Option<CancellationToken>,
    progress: mpsc::UnboundedSender<FileProgress>,
) -> Result<()> {
    let _platform = platform_info()?;
    let latest = crate::versions::latest_ffmpeg(client).await?;
    if latest.url.trim().is_empty() {
        bail!("FFmpeg release has no download URL");
    }
    std::fs::create_dir_all(&paths.deps_dir)?;
    let staging = tempfile::tempdir_in(&paths.deps_dir)?;
    let archive_name = safe_asset_name(
        latest
            .url
            .rsplit('/')
            .next()
            .filter(|name| !name.is_empty())
            .unwrap_or("ffmpeg-archive"),
    )?
    .to_owned();
    let archive = staging.path().join(&archive_name);
    download_file(
        client,
        &latest.url,
        &archive,
        MAX_ARCHIVE_BYTES,
        locale,
        Some(&progress),
        cancel.clone(),
    )
    .await?;
    let expected = std::env::var("VOLVID_FFMPEG_SHA256")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| latest.checksum.clone());
    if expected.is_empty() {
        bail!("FFmpeg checksum is unavailable; refusing to install an unverified archive");
    }
    let ffmpeg = staging.path().join(binary_name("ffmpeg"));
    let ffprobe = staging.path().join(binary_name("ffprobe"));
    prepare_binaries(
        archive.clone(),
        expected,
        vec![
            (binary_name("ffmpeg"), ffmpeg.clone()),
            (binary_name("ffprobe"), ffprobe.clone()),
        ],
    )
    .await?;
    let version = probe_version(&ffmpeg.to_string_lossy(), &["-version"], cancel.clone()).await;
    if version.is_empty() {
        bail!("downloaded ffmpeg does not run");
    }
    if probe_version(&ffprobe.to_string_lossy(), &["-version"], cancel)
        .await
        .is_empty()
    {
        bail!("downloaded ffprobe does not run");
    }
    replace_file(&ffmpeg, &paths.ffmpeg_bin())?;
    replace_file(&ffprobe, &paths.ffprobe_bin())?;
    if let Err(err) = crate::versions::write_ffmpeg_meta(
        paths,
        &crate::versions::FfmpegMeta {
            version,
            build: latest.build,
        },
    ) {
        tracing::warn!(%err, "could not record the installed FFmpeg build");
    }
    Ok(())
}

async fn install_node(
    paths: &AppPaths,
    client: &reqwest::Client,
    locale: Locale,
    cancel: Option<CancellationToken>,
    progress: mpsc::UnboundedSender<FileProgress>,
) -> Result<()> {
    let platform = platform_info()?;
    let manifest = fetch_text_limited(
        client,
        &format!("{NODE_BASE}SHASUMS256.txt"),
        MAX_MANIFEST_BYTES,
    )
    .await?;
    let (asset, checksum) = asset_from_manifest(&manifest, platform.node_suffix)?;
    std::fs::create_dir_all(&paths.deps_dir)?;
    let staging = tempfile::tempdir_in(&paths.deps_dir)?;
    let archive = staging.path().join(&asset);
    download_file(
        client,
        &format!("{NODE_BASE}{asset}"),
        &archive,
        MAX_ARCHIVE_BYTES,
        locale,
        Some(&progress),
        cancel.clone(),
    )
    .await?;
    let node = staging.path().join(binary_name("node"));
    prepare_binaries(
        archive.clone(),
        checksum,
        vec![(binary_name("node"), node.clone())],
    )
    .await?;
    let version = probe_version(&node.to_string_lossy(), &["--version"], cancel).await;
    if version.is_empty() {
        bail!("downloaded node does not run");
    }
    if node_major(&version).is_none_or(|major| major < MIN_NODE_MAJOR) {
        bail!("downloaded node {version} is older than {MIN_NODE_MAJOR}");
    }
    replace_file(&node, &paths.node_bin())?;
    Ok(())
}

// Windows has no executable permission bit, so `path` stays unused there.
#[cfg_attr(windows, allow(unused_variables))]
fn make_executable(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

fn safe_asset_name(name: &str) -> Result<&str> {
    let path = Path::new(name);
    if name.is_empty()
        || name == "."
        || name == ".."
        || path.is_absolute()
        || path.components().count() != 1
        || path.file_name().and_then(|value| value.to_str()) != Some(name)
    {
        bail!("invalid release asset name: {name}");
    }
    Ok(name)
}

fn checksum_from_manifest(manifest: &str, asset: &str) -> Result<String> {
    for line in manifest.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() >= 2 && fields[fields.len() - 1].trim_start_matches('*') == asset {
            return Ok(fields[0].to_owned());
        }
    }
    bail!("asset {asset} not found in checksum manifest")
}

fn asset_from_manifest(manifest: &str, suffix: &str) -> Result<(String, String)> {
    for line in manifest.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 2 {
            continue;
        }
        let asset = fields[fields.len() - 1].trim_start_matches('*');
        if asset.ends_with(suffix) {
            let name = Path::new(asset)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            if name.is_empty() {
                continue;
            }
            return Ok((name, fields[0].to_owned()));
        }
    }
    bail!("asset with suffix {suffix} not found in manifest")
}

async fn prepare_binaries(
    archive: PathBuf,
    expected_sha256: String,
    targets: Vec<(String, PathBuf)>,
) -> Result<()> {
    tokio::task::spawn_blocking(move || {
        verify_sha256(&archive, &expected_sha256)?;
        extract_binaries(&archive, &targets)?;
        for (_, target) in &targets {
            make_executable(target)?;
        }
        Ok::<(), anyhow::Error>(())
    })
    .await??;
    Ok(())
}

fn extract_binaries(archive: &Path, targets: &[(String, PathBuf)]) -> Result<()> {
    let lower = archive.to_string_lossy().to_ascii_lowercase();
    if lower.ends_with(".zip") {
        extract_zip(archive, targets)
    } else if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        extract_tar_gz(archive, targets)
    } else {
        extract_tar_xz(archive, targets)
    }
}

fn extract_zip(archive: &Path, targets: &[(String, PathBuf)]) -> Result<()> {
    let file = File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file)?;
    let mut total = 0u64;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index)?;
        let entry_name = entry.name()?.into_owned();
        let Some(name) = Path::new(&entry_name)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            continue;
        };
        let Some((_, target)) = targets.iter().find(|(expected, _)| *expected == name) else {
            continue;
        };
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = File::create(target)?;
        copy_entry_limited(&mut entry, &mut out, &mut total)?;
        out.flush()?;
    }
    for (name, target) in targets {
        if !target.is_file() {
            bail!("{name} not found in archive");
        }
    }
    Ok(())
}

fn extract_tar_xz(archive: &Path, targets: &[(String, PathBuf)]) -> Result<()> {
    let file = File::open(archive)?;
    extract_tar(xz2::read::XzDecoder::new(file), targets)
}

fn extract_tar_gz(archive: &Path, targets: &[(String, PathBuf)]) -> Result<()> {
    let file = File::open(archive)?;
    extract_tar(flate2::read::GzDecoder::new(file), targets)
}

/// Copies one archive entry while counting the bytes actually produced, so a
/// forged header cannot bypass the extraction budget.
fn copy_entry_limited<R: Read>(reader: R, output: &mut File, total: &mut u64) -> Result<()> {
    let remaining = MAX_EXTRACTED_BYTES.saturating_sub(*total);
    let copied = std::io::copy(&mut reader.take(remaining.saturating_add(1)), output)?;
    if copied > remaining {
        bail!("archive expands beyond the {MAX_EXTRACTED_BYTES} byte limit");
    }
    *total += copied;
    Ok(())
}

fn extract_tar<R: Read>(reader: R, targets: &[(String, PathBuf)]) -> Result<()> {
    let mut tar = tar::Archive::new(reader);
    let mut found = vec![false; targets.len()];
    let mut total = 0u64;
    for entry in tar.entries()? {
        let entry = entry?;
        let path = entry.path()?.to_path_buf();
        let Some(name) = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            continue;
        };
        let Some((index, (_, target))) = targets
            .iter()
            .enumerate()
            .find(|(_, (expected, _))| *expected == name)
        else {
            continue;
        };
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = File::create(target)?;
        copy_entry_limited(entry, &mut out, &mut total)?;
        out.flush()?;
        found[index] = true;
    }
    for (index, (name, _)) in targets.iter().enumerate() {
        if !found[index] {
            bail!("{name} not found in archive");
        }
    }
    Ok(())
}

pub(crate) struct PlatformInfo {
    pub ytrust_suffix: &'static str,
    pub ffmpeg_asset_suffix: &'static str,
    pub node_suffix: &'static str,
}

pub(crate) fn platform_info() -> Result<PlatformInfo> {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Ok(PlatformInfo {
            ytrust_suffix: "-x86_64-pc-windows-msvc.zip",
            ffmpeg_asset_suffix: "win64-gpl.zip",
            node_suffix: "-win-x64.zip",
        })
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Ok(PlatformInfo {
            ytrust_suffix: "-x86_64-unknown-linux-gnu.tar.gz",
            ffmpeg_asset_suffix: "linux64-gpl.tar.xz",
            node_suffix: "-linux-x64.tar.gz",
        })
    } else {
        bail!("unsupported platform for managed dependencies")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_checksum_manifests() {
        let manifest = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789  ytrust-v1.1.1-x86_64-unknown-linux-gnu.tar.gz\n";
        assert_eq!(
            checksum_from_manifest(manifest, "ytrust-v1.1.1-x86_64-unknown-linux-gnu.tar.gz")
                .unwrap(),
            "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"
        );
    }

    #[test]
    fn finds_release_assets_by_suffix() {
        let release: Value = serde_json::from_str(
            r#"{
                "tag_name": "v1.1.1",
                "assets": [
                    {"name": "SHA256SUMS", "browser_download_url": "https://example.com/SHA256SUMS"},
                    {"name": "ytrust-v1.1.1-x86_64-unknown-linux-gnu.tar.gz", "browser_download_url": "https://example.com/linux.tar.gz"}
                ]
            }"#,
        )
        .unwrap();
        let (name, url) = release_asset(&release, "-x86_64-unknown-linux-gnu.tar.gz").unwrap();
        assert_eq!(name, "ytrust-v1.1.1-x86_64-unknown-linux-gnu.tar.gz");
        assert_eq!(url, "https://example.com/linux.tar.gz");
        assert_eq!(
            release_asset(&release, "SHA256SUMS").unwrap().0,
            "SHA256SUMS"
        );
    }

    #[test]
    fn parses_ytrust_release_versions() {
        let release: Value = serde_json::from_str(r#"{"tag_name":"v1.6.0"}"#).unwrap();
        assert_eq!(
            release_version(&release).unwrap(),
            Version::parse("1.6.0").unwrap()
        );
        let release: Value = serde_json::from_str(r#"{"tag_name":"2.0.0"}"#).unwrap();
        assert_eq!(
            release_version(&release).unwrap(),
            Version::parse("2.0.0").unwrap()
        );
    }

    #[test]
    fn accepts_only_supported_ytrust_releases() {
        assert!(!ytrust_version_supported("1.0.0"));
        assert!(!ytrust_version_supported("1.2.3"));
        assert!(!ytrust_version_supported("1.3.4"));
        assert!(!ytrust_version_supported("1.5.1"));
        assert!(ytrust_version_supported("1.6.0"));
        assert!(ytrust_version_supported("1.6.1"));
        assert!(!ytrust_version_supported("0.4.3"));
        assert!(!ytrust_version_supported("2.0.0"));
    }

    #[test]
    fn picks_newest_supported_ytrust_release() {
        let releases: Vec<Value> = serde_json::from_str(
            r#"[
                {"tag_name": "v2.0.0"},
                {"tag_name": "v1.6.0"},
                {"tag_name": "v1.7.2"},
                {"tag_name": "v1.5.0"}
            ]"#,
        )
        .unwrap();
        let picked = pick_supported_release(&releases).unwrap();
        assert_eq!(picked["tag_name"], "v1.7.2");

        let releases: Vec<Value> =
            serde_json::from_str(r#"[{"tag_name": "v2.0.0"}, {"tag_name": "v1.5.0"}]"#).unwrap();
        assert!(pick_supported_release(&releases).is_none());
    }

    #[test]
    fn rejects_unsafe_ffmpeg_archive_names() {
        assert!(safe_asset_name("../ffmpeg.zip").is_err());
        assert!(safe_asset_name("ffmpeg-master-latest-linux64-gpl.tar.xz").is_ok());
    }

    #[test]
    fn finds_node_asset() {
        let manifest = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789  node-v99.0.0-linux-x64.tar.gz\n";
        let (name, _) = asset_from_manifest(manifest, "-linux-x64.tar.gz").unwrap();
        assert_eq!(name, "node-v99.0.0-linux-x64.tar.gz");
    }

    #[test]
    fn extracts_gzip_node_archive() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("node-v99-linux-x64.tar.gz");
        let file = File::create(&archive).unwrap();
        let encoder = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
        let mut builder = tar::Builder::new(encoder);
        let data = b"node binary";
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        builder
            .append_data(&mut header, "node-v99/bin/node", &data[..])
            .unwrap();
        builder.into_inner().unwrap().finish().unwrap();

        let target = dir.path().join("node");
        extract_binaries(&archive, &[("node".to_owned(), target.clone())]).unwrap();
        assert!(target.is_file());
    }
}
