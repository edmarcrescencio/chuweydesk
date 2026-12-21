//! Platform abstraction layer.
//!
//! Everything that touches the operating system sits behind these traits so other
//! platforms (macOS, Linux) can be added without touching session or UI code. The
//! Windows implementation lives in `windows.rs`.
//!
//! Implemented: system information, display enumeration, screen capture
//! (`capture_windows`, DXGI Desktop Duplication) and input injection (`input_windows`,
//! `SendInput`).

use serde::Serialize;

use crate::error::AppResult;

#[cfg(windows)]
pub mod audio_windows;
#[cfg(windows)]
pub mod capture_windows;
#[cfg(windows)]
pub mod encoder_mf;
#[cfg(windows)]
pub mod input_windows;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::{WindowsPlatform as NativePlatform, process_usage};

#[cfg(not(windows))]
mod unsupported;
#[cfg(not(windows))]
pub use self::unsupported::UnsupportedPlatform as NativePlatform;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    /// `windows`, `macos`, `linux`, matching the backend's `platform` column.
    pub platform: &'static str,
    /// e.g. `10.0.26100`.
    pub os_version: String,
    /// Marketing name derived from the build, e.g. `Windows 11`.
    pub os_name: String,
    pub hostname: String,
    pub arch: &'static str,
}

/// One monitor, in virtual-desktop physical pixels. Coordinates can be negative for
/// monitors left of / above the primary one; Phase 5 input mapping relies on this.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DisplayInfo {
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub is_primary: bool,
}

pub trait SystemInfoProvider {
    fn system_info(&self) -> AppResult<SystemInfo>;
}

pub trait DisplayProvider {
    fn displays(&self) -> AppResult<Vec<DisplayInfo>>;
}
