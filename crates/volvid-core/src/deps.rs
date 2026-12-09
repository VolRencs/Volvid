use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DependencySource {
    #[default]
    Missing,
    System,
    Managed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyInfo {
    pub key: String,
    pub name: String,
    pub path: String,
    pub version: String,
    pub source: DependencySource,
    pub required: bool,
    pub downloadable: bool,
    pub available: bool,
    /// Latest version reported by the upstream release channel.
    #[serde(default)]
    pub latest_version: String,
    /// Human-readable build identifier (used for rolling FFmpeg builds).
    #[serde(default)]
    pub latest_build: String,
    /// True when the installed build is older than the upstream one.
    #[serde(default)]
    pub update_available: bool,
    /// Unix timestamp of the last successful or attempted check.
    #[serde(default)]
    pub last_checked: u64,
    /// Non-fatal error from the latest-version check.
    #[serde(default)]
    pub check_error: String,
}

impl DependencyInfo {
    /// True when the installed dependency is present and not older than the
    /// latest known upstream release.
    pub fn up_to_date(&self) -> bool {
        self.available && !self.update_available
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserCookiesInfo {
    pub status: String,
    pub browser: String,
    pub profile_name: String,
    pub profile_arg: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct JSRuntimeInfo {
    pub status: String,
    pub name: String,
    pub path: String,
}

pub const STATUS_ACTIVE: &str = "active";
pub const STATUS_NO_PROFILE: &str = "browser found but no usable profile";
pub const STATUS_NOT_FOUND: &str = "not found";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckDepsResult {
    pub ytrust: DependencyInfo,
    pub ffmpeg: DependencyInfo,
    pub node: DependencyInfo,
    pub cookies: BrowserCookiesInfo,
    pub runtime: JSRuntimeInfo,
}

impl CheckDepsResult {
    pub fn dependencies(&self) -> [&DependencyInfo; 3] {
        [&self.ytrust, &self.ffmpeg, &self.node]
    }

    pub fn missing_required(&self) -> bool {
        self.dependencies()
            .into_iter()
            .any(|dep| dep.required && !dep.available)
    }
}
