# Changelog

## 8.3.0

### Changed

- Updated Rust to 1.101.0 and refreshed every direct and transitive Cargo
  dependency, including GPUI 0.3. Removed the obsolete vendored `xattr` and
  `proc-macro-error2` patches and the direct `smallvec` dependency.
- Reworked the interface: a unified design system and icon set, a two-colour
  VOLVID wordmark in the sidebar, redesigned home, configuration, playlist,
  queue, history and settings pages, refreshed modals and toasts, and proper
  disabled states.
- The queue now exposes separate Pause all and Resume all actions and groups
  active and finished jobs.
- Clearing history asks for confirmation, and "Select all" in a filtered
  playlist only selects visible entries.
- Transcoding and audio-language retagging show their phase in the queue.
- Polished UI alignment: dialog close buttons sit in the top-right corner,
  form controls share a consistent height, page header actions wrap cleanly,
  and settings update actions align with the version row.

### Fixed

- Updates are rejected unless the manifest or API provides both a size and a
  SHA-256 checksum, and download URLs must match the advertised release tag.
- Restarting after an update no longer blocks the UI thread while the new
  process starts.
- Clearing finished jobs now removes cancelled jobs once their cleanup task
  has stopped.
- A successful backend result during a pause/resume race is no longer
  discarded and re-downloaded.
- Dependency detection uses the injected application paths, and installing
  ytrust picks the newest supported 1.x release instead of falling back to
  the minimum version when the latest release is an unsupported major.
- FFmpeg archives are validated before extraction, and archive extraction
  counts actual written bytes rather than trusting archive headers.
- Failed download attempts clean up their own artifacts while preserving
  pre-existing files; paths reported by ytrust are restricted to the job's
  output directory.
- IME composition keeps its caret and selection inside the composed text.
- `hh:mm:ss` timestamps reject minute values above 59, and YouTube
  `/embed/` and `/v/` links are recognized.
- Switching language clears stale localized messages and regenerates queue
  job details in the selected language.
- Playlist quality scanning reuses the first video's probe instead of
  fetching it twice.

## 8.2.0

### Changed

- Updated Rust to 1.100.1 and refreshed all direct Cargo dependencies.
- Requires **ytrust 1.6.0** or newer in the 1.x series and **Node.js 26+**.
- Removed the obsolete ytrust muxed-fallback event; Volvid's own quality
  fallback remains.
- The dependency manager now shows installed and latest available versions and
  skips re-downloading dependencies that are already current.
- Managed FFmpeg installs are verified against the upstream SHA-256 and record
  their build for update checks.

### Fixed

- Cancelling a download now removes ytrust 1.6 parallel state, intermediate
  streams, merge/remux/audio temps, sidecar files and multi-language audio
  outputs. Pre-existing user files are preserved.
- Audio mode reports an error instead of silently succeeding when fewer
  requested language files were produced.
- Multi-language video no longer falls back to a single muxed audio stream.
- A cancelled job can no longer race a newly started job and delete its files.
- Shutdown waits for download cleanup before exiting.
- Update installation uses an exclusive lock, revalidates the target version,
  and replaces the executable atomically on Unix.
- Update manifests require both a size and a SHA-256 checksum.
- Browser cookie detection accepts root-level `Cookies` and custom profile
  directory names.
- Modal overlays block mouse input to the page underneath.
- Pausing or cancelling near completion no longer loses the completed job or
  its history entry.
- Playlist size estimates are no longer multiplied twice.
- Audio/thumbnail downloads are not blocked by an unnecessary quality scan.
- Configuration and history writes are ordered so older snapshots cannot
  overwrite newer ones.

## 8.1.5

### Fixed

- Thumbnails and previews render with correct colors instead of having their
  red and blue channels swapped.
- The playlist scrollbar no longer overlaps video durations.
- Double-clicking the download URL selects the whole link, and triple-clicking
  selects all text, matching common browser behavior.

## 8.1.4

### Added

- Downloads use four parallel range connections per file through
  `ytrust --concurrent-fragments 4`, speeding up direct HTTP video and audio
  downloads.

### Changed

- Requires **ytrust 1.3.0** or newer in the 1.x series. ytrust 1.2 adds the
  `tv_samsung` client and 1.3 adds parallel range downloads.
- Automatic ytrust installation falls back to the required `v1.3.0` release
  tag if GitHub's "latest" pointer has not caught up yet.

### Fixed

- Cancelling a download now removes its leftover `.part` files and ytrust
  temporary files from the output folder.

## 8.1.3

### Added

- Update manifest (`latest.json`) published with every release, containing
  per-platform downloads, sizes and SHA-256 checksums.
- `--version` and `--update-check [--json]` diagnostics.
- Periodic update checks with retry backoff, visible check errors and a
  downloadable-update progress dialog with cancellation.
- Integrity checks and a health check before an update is installed.

### Changed

- Releases are built and published atomically from version tags; the GitHub
  API is only a fallback for older releases.
- Update checks prefer `releases/latest/download/latest.json`, avoiding the
  GitHub API rate limit and the gap while release assets are uploading.
- The updater uses a verified staging file and an atomic swap with rollback
  instead of `self-replace`.
- Restarting after an update now exits the old process deterministically.
- Updated all direct dependencies to their latest stable releases.

### Fixed

- Updates no longer appear missing when a release is published before its
  assets finish uploading.
- Corrupted or truncated update downloads are rejected instead of replacing
  the working executable.
- Read-only installation folders now produce an actionable error.
- Stale update files are cleaned up on startup.

## 8.1.2

### Changed

- Requires **ytrust 1.1.2** or newer in the 1.x series. ytrust now retries
  cold CDN `403`s before falling back to a muxed stream, so separate
  video/audio downloads stay at the requested quality.
- The fallback notification now says that YouTube's CDN rejected the stream
  instead of claiming that YouTube blocked separate streams.

## 8.1.1

### Fixed

- Linux release builds install `libxkbcommon-x11-dev`. GPUI links
  `libxkbcommon-x11` even in the Wayland-only build, so the previous CI runner
  failed at the linker step.

## 8.1.0

Volvid 8.1 is the first release built on the rewritten Rust/GPUI codebase from
the `Dev` branch.

### Added

- GPUI desktop application with dark/light themes and embedded SVG assets.
- Full ytrust integration: probing, quality scan, playlists, search, downloads,
  thumbnails, subtitles, dubbed audio tracks and fragments.
- Download queue with pause/resume/cancel, ETA, playlist workers and history.
- Fragment editor with URL timestamps and custom ranges.
- Dependency manager for managed ytrust, ffmpeg and Node.js.
- Browser cookie detection and JS runtime checks for YouTube challenges.
- English and Russian interface, switchable without restarting.
- In-app update check, restart flow and global update badge.
- Live engine checks: `search`, `formats`, `install` and `cancel` examples.

### Changed

- Requires **ytrust 1.1.1** or newer in the 1.x series.
- Linux builds are Wayland-only; the X11 backend is no longer compiled.
- Release assets are embedded, so the binary no longer depends on the build tree.
- Downloads rely on ytrust's native muxed fallback when YouTube rejects adaptive
  streams, and show the fallback state in the queue.

### Fixed

- Visible URL, playlist range, quality, track, thumbnail and dependency errors.
- Queue actions, playlist counts, history metadata, modal focus and text input
  behaviour.
- FFmpeg version parsing for nightly/static builds.
- Wayland/Vulkan build dependencies in CI.
