//! Video encoding.
//!
//! [`VideoEncoder`] hides the codec. [`create`] picks, in order:
//! 1. a hardware H.264 encoder through Windows Media Foundation (Intel Quick Sync,
//!    NVIDIA NVENC, AMD AMF…),
//! 2. Microsoft's software H.264 encoder (ships with Windows; absent on "N" editions
//!    without the Media Feature Pack),
//! 3. OpenH264, only when built with the opt-in `openh264` feature (comparison tests).
//!
//! `CHUWEYDESK_ENCODER=hardware|software|openh264` forces one (for testing).

use super::frame::Frame;
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncoderSettings {
    pub bitrate_bps: u32,
    pub fps: u32,
    /// Keyframe (IDR) interval in seconds, so a viewer that lost packets recovers.
    pub keyframe_secs: u32,
}

pub trait VideoEncoder: Send {
    /// Encodes one frame to an H.264 Annex-B access unit. `keyframe` forces an IDR.
    /// May return an empty vector when the encoder skips or delays a frame.
    fn encode(&mut self, frame: &Frame, keyframe: bool) -> AppResult<Vec<u8>>;

    /// Human-readable encoder name for logs and diagnostics.
    fn name(&self) -> String;
}

/// Creates the best available encoder. Must be called on the thread that will use it
/// (Media Foundation objects are bound to the capture thread).
pub fn create(settings: EncoderSettings) -> AppResult<Box<dyn VideoEncoder>> {
    let forced = std::env::var("CHUWEYDESK_ENCODER").ok();
    let order: &[&str] = match forced.as_deref() {
        Some("hardware") => &["hardware"],
        Some("software") => &["software"],
        Some("openh264") => &["openh264"],
        _ => &["hardware", "software", "openh264"],
    };
    let mut errors = Vec::new();
    for kind in order {
        match try_create(kind, settings) {
            Ok(Some(enc)) => {
                tracing::info!(encoder = %enc.name(), "video encoder selected");
                return Ok(enc);
            }
            Ok(None) => {}
            Err(e) => errors.push(format!("{kind}: {e}")),
        }
    }
    Err(AppError::Platform(format!("no H.264 encoder available ({})", errors.join("; "))))
}

fn try_create(kind: &str, settings: EncoderSettings) -> AppResult<Option<Box<dyn VideoEncoder>>> {
    match kind {
        #[cfg(windows)]
        "hardware" => Ok(Some(Box::new(crate::platform::encoder_mf::MfEncoder::new(
            crate::platform::encoder_mf::MfKind::Hardware,
            settings,
        )?))),
        #[cfg(windows)]
        "software" => Ok(Some(Box::new(crate::platform::encoder_mf::MfEncoder::new(
            crate::platform::encoder_mf::MfKind::Software,
            settings,
        )?))),
        #[cfg(feature = "openh264")]
        "openh264" => Ok(Some(Box::new(super::openh264_encoder::OpenH264Encoder::new(settings)?))),
        _ => Ok(None),
    }
}

#[cfg(all(test, windows))]
mod bench {
    use std::time::Instant;

    use super::*;
    use crate::platform::capture_windows::{DESKTOP_TEST_LOCK, DxgiCapturer};

    /// Compares every available encoder on a real desktop frame.
    /// `cargo test --release --features openh264 compare_encoders -- --ignored --nocapture`
    #[test]
    #[ignore = "benchmark; run manually"]
    fn compare_encoders() {
        let frame = {
            let _guard = DESKTOP_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let mut cap = DxgiCapturer::open(None).unwrap();
            loop {
                if let Some(f) = cap.next_frame(100).unwrap() {
                    break f.crop_to_even();
                }
            }
        };
        let settings = EncoderSettings { bitrate_bps: 2_500_000, fps: 30, keyframe_secs: 2 };
        const FRAMES: usize = 90;
        for kind in ["hardware", "software", "openh264"] {
            let mut enc = match try_create(kind, settings) {
                Ok(Some(e)) => e,
                Ok(None) => {
                    println!("{kind}: not compiled in");
                    continue;
                }
                Err(e) => {
                    println!("{kind}: unavailable ({e})");
                    continue;
                }
            };
            for scenario in ["static", "scrolling"] {
                let mut f = frame.clone();
                let row = f.width * 4;
                let (mut total, mut worst, mut bytes, mut empty) = (0u128, 0u128, 0usize, 0);
                for i in 0..FRAMES {
                    if scenario == "static" {
                        let idx = (i * 4096) % f.data.len();
                        f.data[idx] ^= 0xff;
                    } else {
                        f.data.rotate_left(row * 8); // scroll 8 px per frame
                    }
                    let t = Instant::now();
                    let out = enc.encode(&f, false).unwrap();
                    let us = t.elapsed().as_micros();
                    if i > 0 {
                        total += us;
                        worst = worst.max(us);
                    }
                    bytes += out.len();
                    empty += usize::from(out.is_empty());
                }
                let avg_ms = total as f64 / (FRAMES - 1) as f64 / 1000.0;
                println!(
                    "{:<46} {}x{} {:<9}: avg {:>5.1} ms/frame (≈{:>3.0} fps max), worst {:>5.1} ms, {:>4.0} kbit/s at 30 fps, {} empty",
                    enc.name(),
                    f.width,
                    f.height,
                    scenario,
                    avg_ms,
                    1000.0 / avg_ms,
                    worst as f64 / 1000.0,
                    bytes as f64 * 8.0 / (FRAMES as f64 / 30.0) / 1000.0,
                    empty
                );
            }
        }
    }
}
