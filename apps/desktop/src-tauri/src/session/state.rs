//! Connection session state machine.
//!
//! Every session (outgoing or incoming) moves through these states. Transitions not
//! listed in [`SessionState::can_transition_to`] are rejected, so a late or replayed
//! event (for example an `accepted` after the request expired) cannot push a session
//! into a state it should not reach.
//!
//! ```text
//! idle -> resolving_device -> requesting -> awaiting_approval -> approved
//!      -> negotiating -> connecting -> connected <-> reconnecting
//!      -> disconnecting -> disconnected
//! failure exits: failed / rejected / expired (terminal, like disconnected)
//! ```

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Idle,
    ResolvingDevice,
    Requesting,
    AwaitingApproval,
    Approved,
    Negotiating,
    Connecting,
    Connected,
    Reconnecting,
    Disconnecting,
    Disconnected,
    Failed,
    Rejected,
    Expired,
}

impl SessionState {
    pub const ALL: [SessionState; 14] = [
        Self::Idle,
        Self::ResolvingDevice,
        Self::Requesting,
        Self::AwaitingApproval,
        Self::Approved,
        Self::Negotiating,
        Self::Connecting,
        Self::Connected,
        Self::Reconnecting,
        Self::Disconnecting,
        Self::Disconnected,
        Self::Failed,
        Self::Rejected,
        Self::Expired,
    ];

    /// Terminal states end a session; a new attempt starts a new session from `Idle`.
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Disconnected | Self::Failed | Self::Rejected | Self::Expired)
    }

    /// States in which the screen may be streamed and input processed.
    pub fn is_live(self) -> bool {
        matches!(self, Self::Connected)
    }

    pub fn can_transition_to(self, next: SessionState) -> bool {
        use SessionState::*;
        match (self, next) {
            // Outgoing request path. An incoming request starts at AwaitingApproval.
            (Idle, ResolvingDevice) | (Idle, AwaitingApproval) => true,
            (ResolvingDevice, Requesting) | (ResolvingDevice, Failed) => true,
            (Requesting, AwaitingApproval) | (Requesting, Failed) => true,
            (AwaitingApproval, Approved | Rejected | Expired | Failed | Disconnected) => true,
            // Media setup.
            (Approved, Negotiating | Failed | Disconnecting) => true,
            (Negotiating, Connecting | Failed | Disconnecting) => true,
            (Connecting, Connected | Failed | Disconnecting) => true,
            // Live session and recovery from network interruptions.
            (Connected, Reconnecting | Disconnecting | Failed) => true,
            (Reconnecting, Connected | Disconnecting | Failed) => true,
            (Disconnecting, Disconnected) => true,
            // Cancelling before approval ends the session directly (pending requests).
            (ResolvingDevice | Requesting, Disconnected) => true,
            _ => false,
        }
    }
}

impl std::fmt::Display for SessionState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = serde_json::to_value(self).ok().and_then(|v| v.as_str().map(String::from));
        f.write_str(s.as_deref().unwrap_or("unknown"))
    }
}

/// Tracks one session's current state and enforces valid transitions.
#[derive(Debug, Clone)]
pub struct SessionMachine {
    state: SessionState,
    history: Vec<SessionState>,
}

impl Default for SessionMachine {
    fn default() -> Self {
        Self { state: SessionState::Idle, history: vec![SessionState::Idle] }
    }
}

impl SessionMachine {
    pub fn state(&self) -> SessionState {
        self.state
    }

    pub fn history(&self) -> &[SessionState] {
        &self.history
    }

    pub fn transition(&mut self, next: SessionState) -> AppResult<SessionState> {
        if !self.state.can_transition_to(next) {
            return Err(AppError::InvalidTransition {
                from: self.state.to_string(),
                to: next.to_string(),
            });
        }
        tracing::debug!(from = %self.state, to = %next, "session transition");
        self.state = next;
        self.history.push(next);
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::SessionState::*;
    use super::*;

    fn run(steps: &[SessionState]) -> AppResult<SessionMachine> {
        let mut m = SessionMachine::default();
        for s in steps {
            m.transition(*s)?;
        }
        Ok(m)
    }

    #[test]
    fn full_outgoing_happy_path() {
        let m = run(&[
            ResolvingDevice, Requesting, AwaitingApproval, Approved, Negotiating, Connecting,
            Connected, Reconnecting, Connected, Disconnecting, Disconnected,
        ])
        .unwrap();
        assert_eq!(m.state(), Disconnected);
        assert!(m.state().is_terminal());
    }

    #[test]
    fn incoming_request_starts_at_awaiting_approval() {
        assert_eq!(run(&[AwaitingApproval, Rejected]).unwrap().state(), Rejected);
    }

    #[test]
    fn cannot_skip_approval() {
        let err = run(&[ResolvingDevice, Requesting, Connected]).unwrap_err();
        assert!(matches!(err, AppError::InvalidTransition { .. }));
        assert!(run(&[AwaitingApproval, Connected]).is_err());
        assert!(run(&[AwaitingApproval, Negotiating]).is_err());
    }

    #[test]
    fn late_accept_after_expiry_is_rejected() {
        assert!(run(&[AwaitingApproval, Expired, Approved]).is_err());
    }

    #[test]
    fn terminal_states_have_no_exits() {
        for t in SessionState::ALL.into_iter().filter(|s| s.is_terminal()) {
            for next in SessionState::ALL {
                assert!(!t.can_transition_to(next), "{t} -> {next} should be invalid");
            }
        }
    }

    #[test]
    fn only_connected_is_live() {
        let live: Vec<_> = SessionState::ALL.into_iter().filter(|s| s.is_live()).collect();
        assert_eq!(live, vec![Connected]);
    }

    #[test]
    fn failed_transition_leaves_state_unchanged() {
        let mut m = run(&[ResolvingDevice]).unwrap();
        assert!(m.transition(Connected).is_err());
        assert_eq!(m.state(), ResolvingDevice);
        assert_eq!(m.history(), &[Idle, ResolvingDevice]);
    }

    #[test]
    fn display_uses_snake_case() {
        assert_eq!(AwaitingApproval.to_string(), "awaiting_approval");
    }
}
