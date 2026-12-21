//! Secure storage for the device token.
//!
//! On Windows the token lives in the Windows Credential Manager (DPAPI-protected, per
//! user), never in a plain file. The credential is keyed by the local device UUID, so
//! resetting the identity naturally abandons the old credential.

use std::sync::Mutex;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

const SERVICE: &str = "com.chuweydesk.app";

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StoredCredential {
    pub token: String,
    pub expires_at: DateTime<Utc>,
}

// Never print the token, even in debug logs.
impl std::fmt::Debug for StoredCredential {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoredCredential")
            .field("token", &"<redacted>")
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

pub trait CredentialStore: Send + Sync + 'static {
    fn load(&self, account: &str) -> AppResult<Option<StoredCredential>>;
    fn save(&self, account: &str, credential: &StoredCredential) -> AppResult<()>;
    fn clear(&self, account: &str) -> AppResult<()>;
}

/// OS keychain: Windows Credential Manager (macOS Keychain / Secret Service later).
#[derive(Debug, Default)]
pub struct KeyringStore;

impl KeyringStore {
    fn entry(account: &str) -> AppResult<keyring::Entry> {
        keyring::Entry::new(SERVICE, account).map_err(|e| AppError::Platform(format!("credential store: {e}")))
    }
}

impl CredentialStore for KeyringStore {
    fn load(&self, account: &str) -> AppResult<Option<StoredCredential>> {
        match Self::entry(account)?.get_password() {
            Ok(secret) => match serde_json::from_str(&secret) {
                Ok(c) => Ok(Some(c)),
                Err(_) => {
                    tracing::warn!("stored credential unreadable; discarding it");
                    self.clear(account)?;
                    Ok(None)
                }
            },
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(AppError::Platform(format!("credential store: {e}"))),
        }
    }

    fn save(&self, account: &str, credential: &StoredCredential) -> AppResult<()> {
        let secret = serde_json::to_string(credential)?;
        Self::entry(account)?
            .set_password(&secret)
            .map_err(|e| AppError::Platform(format!("credential store: {e}")))
    }

    fn clear(&self, account: &str) -> AppResult<()> {
        match Self::entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AppError::Platform(format!("credential store: {e}"))),
        }
    }
}

/// In-memory store for tests.
#[derive(Debug, Default)]
pub struct MemoryStore {
    inner: Mutex<std::collections::HashMap<String, StoredCredential>>,
}

impl CredentialStore for MemoryStore {
    fn load(&self, account: &str) -> AppResult<Option<StoredCredential>> {
        Ok(self.inner.lock().unwrap().get(account).cloned())
    }
    fn save(&self, account: &str, credential: &StoredCredential) -> AppResult<()> {
        self.inner.lock().unwrap().insert(account.to_string(), credential.clone());
        Ok(())
    }
    fn clear(&self, account: &str) -> AppResult<()> {
        self.inner.lock().unwrap().remove(account);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_never_contains_the_token() {
        let c = StoredCredential { token: "cdt_secret".into(), expires_at: Utc::now() };
        assert!(!format!("{c:?}").contains("cdt_secret"));
    }

    /// Exercises the real Windows Credential Manager with a throwaway account.
    #[cfg(windows)]
    #[test]
    fn keyring_round_trip() {
        let store = KeyringStore;
        let account = format!("test-{}", uuid::Uuid::new_v4());
        let c = StoredCredential { token: "cdt_test".into(), expires_at: Utc::now() };
        store.save(&account, &c).unwrap();
        assert_eq!(store.load(&account).unwrap(), Some(c));
        store.clear(&account).unwrap();
        assert_eq!(store.load(&account).unwrap(), None);
    }
}
