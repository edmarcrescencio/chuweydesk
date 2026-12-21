//! Session management. Phase 1 holds the state machine; signaling (Phase 3) and the
//! WebRTC media pipeline (Phase 4) drive it.

pub mod state;

pub use state::{SessionMachine, SessionState};
