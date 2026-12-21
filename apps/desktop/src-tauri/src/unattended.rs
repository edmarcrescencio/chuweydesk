//! Unattended access: lets a computer accept sessions while nobody is at it, but only
//! from a viewer that proves it knows the password set on that computer.
//!
//! ## Security model
//! - **Opt-in, per computer.** Off by default. Turning it on requires setting a password
//!   on this computer; the server only learns *that* it is on (`unattended_enabled`).
//! - **The password never leaves either computer.** This computer stores an Argon2id
//!   verifier (salt + 32-byte key) in Windows Credential Manager, never the password.
//!   The viewer derives the same key from the typed password and answers a one-time
//!   challenge over the WebRTC data channel (DTLS-encrypted end to end).
//! - **Bound to the encrypted connection.** The proof covers the session ID, a fresh nonce
//!   and *both* DTLS certificate fingerprints as each side sees them in its SDP. If the
//!   signaling server (or anyone relaying it) swaps certificates to sit in the middle, the
//!   two sides compute different proofs and the check fails, so a relayed or replayed
//!   proof is useless. The server sees neither the password nor the challenge.
//! - **Nothing before the proof.** The host captures no screen, sends no display list and
//!   accepts no input until the proof checks out. One attempt per session; a wrong or
//!   missing proof ends the session as `auth_failed`.
//! - **Lockout on both ends.** This computer refuses unattended sessions for
//!   [`LOCKOUT`] after [`MAX_FAILURES`] failures within [`FAILURE_WINDOW`]; the server
//!   additionally refuses requests per viewer/host pair, per host and per viewer.
//! - **Still visible and still stoppable.** The host shows the session banner with
//!   "End session" and a notification, exactly as for attended sessions.
//! - **Scoped.** Unattended sessions get at most the mouse/keyboard permissions chosen
//!   here, and can be limited to an allow-list of viewer IDs.
//!
//! Limitation: whoever can read this user's Credential Manager entries can use the stored
//! verifier to authenticate (it is password-equivalent for this protocol, as with any
//! challenge-response scheme without a PAKE). It is protected by the user's Windows login.

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

use argon2::{Algorithm, Argon2, Params, Version};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};

/// Argon2id cost used for new verifiers (OWASP-recommended range).
pub const KDF_MEMORY_KIB: u32 = 64 * 1024;
pub const KDF_ITERATIONS: u32 = 3;
pub const KDF_PARALLELISM: u32 = 1;
/// Bounds a viewer accepts in a challenge, so a malicious host can't make it burn memory.
const KDF_MEMORY_RANGE: std::ops::RangeInclusive<u32> = (19 * 1024)..=(256 * 1024);
const KDF_ITERATIONS_RANGE: std::ops::RangeInclusive<u32> = 1..=10;
const KDF_PARALLELISM_RANGE: std::ops::RangeInclusive<u32> = 1..=4;

pub const MIN_PASSWORD_CHARS: usize = 12;
pub const MAX_PASSWORD_CHARS: usize = 128;

pub const MAX_FAILURES: usize = 3;
pub fn failure_window() -> Duration {
    Duration::minutes(15)
}
/// Alias so the module docs can name the window.
pub const FAILURE_WINDOW: &str = "15 minutes";
pub fn lockout_duration() -> Duration {
    Duration::minutes(30)
}
pub const LOCKOUT: &str = "30 minutes";
/// The viewer must answer the challenge within this time once the channel is open.
pub const AUTH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

const PROOF_CONTEXT: &str = "chuweydesk-unattended-v1";

// --- Password rules ----------------------------------------------------------------------

