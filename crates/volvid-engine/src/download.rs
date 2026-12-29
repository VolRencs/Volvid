use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result, anyhow, bail};
use serde_json::Value;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use volvid_core::{
    CheckDepsResult, DlEventType, DlUpdate, DownloadMode, DownloadRequest, Locale, PlaylistEntry,
    parse_target,
};

use crate::args::{
    build_download_args, download_formats, format_label, playlist_output_template,
    single_output_template,
};
use crate::deps::ytrust_bin;
use crate::ffmpeg::{retag_audio_languages, transcode_video};
use crate::paths::{AppPaths, clean_abs};
use crate::process::{ProcessError, ProcessLine, run_lines_with_pid};
use crate::ytrust::{format_progress_speed, postprocess_label};

const SLOT_RESET_DELAY: Duration = Duration::from_millis(300);

pub async fn run_download(
    paths: Arc<AppPaths>,
    deps: CheckDepsResult,
    request: DownloadRequest,
    tx: mpsc::UnboundedSender<DlUpdate>,
    cancel: CancellationToken,
    encoders: Option<Arc<HashSet<String>>>,
) -> Result<()> {
    let request = normalize_request(request, &paths);
    validate_request(&request, &deps)?;
    let output_dir = prepare_dir(&request.output_dir)?;
    if request.uses_playlist() {
        run_playlist(paths, deps, request, output_dir, tx, cancel, encoders).await
    } else {
        run_single(paths, deps, request, output_dir, tx, cancel, encoders).await
    }
}

async fn run_single(
    paths: Arc<AppPaths>,
    deps: CheckDepsResult,
    request: DownloadRequest,
    output_dir: PathBuf,
    tx: mpsc::UnboundedSender<DlUpdate>,
    cancel: CancellationToken,
    encoders: Option<Arc<HashSet<String>>>,
) -> Result<()> {
    let url = request.target.download_url(request.force_single);
    send(
        &tx,
        DlUpdate {
            event_type: DlEventType::Start,
            slot: 0,
            text: volvid_i18n::strings(request.locale).downloading.to_owned(),
            ..DlUpdate::default()
        },
    );
    let result = run_one(
        paths,
        deps,
        &request,
        0,
        &url,
        &output_dir,
        &single_output_template(),
        None,
        &tx,
        &cancel,
        encoders.as_deref(),
    )
    .await;
    send(
        &tx,
        DlUpdate {
            event_type: DlEventType::Done,
            slot: 0,
            ok: result.is_ok(),
            err_text: result.as_ref().err().cloned().unwrap_or_default(),
            pct: 100.0,
            ..DlUpdate::default()
        },
    );
    result.map_err(|err| anyhow!("{err}"))
}

