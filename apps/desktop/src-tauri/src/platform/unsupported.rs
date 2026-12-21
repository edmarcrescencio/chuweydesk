//! Fallback for platforms that are not implemented yet. It lets the crate build (for
//! example in CI on Linux) and reports clearly that native features are unavailable.

use super::{DisplayInfo, DisplayProvider, SystemInfo, SystemInfoProvider};
use crate::error::{AppError, AppResult};

#[derive(Debug, Default, Clone, Copy)]
pub struct UnsupportedPlatform;

impl SystemInfoProvider for UnsupportedPlatform {
    fn system_info(&self) -> AppResult<SystemInfo> {
        Ok(SystemInfo {
            platform: std::env::consts::OS,
            os_version: "unknown".into(),
            os_name: std::env::consts::OS.into(),
            hostname: std::env::var("HOSTNAME").unwrap_or_else(|_| "unknown".into()),
            arch: std::env::consts::ARCH,
        })
    }
}

impl DisplayProvider for UnsupportedPlatform {
    fn displays(&self) -> AppResult<Vec<DisplayInfo>> {
        Err(AppError::Unsupported("display enumeration"))
    }
}
