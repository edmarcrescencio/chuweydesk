//! Tauri commands: the only surface the webview can call into. Keep them thin — they
//! validate input and delegate to the modules that own the logic.

use serde::Serialize;
use tauri::State;

use crate::{
    AppState,
    error::AppResult,
    platform::{DisplayInfo, DisplayProvider, SystemInfo, SystemInfoProvider},
    server::ServerState,
    settings::{Settings, SettingsPatch},
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub system: SystemInfo,
    /// The name shown to other devices: the user's custom name, else the host name.
    pub device_name: String,
    pub log_dir: String,
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppResult<AppInfo> {
    let system = state.platform.system_info()?;
    let device_name = state
        .settings
        .get()
        .device_name
        .unwrap_or_else(|| system.hostname.clone());
    Ok(AppInfo {
        name: "ChuweyDesk",
        version: env!("CARGO_PKG_VERSION"),
        system,
        device_name,
        log_dir: state.log_dir.display().to_string(),
    })
}

#[tauri::command]
pub fn list_displays(state: State<'_, AppState>) -> AppResult<Vec<DisplayInfo>> {
    state.platform.displays()
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.get()
}

#[tauri::command]
pub fn update_settings(app: tauri::AppHandle, state: State<'_, AppState>, patch: SettingsPatch) -> AppResult<Settings> {
    let before = state.settings.get();
    let updated = state.settings.update(patch)?;
    if updated.device_name != before.device_name {
        state.device_name_changed.notify_one();
    }
    if updated.start_at_login != before.start_at_login && state.profile.is_none() {
        apply_start_at_login(&app, updated.start_at_login);
    }
    tracing::info!("settings updated");
    Ok(updated)
}

/// Current server connection state; later changes arrive as `server-state` events.
#[tauri::command]
pub fn server_state(state: State<'_, AppState>) -> ServerState {
    state.server_state.borrow().clone()
}

// --- Connections (Phase 3) -----------------------------------------------------------

use std::sync::Arc;

use crate::{
    connection::{ConnectionManager, ConnectionsView},
    error::AppError,
    server::api::RemoteSession,
};

fn manager(state: &State<'_, AppState>) -> AppResult<Arc<ConnectionManager>> {
    state
        .connections
        .clone()
        .ok_or_else(|| AppError::Validation("No ChuweyDesk server is configured.".into()))
}

/// Validates a typed ChuweyDesk ID (spaces and dashes allowed) and returns the 9 digits.
fn normalize_device_id(input: &str) -> AppResult<String> {
    let digits: String = input.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
    let valid = digits.len() == 9 && digits.chars().all(|c| c.is_ascii_digit()) && !digits.starts_with('0');
    if valid { Ok(digits) } else { Err(AppError::Validation("Enter a 9-digit ChuweyDesk ID.".into())) }
}

#[tauri::command]
pub fn connections_state(state: State<'_, AppState>) -> ConnectionsView {
    state.connections.as_ref().map(|m| m.view()).unwrap_or_default()
}

#[tauri::command]
pub async fn connect_to_device(
    state: State<'_, AppState>,
    device_id: String,
    mouse: bool,
    keyboard: bool,
    password: Option<String>,
    use_saved_password: Option<bool>,
) -> AppResult<()> {
    let id = normalize_device_id(&device_id)?;
    if state.server_state.borrow().device_id.as_deref() == Some(id.as_str()) {
        return Err(AppError::Validation("That is this device's own ID.".into()));
    }
    // A password means unattended access; it stays in memory on this computer.
    // When `use_saved_password` is true and no typed password was supplied, load the
    // remembered password straight from Windows Credential Manager without exposing it to JS.
    let typed = password.filter(|p| !p.is_empty());
    let resolved_password = match typed {
        Some(p) => Some(p),
        None if use_saved_password.unwrap_or(false) => state
            .saved_devices
            .password_for(&id)?
            .map(|z| z.to_string()),
        None => None,
    };
    if resolved_password.as_ref().is_some_and(|p| p.chars().count() > crate::unattended::MAX_PASSWORD_CHARS) {
        return Err(AppError::Validation("That password is too long.".into()));
    }
    state.saved_devices.touch_connected(&id);
    manager(&state)?.connect(id, mouse, keyboard, resolved_password).await
}

// --- Saved devices & favorites -----------------------------------------------------------

#[tauri::command]
pub fn list_saved_devices(state: State<'_, AppState>) -> Vec<crate::saved_devices::SavedDevice> {
    state.saved_devices.list()
}

#[tauri::command]
pub fn save_device(state: State<'_, AppState>, input: crate::saved_devices::UpsertSavedDevice) -> AppResult<crate::saved_devices::SavedDevice> {
    let saved = state.saved_devices.upsert(input)?;
    tracing::info!(device_id = %saved.device_id, favorite = saved.favorite, has_password = saved.has_saved_password, "saved device updated");
    Ok(saved)
}

#[tauri::command]
pub fn toggle_favorite_device(state: State<'_, AppState>, device_id: String) -> AppResult<crate::saved_devices::SavedDevice> {
    state.saved_devices.toggle_favorite(&device_id)
}

#[tauri::command]
pub fn remove_saved_device(state: State<'_, AppState>, device_id: String) -> AppResult<()> {
    state.saved_devices.remove(&device_id)
}

// --- Unattended access -------------------------------------------------------------------

#[tauri::command]
pub fn unattended_state(state: State<'_, AppState>) -> crate::unattended::UnattendedView {
    state.unattended.view()
}

/// Turns unattended access on, or changes its options. `password` is required to turn it
/// on and replaces the current one when given.
#[tauri::command]
pub async fn unattended_configure(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    password: Option<String>,
    allow_mouse: bool,
    allow_keyboard: bool,
    allowed_ids: Vec<String>,
) -> AppResult<crate::unattended::UnattendedView> {
    let was_enabled = state.unattended.is_enabled();
    let store = std::sync::Arc::clone(&state.unattended);
    let device_id = state.server_state.borrow().device_id.clone();
    let password = password.filter(|p| !p.is_empty()).map(zeroize::Zeroizing::new);
    // Argon2id takes a moment: keep it off the UI thread.
    let view = tokio::task::spawn_blocking(move || {
        store.configure(password.as_deref().map(String::as_str), allow_mouse, allow_keyboard, &allowed_ids, device_id.as_deref())
    })
    .await
    .map_err(|e| AppError::Platform(format!("saving unattended access: {e}")))??;
    tracing::info!(allow_mouse, allow_keyboard, allow_list = view.allowed_ids.len(), "unattended access turned on or changed");
    // Ensure ChuweyDesk starts automatically at Windows sign-in when unattended access is turned on.
    if !was_enabled && view.enabled && state.profile.is_none() && !state.settings.get().start_at_login {
        let patch = SettingsPatch { start_at_login: Some(true), ..Default::default() };
        if let Err(e) = state.settings.update(patch) {
            tracing::warn!("could not enable start_at_login for unattended access: {e}");
        } else {
            apply_start_at_login(&app, true);
        }
    }
    if let Some(m) = state.connections.as_ref() {
        m.sync_unattended_flag().await;
    }
    Ok(view)
}

/// Turns unattended access off and deletes the stored password verifier.
#[tauri::command]
pub async fn unattended_disable(state: State<'_, AppState>) -> AppResult<crate::unattended::UnattendedView> {
    let view = state.unattended.disable()?;
    tracing::info!("unattended access turned off");
    if let Some(m) = state.connections.as_ref() {
        m.sync_unattended_flag().await;
    }
    Ok(view)
}

/// Viewer: answers the host's unattended challenge (see unattended.rs).
#[tauri::command]
pub async fn viewer_unattended_proof(
    state: State<'_, AppState>,
    session_id: String,
    challenge: crate::unattended::Challenge,
    host_fingerprint: String,
    viewer_fingerprint: String,
) -> AppResult<String> {
    manager(&state)?.viewer_unattended_proof(&session_id, challenge, host_fingerprint, viewer_fingerprint).await
}

#[tauri::command]
pub async fn cancel_connection(state: State<'_, AppState>) -> AppResult<()> {
    manager(&state)?.cancel().await
}

#[tauri::command]
pub fn dismiss_connection(state: State<'_, AppState>) -> AppResult<()> {
    manager(&state)?.dismiss();
    Ok(())
}

#[tauri::command]
pub async fn disconnect_session(state: State<'_, AppState>) -> AppResult<()> {
    manager(&state)?.disconnect().await
}

#[tauri::command]
pub async fn accept_request(state: State<'_, AppState>, session_id: String, mouse: bool, keyboard: bool) -> AppResult<()> {
    manager(&state)?.accept(session_id, mouse, keyboard).await
}

#[tauri::command]
pub async fn reject_request(state: State<'_, AppState>, session_id: String) -> AppResult<()> {
    manager(&state)?.reject(session_id).await
}

#[tauri::command]
pub async fn end_hosted_session(state: State<'_, AppState>) -> AppResult<()> {
    manager(&state)?.end_hosting().await
}

#[tauri::command]
pub async fn session_history(state: State<'_, AppState>) -> AppResult<Vec<RemoteSession>> {
    manager(&state)?.history(50).await
}

#[cfg(test)]
mod tests {
    use super::normalize_device_id;

    #[test]
    fn device_ids_are_normalized_and_validated() {
        assert_eq!(normalize_device_id("482 913-075").unwrap(), "482913075");
        assert!(normalize_device_id("082913075").is_err());
        assert!(normalize_device_id("48291307").is_err());
        assert!(normalize_device_id("48291307x").is_err());
    }
}

// --- Viewer media (Phase 4) ----------------------------------------------------------

#[tauri::command]
pub async fn viewer_ice_servers(state: State<'_, AppState>, session_id: String) -> AppResult<crate::server::api::IceServers> {
    manager(&state)?.viewer_ice_servers(&session_id).await
}

#[tauri::command]
pub async fn viewer_signal(state: State<'_, AppState>, session_id: String, signal: serde_json::Value) -> AppResult<()> {
    let settings = state.settings.get();
    manager(&state)?.viewer_signal(&session_id, signal, settings.quality, settings.max_fps).await
}

#[tauri::command]
pub async fn viewer_media_state(state: State<'_, AppState>, session_id: String, media_state: String) -> AppResult<()> {
    manager(&state)?.viewer_media_state(&session_id, &media_state).await
}

#[tauri::command]
pub fn viewer_pending_signals(state: State<'_, AppState>, session_id: String) -> AppResult<Vec<serde_json::Value>> {
    Ok(manager(&state)?.viewer_pending(&session_id))
}

// --- Startup and updates (Phase 7) ---------------------------------------------------

/// Adds or removes ChuweyDesk from the programs Windows starts at sign-in.
pub fn apply_start_at_login(app: &tauri::AppHandle, enabled: bool) {
    use tauri_plugin_autostart::ManagerExt;
    let launcher = app.autolaunch();
    let result = match (enabled, launcher.is_enabled().unwrap_or(false)) {
        (true, false) => launcher.enable(),
        (false, true) => launcher.disable(),
        _ => Ok(()),
    };
    if let Err(e) = result {
        tracing::warn!("could not change start-at-login: {e}");
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
}

/// The updater asks this ChuweyDesk server for releases; the download is accepted only
/// if its signature matches the public key built into the app.
fn updater(app: &tauri::AppHandle) -> AppResult<tauri_plugin_updater::Updater> {
    use tauri_plugin_updater::UpdaterExt;
    let base = crate::server::configured_server_url().ok_or_else(|| AppError::Validation("No ChuweyDesk server is configured.".into()))?;
    let endpoint = base
        .join("updates/{{target}}/{{arch}}/{{current_version}}")
        .map_err(|e| AppError::Platform(e.to_string()))?;
    app.updater_builder()
        .endpoints(vec![endpoint])
        .and_then(|b| b.build())
        .map_err(|e| AppError::Platform(format!("updater: {e}")))
}

#[tauri::command]
pub async fn check_for_update(app: tauri::AppHandle) -> AppResult<Option<UpdateInfo>> {
    let update = updater(&app)?.check().await.map_err(|e| AppError::Validation(format!("Could not check for updates: {e}")))?;
    Ok(update.map(|u| UpdateInfo { version: u.version, notes: u.body }))
}

/// Downloads, verifies and installs the update, then restarts ChuweyDesk.
#[tauri::command]
pub async fn install_update(app: tauri::AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    if state.connections.as_ref().is_some_and(|m| {
        let v = m.view();
        v.hosting.is_some() || v.outgoing.as_ref().is_some_and(|o| !o.state.is_terminal())
    }) {
        return Err(AppError::Validation("End the current session before updating.".into()));
    }
    let update = updater(&app)?
        .check()
        .await
        .map_err(|e| AppError::Validation(format!("Could not check for updates: {e}")))?
        .ok_or_else(|| AppError::Validation("ChuweyDesk is up to date.".into()))?;
    tracing::info!(version = %update.version, "installing update");
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| AppError::Validation(format!("The update was not installed: {e}")))?;
    app.restart();
}