async fn run_playlist(
    paths: Arc<AppPaths>,
    deps: CheckDepsResult,
    request: DownloadRequest,
    output_dir: PathBuf,
    tx: mpsc::UnboundedSender<DlUpdate>,
    cancel: CancellationToken,
    encoders: Option<Arc<HashSet<String>>>,
) -> Result<()> {
    let entries = request.entries.clone();
    if entries.is_empty() {
        bail!("playlist entries are required");
    }
    let title = request
        .playlist_info
        .as_ref()
        .map(|info| info.title.as_str())
        .unwrap_or("playlist");
    let playlist_dir = playlist_output_dir(&output_dir, title);
    let workers = request.workers.clamp(1, 8).min(entries.len());
    let mut worker_request = request.clone();
    worker_request.entries.clear();
    worker_request.playlist_info = None;
    let (jobs_tx, jobs_rx) = mpsc::channel::<PlaylistEntry>(entries.len().max(1));
    let jobs_rx = Arc::new(tokio::sync::Mutex::new(jobs_rx));
    let mut tasks = Vec::new();
    for slot in 0..workers {
        let paths = paths.clone();
        let deps = deps.clone();
        let request = worker_request.clone();
        let tx = tx.clone();
        let cancel = cancel.clone();
        let jobs_rx = jobs_rx.clone();
        let playlist_dir = playlist_dir.clone();
        let encoders = encoders.clone();
        tasks.push(tokio::spawn(async move {
            loop {
                let entry = {
                    let mut rx = jobs_rx.lock().await;
                    match rx.recv().await {
                        Some(entry) => entry,
                        None => break,
                    }
                };
                if cancel.is_cancelled() {
                    break;
                }
                let result = run_playlist_entry(
                    paths.clone(),
                    deps.clone(),
                    request.clone(),
                    slot,
                    &playlist_dir,
                    entry,
                    &tx,
                    &cancel,
                    encoders.as_deref(),
                )
                .await;
                if let Err(err) = &result {
                    tracing::debug!(%err, "playlist entry failed");
                }
            }
        }));
    }
    for entry in entries {
        if cancel.is_cancelled() {
            break;
        }
        if jobs_tx.send(entry).await.is_err() {
            break;
        }
    }
    drop(jobs_tx);
    let mut worker_failed = false;
    for task in tasks {
        if let Err(err) = task.await {
            worker_failed = true;
            tracing::warn!(%err, "playlist worker stopped unexpectedly");
        }
    }
    if cancel.is_cancelled() {
        bail!("operation cancelled");
    }
    if worker_failed {
        bail!("playlist worker failed");
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn run_playlist_entry(
    paths: Arc<AppPaths>,
    deps: CheckDepsResult,
    request: DownloadRequest,
    slot: usize,
    output_dir: &Path,
    entry: PlaylistEntry,
    tx: &mpsc::UnboundedSender<DlUpdate>,
    cancel: &CancellationToken,
    encoders: Option<&HashSet<String>>,
) -> Result<(), String> {
    send(
        tx,
        DlUpdate {
            event_type: DlEventType::Start,
            slot,
            text: entry.title.clone(),
            ..DlUpdate::default()
        },
    );
    let template = playlist_output_template(&entry);
    let prefix = format!("{:03} - ", entry.index);
    let result = run_one(
        paths,
        deps,
        &request,
        slot,
        &entry.url,
        output_dir,
        &template,
        Some(&prefix),
        tx,
        cancel,
        encoders,
    )
    .await;
    send(
        tx,
        DlUpdate {
            event_type: DlEventType::Done,
            slot,
            ok: result.is_ok(),
            err_text: result.as_ref().err().cloned().unwrap_or_default(),
            pct: 100.0,
            ..DlUpdate::default()
        },
    );
    tokio::time::sleep(SLOT_RESET_DELAY).await;
    send(
        tx,
        DlUpdate {
            event_type: DlEventType::Reset,
            slot,
            ..DlUpdate::default()
        },
    );
    result
}

/// Tracks artifacts created by one ytrust run and removes them when the user
/// cancels. ytrust cleans ordinary errors itself, but a killed process cannot.
#[derive(Default)]
struct TrackedArtifacts {
    pid: Option<u32>,
    paths: Vec<PathBuf>,
}

struct PartialCleanup {
    dir: PathBuf,
    video_id: Option<String>,
    /// Playlist entries are prefixed with their index, which makes concurrent
    /// workers in the same directory distinguishable.
    prefix: Option<String>,
    started: SystemTime,
    cancel: CancellationToken,
    before: HashSet<PathBuf>,
    tracked: Arc<Mutex<TrackedArtifacts>>,
}

impl PartialCleanup {
    fn new(
        dir: &Path,
        url: &str,
        prefix: Option<String>,
        cancel: &CancellationToken,
        tracked: Arc<Mutex<TrackedArtifacts>>,
    ) -> Self {
        let video_id = parse_target(url)
            .ok()
            .map(|target| target.video_id)
            .filter(|id| !id.is_empty());
        let before = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .collect();
        Self {
            dir: dir.to_path_buf(),
            video_id,
            prefix,
            started: SystemTime::now(),
            cancel: cancel.clone(),
            before,
            tracked,
        }
    }

    fn is_preexisting(&self, path: &Path) -> bool {
        self.before.contains(path)
    }

    /// Removes artifacts produced by a failed attempt without touching files
    /// that already existed before the download started.
    fn cleanup_now(&mut self) {
        let (pid, tracked) = {
            let mut state = self
                .tracked
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let snapshot = (state.pid, state.paths.clone());
            state.paths.clear();
            snapshot
        };
        cleanup_partial_artifacts(
            &self.dir,
            self.video_id.as_deref(),
            self.prefix.as_deref(),
            self.started,
            pid,
            &self.before,
            &tracked,
        );
    }
}

impl Drop for PartialCleanup {
    fn drop(&mut self) {
        if self.cancel.is_cancelled() {
            self.cleanup_now();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn cleanup_partial_artifacts(
    dir: &Path,
    video_id: Option<&str>,
    prefix: Option<&str>,
    started: SystemTime,
    pid: Option<u32>,
    before: &HashSet<PathBuf>,
    tracked_paths: &[PathBuf],
) {
    let marker = video_id.map(|id| format!("[{id}]"));
    let cutoff = started
        .checked_sub(Duration::from_secs(2))
        .unwrap_or(started);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let tracked: HashSet<&Path> = tracked_paths.iter().map(PathBuf::as_path).collect();
    let mut removed = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if !entry
            .file_type()
            .map(|kind| kind.is_file())
            .unwrap_or(false)
        {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let exact = tracked.contains(path.as_path());
        let owned_by_pid = pid.is_some_and(|pid| {
            let marker = format!(".{pid}");
            (name.contains(&format!("{marker}.")) || name.ends_with(&marker))
                && is_cleanup_artifact(name, Some(pid))
        });
        let scoped = is_in_scope(name, marker.as_deref(), prefix) || owned_by_pid;
        if !exact && !scoped {
            continue;
        }
        if !exact && !is_cleanup_artifact(name, pid) {
            continue;
        }
        let fresh = std::fs::metadata(&path)
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| modified >= cutoff);
        // A file that existed before this run is only removed if ytrust
        // touched it during the run (an old .part being resumed), never if it
        // is user data.
        if before.contains(&path) && (!is_cleanup_artifact(name, pid) || !fresh) {
            continue;
        }
        if !exact && !fresh {
            continue;
        }
        if remove_with_retries(&path) {
            removed += 1;
        }
    }
    if removed > 0 {
        tracing::info!(
            removed,
            video_id = video_id.unwrap_or(""),
            dir = %dir.display(),
            "removed cancelled download artifacts"
        );
    }
}

fn is_in_scope(name: &str, marker: Option<&str>, prefix: Option<&str>) -> bool {
    if let Some(prefix) = prefix
        && (name.starts_with(prefix) || name.starts_with(&format!(".{prefix}")))
    {
        return true;
    }
    marker.is_some_and(|marker| name.contains(marker))
}

/// Recognizes the temporary files produced by ytrust 1.6 and by Volvid's
/// post-processing. The destination extension is part of the ytrust temp
/// name, so matching from the right is essential.
fn is_cleanup_artifact(name: &str, pid: Option<u32>) -> bool {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".part")
        || lower.ends_with(".part.state")
        || lower.ends_with(".part.lock")
        || lower.ends_with(".bak-volvid")
        || lower.contains(".part.state.tmp.")
        || lower.contains(".part.orphan-")
        || lower.contains(".part.state.orphan-")
    {
        return true;
    }
    if !name.starts_with('.') {
        return false;
    }
    if name.contains(".transcode-") || name.contains(".retag-") {
        return true;
    }
    match pid {
        Some(pid) => {
            let suffix = format!(".{pid}");
            name.contains(&format!("{suffix}.")) || name.ends_with(&suffix)
        }
        None => true,
    }
}

/// Removes artifacts left behind by a hard kill or crash. Only well-known
/// temporary names older than `max_age` are touched.
pub fn cleanup_stale_download_artifacts(dir: &Path, max_age: Duration) {
    fn scan(dir: &Path, cutoff: SystemTime, removed: &mut usize, depth: usize) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                // Playlists are one level deep.
                if depth < 1 {
                    scan(&path, cutoff, removed, depth + 1);
                }
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if !is_stale_artifact(&name) {
                continue;
            }
            let fresh = std::fs::metadata(&path)
                .and_then(|metadata| metadata.modified())
                .is_ok_and(|modified| modified >= cutoff);
            if fresh {
                continue;
            }
            if remove_with_retries(&path) {
                *removed += 1;
            }
        }
    }

    let cutoff = SystemTime::now()
        .checked_sub(max_age)
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let mut removed = 0;
    scan(dir, cutoff, &mut removed, 0);
    if removed > 0 {
        tracing::info!(removed, dir = %dir.display(), "removed stale download artifacts");
    }
}

fn is_stale_artifact(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".part")
        || lower.ends_with(".part.state")
        || lower.ends_with(".part.lock")
        || lower.ends_with(".bak-volvid")
        || lower.contains(".part.orphan-")
        || lower.contains(".part.state.orphan-")
        || lower.contains(".transcode-")
        || lower.contains(".retag-")
        || (name.starts_with('.')
            && [
                ".video.",
                ".audio.",
                ".source.",
                ".merge.",
                ".download.",
                ".embed.",
                ".remux.",
                ".backup.",
            ]
            .iter()
            .any(|kind| lower.contains(kind)))
}