/// At least 12 characters, and either 3 of the 4 character classes or a long passphrase
/// (20+ characters). Rejects passwords that are one repeated character or contain the
/// device ID.
pub fn validate_password(password: &str, device_id: Option<&str>) -> AppResult<()> {
    let n = password.chars().count();
    if n < MIN_PASSWORD_CHARS {
        return Err(AppError::Validation(format!("Use at least {MIN_PASSWORD_CHARS} characters.")));
    }
    if n > MAX_PASSWORD_CHARS {
        return Err(AppError::Validation(format!("Use at most {MAX_PASSWORD_CHARS} characters.")));
    }
    let mut chars = password.chars();
    let first = chars.next();
    if chars.all(|c| Some(c) == first) {
        return Err(AppError::Validation("The password can't be one repeated character.".into()));
    }
    if let Some(id) = device_id.filter(|id| !id.is_empty()) {
        let digits: String = password.chars().filter(char::is_ascii_digit).collect();
        if digits.contains(id) {
            return Err(AppError::Validation("The password must not contain this computer's ChuweyDesk ID.".into()));
        }
    }
    let classes = [
        password.chars().any(|c| c.is_lowercase()),
        password.chars().any(|c| c.is_uppercase()),
        password.chars().any(|c| c.is_ascii_digit()),
        password.chars().any(|c| !c.is_alphanumeric()),
    ]
    .iter()
    .filter(|b| **b)
    .count();
    if classes < 3 && n < 20 {
        return Err(AppError::Validation(
            "Mix at least three of: lowercase, uppercase, digits, symbols — or use a passphrase of 20+ characters.".into(),
        ));
    }
    Ok(())
}

// --- Key derivation and proofs -------------------------------------------------------------

fn derive_key(password: &str, salt: &[u8], memory_kib: u32, iterations: u32, parallelism: u32) -> AppResult<Zeroizing<[u8; 32]>> {
    let params = Params::new(memory_kib, iterations, parallelism, Some(32)).map_err(|e| AppError::Validation(format!("key derivation: {e}")))?;
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, key.as_mut())
        .map_err(|e| AppError::Validation(format!("key derivation: {e}")))?;
    Ok(key)
}

fn random_bytes<const N: usize>() -> AppResult<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| AppError::Platform(format!("random number generator: {e}")))?;
    Ok(b)
}

/// What this computer stores instead of the password.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Verifier {
    pub v: u8,
    pub salt: String,
    pub m: u32,
    pub t: u32,
    pub p: u32,
    key: String,
}

impl std::fmt::Debug for Verifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Verifier").field("m", &self.m).field("t", &self.t).field("p", &self.p).field("key", &"<redacted>").finish()
    }
}

impl Verifier {
    /// Derives a verifier from a new password (slow: Argon2id; run off the UI thread).
    pub fn create(password: &str) -> AppResult<Self> {
        Self::create_with(password, KDF_MEMORY_KIB, KDF_ITERATIONS, KDF_PARALLELISM)
    }

    fn create_with(password: &str, m: u32, t: u32, p: u32) -> AppResult<Self> {
        let salt = random_bytes::<16>()?;
        let key = derive_key(password, &salt, m, t, p)?;
        Ok(Self { v: 1, salt: B64.encode(salt), m, t, p, key: B64.encode(key.as_ref()) })
    }

    fn key(&self) -> AppResult<Zeroizing<Vec<u8>>> {
        B64.decode(&self.key).map(Zeroizing::new).map_err(|_| AppError::Validation("stored verifier is corrupt".into()))
    }
}

/// Sent by the host when the data channel opens.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Challenge {
    pub salt: String,
    pub m: u32,
    pub t: u32,
    pub p: u32,
    pub nonce: String,
}

impl Challenge {
    pub fn new(verifier: &Verifier) -> AppResult<Self> {
        Ok(Self { salt: verifier.salt.clone(), m: verifier.m, t: verifier.t, p: verifier.p, nonce: B64.encode(random_bytes::<32>()?) })
    }
}

/// The `a=fingerprint:` value of an SDP (first one; all sections share one certificate
/// in a bundled session), normalised to `ALGO HEX`.
pub fn sdp_fingerprint(sdp: &str) -> Option<String> {
    sdp.lines().find_map(|line| {
        let v = line.trim().strip_prefix("a=fingerprint:")?;
        let (algo, hex) = v.split_once(' ')?;
        Some(format!("{} {}", algo.to_ascii_lowercase(), hex.trim().to_ascii_uppercase()))
    })
}

fn mac(key: &[u8], session_id: &str, nonce: &str, host_fp: &str, viewer_fp: &str) -> Hmac<Sha256> {
    let mut m = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("HMAC takes any key length");
    for part in [PROOF_CONTEXT, session_id, nonce, host_fp, viewer_fp] {
        m.update(&(part.len() as u32).to_be_bytes()); // length-prefixed: no ambiguity
        m.update(part.as_bytes());
    }
    m
}

