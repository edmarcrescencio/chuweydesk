//! Remote input on the controlled computer (Phase 5).
//!
//! The viewer sends compact JSON messages over the `input` WebRTC data channel
//! (ordered, reliable, DTLS-encrypted). Everything here runs on the controlled computer
//! and is the authority on what gets injected:
//!
//! - **Permissions:** mouse messages are dropped unless the session grants mouse
//!   control, key messages unless it grants keyboard control. The grant comes from the
//!   server's session record, never from the viewer.
//! - **Coordinates:** the viewer sends positions normalised to the shared display
//!   (0..=65535 on each axis); they are mapped to that display's pixels here, so a
//!   viewer can't address points outside it.
//! - **Keys:** physical keys (`KeyboardEvent.code`) map to scan codes, so the controlled
//!   computer's own keyboard layout decides the character, like a local keyboard.
//! - **Rate:** at most [`MAX_EVENTS_PER_SEC`]; excess is dropped.
//! - **Cleanup:** keys and buttons still held are released when the session ends or
//!   the viewer loses focus, so nothing stays stuck down.
//!
//! Keystrokes are never logged; only counts of dropped events are.

use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

use serde::Deserialize;

use crate::{platform::DisplayInfo, server::api::Permissions};

pub const MAX_EVENTS_PER_SEC: u32 = 600;
/// Largest wheel step accepted in one message (10 notches of 120).
const MAX_WHEEL: i32 = 1200;

