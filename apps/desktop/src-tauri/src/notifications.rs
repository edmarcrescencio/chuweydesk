//! Windows notifications for events the user must not miss: an incoming request, and a
//! session ending. Controlled by the "Show notifications" setting. Notifications never
//! include screen content; only the other device's name and ID.

use std::sync::Mutex;

use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::{AppState, connection::ConnectionsView, session::SessionState};

pub struct Notifier {
    app: AppHandle,
    previous: Mutex<ConnectionsView>,
}

/// What changed between two views that deserves a notification.
pub fn changes(prev: &ConnectionsView, next: &ConnectionsView) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let name = |s: &crate::server::api::RemoteSession| {
        s.remote_device.as_ref().map_or_else(|| "A device".to_string(), |d| format!("{} ({})", d.device_name, d.device_id))
    };
    for r in next.incoming.iter().filter(|r| !prev.incoming.iter().any(|p| p.session_id == r.session_id)) {
        out.push(("Connection request".into(), format!("{} wants to connect to this computer. Open ChuweyDesk to accept or decline.", name(r))));
    }
    if let (Some(h), None) = (&prev.hosting, &next.hosting) {
        out.push(("Session ended".into(), format!("{} is no longer connected to this computer.", name(h))));
    }
    let live = |s: SessionState| matches!(s, SessionState::Approved | SessionState::Negotiating | SessionState::Connecting | SessionState::Connected | SessionState::Reconnecting);
    if let (Some(p), Some(n)) = (&prev.outgoing, &next.outgoing) {
        if live(p.state) && matches!(n.state, SessionState::Disconnected | SessionState::Failed) {
            let who = n.session.as_ref().map(name).unwrap_or_else(|| n.target_id.clone());
            out.push(("Session ended".into(), format!("Your session with {who} has ended.")));
        }
    }
    out
}

/// Shown even when notifications are turned off: someone is on this computer without
/// anyone having approved it here.
pub fn security_notices(prev: &ConnectionsView, next: &ConnectionsView) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(h) = next.hosting.as_ref().filter(|h| h.access_mode == "unattended") {
        if prev.hosting.as_ref().is_none_or(|p| p.session_id != h.session_id) {
            let who = h.remote_device.as_ref().map_or_else(|| "A device".to_string(), |d| format!("{} ({})", d.device_name, d.device_id));
            out.push((
                "Unattended session".into(),
                format!("{who} is connecting with this computer's unattended access password. Open ChuweyDesk to end the session."),
            ));
        }
    }
    out
}

impl Notifier {
    pub fn new(app: AppHandle) -> Self {
        Self { app, previous: Mutex::new(ConnectionsView::default()) }
    }

    pub fn on_change(&self, view: &ConnectionsView) {
        let prev = std::mem::replace(&mut *self.previous.lock().expect("notifier lock"), view.clone());
        let enabled = self.app.try_state::<AppState>().is_none_or(|s| s.settings.get().notifications);
        let mut notices = security_notices(&prev, view);
        if enabled {
            notices.extend(changes(&prev, view));
        }
        for (title, body) in notices {
            if let Err(e) = self.app.notification().builder().title(title).body(body).show() {
                tracing::warn!("could not show notification: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::api::{Permissions, RemoteSession, RemoteSessionDevice};

    fn s(id: &str) -> RemoteSession {
        RemoteSession {
            access_mode: "attended".into(),
            session_id: id.into(), status: "awaiting_approval".into(), role: "target".into(),
            remote_device: Some(RemoteSessionDevice { device_id: "733308937".into(), device_name: "Office".into() }),
            permissions: Permissions::default(), requested_at: None, expires_at: None, approved_at: None,
            started_at: None, ended_at: None, duration_seconds: None, disconnect_reason: None,
        }
    }

    #[test]
    fn notifies_new_requests_once() {
        let empty = ConnectionsView::default();
        let one = ConnectionsView { incoming: vec![s("a")], ..Default::default() };
        assert_eq!(changes(&empty, &one).len(), 1);
        assert!(changes(&empty, &one)[0].1.contains("Office (733308937)"));
        assert!(changes(&one, &one).is_empty());
    }

    #[test]
    fn unattended_sessions_always_raise_a_notice_once() {
        let mut u = s("u");
        u.access_mode = "unattended".into();
        let hosting = ConnectionsView { hosting: Some(u), ..Default::default() };
        let notice = security_notices(&ConnectionsView::default(), &hosting);
        assert_eq!(notice.len(), 1);
        assert!(notice[0].1.contains("Office (733308937)"));
        assert!(security_notices(&hosting, &hosting).is_empty());
        let attended = ConnectionsView { hosting: Some(s("a")), ..Default::default() };
        assert!(security_notices(&ConnectionsView::default(), &attended).is_empty());
    }

    #[test]
    fn notifies_when_a_hosted_session_ends() {
        let hosting = ConnectionsView { hosting: Some(s("h")), ..Default::default() };
        let ended = changes(&hosting, &ConnectionsView::default());
        assert_eq!(ended[0].0, "Session ended");
    }
}