/// Viewer side: proof for `challenge`, from the typed password. `host_fp` is the
/// fingerprint in the host's offer (remote description), `viewer_fp` the one in this
/// viewer's own answer (local description).
pub fn viewer_proof(password: &str, challenge: &Challenge, session_id: &str, host_fp: &str, viewer_fp: &str) -> AppResult<String> {
    if !KDF_MEMORY_RANGE.contains(&challenge.m) || !KDF_ITERATIONS_RANGE.contains(&challenge.t) || !KDF_PARALLELISM_RANGE.contains(&challenge.p) {
        return Err(AppError::Validation("The other computer sent unexpected security parameters.".into()));
    }
    let salt = B64.decode(&challenge.salt).map_err(|_| AppError::Validation("invalid challenge".into()))?;
    if !(8..=64).contains(&salt.len()) || challenge.nonce.len() > 128 {
        return Err(AppError::Validation("invalid challenge".into()));
    }
    let key = derive_key(password, &salt, challenge.m, challenge.t, challenge.p)?;
    Ok(B64.encode(mac(key.as_ref(), session_id, &challenge.nonce, host_fp, viewer_fp).finalize().into_bytes()))
}

/// Host side: constant-time check of the viewer's proof. `host_fp` is this host's own
/// fingerprint (local offer), `viewer_fp` the one in the viewer's answer.
pub fn verify_proof(verifier: &Verifier, challenge: &Challenge, session_id: &str, host_fp: &str, viewer_fp: &str, proof_b64: &str) -> bool {
    let (Ok(key), Ok(proof)) = (verifier.key(), B64.decode(proof_b64)) else { return false };
    mac(&key, session_id, &challenge.nonce, host_fp, viewer_fp).verify_slice(&proof).is_ok()
}

// --- Configuration and local lockout ---------------------------------------------------------

/// Stored in `unattended.json` next to the settings (no secrets in it).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct UnattendedConfig {
    pub enabled: bool,
    pub allow_mouse: bool,
    pub allow_keyboard: bool,
    /// If not empty, only these viewer IDs may use unattended access.
    pub allowed_ids: Vec<String>,
    pub failures: Vec<DateTime<Utc>>,
    pub locked_until: Option<DateTime<Utc>>,
}

/// What the Settings page shows.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UnattendedView {
    pub enabled: bool,
    pub allow_mouse: bool,
    pub allow_keyboard: bool,
    pub allowed_ids: Vec<String>,
    pub locked_until: Option<DateTime<Utc>>,
    pub recent_failures: usize,
}

/// How to treat an incoming unattended request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Accept now and require the password proof; permissions are already narrowed.
    Accept { mouse: bool, keyboard: bool },
    /// Refuse without asking (locked out, or viewer not on the allow-list).
    Refuse(&'static str),
    /// Unattended access is off here: show the normal request dialog instead.
    AskUser,
}

impl UnattendedConfig {
    fn prune(&mut self, now: DateTime<Utc>) {
        let cutoff = now - failure_window();
        self.failures.retain(|t| *t > cutoff);
        if self.locked_until.is_some_and(|t| t <= now) {
            self.locked_until = None;
        }
    }

    pub fn decide(&mut self, requester_id: &str, requested_mouse: bool, requested_keyboard: bool, has_verifier: bool, now: DateTime<Utc>) -> Decision {
        self.prune(now);
        if !self.enabled || !has_verifier {
            return Decision::AskUser;
        }
        if self.locked_until.is_some() {
            return Decision::Refuse("locked_out");
        }
        if !self.allowed_ids.is_empty() && !self.allowed_ids.iter().any(|id| id == requester_id) {
            return Decision::Refuse("not_allowed");
        }
        Decision::Accept { mouse: requested_mouse && self.allow_mouse, keyboard: requested_keyboard && self.allow_keyboard }
    }

    pub fn record_failure(&mut self, now: DateTime<Utc>) {
        self.prune(now);
        self.failures.push(now);
        if self.failures.len() >= MAX_FAILURES {
            self.locked_until = Some(now + lockout_duration());
            self.failures.clear();
        }
    }

    pub fn record_success(&mut self) {
        self.failures.clear();
    }

    pub fn view(&self, now: DateTime<Utc>) -> UnattendedView {
        let mut c = self.clone();
        c.prune(now);
        UnattendedView {
            enabled: c.enabled,
            allow_mouse: c.allow_mouse,
            allow_keyboard: c.allow_keyboard,
            allowed_ids: c.allowed_ids,
            locked_until: c.locked_until,
            recent_failures: c.failures.len(),
        }
    }
}