/// Messages from the viewer. Field names are short to keep mouse moves small.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "t")]
pub enum InputMessage {
    /// Pointer moved to (x, y), normalised 0..=65535 over the shared display.
    #[serde(rename = "mv")]
    Move { x: u16, y: u16 },
    /// Button `b` (0 left, 1 middle, 2 right) pressed (`d`) or released at (x, y).
    #[serde(rename = "mb")]
    Button { b: u8, d: bool, x: u16, y: u16 },
    /// Wheel delta in Windows units (120 = one notch); positive dy scrolls up.
    #[serde(rename = "wh")]
    Wheel { dx: i32, dy: i32 },
    /// Physical key `code` (KeyboardEvent.code) down (`d`) or up.
    #[serde(rename = "k")]
    Key { code: String, d: bool },
    /// Release everything held (viewer lost focus).
    #[serde(rename = "rel")]
    ReleaseAll,
    /// Switch the shared display (handled by the host session, not injected).
    #[serde(rename = "disp")]
    SelectDisplay { id: String },
    /// Viewer muted or unmuted remote audio (handled by the host session, not injected).
    #[serde(rename = "audio")]
    AudioMute { muted: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

/// What the OS layer must do. Implemented with `SendInput` on Windows and by a recorder
/// in tests.
pub trait Injector {
    /// Absolute position in virtual-desktop pixels.
    fn move_to(&mut self, x: i32, y: i32);
    fn button(&mut self, button: MouseButton, down: bool);
    /// Moves to `(x, y)` and presses/releases `button` in a single atomic OS call when supported.
    fn move_and_button(&mut self, x: i32, y: i32, button: MouseButton, down: bool) {
        self.move_to(x, y);
        self.button(button, down);
    }
    fn wheel(&mut self, dx: i32, dy: i32);
    fn key(&mut self, scan: u16, extended: bool, down: bool);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InputStats {
    pub injected: u64,
    pub denied: u64,
    pub rate_limited: u64,
    pub invalid: u64,
}

/// Applies viewer messages under the session's permissions.
pub struct InputGate {
    permissions: Permissions,
    display: DisplayInfo,
    keys_down: HashSet<(u16, bool)>,
    buttons_down: HashSet<MouseButton>,
    window_start: Instant,
    window_count: u32,
    pub stats: InputStats,
}

impl InputGate {
    pub fn new(permissions: Permissions, display: DisplayInfo) -> Self {
        Self {
            permissions,
            display,
            keys_down: HashSet::new(),
            buttons_down: HashSet::new(),
            window_start: Instant::now(),
            window_count: 0,
            stats: InputStats::default(),
        }
    }

    /// The shared display changed: positions now map onto the new one.
    pub fn set_display(&mut self, display: DisplayInfo) {
        self.display = display;
    }

    fn allow_rate(&mut self) -> bool {
        if self.window_start.elapsed() >= Duration::from_secs(1) {
            self.window_start = Instant::now();
            self.window_count = 0;
        }
        self.window_count += 1;
        self.window_count <= MAX_EVENTS_PER_SEC
    }

    /// Maps a normalised position onto the shared display's pixels.
    pub fn to_pixels(&self, x: u16, y: u16) -> (i32, i32) {
        let d = &self.display;
        let px = d.x + ((f64::from(x) / 65535.0) * f64::from(d.width.saturating_sub(1))).round() as i32;
        let py = d.y + ((f64::from(y) / 65535.0) * f64::from(d.height.saturating_sub(1))).round() as i32;
        (px, py)
    }

    pub fn apply(&mut self, msg: &InputMessage, out: &mut impl Injector) {
        if matches!(msg, InputMessage::SelectDisplay { .. } | InputMessage::AudioMute { .. }) {
            return;
        }
        // Only high-frequency pointer moves are subject to the per-second rate cap;
        // discrete clicks, keys, wheel, and release-all are never starved by move floods.
        if matches!(msg, InputMessage::Move { .. }) && !self.allow_rate() {
            self.stats.rate_limited += 1;
            return;
        }
        match msg {
            InputMessage::Move { x, y } => {
                if !self.permissions.mouse {
                    return self.deny();
                }
                let (px, py) = self.to_pixels(*x, *y);
                out.move_to(px, py);
            }
            InputMessage::Button { b, d, x, y } => {
                if !self.permissions.mouse {
                    return self.deny();
                }
                let button = match b {
                    0 => MouseButton::Left,
                    1 => MouseButton::Middle,
                    2 => MouseButton::Right,
                    _ => return self.invalid(),
                };
                // Ignore a release for a button we never pressed (e.g. pressed before
                // control was granted) and repeated presses.
                if *d == self.buttons_down.contains(&button) {
                    return;
                }
                let (px, py) = self.to_pixels(*x, *y);
                out.move_and_button(px, py, button, *d);
                if *d {
                    self.buttons_down.insert(button);
                } else {
                    self.buttons_down.remove(&button);
                }
            }
            InputMessage::Wheel { dx, dy } => {
                if !self.permissions.mouse {
                    return self.deny();
                }
                out.wheel((*dx).clamp(-MAX_WHEEL, MAX_WHEEL), (*dy).clamp(-MAX_WHEEL, MAX_WHEEL));
            }
            InputMessage::Key { code, d } => {
                if !self.permissions.keyboard {
                    return self.deny();
                }
                let Some((scan, extended)) = scan_code(code) else { return self.invalid() };
                if !*d && !self.keys_down.contains(&(scan, extended)) {
                    return; // release of a key we never pressed
                }
                out.key(scan, extended, *d);
                if *d {
                    self.keys_down.insert((scan, extended));
                } else {
                    self.keys_down.remove(&(scan, extended));
                }
            }
            InputMessage::ReleaseAll => return self.release_all(out),
            InputMessage::SelectDisplay { .. } | InputMessage::AudioMute { .. } => unreachable!("handled above"),
        }
        self.stats.injected += 1;
    }

    /// Releases everything still held down. Called on focus loss and session end.
    pub fn release_all(&mut self, out: &mut impl Injector) {
        for (scan, ext) in self.keys_down.drain() {
            out.key(scan, ext, false);
        }
        for b in self.buttons_down.drain() {
            out.button(b, false);
        }
    }

    fn deny(&mut self) {
        self.stats.denied += 1;
    }

    fn invalid(&mut self) {
        self.stats.invalid += 1;
    }
}

/// Maps `KeyboardEvent.code` to a PC/AT set-1 scan code and whether it is an extended
/// (E0-prefixed) key. Physical positions, independent of keyboard layout.
pub fn scan_code(code: &str) -> Option<(u16, bool)> {
    const LETTERS: [(&str, u16); 26] = [
        ("KeyQ", 0x10), ("KeyW", 0x11), ("KeyE", 0x12), ("KeyR", 0x13), ("KeyT", 0x14), ("KeyY", 0x15),
        ("KeyU", 0x16), ("KeyI", 0x17), ("KeyO", 0x18), ("KeyP", 0x19), ("KeyA", 0x1E), ("KeyS", 0x1F),
        ("KeyD", 0x20), ("KeyF", 0x21), ("KeyG", 0x22), ("KeyH", 0x23), ("KeyJ", 0x24), ("KeyK", 0x25),
        ("KeyL", 0x26), ("KeyZ", 0x2C), ("KeyX", 0x2D), ("KeyC", 0x2E), ("KeyV", 0x2F), ("KeyB", 0x30),
        ("KeyN", 0x31), ("KeyM", 0x32),
    ];
    if let Some((_, s)) = LETTERS.iter().find(|(c, _)| *c == code) {
        return Some((*s, false));
    }
    if let Some(d) = code.strip_prefix("Digit").and_then(|d| d.parse::<u16>().ok()).filter(|d| *d <= 9) {
        return Some((if d == 0 { 0x0B } else { 0x01 + d }, false));
    }
    if let Some(n) = code.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()) {
        return match n {
            1..=10 => Some((0x3A + n, false)),
            11 => Some((0x57, false)),
            12 => Some((0x58, false)),
            _ => None,
        };
    }
    let (scan, ext) = match code {
        "Escape" => (0x01, false),
        "Minus" => (0x0C, false),
        "Equal" => (0x0D, false),
        "Backspace" => (0x0E, false),
        "Tab" => (0x0F, false),
        "BracketLeft" => (0x1A, false),
        "BracketRight" => (0x1B, false),
        "Enter" => (0x1C, false),
        "ControlLeft" => (0x1D, false),
        "Semicolon" => (0x27, false),
        "Quote" => (0x28, false),
        "Backquote" => (0x29, false),
        "ShiftLeft" => (0x2A, false),
        "Backslash" => (0x2B, false),
        "Comma" => (0x33, false),
        "Period" => (0x34, false),
        "Slash" => (0x35, false),
        "ShiftRight" => (0x36, false),
        "NumpadMultiply" => (0x37, false),
        "AltLeft" => (0x38, false),
        "Space" => (0x39, false),
        "CapsLock" => (0x3A, false),
        "NumLock" => (0x45, false),
        "ScrollLock" => (0x46, false),
        "Numpad7" => (0x47, false),
        "Numpad8" => (0x48, false),
        "Numpad9" => (0x49, false),
        "NumpadSubtract" => (0x4A, false),
        "Numpad4" => (0x4B, false),
        "Numpad5" => (0x4C, false),
        "Numpad6" => (0x4D, false),
        "NumpadAdd" => (0x4E, false),
        "Numpad1" => (0x4F, false),
        "Numpad2" => (0x50, false),
        "Numpad3" => (0x51, false),
        "Numpad0" => (0x52, false),
        "NumpadDecimal" => (0x53, false),
        "IntlBackslash" => (0x56, false),
        // Extended keys (E0 prefix).
        "NumpadEnter" => (0x1C, true),
        "ControlRight" => (0x1D, true),
        "NumpadDivide" => (0x35, true),
        "PrintScreen" => (0x37, true),
        "AltRight" => (0x38, true),
        "Home" => (0x47, true),
        "ArrowUp" => (0x48, true),
        "PageUp" => (0x49, true),
        "ArrowLeft" => (0x4B, true),
        "ArrowRight" => (0x4D, true),
        "End" => (0x4F, true),
        "ArrowDown" => (0x50, true),
        "PageDown" => (0x51, true),
        "Insert" => (0x52, true),
        "Delete" => (0x53, true),
        "MetaLeft" => (0x5B, true),
        "MetaRight" => (0x5C, true),
        "ContextMenu" => (0x5D, true),
        _ => return None,
    };
    Some((scan, ext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder(Vec<String>);
    impl Injector for Recorder {
        fn move_to(&mut self, x: i32, y: i32) {
            self.0.push(format!("move {x},{y}"));
        }
        fn button(&mut self, b: MouseButton, d: bool) {
            self.0.push(format!("{b:?} {}", if d { "down" } else { "up" }));
        }
        fn wheel(&mut self, dx: i32, dy: i32) {
            self.0.push(format!("wheel {dx},{dy}"));
        }
        fn key(&mut self, s: u16, e: bool, d: bool) {
            self.0.push(format!("key {s:#x}{} {}", if e { "e" } else { "" }, if d { "down" } else { "up" }));
        }
    }

    fn display(x: i32, y: i32) -> DisplayInfo {
        DisplayInfo { id: "\\\\.\\DISPLAY2".into(), name: "Display 2".into(), x, y, width: 1920, height: 1080, is_primary: false }
    }

    fn gate(mouse: bool, keyboard: bool) -> InputGate {
        InputGate::new(Permissions { view_screen: true, mouse, keyboard }, display(-1920, 5))
    }

    fn parse(json: &str) -> InputMessage {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn parses_wire_messages() {
        assert_eq!(parse(r#"{"t":"mv","x":10,"y":20}"#), InputMessage::Move { x: 10, y: 20 });
        assert_eq!(parse(r#"{"t":"k","code":"KeyA","d":true}"#), InputMessage::Key { code: "KeyA".into(), d: true });
        assert!(serde_json::from_str::<InputMessage>(r#"{"t":"exec","cmd":"calc"}"#).is_err());
        assert!(serde_json::from_str::<InputMessage>(r#"{"t":"mv","x":70000,"y":0}"#).is_err(), "out of range");
    }

    #[test]
    fn maps_corners_onto_the_shared_display_including_negative_origins() {
        let g = gate(true, true);
        assert_eq!(g.to_pixels(0, 0), (-1920, 5));
        assert_eq!(g.to_pixels(65535, 65535), (-1, 1084));
        assert_eq!(g.to_pixels(32768, 32768), (-960, 545));
    }

    #[test]
    fn mouse_requires_mouse_permission() {
        let (mut g, mut r) = (gate(false, true), Recorder::default());
        g.apply(&parse(r#"{"t":"mv","x":0,"y":0}"#), &mut r);
        g.apply(&parse(r#"{"t":"mb","b":0,"d":true,"x":0,"y":0}"#), &mut r);
        g.apply(&parse(r#"{"t":"wh","dx":0,"dy":120}"#), &mut r);
        assert!(r.0.is_empty());
        assert_eq!(g.stats.denied, 3);
    }

    #[test]
    fn keyboard_requires_keyboard_permission() {
        let (mut g, mut r) = (gate(true, false), Recorder::default());
        g.apply(&parse(r#"{"t":"k","code":"KeyA","d":true}"#), &mut r);
        assert!(r.0.is_empty());
        assert_eq!(g.stats.denied, 1);
    }

    #[test]
    fn click_moves_then_presses_and_ignores_unmatched_release() {
        let (mut g, mut r) = (gate(true, true), Recorder::default());
        g.apply(&parse(r#"{"t":"mb","b":2,"d":false,"x":0,"y":0}"#), &mut r);
        assert!(r.0.is_empty(), "release without press is ignored");
        g.apply(&parse(r#"{"t":"mb","b":0,"d":true,"x":0,"y":0}"#), &mut r);
        g.apply(&parse(r#"{"t":"mb","b":0,"d":false,"x":0,"y":0}"#), &mut r);
        assert_eq!(r.0, ["move -1920,5", "Left down", "move -1920,5", "Left up"]);
    }

    #[test]
    fn release_all_lifts_held_keys_and_buttons() {
        let (mut g, mut r) = (gate(true, true), Recorder::default());
        g.apply(&parse(r#"{"t":"k","code":"ShiftLeft","d":true}"#), &mut r);
        g.apply(&parse(r#"{"t":"mb","b":1,"d":true,"x":0,"y":0}"#), &mut r);
        r.0.clear();
        g.release_all(&mut r);
        r.0.sort();
        assert_eq!(r.0, ["Middle up", "key 0x2a up"]);
        g.release_all(&mut r);
        assert_eq!(r.0.len(), 2, "nothing left to release");
    }

    #[test]
    fn wheel_is_clamped_and_unknown_keys_are_invalid() {
        let (mut g, mut r) = (gate(true, true), Recorder::default());
        g.apply(&parse(r#"{"t":"wh","dx":0,"dy":99999}"#), &mut r);
        g.apply(&parse(r#"{"t":"k","code":"LaunchMissiles","d":true}"#), &mut r);
        assert_eq!(r.0, ["wheel 0,1200"]);
        assert_eq!(g.stats.invalid, 1);
    }

    #[test]
    fn floods_are_rate_limited() {
        let (mut g, mut r) = (gate(true, true), Recorder::default());
        for _ in 0..(MAX_EVENTS_PER_SEC + 50) {
            g.apply(&InputMessage::Move { x: 1, y: 1 }, &mut r);
        }
        assert_eq!(r.0.len(), MAX_EVENTS_PER_SEC as usize);
        assert_eq!(g.stats.rate_limited, 50);
    }

    #[test]
    fn scan_codes_cover_letters_digits_function_and_extended_keys() {
        assert_eq!(scan_code("KeyA"), Some((0x1E, false)));
        assert_eq!(scan_code("Digit1"), Some((0x02, false)));
        assert_eq!(scan_code("Digit0"), Some((0x0B, false)));
        assert_eq!(scan_code("F1"), Some((0x3B, false)));
        assert_eq!(scan_code("F12"), Some((0x58, false)));
        assert_eq!(scan_code("ArrowLeft"), Some((0x4B, true)));
        assert_eq!(scan_code("ControlRight"), Some((0x1D, true)));
        assert_eq!(scan_code("F13"), None);
    }
}
