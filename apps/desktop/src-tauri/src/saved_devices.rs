//! Saved remote devices (favorites + remembered unattended credentials).
//!
//! Metadata (9-digit ID, nickname, favorite flag, default permissions) is stored in
//! `saved_devices.json`. Remembered unattended passwords are NEVER written to JSON; they
//! live exclusively in Windows Credential Manager via [`SavedPasswordStore`] and are read
//! directly inside Rust when connecting, never returned to the webview.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{
    error::{AppError, AppResult},
    identity::write_atomic,
    settings::MAX_DEVICE_NAME_LEN,
    unattended::{MAX_PASSWORD_CHARS, normalize_id},
};

const FILE_NAME: &str = "saved_devices.json";
const MAX_SAVED_DEVICES: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SavedDevice {
    pub device_id: String,
    pub label: String,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default = "default_true")]
    pub allow_mouse: bool,
    #[serde(default = "default_true")]
    pub allow_keyboard: bool,
    #[serde(default)]
    pub has_saved_password: bool,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub last_connected_at: Option<DateTime<Utc>>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertSavedDevice {
    pub device_id: String,
    pub label: Option<String>,
    pub favorite: Option<bool>,
    pub allow_mouse: Option<bool>,
    pub allow_keyboard: Option<bool>,
    /// `Some(pw)` saves/replaces the password in Credential Manager.
    pub password: Option<String>,
    /// When true, removes any saved password from Credential Manager.
    #[serde(default)]
    pub clear_password: bool,
}

/// Secret store for remembered remote-device unattended passwords.
pub trait SavedPasswordStore: Send + Sync + 'static {
    fn load(&self, device_id: &str) -> AppResult<Option<Zeroizing<String>>>;
    fn save(&self, device_id: &str, password: &str) -> AppResult<()>;
    fn clear(&self, device_id: &str) -> AppResult<()>;
}

pub struct KeyringSavedPasswords {
    prefix: String,
}

impl KeyringSavedPasswords {
    pub fn new(profile: Option<&str>) -> Self {
        Self { prefix: format!("saved-device-pw:{}", profile.unwrap_or("default")) }
    }

    fn entry(&self, device_id: &str) -> AppResult<keyring::Entry> {
        let account = format!("{}:{device_id}", self.prefix);
        keyring::Entry::new("com.chuweydesk.app", &account).map_err(|e| AppError::Platform(format!("credential store: {e}")))
    }
}

impl SavedPasswordStore for KeyringSavedPasswords {
    fn load(&self, device_id: &str) -> AppResult<Option<Zeroizing<String>>> {
        match self.entry(device_id)?.get_password() {
            Ok(s) => Ok(Some(Zeroizing::new(s))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(AppError::Platform(format!("credential store: {e}"))),
        }
    }

    fn save(&self, device_id: &str, password: &str) -> AppResult<()> {
        self.entry(device_id)?
            .set_password(password)
            .map_err(|e| AppError::Platform(format!("credential store: {e}")))
    }

    fn clear(&self, device_id: &str) -> AppResult<()> {
        match self.entry(device_id)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AppError::Platform(format!("credential store: {e}"))),
        }
    }
}

#[derive(Default)]
pub struct MemorySavedPasswords(Mutex<HashMap<String, String>>);

impl SavedPasswordStore for MemorySavedPasswords {
    fn load(&self, device_id: &str) -> AppResult<Option<Zeroizing<String>>> {
        Ok(self.0.lock().expect("mem pw lock").get(device_id).cloned().map(Zeroizing::new))
    }

    fn save(&self, device_id: &str, password: &str) -> AppResult<()> {
        self.0.lock().expect("mem pw lock").insert(device_id.to_string(), password.to_string());
        Ok(())
    }

    fn clear(&self, device_id: &str) -> AppResult<()> {
        self.0.lock().expect("mem pw lock").remove(device_id);
        Ok(())
    }
}

fn validate_label(raw: &str, fallback_id: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(format!("PC {}", &fallback_id[..3]));
    }
    if trimmed.chars().count() > MAX_DEVICE_NAME_LEN {
        return Err(AppError::Validation(format!("Device label must be at most {MAX_DEVICE_NAME_LEN} characters.")));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(AppError::Validation("Device label contains invalid characters.".into()));
    }
    Ok(trimmed.to_string())
}

pub struct SavedDevicesStore {
    path: PathBuf,
    devices: Mutex<Vec<SavedDevice>>,
    secrets: Box<dyn SavedPasswordStore>,
}

impl SavedDevicesStore {
    pub fn open(dir: &Path, secrets: Box<dyn SavedPasswordStore>) -> AppResult<Self> {
        fs::create_dir_all(dir)?;
        let path = dir.join(FILE_NAME);
        let devices: Vec<SavedDevice> = match fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str(raw.trim_start_matches('\u{feff}')).unwrap_or_else(|e| {
                tracing::warn!("saved_devices.json unreadable ({e}); starting empty");
                Vec::new()
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e.into()),
        };
        Ok(Self { path, devices: Mutex::new(devices), secrets })
    }

    fn persist(&self, list: &[SavedDevice]) -> AppResult<()> {
        write_atomic(&self.path, &serde_json::to_vec_pretty(list)?)
    }

    fn sorted(mut list: Vec<SavedDevice>) -> Vec<SavedDevice> {
        list.sort_by(|a, b| {
            b.favorite
                .cmp(&a.favorite)
                .then_with(|| b.last_connected_at.cmp(&a.last_connected_at))
                .then_with(|| a.label.to_ascii_lowercase().cmp(&b.label.to_ascii_lowercase()))
        });
        list
    }