/// Normalises an allow-list entry to a 9-digit ID.
pub fn normalize_id(raw: &str) -> AppResult<String> {
    let id: String = raw.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
    if id.len() == 9 && id.chars().all(|c| c.is_ascii_digit()) && !id.starts_with('0') {
        Ok(id)
    } else {
        Err(AppError::Validation(format!("\"{raw}\" is not a 9-digit ChuweyDesk ID.")))
    }
}

/// Where the verifier lives: Windows Credential Manager in the app, memory in tests.
pub trait SecretStore: Send + Sync + 'static {
    fn load(&self) -> AppResult<Option<String>>;
    fn save(&self, secret: &str) -> AppResult<()>;
    fn clear(&self) -> AppResult<()>;
}

pub struct KeyringSecret {
    account: String,
}

impl KeyringSecret {
    pub fn new(profile: Option<&str>) -> Self {
        Self { account: format!("unattended-verifier:{}", profile.unwrap_or("default")) }
    }

    fn entry(&self) -> AppResult<keyring::Entry> {
        keyring::Entry::new("com.chuweydesk.app", &self.account).map_err(|e| AppError::Platform(format!("credential store: {e}")))
    }
}

impl SecretStore for KeyringSecret {
    fn load(&self) -> AppResult<Option<String>> {
        match self.entry()?.get_password() {
            Ok(s) => Ok(Some(s)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(AppError::Platform(format!("credential store: {e}"))),
        }
    }
    fn save(&self, secret: &str) -> AppResult<()> {
        self.entry()?.set_password(secret).map_err(|e| AppError::Platform(format!("credential store: {e}")))
    }
    fn clear(&self) -> AppResult<()> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AppError::Platform(format!("credential store: {e}"))),
        }
    }
}

#[derive(Default)]
pub struct MemorySecret(Mutex<Option<String>>);

impl SecretStore for MemorySecret {
    fn load(&self) -> AppResult<Option<String>> {
        Ok(self.0.lock().expect("secret lock").clone())
    }
    fn save(&self, secret: &str) -> AppResult<()> {
        *self.0.lock().expect("secret lock") = Some(secret.to_string());
        Ok(())
    }
    fn clear(&self) -> AppResult<()> {
        *self.0.lock().expect("secret lock") = None;
        Ok(())
    }
}

/// Configuration file + verifier, behind one lock.
pub struct UnattendedStore {
    path: PathBuf,
    config: Mutex<UnattendedConfig>,
    secret: Box<dyn SecretStore>,
}

impl UnattendedStore {
    pub fn open(dir: &Path, secret: Box<dyn SecretStore>) -> AppResult<Self> {
        let path = dir.join("unattended.json");
        let mut config: UnattendedConfig = match std::fs::read_to_string(&path) {
            // Tolerate a UTF-8 byte-order mark (e.g. after editing with Windows PowerShell 5.1).
            Ok(text) => serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_else(|e| {
                tracing::warn!("unattended.json unreadable ({e}); unattended access turned off");
                UnattendedConfig::default()
            }),
            Err(_) => UnattendedConfig::default(),
        };
        // A config that says "on" without a verifier (e.g. credential removed) is off.
        if config.enabled && secret.load()?.is_none() {
            config.enabled = false;
        }
        Ok(Self { path, config: Mutex::new(config), secret })
    }

