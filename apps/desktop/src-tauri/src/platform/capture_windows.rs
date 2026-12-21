//! Screen capture with DXGI Desktop Duplication (Windows 8+).
//!
//! Pipeline per frame:
//! 1. `AcquireNextFrame` waits (up to the frame interval) for the desktop to change and
//!    returns a GPU texture of the whole output.
//! 2. `CopyResource` into a CPU-readable staging texture, then `ReleaseFrame` at once so
//!    Windows can keep composing.
//! 3. `Map` the staging texture and copy rows out (row pitch may exceed width × 4).
//!
//! `DXGI_ERROR_ACCESS_LOST` (resolution change, full-screen app, desktop switch) means
//! the duplication must be recreated. While the secure desktop (UAC prompt, lock screen,
//! Ctrl+Alt+Del) is shown, a normal user process cannot capture it — by design; ChuweyDesk
//! does not try to bypass this.
//!
//! Desktop Duplication does not draw the mouse pointer; the caller overlays it using
//! [`cursor_position`].

use windows::{
    Win32::{
        Foundation::{HMODULE, POINT},
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_UNKNOWN,
            Direct3D11::{
                D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE,
                D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING, D3D11CreateDevice, ID3D11Device,
                ID3D11DeviceContext, ID3D11Texture2D,
            },
            Dxgi::{
                CreateDXGIFactory1, DXGI_ERROR_ACCESS_LOST, DXGI_ERROR_NOT_FOUND, DXGI_ERROR_WAIT_TIMEOUT,
                DXGI_OUTDUPL_FRAME_INFO, DXGI_OUTPUT_DESC, IDXGIAdapter1, IDXGIFactory1, IDXGIOutput1,
                IDXGIOutputDuplication, IDXGIResource,
            },
        },
        UI::WindowsAndMessaging::{CURSOR_SHOWING, CURSORINFO, GetCursorInfo},
    },
    core::Interface,
};

use crate::{
    error::{AppError, AppResult},
    media::frame::Frame,
};

fn err(context: &str, e: windows::core::Error) -> AppError {
    AppError::Platform(format!("{context}: {e}"))
}

pub struct DxgiCapturer {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    output: IDXGIOutput1,
    duplication: Option<IDXGIOutputDuplication>,
    staging: Option<(ID3D11Texture2D, u32, u32)>,
    /// Top-left of this output in virtual-desktop coordinates.
    pub origin: (i32, i32),
}

// The COM objects are only ever used from the capture thread that created them.
unsafe impl Send for DxgiCapturer {}

impl DxgiCapturer {
    /// Opens the output whose GDI device name is `display_id` (e.g. `\\.\DISPLAY1`, as
    /// returned by display enumeration), or the primary output when `None`.
    pub fn open(display_id: Option<&str>) -> AppResult<Self> {
        // SAFETY: plain COM calls; every out-parameter is initialised before use.
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1().map_err(|e| err("CreateDXGIFactory1", e))?;
            let (adapter, output, desc) = find_output(&factory, display_id)?;

            let mut device = None;
            let mut context = None;
            D3D11CreateDevice(
                &adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .map_err(|e| err("D3D11CreateDevice", e))?;

            let mut capturer = Self {
                device: device.ok_or_else(|| AppError::Platform("no D3D11 device".into()))?,
                context: context.ok_or_else(|| AppError::Platform("no D3D11 context".into()))?,
                output: output.cast().map_err(|e| err("IDXGIOutput1", e))?,
                duplication: None,
                staging: None,
                origin: (desc.DesktopCoordinates.left, desc.DesktopCoordinates.top),
            };
            capturer.duplicate()?;
            Ok(capturer)
        }
    }

    fn duplicate(&mut self) -> AppResult<()> {
        self.duplication = None;
        // SAFETY: device and output are valid for the lifetime of self.
        let dup = unsafe { self.output.DuplicateOutput(&self.device) }.map_err(|e| err("DuplicateOutput", e))?;
        self.duplication = Some(dup);
        Ok(())
    }

    /// Waits up to `timeout_ms` for a new desktop image. `Ok(None)` means nothing changed
    /// (or capture is temporarily unavailable, e.g. on the secure desktop).
    pub fn next_frame(&mut self, timeout_ms: u32) -> AppResult<Option<Frame>> {
        if self.duplication.is_none() && self.duplicate().is_err() {
            std::thread::sleep(std::time::Duration::from_millis(timeout_ms.into()));
            return Ok(None);
        }
        let dup = self.duplication.clone().expect("checked above");

        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut resource: Option<IDXGIResource> = None;
        // SAFETY: out-parameters are valid; the frame is released below on every path.
        match unsafe { dup.AcquireNextFrame(timeout_ms, &mut info, &mut resource) } {
            Ok(()) => {}
            Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(None),
            Err(e) if e.code() == DXGI_ERROR_ACCESS_LOST => {
                tracing::info!("desktop duplication lost (mode change or desktop switch); recreating");
                self.duplication = None;
                return Ok(None);
            }
            Err(e) => return Err(err("AcquireNextFrame", e)),
        }

        let result = self.copy_frame(resource);
        // SAFETY: a frame was acquired above.
        let _ = unsafe { dup.ReleaseFrame() };
        result.map(Some)
    }

