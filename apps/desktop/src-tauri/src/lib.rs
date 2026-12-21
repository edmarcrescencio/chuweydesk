//! ChuweyDesk desktop client core.
//!
//! Module map:
//! - `platform`    OS integration behind traits (system info, displays; capture and input later)
//! - `identity`    persistent, random local installation identity
//! - `settings`    validated user preferences
//! - `server`      backend registration, credentials (Credential Manager), presence, realtime
//! - `connection`  connection requests: outgoing, incoming and hosted sessions
//! - `session`     connection session state machine
//! - `commands`    Tauri commands exposed to the React UI
//! - `logging`     stdout + rotating file logs

pub mod commands;
pub mod connection;
pub mod error;
pub mod identity;
pub mod logging;
pub mod notifications;
pub mod media;
pub mod platform;
pub mod saved_devices;
pub mod server;
pub mod session;
pub mod settings;
pub mod unattended;

use std::{path::PathBuf, sync::Arc, time::Duration};

use tauri::{
    Emitter, Manager, UserAttentionType, WindowEvent,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tokio::sync::{Notify, mpsc, watch};

use crate::{
    connection::ConnectionManager,
    platform::{NativePlatform, SystemInfoProvider},
    server::{DeviceProfile, Registrar, ServerState, api::HttpApi, credentials::KeyringStore, realtime},
    settings::SettingsStore,
};

/// Event the UI listens to for server connection changes.
pub const SERVER_STATE_EVENT: &str = "server-state";
/// Event the UI listens to for connection request/session changes.
pub const CONNECTIONS_EVENT: &str = "connections-state";
/// Offer/ICE candidates from the host, for the viewer's RTCPeerConnection.
pub const MEDIA_SIGNAL_EVENT: &str = "media-signal";
/// Passed when Windows starts the app at sign-in: start minimized.
const AUTOSTART_ARG: &str = "--autostart";

/// Shared state managed by Tauri and available to every command.
pub struct AppState {
    pub settings: SettingsStore,
    pub platform: NativePlatform,
    pub log_dir: PathBuf,
    pub profile: Option<String>,
    pub server_state: watch::Receiver<ServerState>,
    /// Wakes the registrar to push a changed device name to the server.
    pub device_name_changed: Arc<Notify>,
    /// None when no server is configured.
    pub connections: Option<Arc<ConnectionManager>>,
    /// Unattended access settings and password verifier.
    pub unattended: Arc<unattended::UnattendedStore>,
    /// Saved remote devices (favorites + remembered credentials in Credential Manager).
    pub saved_devices: saved_devices::SavedDevicesStore,
}

/// Optional `CHUWEYDESK_PROFILE` (lowercase letters/digits, ≤ 16 chars) gives this process
/// its own identity, settings and logs, so several clients can run on one PC for testing.
fn profile_from_env() -> Option<String> {
    let p = std::env::var("CHUWEYDESK_PROFILE").ok()?;
    let valid = !p.is_empty() && p.len() <= 16 && p.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    if !valid {
        eprintln!("ignoring invalid CHUWEYDESK_PROFILE (use 1-16 lowercase letters or digits)");
    }
    valid.then_some(p)
}

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();
    // One instance per user, so two copies never both answer connection requests. Test
    // profiles (CHUWEYDESK_PROFILE) are exempt so several clients can run side by side.
    // Must be the first plugin registered.
    if profile_from_env().is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }));
    }
    builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::Builder::new().args([AUTOSTART_ARG]).build())
        .setup(|app| {
            let profile = profile_from_env();
            let scoped = |dir: PathBuf| match &profile {
                Some(p) => dir.join("profiles").join(p),
                None => dir,
            };
            let paths = app.path();
            let log_dir = scoped(paths.app_log_dir()?);
            let data_dir = scoped(paths.app_data_dir()?);
            let config_dir = scoped(paths.app_config_dir()?);

            let guard = logging::init(&log_dir)?;
            // Keep the log writer alive for the whole process.
            app.manage(guard);
            tracing::info!(version = env!("CARGO_PKG_VERSION"), profile = ?profile, "ChuweyDesk starting");

            let identity = identity::load_or_create(&data_dir)?;
            let settings = SettingsStore::open(&config_dir)?;
            let unattended = Arc::new(unattended::UnattendedStore::open(
                &config_dir,
                Box::new(unattended::KeyringSecret::new(profile.as_deref())),
            )?);
            let saved_devices = saved_devices::SavedDevicesStore::open(
                &config_dir,
                Box::new(saved_devices::KeyringSavedPasswords::new(profile.as_deref())),
            )?;

            // The main window is created here (not from config) so each profile gets its own
            // WebView2 data folder: two processes sharing one folder interfere.
            let mut window_config = app.config().app.windows.first().cloned().ok_or("missing window config")?;
            if let Some(p) = &profile {
                window_config.title = format!("ChuweyDesk — {p}");
            }
            let webview_dir = scoped(paths.app_local_data_dir()?).join("webview");
            let window = tauri::WebviewWindowBuilder::from_config(app.handle(), &window_config)?
                .data_directory(webview_dir)
                .build()?;

            // System tray icon so ChuweyDesk can keep running in the background when
            // unattended access is enabled (and always gives an explicit Quit action).
            let show_item = MenuItem::with_id(app, "show", "Open ChuweyDesk", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit ChuweyDesk", true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&show_item, &quit_item])?;
            let mut tray = TrayIconBuilder::with_id("main-tray")
                .tooltip(&window_config.title)
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        show_main_window(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;

            // When unattended access is on, closing the window hides it to the tray
            // instead of exiting so this computer stays reachable in the background.
            let unattended_for_close = Arc::clone(&unattended);
            let window_for_close = window.clone();
            window.on_window_event(move |event| {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    if unattended_for_close.is_enabled() {
                        api.prevent_close();
                        let _ = window_for_close.hide();
                        tracing::info!("window closed with unattended access enabled; continuing in background tray");
                    }
                }
            });

            if std::env::args().any(|a| a == AUTOSTART_ARG) {
                if unattended.is_enabled() {
                    let _ = window.hide();
                } else {
                    let _ = window.minimize();
                }
            }
            // Keep Windows' sign-in entry in step with the setting (e.g. after reinstall).
            if profile.is_none() {
                commands::apply_start_at_login(app.handle(), settings.get().start_at_login);
            }
            let platform = NativePlatform;
            let system = platform.system_info()?;

            let server_url = server::configured_server_url();
            let (state_tx, state_rx) = watch::channel(ServerState {
                server_url: server_url.as_ref().map(|u| u.origin().ascii_serialization()),
                ..ServerState::unconfigured()
            });
            let device_name_changed = Arc::new(Notify::new());

            // Forward server state changes to the UI.
            let handle = app.handle().clone();
            let mut rx = state_rx.clone();
            tauri::async_runtime::spawn(async move {
                while rx.changed().await.is_ok() {
                    let state = rx.borrow_and_update().clone();
                    let _ = handle.emit(SERVER_STATE_EVENT, state);
                }
            });

            let mut connections = None;
            match server_url {
                Some(url) => {
                    tracing::info!(server = %url.origin().ascii_serialization(), "connecting to server");
                    let api = HttpApi::new(url)?;

                    let handle = app.handle().clone();
                    let profile_fn = Arc::new(move || {
                        // AppState is managed at the end of setup; the registrar may run first.
                        let custom = handle.try_state::<AppState>().and_then(|s| s.settings.get().device_name);
                        DeviceProfile {
                            device_name: custom.unwrap_or_else(|| system.hostname.clone()),
                            platform: system.platform.to_string(),
                            platform_version: system.os_version.clone(),
                        }
                    });
                    let registrar = Registrar::new(api.clone(), KeyringStore, data_dir, identity, profile_fn, state_tx);
                    let tokens = registrar.tokens();

                    let emit_handle = app.handle().clone();
                    let notifier = notifications::Notifier::new(app.handle().clone());
                    let attention_handle = app.handle().clone();
                    let signal_handle = app.handle().clone();
                    let manager = ConnectionManager::new(
                        api.clone(),
                        Arc::clone(&unattended),
                        tokens.clone(),
                        move |view| {
                            let _ = emit_handle.emit(CONNECTIONS_EVENT, view);
                            notifier.on_change(view);
                        },
                        // An incoming request must never go unnoticed: show, flash and raise the window.
                        move || {
                            if let Some(w) = attention_handle.get_webview_window("main") {
                                let _ = w.show();
                                let _ = w.unminimize();
                                let _ = w.request_user_attention(Some(UserAttentionType::Critical));
                            }
                        },
                        move |signal| {
                            let _ = signal_handle.emit(MEDIA_SIGNAL_EVENT, signal);
                        },
                    );
                    connections = Some(manager.clone());

                    tauri::async_runtime::spawn(registrar.run(device_name_changed.clone()));

                    let (rt_tx, mut rt_rx) = mpsc::unbounded_channel();
                    tauri::async_runtime::spawn(realtime::run(api, tokens, rt_tx));

                    let m = manager.clone();
                    tauri::async_runtime::spawn(async move {
                        while let Some(msg) = rt_rx.recv().await {
                            m.handle_realtime(msg).await;
                        }
                    });

                    tauri::async_runtime::spawn(async move {
                        let mut ticker = tokio::time::interval(Duration::from_secs(1));
                        loop {
                            ticker.tick().await;
                            manager.tick().await;
                        }
                    });
                }
                None => tracing::warn!("no server URL configured; running offline"),
            }

            app.manage(AppState {
                settings,
                platform,
                log_dir,
                profile,
                server_state: state_rx,
                device_name_changed,
                connections,
                unattended,
                saved_devices,
            });

            tracing::info!("native services initialized");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::list_displays,
            commands::get_settings,
            commands::update_settings,
            commands::server_state,
            commands::connections_state,
            commands::connect_to_device,
            commands::unattended_state,
            commands::unattended_configure,
            commands::unattended_disable,
            commands::viewer_unattended_proof,
            commands::cancel_connection,
            commands::dismiss_connection,
            commands::disconnect_session,
            commands::accept_request,
            commands::reject_request,
            commands::end_hosted_session,
            commands::session_history,
            commands::viewer_ice_servers,
            commands::viewer_signal,
            commands::viewer_media_state,
            commands::viewer_pending_signals,
            commands::check_for_update,
            commands::install_update,
            commands::list_saved_devices,
            commands::save_device,
            commands::toggle_favorite_device,
            commands::remove_saved_device,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ChuweyDesk");
}
