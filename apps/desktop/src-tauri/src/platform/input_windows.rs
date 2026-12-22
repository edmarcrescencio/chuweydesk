//! Input injection with `SendInput`.
//!
//! - Mouse positions are absolute over the whole virtual desktop
//!   (`MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK`), so multi-monitor layouts with
//!   negative coordinates work. Absolute units are 0..=65535 across the virtual desktop.
//! - Keys are sent as scan codes (`KEYEVENTF_SCANCODE`), with `KEYEVENTF_EXTENDEDKEY` for
//!   E0-prefixed keys, so the controlled computer's layout applies.
//!
//! Windows' User Interface Privilege Isolation (UIPI) blocks injection into windows of
//! higher integrity (elevated apps, UAC prompts, the secure desktop). ChuweyDesk runs as
//! the normal user and does not attempt to get around this. Ctrl+Alt+Del can't be
//! injected by applications.

use std::time::{Duration, Instant};

use windows::Win32::UI::{
    Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
        KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_HWHEEL,
        MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE,
        MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput,
        VIRTUAL_KEY,
    },
    WindowsAndMessaging::{GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN},
};

use crate::media::input::{Injector, MouseButton};

/// Bounds of the virtual desktop (all monitors) in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VirtualDesktop {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl VirtualDesktop {
    pub fn current() -> Self {
        // SAFETY: GetSystemMetrics has no preconditions.
        unsafe {
            Self {
                left: GetSystemMetrics(SM_XVIRTUALSCREEN),
                top: GetSystemMetrics(SM_YVIRTUALSCREEN),
                width: GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1),
                height: GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1),
            }
        }
    }

    /// Pixel → SendInput absolute units (0..=65535 across the virtual desktop).
    pub fn to_absolute(&self, x: i32, y: i32) -> (i32, i32) {
        let scale = |v: i32, origin: i32, size: i32| -> i32 {
            let span = (size - 1).max(1) as i64;
            let offset = (v - origin).clamp(0, size - 1) as i64;
            ((offset * 65535 + span / 2) / span) as i32
        };
        (scale(x, self.left, self.width), scale(y, self.top, self.height))
    }
}

const DESKTOP_CACHE_TTL: Duration = Duration::from_secs(2);

pub struct WindowsInjector {
    desktop: VirtualDesktop,
    desktop_refreshed: Instant,
}

impl Default for WindowsInjector {
    fn default() -> Self {
        Self { desktop: VirtualDesktop::current(), desktop_refreshed: Instant::now() }
    }
}

impl WindowsInjector {
    fn virtual_desktop(&mut self) -> VirtualDesktop {
        if self.desktop_refreshed.elapsed() >= DESKTOP_CACHE_TTL {
            self.desktop = VirtualDesktop::current();
            self.desktop_refreshed = Instant::now();
        }
        self.desktop
    }
}

fn send(inputs: &[INPUT]) {
    // SAFETY: the slice holds fully initialised INPUT structs; cbSize matches.
    let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        // Typically UIPI: the foreground window belongs to an elevated process.
        tracing::debug!("SendInput injected {sent} of {} events (blocked by UIPI?)", inputs.len());
    }
}

fn mouse(dx: i32, dy: i32, data: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    }
}

fn button_flags(button: MouseButton, down: bool) -> MOUSE_EVENT_FLAGS {
    match (button, down) {
        (MouseButton::Left, true) => MOUSEEVENTF_LEFTDOWN,
        (MouseButton::Left, false) => MOUSEEVENTF_LEFTUP,
        (MouseButton::Middle, true) => MOUSEEVENTF_MIDDLEDOWN,
        (MouseButton::Middle, false) => MOUSEEVENTF_MIDDLEUP,
        (MouseButton::Right, true) => MOUSEEVENTF_RIGHTDOWN,
        (MouseButton::Right, false) => MOUSEEVENTF_RIGHTUP,
    }
}

impl Injector for WindowsInjector {
    fn move_to(&mut self, x: i32, y: i32) {
        let (ax, ay) = self.virtual_desktop().to_absolute(x, y);
        send(&[mouse(ax, ay, 0, MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK)]);
    }

    fn button(&mut self, button: MouseButton, down: bool) {
        send(&[mouse(0, 0, 0, button_flags(button, down))]);
    }

    fn move_and_button(&mut self, x: i32, y: i32, button: MouseButton, down: bool) {
        let (ax, ay) = self.virtual_desktop().to_absolute(x, y);
        let flags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK | button_flags(button, down);
        send(&[mouse(ax, ay, 0, flags)]);
    }

    fn wheel(&mut self, dx: i32, dy: i32) {
        if dy != 0 {
            send(&[mouse(0, 0, dy, MOUSEEVENTF_WHEEL)]);
        }
        if dx != 0 {
            send(&[mouse(0, 0, dx, MOUSEEVENTF_HWHEEL)]);
        }
    }

    fn key(&mut self, scan: u16, extended: bool, down: bool) {
        let mut flags: KEYBD_EVENT_FLAGS = KEYEVENTF_SCANCODE;
        if extended {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if !down {
            flags |= KEYEVENTF_KEYUP;
        }
        send(&[INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
        }]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absolute_units_span_the_virtual_desktop() {
        // Two 1920×1080 monitors, the secondary to the left of the primary.
        let vd = VirtualDesktop { left: -1920, top: 0, width: 3840, height: 1085 };
        assert_eq!(vd.to_absolute(-1920, 0), (0, 0));
        assert_eq!(vd.to_absolute(1919, 1084), (65535, 65535));
        assert_eq!(vd.to_absolute(0, 542), (32776, 32768));
        // Out-of-range points are clamped onto the desktop.
        assert_eq!(vd.to_absolute(-5000, 9999), (0, 65535));
    }

    #[test]
    fn reads_real_virtual_desktop_metrics() {
        let vd = VirtualDesktop::current();
        assert!(vd.width >= 1 && vd.height >= 1);
    }
}
