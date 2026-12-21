//! Windows implementation of the platform layer.
//!
//! - OS version: `RtlGetVersion` (ntdll). `GetVersionEx` is not used because it lies to
//!   applications without a compatibility manifest.
//! - Host name: `GetComputerNameExW(ComputerNameDnsHostname)`.
//! - Monitors: `EnumDisplayMonitors` + `GetMonitorInfoW`. Tauri marks the process as
//!   per-monitor DPI aware (v2), so the rectangles are physical pixels, which is what
//!   screen capture and `SendInput` use.

use windows::{
    Wdk::System::SystemServices::RtlGetVersion,
    Win32::{
        Foundation::{LPARAM, RECT},
        Graphics::Gdi::{
            EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
        },
        System::SystemInformation::{
            ComputerNameDnsHostname, GetComputerNameExW, OSVERSIONINFOW,
        },
    },
    core::{BOOL, PWSTR},
};

use super::{DisplayInfo, DisplayProvider, SystemInfo, SystemInfoProvider};
use crate::error::{AppError, AppResult};

/// `MONITORINFOF_PRIMARY` from WinUser.h.
const MONITORINFOF_PRIMARY: u32 = 1;
/// Windows 11 kept major version 10; builds from 22000 up are Windows 11.
const WINDOWS_11_FIRST_BUILD: u32 = 22000;

#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsPlatform;

impl SystemInfoProvider for WindowsPlatform {
    fn system_info(&self) -> AppResult<SystemInfo> {
        let (major, minor, build) = os_version()?;
        Ok(SystemInfo {
            platform: "windows",
            os_version: format!("{major}.{minor}.{build}"),
            os_name: os_name(major, build),
            hostname: hostname()?,
            arch: std::env::consts::ARCH,
        })
    }
}

impl DisplayProvider for WindowsPlatform {
    fn displays(&self) -> AppResult<Vec<DisplayInfo>> {
        let mut monitors: Vec<HMONITOR> = Vec::new();
        // SAFETY: the callback only pushes into the Vec passed through LPARAM, which
        // outlives the synchronous EnumDisplayMonitors call.
        let ok = unsafe {
            EnumDisplayMonitors(
                None,
                None,
                Some(collect_monitor),
                LPARAM(&mut monitors as *mut Vec<HMONITOR> as isize),
            )
        };
        if !ok.as_bool() {
            return Err(AppError::Platform("EnumDisplayMonitors failed".into()));
        }

        let mut out = Vec::with_capacity(monitors.len());
        for (index, hmon) in monitors.into_iter().enumerate() {
            let mut info = MONITORINFOEXW::default();
            info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            // SAFETY: cbSize tells the API it may write the extended struct.
            let ok = unsafe {
                GetMonitorInfoW(hmon, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO)
            };
            if !ok.as_bool() {
                tracing::warn!(index, "GetMonitorInfoW failed; skipping monitor");
                continue;
            }
            let r = info.monitorInfo.rcMonitor;
            let device = wide_to_string(&info.szDevice);
            out.push(DisplayInfo {
                id: device.clone(),
                name: format!("Display {}", index + 1),
                x: r.left,
                y: r.top,
                width: (r.right - r.left).max(0) as u32,
                height: (r.bottom - r.top).max(0) as u32,
                is_primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            });
        }
        // Primary first, then left-to-right, so "Display 1" is predictable in the UI.
        out.sort_by_key(|d| (!d.is_primary, d.x, d.y));
        for (i, d) in out.iter_mut().enumerate() {
            d.name = format!("Display {}", i + 1);
        }
        Ok(out)
    }
}

unsafe extern "system" fn collect_monitor(
    hmon: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    // SAFETY: `data` is the &mut Vec<HMONITOR> passed by `displays`.
    let monitors = unsafe { &mut *(data.0 as *mut Vec<HMONITOR>) };
    monitors.push(hmon);
    BOOL(1)
}

/// CPU time used by this process (user + kernel, in 100 ns units) and its working set.
pub fn process_usage() -> Option<(u64, u64)> {
    use windows::Win32::{
        Foundation::FILETIME,
        System::{
            ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
            Threading::{GetCurrentProcess, GetProcessTimes},
        },
    };
    // SAFETY: the pseudo-handle from GetCurrentProcess needs no closing; out-params are valid.
    unsafe {
        let process = GetCurrentProcess();
        let (mut created, mut exited, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user).ok()?;
        let to_u64 = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
        let mut mem = PROCESS_MEMORY_COUNTERS { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
        GetProcessMemoryInfo(process, &mut mem, mem.cb).ok()?;
        Some((to_u64(kernel) + to_u64(user), mem.WorkingSetSize as u64))
    }
}

fn os_version() -> AppResult<(u32, u32, u32)> {
    let mut v = OSVERSIONINFOW {
        dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // SAFETY: the struct is correctly sized and initialized.
    let status = unsafe { RtlGetVersion(&mut v) };
    if status.is_err() {
        return Err(AppError::Platform(format!("RtlGetVersion failed: {:?}", status)));
    }
    Ok((v.dwMajorVersion, v.dwMinorVersion, v.dwBuildNumber))
}

fn os_name(major: u32, build: u32) -> String {
    match major {
        10 if build >= WINDOWS_11_FIRST_BUILD => "Windows 11".into(),
        10 => "Windows 10".into(),
        _ => format!("Windows {major}"),
    }
}

fn hostname() -> AppResult<String> {
    let mut len: u32 = 0;
    // First call reports the required buffer length (and fails with ERROR_MORE_DATA).
    let _ = unsafe { GetComputerNameExW(ComputerNameDnsHostname, None, &mut len) };
    let mut buf = vec![0u16; len.max(1) as usize];
    unsafe { GetComputerNameExW(ComputerNameDnsHostname, Some(PWSTR(buf.as_mut_ptr())), &mut len) }
        .map_err(|e| AppError::Platform(format!("GetComputerNameExW failed: {e}")))?;
    Ok(String::from_utf16_lossy(&buf[..len as usize]))
}

fn wide_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_process_cpu_time_and_memory() {
        let (cpu, mem) = process_usage().expect("process usage");
        assert!(mem > 1024 * 1024, "working set should be at least 1 MB");
        let busy: u64 = (0..2_000_000u64).map(std::hint::black_box).sum();
        assert!(busy > 0);
        assert!(process_usage().unwrap().0 >= cpu);
    }

    #[test]
    fn maps_build_numbers_to_names() {
        assert_eq!(os_name(10, 19045), "Windows 10");
        assert_eq!(os_name(10, 22631), "Windows 11");
    }

    #[test]
    fn reads_real_system_info() {
        let info = WindowsPlatform.system_info().unwrap();
        assert_eq!(info.platform, "windows");
        assert!(!info.hostname.is_empty());
        assert!(info.os_version.starts_with("10."));
    }

    #[test]
    fn enumerates_at_least_one_display_with_one_primary() {
        let displays = WindowsPlatform.displays().unwrap();
        assert!(!displays.is_empty(), "expected at least one monitor");
        assert_eq!(displays.iter().filter(|d| d.is_primary).count(), 1);
        assert!(displays[0].is_primary);
        assert!(displays.iter().all(|d| d.width > 0 && d.height > 0));
    }
}