fn remove_with_retries(path: &Path) -> bool {
    for attempt in 0..5 {
        match std::fs::remove_file(path) {
            Ok(()) => return true,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return true,
            Err(err) if attempt < 4 => {
                tracing::debug!(
                    error = %err,
                    path = %path.display(),
                    "waiting for a cancelled download artifact to unlock"
                );
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(err) => {
                tracing::warn!(
                    error = %err,
                    path = %path.display(),
                    "could not remove a cancelled download artifact"
                );
                return false;
            }
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
async fn run_one(
    paths: Arc<AppPaths>,
    deps: CheckDepsResult,
    request: &DownloadRequest,
    slot: usize,
    url: &str,
    output_dir: &Path,
    output_template: &str,
    scope_prefix: Option<&str>,
    tx: &mpsc::UnboundedSender<DlUpdate>,
    cancel: &CancellationToken,
    encoders: Option<&HashSet<String>>,
) -> Result<(), String> {
    let (mut formats, labels) = download_formats(request);
    if formats.is_empty() {
        formats.push(String::new());
    }
    let tracked = Arc::new(Mutex::new(TrackedArtifacts::default()));
    let mut partial_cleanup = PartialCleanup::new(
        output_dir,
        url,
        scope_prefix.map(str::to_owned),
        cancel,
        tracked.clone(),
    );
    let mut progress = ProgressState {
        tracked: tracked.clone(),
        output_root: Some(output_dir.to_path_buf()),
        ..ProgressState::default()
    };
    let mut last_result: Result<(), String> = Err("download failed".to_owned());
    for (index, format) in formats.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(volvid_i18n::strings(request.locale)
                .operation_cancelled
                .to_owned());
        }
        if request.profile.mode == DownloadMode::Video && index > 0 {
            let label = format_label(format, &labels, index);
            let text = volvid_i18n::strings(request.locale)
                .fallback_format
                .replace("%d", &index.to_string())
                .replace("%s", &label);
            send(
                tx,
                DlUpdate {
                    event_type: DlEventType::Fallback,
                    slot,
                    text,
                    ..DlUpdate::default()
                },
            );
        }
        progress.output_path.clear();
        progress.error_text.clear();
        progress.extra_files.clear();
        progress.done_files.clear();
        let args = build_download_args(
            request,
            &deps,
            url,
            output_dir,
            output_template,
            format,
            &["--no-playlist".to_owned()],
        );
        let Some(ytrust) = ytrust_bin(&deps) else {
            return Err("ytrust is required".to_owned());
        };
        let result = run_ytrust_download(
            ytrust,
            &args,
            slot,
            request.locale,
            tx,
            cancel,
            &mut progress,
        )
        .await;
        if let Err(err) = result {
            last_result = Err(err.to_string());
            partial_cleanup.cleanup_now();
            continue;
        }
        if request.profile.mode == DownloadMode::Audio {
            let requested = request
                .profile
                .audio_langs
                .iter()
                .filter(|lang| !lang.trim().is_empty())
                .count();
            let produced = progress
                .done_files
                .iter()
                .filter(|file| file.kind == "audio")
                .count();
            if requested > 1 && produced < requested {
                let message = volvid_i18n::strings(request.locale)
                    .audio_tracks_missing
                    .replacen("%d", &produced.to_string(), 1)
                    .replacen("%d", &requested.to_string(), 1);
                partial_cleanup.cleanup_now();
                return Err(message);
            }
            if let Some(first) = progress.done_files.iter().find(|file| file.kind == "audio") {
                progress.output_path = first.path.clone();
            }
        }
        let mut output_path = progress.output_path.clone();
        if output_path.as_os_str().is_empty() {
            last_result = Err("downloaded file path is unknown".to_owned());
            partial_cleanup.cleanup_now();
            continue;
        }
        if !output_path.is_file() {
            last_result = Err(format!(
                "downloaded file is missing: {}",
                output_path.display()
            ));
            partial_cleanup.cleanup_now();
            continue;
        }
        track_path(&progress, &output_path);
        if request.profile.needs_video_transcode() {
            send(
                tx,
                DlUpdate {
                    event_type: DlEventType::Proc,
                    slot,
                    text: volvid_i18n::strings(request.locale).transcoding.to_owned(),
                    ..DlUpdate::default()
                },
            );
        }
        match transcode_video(
            &paths,
            &deps,
            &request.profile,
            &output_path,
            encoders,
            Some(cancel.clone()),
        )
        .await
        {
            Ok(Some(final_path)) => {
                output_path = final_path;
                track_path(&progress, &output_path);
            }
            Ok(None) => {}
            Err(err) => {
                last_result = Err(err.to_string());
                partial_cleanup.cleanup_now();
                continue;
            }
        }
        if request.profile.wants_subtitles() {
            let embedded = !request.profile.video_container.eq_ignore_ascii_case("webm");
            if embedded {
                // Only remove sidecars created by this run. A pre-existing
                // user subtitle must survive even when ytrust reports it.
                for sidecar in progress.extra_files.clone() {
                    if !partial_cleanup.is_preexisting(&sidecar) {
                        let _ = std::fs::remove_file(&sidecar);
                    }
                }
            }
        }
        if request.profile.mode == DownloadMode::Video && !request.profile.audio_langs.is_empty() {
            send(
                tx,
                DlUpdate {
                    event_type: DlEventType::Proc,
                    slot,
                    text: volvid_i18n::strings(request.locale).retagging.to_owned(),
                    ..DlUpdate::default()
                },
            );
        }
        if request.profile.mode == DownloadMode::Video
            && !request.profile.audio_langs.is_empty()
            && let Err(err) = retag_audio_languages(
                &paths,
                &deps,
                &output_path,
                &request.profile.audio_langs,
                Some(cancel.clone()),
            )
            .await
        {
            if cancel.is_cancelled() {
                return Err(volvid_i18n::strings(request.locale)
                    .operation_cancelled
                    .to_owned());
            }
            tracing::warn!(%err, "could not retag audio languages");
        }
        if cancel.is_cancelled() {
            return Err(volvid_i18n::strings(request.locale)
                .operation_cancelled
                .to_owned());
        }
        return Ok(());
    }
    if last_result.is_err() {
        partial_cleanup.cleanup_now();
    }
    last_result
}

#[derive(Clone, Debug, Default)]
struct DoneFile {
    path: PathBuf,
    kind: String,
}

#[derive(Default)]
struct ProgressState {
    output_path: PathBuf,
    error_text: String,
    extra_files: Vec<PathBuf>,
    done_files: Vec<DoneFile>,
    tracked: Arc<Mutex<TrackedArtifacts>>,
    output_root: Option<PathBuf>,
}

impl ProgressState {
    /// Accepts only paths inside the job's output directory. Paths come from
    /// an external process and are later used for cleanup, so they must never
    /// point outside the folder the user selected.
    fn resolve_reported_path(&self, raw: &str) -> Option<PathBuf> {
        let raw_path = Path::new(raw);
        if raw_path.as_os_str().is_empty() {
            return None;
        }
        let candidate = match (&self.output_root, raw_path.is_absolute()) {
            (Some(root), false) => root.join(raw_path),
            _ => raw_path.to_path_buf(),
        };
        let candidate = normalize_lexically(&clean_abs(candidate));
        if let Some(root) = &self.output_root
            && !candidate.starts_with(normalize_lexically(&clean_abs(root.clone())))
        {
            tracing::warn!(
                path = %candidate.display(),
                root = %root.display(),
                "ignored a download file reported outside the output directory"
            );
            return None;
        }
        Some(candidate)
    }
}

async fn run_ytrust_download(
    bin: &str,
    args: &[String],
    slot: usize,
    locale: Locale,
    tx: &mpsc::UnboundedSender<DlUpdate>,
    cancel: &CancellationToken,
    progress: &mut ProgressState,
) -> Result<()> {
    let tracked = progress.tracked.clone();
    let status = run_lines_with_pid(
        bin,
        args,
        None,
        Some(cancel.clone()),
        move |pid| {
            let mut state = tracked
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.pid = Some(pid);
        },
        |line| handle_line(line, slot, locale, tx, progress),
    )
    .await
    .map_err(ProcessError::into_anyhow)?;
    if !status.success() {
        let message = if progress.error_text.is_empty() {
            format!("ytrust exited with status {status}")
        } else {
            progress.error_text.clone()
        };
        bail!("{message}");
    }
    Ok(())
}

fn track_path(progress: &ProgressState, path: &Path) {
    if path.as_os_str().is_empty() {
        return;
    }
    let mut tracked = progress
        .tracked
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if !tracked.paths.iter().any(|existing| existing == path) {
        tracked.paths.push(path.to_path_buf());
    }
}

fn handle_line(
    line: ProcessLine,
    slot: usize,
    locale: Locale,
    tx: &mpsc::UnboundedSender<DlUpdate>,
    progress: &mut ProgressState,
) {
    if !line.stdout {
        let lower = line.text.to_ascii_lowercase();
        if lower.starts_with("error:") && progress.error_text.is_empty() {
            progress.error_text = line.text[6..].trim().to_owned();
        }
        return;
    }
    let Ok(value) = serde_json::from_str::<Value>(&line.text) else {
        return;
    };
    match value.get("event").and_then(Value::as_str) {
        Some("start") => {
            let title = value
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if !title.is_empty() {
                send(
                    tx,
                    DlUpdate {
                        event_type: DlEventType::Start,
                        slot,
                        text: title.to_owned(),
                        ..DlUpdate::default()
                    },
                );
            }
        }
        Some("progress") => {
            let done_b = event_i64(&value, "downloaded_bytes");
            let mut total_b = event_i64(&value, "total_bytes");
            if total_b <= 0 {
                total_b = event_i64(&value, "total_bytes_estimate");
            }
            let speed = value
                .get("speed_bps")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let mut pct = value.get("percent").and_then(Value::as_f64).unwrap_or(0.0);
            if pct <= 0.0 && total_b > 0 && done_b > 0 {
                pct = done_b as f64 / total_b as f64 * 100.0;
            }
            let phase = value
                .get("phase")
                .and_then(Value::as_str)
                .map(|phase| postprocess_label(phase, locale))
                .unwrap_or_default();
            send(
                tx,
                DlUpdate {
                    event_type: DlEventType::Progress,
                    slot,
                    text: phase,
                    pct: pct.clamp(0.0, 100.0),
                    done_b,
                    total_b,
                    speed: format_progress_speed(speed, locale),
                    speed_bps: speed.max(0.0) as i64,
                    eta_secs: event_i64(&value, "eta_seconds"),
                    ..DlUpdate::default()
                },
            );
        }
        Some("postprocess") => {
            let status = value.get("status").and_then(Value::as_str).unwrap_or("");
            let name = value
                .get("processor")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if matches!(status, "started" | "progress" | "finished" | "failed") {
                send(
                    tx,
                    DlUpdate {
                        event_type: DlEventType::Proc,
                        slot,
                        text: postprocess_label(name, locale),
                        pct: value.get("percent").and_then(Value::as_f64).unwrap_or(0.0),
                        ..DlUpdate::default()
                    },
                );
            }
        }
        Some("file") => {
            let Some(raw_path) = value.get("path").and_then(Value::as_str) else {
                return;
            };
            let Some(path) = progress.resolve_reported_path(raw_path) else {
                return;
            };
            match value.get("kind").and_then(Value::as_str) {
                Some("subtitle") => {
                    progress.extra_files.push(path.clone());
                    track_path(progress, &path);
                }
                Some("thumbnail") => {
                    progress.output_path = path.clone();
                    track_path(progress, &path);
                }
                _ => {}
            }
        }
        Some("done") => {
            let Some(raw_path) = value.get("filepath").and_then(Value::as_str) else {
                return;
            };
            let Some(path) = progress.resolve_reported_path(raw_path) else {
                return;
            };
            let kind = value
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let skipped = value
                .get("skipped")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let simulated = value
                .get("simulated")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if !simulated {
                progress.done_files.push(DoneFile {
                    path: path.clone(),
                    kind,
                });
                if !skipped {
                    track_path(progress, &path);
                }
                progress.output_path = path;
            }
        }
        Some("error") => {
            if progress.error_text.is_empty()
                && let Some(message) = value.get("message").and_then(Value::as_str)
            {
                progress.error_text = message.to_owned();
            }
        }
        _ => {}
    }
}

/// Resolves `.` and `..` without touching the filesystem. `std::path::absolute`
/// keeps `..` segments, which would let a reported path escape a prefix check.
fn normalize_lexically(path: &Path) -> PathBuf {
    use std::path::Component;

    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

fn event_i64(value: &Value, key: &str) -> i64 {
    value.get(key).and_then(Value::as_i64).unwrap_or(0)
}

fn send(tx: &mpsc::UnboundedSender<DlUpdate>, update: DlUpdate) {
    let _ = tx.send(update);
}

fn prepare_dir(path: &str) -> Result<PathBuf> {
    let path = clean_abs(path);
    if path.as_os_str().is_empty() {
        bail!("directory path is empty");
    }
    std::fs::create_dir_all(&path).with_context(|| format!("create {}", path.display()))?;
    Ok(path)
}

fn playlist_output_dir(output_dir: &Path, title: &str) -> PathBuf {
    for name in [volvid_core::sanitize_dirname(title), "playlist".to_owned()] {
        let dir = output_dir.join(name);
        if std::fs::create_dir_all(&dir).is_ok() {
            return dir;
        }
    }
    output_dir.to_path_buf()
}

pub fn validate_request(request: &DownloadRequest, deps: &CheckDepsResult) -> Result<()> {
    if request.target.kind == volvid_core::TargetKind::Unknown
        || request.target.canonical_url.is_empty()
    {
        bail!("download target is required");
    }
    if request.playlist_info.is_some() && !request.force_single && request.entries.is_empty() {
        bail!("playlist entries are required");
    }
    if request.uses_playlist() && request.fragment.is_some() {
        bail!("trimming is unavailable for playlists");
    }
    if !deps.ytrust.available {
        bail!("ytrust is required");
    }
    if !deps.ytrust.version.is_empty()
        && !crate::deps::ytrust_version_supported(&deps.ytrust.version)
    {
        bail!(
            "ytrust {} or newer is required",
            crate::deps::YTRUST_MIN_VERSION
        );
    }
    if let Some(fragment) = &request.fragment {
        if !fragment.is_valid() {
            bail!("invalid download fragment");
        }
        volvid_core::validate_fragment_duration(fragment, request.media_duration)
            .map_err(|err| anyhow!(err))?;
    }
    if request.profile.needs_ffmpeg(request.fragment.as_ref()) && !deps.ffmpeg.available {
        bail!("ffmpeg is required for this download");
    }
    Ok(())
}

pub fn normalize_request(mut request: DownloadRequest, paths: &AppPaths) -> DownloadRequest {
    if request.profile.mode == DownloadMode::Video && request.profile.video_fmt_chain.is_empty() {
        request.profile.video_fmt_chain = vec![volvid_core::BEST_VIDEO_FORMAT.to_owned()];
    }
    if request.output_dir.trim().is_empty() {
        request.output_dir = paths.downloads_dir.to_string_lossy().into_owned();
    }
    request.workers = request.workers.max(1);
    request
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_phase_progress_and_postprocess_percent() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut progress = ProgressState::default();
        let progress_event = serde_json::json!({
            "v": 1,
            "event": "progress",
            "downloaded_bytes": 10,
            "total_bytes": 100,
            "percent": 25.0,
            "eta_seconds": 42,
            "phase": "merge",
            "phase_percent": 25.0
        });
        handle_line(
            ProcessLine {
                stdout: true,
                text: progress_event.to_string(),
            },
            0,
            Locale::En,
            &tx,
            &mut progress,
        );
        let update = rx.try_recv().unwrap();
        assert_eq!(update.event_type, DlEventType::Progress);
        assert_eq!(update.eta_secs, 42);
        assert_eq!(update.text, "Merging video and audio");

        let postprocess = serde_json::json!({
            "v": 1,
            "event": "postprocess",
            "processor": "audio",
            "status": "progress",
            "percent": 60.0
        });
        handle_line(
            ProcessLine {
                stdout: true,
                text: postprocess.to_string(),
            },
            0,
            Locale::En,
            &tx,
            &mut progress,
        );
        let update = rx.try_recv().unwrap();
        assert_eq!(update.event_type, DlEventType::Proc);
        assert!((update.pct - 60.0).abs() < f64::EPSILON);
    }

    #[test]
    fn normalizes_workers_and_output() {
        let paths = crate::AppPaths::detect();
        let request = DownloadRequest {
            workers: 0,
            ..DownloadRequest::default()
        };
        let normalized = normalize_request(request, &paths);
        assert_eq!(normalized.workers, 1);
        assert!(!normalized.output_dir.is_empty());
    }

    #[test]
    fn parses_progress_lines() {
        let progress = ProgressState::default();
        assert!(progress.output_path.as_os_str().is_empty());
    }

    #[test]
    fn parses_ytrust_progress_events() {
        let dir = tempfile::tempdir().unwrap();
        let subtitle = dir.path().join("video.en.srt");
        let video = dir.path().join("video.mp4");
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut progress = ProgressState::default();
        let start = serde_json::json!({
            "v": 1,
            "event": "start",
            "title": "Test video",
            "total_bytes": 100
        });
        handle_line(
            ProcessLine {
                stdout: true,
                text: start.to_string(),
            },
            0,
            Locale::En,
            &tx,
            &mut progress,
        );
        let update = rx.try_recv().unwrap();
        assert_eq!(update.event_type, DlEventType::Start);
        assert_eq!(update.text, "Test video");

        let progress_event = serde_json::json!({
            "v": 1,
            "event": "progress",
            "downloaded_bytes": 50,
            "total_bytes": 100,
            "percent": 50.0,
            "speed_bps": 1024.0
        });
        handle_line(
            ProcessLine {
                stdout: true,
                text: progress_event.to_string(),
            },
            0,
            Locale::En,
            &tx,
            &mut progress,
        );
        let update = rx.try_recv().unwrap();
        assert_eq!(update.event_type, DlEventType::Progress);
        assert_eq!(update.done_b, 50);
        assert_eq!(update.total_b, 100);
        assert!((update.pct - 50.0).abs() < f64::EPSILON);
        assert_eq!(update.speed_bps, 1024);

        let file = serde_json::json!({
            "v": 1,
            "event": "file",
            "kind": "subtitle",
            "path": subtitle.to_string_lossy()
        });
        handle_line(
            ProcessLine {
                stdout: true,
                text: file.to_string(),
            },
            0,
            Locale::En,
            &tx,
            &mut progress,
        );
        assert_eq!(progress.extra_files, vec![subtitle]);

        let done = serde_json::json!({
            "v": 1,
            "event": "done",
            "filepath": video.to_string_lossy(),
            "kind": "video"
        });
        handle_line(
            ProcessLine {
                stdout: true,
                text: done.to_string(),
            },
            0,
            Locale::En,
            &tx,
            &mut progress,
        );
        assert_eq!(progress.output_path, video);

        let error = serde_json::json!({
            "v": 1,
            "event": "error",
            "message": "HTTP: error sending request"
        });
        handle_line(
            ProcessLine {
                stdout: true,
                text: error.to_string(),
            },
            0,
            Locale::En,
            &tx,
            &mut progress,
        );
        assert_eq!(progress.error_text, "HTTP: error sending request");
    }

    #[test]
    fn identifies_real_ytrust_artifacts() {
        let pid = Some(1234);
        for name in [
            "Video [id].mp4.1234.part",
            ".Video [id].mp4.137.999.video.part",
            ".Video [id].mp4.137.999.video.part.state",
            ".Video [id].mp4.137.999.video.part.state.tmp.1234",
            ".Video [id].mp4.137.999.video.part.orphan-123-1234",
            ".Video [id].mp4.merge.1234.mp4",
            ".Video [id].mp4.audio.1234.mp3",
            ".Video [id].mp4.video.137.1234.mp4",
            ".Video [id].mp4.audio.140.1.1234.m4a",
            ".Video [id].mp4.download.1234.mp4",
            ".Video [id].mp4.transcode-Ab12.mp4",
            "Video [id].mp4.bak-volvid",
        ] {
            assert!(
                is_cleanup_artifact(name, pid),
                "{name} should be an artifact"
            );
        }
        for name in [
            "Video [id].mp4",
            "Video [id].en.mp3",
            "Video [id].en.srt",
            ".Video [id].mp4.unknown.9999.mp4",
        ] {
            assert!(!is_cleanup_artifact(name, pid), "{name} should be kept");
        }
    }

    #[test]
    fn cleans_only_cancelled_video_artifacts() {
        let dir = tempfile::tempdir().unwrap();
        let video_id = "dQw4w9WgXcQ";
        let other_id = "aaaaaaaaaaa";
        let removed = [
            format!("Video [{video_id}].mp4.1234.part"),
            format!(".Video [{video_id}].137.999.video.part"),
            format!(".Video [{video_id}].mp4.merge.1234.mp4"),
            format!(".Video [{video_id}].mp4.audio.1234.mp3"),
            format!(".Video [{video_id}].mp4.video.137.1234.mp4"),
            format!(".Video [{video_id}].mp4.download.1234.mp4"),
        ];
        let kept = [
            format!("Other [{other_id}].mp4.9999.part"),
            format!("Video [{video_id}].mp4"),
            ".unrelated.merge.9999.mp4".to_owned(),
        ];
        for name in removed.iter().chain(kept.iter()) {
            std::fs::write(dir.path().join(name), b"data").unwrap();
        }

        let tracked = vec![dir.path().join(format!("Video [{video_id}].en.mp3"))];
        std::fs::write(&tracked[0], b"data").unwrap();
        cleanup_partial_artifacts(
            dir.path(),
            Some(video_id),
            None,
            SystemTime::now() - Duration::from_secs(1),
            Some(1234),
            &HashSet::new(),
            &tracked,
        );

        for name in &removed {
            assert!(!dir.path().join(name).exists(), "{name} should be removed");
        }
        for name in &kept {
            assert!(dir.path().join(name).exists(), "{name} should be kept");
        }
        assert!(
            !tracked[0].exists(),
            "tracked audio output should be removed"
        );
    }

    #[test]
    fn cleanup_protects_preexisting_files() {
        let dir = tempfile::tempdir().unwrap();
        let preexisting = dir.path().join("Video [id].en.mp3");
        std::fs::write(&preexisting, b"user data").unwrap();
        let before = HashSet::from([preexisting.clone()]);
        cleanup_partial_artifacts(
            dir.path(),
            Some("id"),
            None,
            SystemTime::now() - Duration::from_secs(1),
            Some(1234),
            &before,
            std::slice::from_ref(&preexisting),
        );
        assert!(preexisting.exists());
    }

    #[test]
    fn ignores_reported_files_outside_output_root() {
        let dir = tempfile::tempdir().unwrap();
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut progress = ProgressState {
            output_root: Some(dir.path().to_path_buf()),
            ..ProgressState::default()
        };
        let inside = dir.path().join("video.en.srt");
        let outside = dir.path().join("..").join("escape.srt");
        for path in [&inside, &outside] {
            handle_line(
                ProcessLine {
                    stdout: true,
                    text: serde_json::json!({
                        "event": "file",
                        "kind": "subtitle",
                        "path": path.to_string_lossy(),
                    })
                    .to_string(),
                },
                0,
                Locale::En,
                &tx,
                &mut progress,
            );
        }
        assert_eq!(progress.extra_files, vec![inside]);
    }

    #[test]
    fn failed_attempt_cleanup_removes_new_artifacts_but_keeps_preexisting_files() {
        let dir = tempfile::tempdir().unwrap();
        let preexisting = dir.path().join("Video [id].mp4");
        std::fs::write(&preexisting, b"user data").unwrap();
        let cancel = CancellationToken::new();
        let tracked = Arc::new(Mutex::new(TrackedArtifacts::default()));
        let mut guard = PartialCleanup::new(
            dir.path(),
            "https://youtu.be/id",
            None,
            &cancel,
            tracked.clone(),
        );
        let part = dir.path().join("Video [id].mp4.1234.part");
        let output = dir.path().join("Video [id].en.mp3");
        std::fs::write(&part, b"partial").unwrap();
        std::fs::write(&output, b"new output").unwrap();
        tracked.lock().unwrap().paths.push(output.clone());
        guard.cleanup_now();
        assert!(!part.exists());
        assert!(!output.exists());
        assert!(preexisting.exists());
    }

    #[test]
    fn cleanup_guard_removes_artifacts_only_after_cancellation() {
        let dir = tempfile::tempdir().unwrap();
        let cancelled_part = dir.path().join("Video [dQw4w9WgXcQ].mp4.1234.part");
        let tracked = Arc::new(Mutex::new(TrackedArtifacts::default()));

        let not_cancelled = CancellationToken::new();
        {
            let _guard = PartialCleanup::new(
                dir.path(),
                "https://youtu.be/dQw4w9WgXcQ",
                None,
                &not_cancelled,
                tracked.clone(),
            );
            std::fs::write(&cancelled_part, b"data").unwrap();
        }
        assert!(cancelled_part.exists());

        std::fs::remove_file(&cancelled_part).unwrap();
        let cancel = CancellationToken::new();
        cancel.cancel();
        let tracked = Arc::new(Mutex::new(TrackedArtifacts::default()));
        {
            let _guard = PartialCleanup::new(
                dir.path(),
                "https://youtu.be/dQw4w9WgXcQ",
                None,
                &cancel,
                tracked,
            );
            std::fs::write(&cancelled_part, b"data").unwrap();
        }
        assert!(!cancelled_part.exists());
    }
}
