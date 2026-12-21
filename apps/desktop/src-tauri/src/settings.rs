//! User preferences, persisted as JSON in the app config directory.
//!
//! Updates are partial (`SettingsPatch`) and validated before they are written.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::{Deserialize, Serialize};

use crate::{
    error::{AppError, AppResult},
    identity::write_atomic,
};

const FILE_NAME: &str = "settings.json";
pub const MAX_DEVICE_NAME_LEN: usize = 64;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum QualityPreset {
    LowBandwidth,
    #[default]
    Balanced,
    HighQuality,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Friendly name shown to the other side. `None` means "use the computer name".
    pub device_name: Option<String>,
    pub theme: Theme,
    pub quality: QualityPreset,
    /// Frame-rate cap used by the `custom` quality preset.
    pub max_fps: u32,
    pub notifications: bool,
    /// Permissions offered by default in the incoming-request dialog. The person
    /// approving can still change them for each request.
    pub default_allow_mouse: bool,
    pub default_allow_keyboard: bool,
    /// Start ChuweyDesk (minimized) when the user signs in to Windows.
    pub start_at_login: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            device_name: None,
            theme: Theme::System,
            quality: QualityPreset::Balanced,
            max_fps: 30,
            notifications: true,
            default_allow_mouse: true,
            default_allow_keyboard: true,
            start_at_login: false,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    /// `Some(None)` clears the custom name; absent leaves it unchanged.
    #[serde(default, with = "double_option")]
    pub device_name: Option<Option<String>>,
    pub theme: Option<Theme>,
    pub quality: Option<QualityPreset>,
    pub max_fps: Option<u32>,
    pub notifications: Option<bool>,
    pub default_allow_mouse: Option<bool>,
    pub default_allow_keyboard: Option<bool>,
    pub start_at_login: Option<bool>,
}

mod double_option {
    use serde::{Deserialize, Deserializer};
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
        Ok(Some(Option::<String>::deserialize(d)?))
    }
}

impl Settings {
    pub fn apply(&self, patch: SettingsPatch) -> AppResult<Settings> {
        let mut next = self.clone();
        if let Some(name) = patch.device_name {
            next.device_name = match name {
                Some(n) => Some(validate_device_name(&n)?),
                None => None,
            };
        }
        if let Some(t) = patch.theme {
            next.theme = t;
        }
        if let Some(q) = patch.quality {
            next.quality = q;
        }
        if let Some(fps) = patch.max_fps {
            if !(5..=60).contains(&fps) {
                return Err(AppError::Validation("Frame rate must be between 5 and 60".into()));
            }
            next.max_fps = fps;
        }
        if let Some(v) = patch.notifications {
            next.notifications = v;
        }
        if let Some(v) = patch.default_allow_mouse {
            next.default_allow_mouse = v;
        }
        if let Some(v) = patch.default_allow_keyboard {
            next.default_allow_keyboard = v;
        }
        if let Some(v) = patch.start_at_login {
            next.start_at_login = v;
        }
        Ok(next)
    }
}

pub fn validate_device_name(name: &str) -> AppResult<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Device name cannot be empty".into()));
    }
    if trimmed.chars().count() > MAX_DEVICE_NAME_LEN {
        return Err(AppError::Validation(format!(
            "Device name must be at most {MAX_DEVICE_NAME_LEN} characters"
        )));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(AppError::Validation("Device name contains invalid characters".into()));
    }
    Ok(trimmed.to_string())
}

/// Thread-safe settings store backed by a JSON file.
pub struct SettingsStore {
    path: PathBuf,
    current: Mutex<Settings>,
}

impl SettingsStore {
    pub fn open(dir: &Path) -> AppResult<Self> {
        fs::create_dir_all(dir)?;
        let path = dir.join(FILE_NAME);
        let current = match fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str(raw.trim_start_matches('\u{feff}')).unwrap_or_else(|e| {
                // Preferences are not critical: fall back to defaults but say so.
                tracing::warn!("settings file unreadable ({e}); using defaults");
                Settings::default()
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Settings::default(),
            Err(e) => return Err(e.into()),
        };
        Ok(Self { path, current: Mutex::new(current) })
    }

    pub fn get(&self) -> Settings {
        self.current.lock().expect("settings lock poisoned").clone()
    }

    pub fn update(&self, patch: SettingsPatch) -> AppResult<Settings> {
        let mut guard = self.current.lock().expect("settings lock poisoned");
        let next = guard.apply(patch)?;
        write_atomic(&self.path, &serde_json::to_vec_pretty(&next)?)?;
        *guard = next.clone();
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_persists_across_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::open(dir.path()).unwrap();
        store
            .update(SettingsPatch {
                device_name: Some(Some("  Office PC ".into())),
                theme: Some(Theme::Dark),
                ..Default::default()
            })
            .unwrap();
        let reopened = SettingsStore::open(dir.path()).unwrap().get();
        assert_eq!(reopened.device_name.as_deref(), Some("Office PC"));
        assert_eq!(reopened.theme, Theme::Dark);
    }

    #[test]
    fn invalid_values_are_rejected_and_not_saved() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::open(dir.path()).unwrap();
        assert!(store.update(SettingsPatch { max_fps: Some(500), ..Default::default() }).is_err());
        assert!(store
            .update(SettingsPatch { device_name: Some(Some("   ".into())), ..Default::default() })
            .is_err());
        assert!(store
            .update(SettingsPatch { device_name: Some(Some("a\u{0007}b".into())), ..Default::default() })
            .is_err());
        assert_eq!(store.get(), Settings::default());
    }

    #[test]
    fn null_device_name_clears_it() {
        let s = Settings { device_name: Some("X".into()), ..Default::default() };
        let patch: SettingsPatch = serde_json::from_str(r#"{"deviceName":null}"#).unwrap();
        assert_eq!(s.apply(patch).unwrap().device_name, None);
        let untouched: SettingsPatch = serde_json::from_str(r#"{"theme":"light"}"#).unwrap();
        assert_eq!(s.apply(untouched).unwrap().device_name.as_deref(), Some("X"));
    }
}