    fn persist(&self, config: &UnattendedConfig) -> AppResult<()> {
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(config)?)?;
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }

    fn with<R>(&self, f: impl FnOnce(&mut UnattendedConfig) -> R) -> AppResult<R> {
        let mut config = self.config.lock().expect("unattended lock");
        let r = f(&mut config);
        self.persist(&config)?;
        Ok(r)
    }

    pub fn view(&self) -> UnattendedView {
        self.config.lock().expect("unattended lock").view(Utc::now())
    }

    pub fn is_enabled(&self) -> bool {
        self.config.lock().expect("unattended lock").enabled
    }

    /// Turns unattended access on (or changes its settings). `password` is required when
    /// turning it on; when given, it replaces the stored verifier.
    pub fn configure(
        &self,
        password: Option<&str>,
        allow_mouse: bool,
        allow_keyboard: bool,
        allowed_ids: &[String],
        device_id: Option<&str>,
    ) -> AppResult<UnattendedView> {
        let ids = allowed_ids.iter().map(|s| normalize_id(s)).collect::<AppResult<Vec<_>>>()?;
        if ids.len() > 50 {
            return Err(AppError::Validation("Allow at most 50 IDs.".into()));
        }
        match password {
            Some(p) => {
                validate_password(p, device_id)?;
                let verifier = Verifier::create(p)?;
                self.secret.save(&serde_json::to_string(&verifier)?)?;
            }
            None if self.secret.load()?.is_none() => {
                return Err(AppError::Validation("Set a password to turn on unattended access.".into()));
            }
            None => {}
        }
        self.with(|c| {
            c.enabled = true;
            c.allow_mouse = allow_mouse;
            c.allow_keyboard = allow_keyboard;
            c.allowed_ids = ids;
            c.view(Utc::now())
        })
    }

    /// Turns unattended access off and deletes the verifier.
    pub fn disable(&self) -> AppResult<UnattendedView> {
        self.secret.clear()?;
        self.with(|c| {
            c.enabled = false;
            c.view(Utc::now())
        })
    }

    pub fn verifier(&self) -> AppResult<Option<Verifier>> {
        Ok(match self.secret.load()? {
            Some(s) => Some(serde_json::from_str(&s).map_err(|_| AppError::Validation("stored verifier is corrupt".into()))?),
            None => None,
        })
    }

    pub fn decide(&self, requester_id: &str, mouse: bool, keyboard: bool) -> AppResult<Decision> {
        let has = self.secret.load()?.is_some();
        self.with(|c| c.decide(requester_id, mouse, keyboard, has, Utc::now()))
    }

    pub fn record_failure(&self) -> AppResult<()> {
        self.with(|c| c.record_failure(Utc::now()))
    }

    pub fn record_success(&self) -> AppResult<()> {
        self.with(UnattendedConfig::record_success)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "Correct-Horse-42";

    fn fast_verifier(password: &str) -> Verifier {
        // Minimum accepted cost keeps the tests quick.
        Verifier::create_with(password, 19 * 1024, 1, 1).unwrap()
    }

    #[test]
    fn password_rules() {
        assert!(validate_password("short1A!", None).is_err());
        assert!(validate_password("aaaaaaaaaaaaaaa", None).is_err());
        assert!(validate_password("alllowercaseletters", None).is_err(), "one class, under 20");
        assert!(validate_password("all lowercase but long enough", None).is_ok(), "passphrase");
        assert!(validate_password(GOOD, None).is_ok());
        assert!(validate_password("Xy!733308937abc", Some("733308937")).is_err(), "contains the device ID");
        assert!(validate_password(&"Ab1!".repeat(40), None).is_err(), "too long");
    }

    #[test]
    fn verifier_debug_hides_the_key() {
        let v = fast_verifier(GOOD);
        assert!(!format!("{v:?}").contains(&v.key));
    }

    #[test]
    fn correct_password_with_matching_fingerprints_verifies() {
        let v = fast_verifier(GOOD);
        let ch = Challenge::new(&v).unwrap();
        let proof = viewer_proof(GOOD, &ch, "sess-1", "sha-256 AA", "sha-256 BB").unwrap();
        assert!(verify_proof(&v, &ch, "sess-1", "sha-256 AA", "sha-256 BB", &proof));
    }

    #[test]
    fn wrong_password_fails() {
        let v = fast_verifier(GOOD);
        let ch = Challenge::new(&v).unwrap();
        let proof = viewer_proof("Correct-Horse-43", &ch, "sess-1", "sha-256 AA", "sha-256 BB").unwrap();
        assert!(!verify_proof(&v, &ch, "sess-1", "sha-256 AA", "sha-256 BB", &proof));
    }

    #[test]
    fn a_man_in_the_middle_with_other_certificates_fails() {
        // The viewer sees the attacker's certificate as the host's, and vice versa.
        let v = fast_verifier(GOOD);
        let ch = Challenge::new(&v).unwrap();
        let proof = viewer_proof(GOOD, &ch, "sess-1", "sha-256 ATTACKER1", "sha-256 BB").unwrap();
        assert!(!verify_proof(&v, &ch, "sess-1", "sha-256 AA", "sha-256 ATTACKER2", &proof));
    }

    #[test]
    fn proofs_do_not_carry_over_to_another_session_or_nonce() {
        let v = fast_verifier(GOOD);
        let ch = Challenge::new(&v).unwrap();
        let proof = viewer_proof(GOOD, &ch, "sess-1", "a", "b").unwrap();
        assert!(!verify_proof(&v, &ch, "sess-2", "a", "b", &proof));
        let ch2 = Challenge::new(&v).unwrap();
        assert_ne!(ch.nonce, ch2.nonce);
        assert!(!verify_proof(&v, &ch2, "sess-1", "a", "b", &proof));
        assert!(!verify_proof(&v, &ch, "sess-1", "a", "b", "not base64 !!"));
    }

    #[test]
    fn viewer_refuses_abusive_kdf_parameters() {
        let v = fast_verifier(GOOD);
        let mut ch = Challenge::new(&v).unwrap();
        ch.m = 4 * 1024 * 1024; // 4 GiB
        assert!(viewer_proof(GOOD, &ch, "s", "a", "b").is_err());
    }

    #[test]
    fn extracts_sdp_fingerprints() {
        let sdp = "v=0\r\na=group:BUNDLE 0\r\na=fingerprint:SHA-256 ab:cd:EF\r\nm=video 9 UDP/TLS/RTP/SAVPF 96\r\n";
        assert_eq!(sdp_fingerprint(sdp).as_deref(), Some("sha-256 AB:CD:EF"));
        assert_eq!(sdp_fingerprint("v=0\r\n"), None);
    }

    #[test]
    fn decisions_follow_settings_allow_list_and_lockout() {
        let now = Utc::now();
        let mut c = UnattendedConfig { enabled: true, allow_mouse: true, allow_keyboard: false, ..Default::default() };
        assert_eq!(c.decide("111111111", true, true, true, now), Decision::Accept { mouse: true, keyboard: false });
        assert_eq!(c.decide("111111111", true, true, false, now), Decision::AskUser, "no verifier");

        c.allowed_ids = vec!["222222222".into()];
        assert_eq!(c.decide("111111111", true, true, true, now), Decision::Refuse("not_allowed"));
        assert!(matches!(c.decide("222222222", true, true, true, now), Decision::Accept { .. }));

        for _ in 0..MAX_FAILURES {
            c.record_failure(now);
        }
        assert_eq!(c.decide("222222222", true, true, true, now), Decision::Refuse("locked_out"));
        let later = now + lockout_duration() + Duration::seconds(1);
        assert!(matches!(c.decide("222222222", true, true, true, later), Decision::Accept { .. }));

        c.enabled = false;
        assert_eq!(c.decide("222222222", true, true, true, later), Decision::AskUser);
    }

    #[test]
    fn old_failures_expire_and_success_clears_them() {
        let now = Utc::now();
        let mut c = UnattendedConfig { enabled: true, ..Default::default() };
        c.record_failure(now - Duration::minutes(20));
        c.record_failure(now - Duration::minutes(1));
        c.record_failure(now);
        assert!(c.locked_until.is_none(), "the 20-minute-old failure is outside the window");
        c.record_success();
        assert!(c.failures.is_empty());
    }

    #[test]
    fn config_with_a_byte_order_mark_is_read() {
        let dir = std::env::temp_dir().join(format!("chuweydesk-unattended-bom-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("unattended.json"), "\u{feff}{\"enabled\":false,\"allow_mouse\":true,\"allowed_ids\":[\"733308937\"]}").unwrap();
        let store = UnattendedStore::open(&dir, Box::new(MemorySecret::default())).unwrap();
        assert_eq!(store.view().allowed_ids, vec!["733308937".to_string()]);
        assert!(store.view().allow_mouse);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn store_requires_a_password_to_turn_on_and_wipes_it_when_off() {
        let dir = std::env::temp_dir().join(format!("chuweydesk-unattended-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = UnattendedStore::open(&dir, Box::new(MemorySecret::default())).unwrap();

        assert!(store.configure(None, true, true, &[], None).is_err());
        assert!(store.configure(Some("weak"), true, true, &[], None).is_err());
        assert!(store.configure(Some(GOOD), true, false, &["733 308 937".into()], None).is_ok());
        assert!(store.is_enabled());
        assert_eq!(store.view().allowed_ids, vec!["733308937".to_string()]);
        assert!(store.verifier().unwrap().is_some());

        // Settings survive a restart; the file never contains the key.
        let text = std::fs::read_to_string(dir.join("unattended.json")).unwrap();
        let key = store.verifier().unwrap().unwrap().key;
        assert!(!text.contains(&key));

        store.disable().unwrap();
        assert!(!store.is_enabled());
        assert!(store.verifier().unwrap().is_none());
        std::fs::remove_dir_all(&dir).ok();
    }
}