    fn copy_frame(&mut self, resource: Option<IDXGIResource>) -> AppResult<Frame> {
        let resource = resource.ok_or_else(|| AppError::Platform("no frame resource".into()))?;
        // SAFETY: standard D3D11 texture copy and map on the capture thread.
        unsafe {
            let texture: ID3D11Texture2D = resource.cast().map_err(|e| err("ID3D11Texture2D", e))?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut desc);

            let staging = match &self.staging {
                Some((t, w, h)) if *w == desc.Width && *h == desc.Height => t.clone(),
                _ => {
                    let staging_desc = D3D11_TEXTURE2D_DESC {
                        Usage: D3D11_USAGE_STAGING,
                        BindFlags: 0,
                        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                        MiscFlags: 0,
                        MipLevels: 1,
                        ArraySize: 1,
                        ..desc
                    };
                    let mut t = None;
                    self.device
                        .CreateTexture2D(&staging_desc, None, Some(&mut t))
                        .map_err(|e| err("CreateTexture2D", e))?;
                    let t = t.ok_or_else(|| AppError::Platform("no staging texture".into()))?;
                    self.staging = Some((t.clone(), desc.Width, desc.Height));
                    t
                }
            };

            self.context.CopyResource(&staging, &texture);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .map_err(|e| err("Map", e))?;
            let (w, h, pitch) = (desc.Width as usize, desc.Height as usize, mapped.RowPitch as usize);
            let bytes = std::slice::from_raw_parts(mapped.pData as *const u8, pitch * h);
            let frame = Frame::from_pitched(w, h, pitch, bytes);
            self.context.Unmap(&staging, 0);
            Ok(frame)
        }
    }
}

/// Finds the adapter/output pair for a display.
unsafe fn find_output(factory: &IDXGIFactory1, display_id: Option<&str>) -> AppResult<(IDXGIAdapter1, windows::Win32::Graphics::Dxgi::IDXGIOutput, DXGI_OUTPUT_DESC)> {
    let mut a = 0;
    loop {
        // SAFETY: enumerating until DXGI_ERROR_NOT_FOUND.
        let adapter = match unsafe { factory.EnumAdapters1(a) } {
            Ok(adapter) => adapter,
            Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
            Err(e) => return Err(err("EnumAdapters1", e)),
        };
        let mut o = 0;
        loop {
            let output = match unsafe { adapter.EnumOutputs(o) } {
                Ok(output) => output,
                Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(e) => return Err(err("EnumOutputs", e)),
            };
            let desc = unsafe { output.GetDesc() }.map_err(|e| err("GetDesc", e))?;
            let name = String::from_utf16_lossy(&desc.DeviceName[..desc.DeviceName.iter().position(|&c| c == 0).unwrap_or(32)]);
            let is_primary = desc.DesktopCoordinates.left == 0 && desc.DesktopCoordinates.top == 0;
            let wanted = match display_id {
                Some(id) => name.eq_ignore_ascii_case(id),
                None => is_primary,
            };
            if desc.AttachedToDesktop.as_bool() && wanted {
                return Ok((adapter, output, desc));
            }
            o += 1;
        }
        a += 1;
    }
    Err(AppError::Platform(format!("display not found: {}", display_id.unwrap_or("primary"))))
}

/// Current pointer position in virtual-desktop coordinates, if the pointer is visible.
pub fn cursor_position() -> Option<(i32, i32)> {
    let mut info = CURSORINFO { cbSize: std::mem::size_of::<CURSORINFO>() as u32, ..Default::default() };
    // SAFETY: cbSize is set as the API requires.
    unsafe { GetCursorInfo(&mut info) }.ok()?;
    let POINT { x, y } = info.ptScreenPos;
    (info.flags.0 & CURSOR_SHOWING.0 != 0).then_some((x, y))
}

/// Desktop Duplication allows one duplication of an output at a time, so tests that
/// capture the real desktop take this lock instead of running in parallel.
#[cfg(test)]
pub static DESKTOP_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    /// Captures a real frame from the primary display (needs an interactive desktop).
    #[test]
    fn captures_the_primary_display() {
        let _guard = DESKTOP_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut cap = DxgiCapturer::open(None).expect("open primary output");
        // The first AcquireNextFrame after duplication normally returns the current image.
        let mut frame = None;
        for _ in 0..20 {
            if let Some(f) = cap.next_frame(100).unwrap() {
                frame = Some(f);
                break;
            }
        }
        let frame = frame.expect("no frame within 2 s");
        assert!(frame.width > 0 && frame.height > 0);
        assert_eq!(frame.data.len(), frame.width * frame.height * 4);
        assert_eq!(cap.origin, (0, 0));
    }
}