    pub fn list(&self) -> Vec<SavedDevice> {
        let list = self.devices.lock().expect("saved devices lock").clone();
        Self::sorted(list)
    }

    pub fn upsert(&self, input: UpsertSavedDevice) -> AppResult<SavedDevice> {
        let id = normalize_id(&input.device_id)?;
        let password = input.password.filter(|p| !p.is_empty());
        if let Some(p) = &password {
            if p.chars().count() > MAX_PASSWORD_CHARS {
                return Err(AppError::Validation("That password is too long.".into()));
            }
        }

        // Update credential store first so we never advertise a password that failed to save.
        if let Some(p) = &password {
            self.secrets.save(&id, p)?;
        } else if input.clear_password {
            self.secrets.clear(&id)?;
        }

        let mut list = self.devices.lock().expect("saved devices lock");
        let now = Utc::now();

        let saved = if let Some(existing) = list.iter_mut().find(|d| d.device_id == id) {
            if let Some(label) = input.label {
                existing.label = validate_label(&label, &id)?;
            }
            if let Some(fav) = input.favorite {
                existing.favorite = fav;
            }
            if let Some(mouse) = input.allow_mouse {
                existing.allow_mouse = mouse;
            }
            if let Some(kb) = input.allow_keyboard {
                existing.allow_keyboard = kb;
            }
            if password.is_some() {
                existing.has_saved_password = true;
            } else if input.clear_password {
                existing.has_saved_password = false;
            }
            existing.clone()
        } else {
            if list.len() >= MAX_SAVED_DEVICES {
                return Err(AppError::Validation(format!("You can save at most {MAX_SAVED_DEVICES} devices.")));
            }
            let label = validate_label(input.label.as_deref().unwrap_or(""), &id)?;
            let entry = SavedDevice {
                device_id: id,
                label,
                favorite: input.favorite.unwrap_or(false),
                allow_mouse: input.allow_mouse.unwrap_or(true),
                allow_keyboard: input.allow_keyboard.unwrap_or(true),
                has_saved_password: password.is_some(),
                created_at: now,
                last_connected_at: None,
            };
            list.push(entry.clone());
            entry
        };

        self.persist(&list)?;
        Ok(saved)
    }

    pub fn toggle_favorite(&self, device_id: &str) -> AppResult<SavedDevice> {
        let id = normalize_id(device_id)?;
        let mut list = self.devices.lock().expect("saved devices lock");
        let entry = list
            .iter_mut()
            .find(|d| d.device_id == id)
            .ok_or_else(|| AppError::Validation("Saved device not found.".into()))?;
        entry.favorite = !entry.favorite;
        let updated = entry.clone();
        self.persist(&list)?;
        Ok(updated)
    }

    pub fn remove(&self, device_id: &str) -> AppResult<()> {
        let id = normalize_id(device_id)?;
        let _ = self.secrets.clear(&id);
        let mut list = self.devices.lock().expect("saved devices lock");
        list.retain(|d| d.device_id != id);
        self.persist(&list)?;
        Ok(())
    }

    pub fn password_for(&self, device_id: &str) -> AppResult<Option<Zeroizing<String>>> {
        let id = normalize_id(device_id)?;
        self.secrets.load(&id)
    }

    pub fn touch_connected(&self, device_id: &str) {
        let Ok(id) = normalize_id(device_id) else { return };
        let mut list = self.devices.lock().expect("saved devices lock");
        if let Some(entry) = list.iter_mut().find(|d| d.device_id == id) {
            entry.last_connected_at = Some(Utc::now());
            let _ = self.persist(&list);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_favorites_and_keeps_passwords_out_of_json() {
        let dir = tempfile::tempdir().unwrap();
        let store = SavedDevicesStore::open(dir.path(), Box::new(MemorySavedPasswords::default())).unwrap();

        let office = store
            .upsert(UpsertSavedDevice {
                device_id: "733 308 937".into(),
                label: Some("Office Workstation".into()),
                favorite: Some(true),
                allow_mouse: Some(true),
                allow_keyboard: Some(true),
                password: Some("Super-Secret-Pass-99!".into()),
                clear_password: false,
            })
            .unwrap();
        assert_eq!(office.device_id, "733308937");
        assert!(office.favorite);
        assert!(office.has_saved_password);

        let home = store
            .upsert(UpsertSavedDevice {
                device_id: "482-913-075".into(),
                label: Some("Home Laptop".into()),
                favorite: Some(false),
                allow_mouse: Some(true),
                allow_keyboard: Some(false),
                password: None,
                clear_password: false,
            })
            .unwrap();
        assert!(!home.has_saved_password);

        // Favorites appear first.
        let listed = store.list();
        assert_eq!(listed[0].device_id, "733308937");
        assert_eq!(listed[1].device_id, "482913075");

        // Password is in the secret store, never in saved_devices.json.
        let json = fs::read_to_string(dir.path().join(FILE_NAME)).unwrap();
        assert!(!json.contains("Super-Secret-Pass-99!"));
        assert_eq!(store.password_for("733308937").unwrap().as_deref().map(String::as_str), Some("Super-Secret-Pass-99!"));

        // Clear password removes it from secret store and updates flag.
        let cleared = store
            .upsert(UpsertSavedDevice {
                device_id: "733308937".into(),
                label: None,
                favorite: None,
                allow_mouse: None,
                allow_keyboard: None,
                password: None,
                clear_password: true,
            })
            .unwrap();
        assert!(!cleared.has_saved_password);
        assert!(store.password_for("733308937").unwrap().is_none());

        // Toggle favorite & remove.
        let toggled = store.toggle_favorite("482913075").unwrap();
        assert!(toggled.favorite);
        store.remove("733308937").unwrap();
        assert_eq!(store.list().len(), 1);
    }
}
