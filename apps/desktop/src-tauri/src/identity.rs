//! Local installation identity.
//!
//! On first start the client generates a random UUIDv4 (`device_uuid`) and stores it in
//! the app data directory. It is sent to the backend at registration so the backend can
//! return the same public ChuweyDesk ID after restarts.
//!
//! The UUID is random: it is not derived from hardware serials, MAC addresses or the IP
//! address, so it reveals nothing about the machine. The public, human-friendly
//! ChuweyDesk ID is assigned by the backend (Phase 2) and is a separate value.

use std::{
    fs,
    path::{Path, PathBuf},
};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{AppError, AppResult};

const FILE_NAME: &str = "identity.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalIdentity {
    pub device_uuid: Uuid,
    pub created_at: DateTime<Utc>,
}

/// Loads the identity from `dir`, creating and persisting a new one if none exists.
/// A corrupt file is an error rather than being silently replaced, because replacing it
/// would give this machine a new identity.
pub fn load_or_create(dir: &Path) -> AppResult<LocalIdentity> {
    let path = file_path(dir);
    if path.exists() {
        let raw = fs::read_to_string(&path)?;
        let identity: LocalIdentity = serde_json::from_str(raw.trim_start_matches('\u{feff}'))?;
        if identity.device_uuid.is_nil() {
            return Err(AppError::Validation("stored device UUID is nil".into()));
        }
        return Ok(identity);
    }

    fs::create_dir_all(dir)?;
    let identity = LocalIdentity {
        device_uuid: Uuid::new_v4(),
        created_at: Utc::now(),
    };
    write_atomic(&path, &serde_json::to_vec_pretty(&identity)?)?;
    tracing::info!("generated new local device identity");
    Ok(identity)
}

/// Replaces the identity with a new random one. Used when the server no longer accepts
/// this installation's credential, so the device registers afresh (and gets a new ID).
pub fn reset(dir: &Path) -> AppResult<LocalIdentity> {
    fs::create_dir_all(dir)?;
    let identity = LocalIdentity {
        device_uuid: Uuid::new_v4(),
        created_at: Utc::now(),
    };
    write_atomic(&file_path(dir), &serde_json::to_vec_pretty(&identity)?)?;
    tracing::info!("local device identity reset");
    Ok(identity)
}

fn file_path(dir: &Path) -> PathBuf {
    dir.join(FILE_NAME)
}

/// Writes to a temp file and renames it so a crash never leaves a half-written file.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> AppResult<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_identity_once_and_reuses_it() {
        let dir = tempfile::tempdir().unwrap();
        let first = load_or_create(dir.path()).unwrap();
        let second = load_or_create(dir.path()).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.device_uuid.get_version_num(), 4);
    }

    #[test]
    fn different_installs_get_different_ids() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        assert_ne!(
            load_or_create(a.path()).unwrap().device_uuid,
            load_or_create(b.path()).unwrap().device_uuid
        );
    }

    #[test]
    fn reset_replaces_and_persists_the_identity() {
        let dir = tempfile::tempdir().unwrap();
        let old = load_or_create(dir.path()).unwrap();
        let new = reset(dir.path()).unwrap();
        assert_ne!(old.device_uuid, new.device_uuid);
        assert_eq!(load_or_create(dir.path()).unwrap(), new);
    }

    #[test]
    fn corrupt_file_is_an_error_not_a_new_identity() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(FILE_NAME), "not json").unwrap();
        assert!(load_or_create(dir.path()).is_err());
    }
}
