//! Capture → encode loop on a dedicated thread.
//!
//! D3D11/DXGI objects and the encoder are not async-friendly, so they live on their own
//! OS thread. Encoded access units go to the async WebRTC writer through a small bounded
//! channel: if the network can't keep up, the thread blocks instead of queueing stale
//! frames (back-pressure keeps latency low).
//!
//! The desktop is only re-encoded when it changes. A keyframe is still sent every
//! `keyframe_secs` (re-encoding the last image if the screen is idle) so a viewer that
//! lost packets, or joins late, recovers.

use std::{
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use tokio::sync::mpsc;

use super::{
    encoder::{self, EncoderSettings},
    frame::Frame,
};
use crate::settings::QualityPreset;

/// What to send for each quality preset. Measured performance is in TESTING.md.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamSettings {
    pub fps: u32,
    pub bitrate_bps: u32,
    pub max_width: usize,
}

impl StreamSettings {
    pub fn for_preset(preset: QualityPreset, custom_fps: u32) -> Self {
        match preset {
            QualityPreset::LowBandwidth => Self { fps: 20, bitrate_bps: 1_500_000, max_width: 1280 },
            QualityPreset::Balanced => Self { fps: 45, bitrate_bps: 4_000_000, max_width: 1920 },
            QualityPreset::HighQuality => Self { fps: 60, bitrate_bps: 8_000_000, max_width: 3840 },
            QualityPreset::Custom => {
                let fps = custom_fps.clamp(5, 60);
                // Scale bitrate proportionally to requested FPS so 60 fps custom stays crisp.
                let bitrate_bps = if fps >= 45 { 6_500_000 } else if fps >= 30 { 4_500_000 } else { 3_000_000 };
                Self { fps, bitrate_bps, max_width: 2560 }
            }
        }
    }
}

pub struct EncodedFrame {
    pub data: Vec<u8>,
    pub duration: Duration,
}

/// Live counters, read by the UI/logs.
#[derive(Debug, Default)]
pub struct PipelineStats {
    pub frames: AtomicU64,
    pub bytes: AtomicU64,
    /// Last encode time in microseconds.
    pub encode_us: AtomicU32,
    pub width: AtomicU32,
    pub height: AtomicU32,
    /// Name of the encoder in use.
    pub encoder: std::sync::Mutex<String>,
}

/// Allows the input handler to wake the capture loop early out of frame-rate pacing
/// so clicks, keystrokes, and scrolls show up on the viewer with minimal delay.
#[derive(Default)]
pub struct InputWakeup {
    signaled: Mutex<bool>,
    cv: Condvar,
}

impl InputWakeup {
    pub fn notify(&self) {
        if let Ok(mut flag) = self.signaled.lock() {
            *flag = true;
            self.cv.notify_one();
        }
    }

    fn wait_timeout(&self, dur: Duration) {
        if let Ok(mut flag) = self.signaled.lock() {
            if !*flag {
                let (guard, _) = self.cv.wait_timeout(flag, dur).unwrap_or_else(|e| e.into_inner());
                flag = guard;
            }
            *flag = false;
        }
    }
}

pub struct Pipeline {
    stop: Arc<AtomicBool>,
    keyframe: Arc<AtomicBool>,
    wakeup: Arc<InputWakeup>,
    pub stats: Arc<PipelineStats>,
    thread: Option<JoinHandle<()>>,
}

impl Pipeline {
    /// Starts capturing `display_id` (primary if None) and sending encoded frames to `tx`.
    pub fn start(display_id: Option<String>, settings: StreamSettings, tx: mpsc::Sender<EncodedFrame>) -> Self {
        Self::start_with_wakeup(display_id, settings, tx, Arc::new(InputWakeup::default()))
    }

    /// Starts capturing with an external [`InputWakeup`] handle shared with the input channel.
    pub fn start_with_wakeup(
        display_id: Option<String>,
        settings: StreamSettings,
        tx: mpsc::Sender<EncodedFrame>,
        wakeup: Arc<InputWakeup>,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let keyframe = Arc::new(AtomicBool::new(true));
        let stats = Arc::new(PipelineStats::default());
        let thread = {
            let (stop, keyframe, stats, wakeup) = (stop.clone(), keyframe.clone(), stats.clone(), wakeup.clone());
            std::thread::Builder::new()
                .name("chuweydesk-capture".into())
                .spawn(move || {
                    if let Err(e) = run(display_id.as_deref(), settings, &tx, &stop, &keyframe, &wakeup, &stats) {
                        tracing::error!("capture pipeline stopped: {e}");
                    }
                })
                .expect("spawn capture thread")
        };
        Self { stop, keyframe, wakeup, stats, thread: Some(thread) }
    }

    /// Asks for a keyframe on the next frame (e.g. a viewer reported picture loss).
    pub fn request_keyframe(&self) {
        self.keyframe.store(true, Ordering::Relaxed);
    }

    /// Stops capture and waits for the thread to release the GPU and encoder.
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.wakeup.notify();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(windows)]
#[link(name = "winmm")]
unsafe extern "system" {
    fn timeBeginPeriod(u_period: u32) -> u32;
    fn timeEndPeriod(u_period: u32) -> u32;
}

#[cfg(windows)]
struct HighResTimer;

#[cfg(windows)]
impl HighResTimer {
    fn enable() -> Self {
        // Drops Windows sleep granularity from 15.6 ms to 1 ms for smooth 45–60 fps pacing
        // and low-latency hardware encoder polling.
        unsafe { timeBeginPeriod(1) };
        Self
    }
}

#[cfg(windows)]
impl Drop for HighResTimer {
    fn drop(&mut self) {
        unsafe { timeEndPeriod(1) };
    }
}

#[cfg(windows)]
fn run(
    display_id: Option<&str>,
    settings: StreamSettings,
    tx: &mpsc::Sender<EncodedFrame>,
    stop: &AtomicBool,
    keyframe: &AtomicBool,
    wakeup: &InputWakeup,
    stats: &PipelineStats,
) -> crate::error::AppResult<()> {
    use crate::platform::capture_windows::{DxgiCapturer, cursor_position};

    let _timer = HighResTimer::enable();
    const KEYFRAME_SECS: u32 = 2;
    let interval = Duration::from_secs_f64(1.0 / f64::from(settings.fps));
    let mut capturer = DxgiCapturer::open(display_id)?;
    let mut encoder = encoder::create(EncoderSettings { bitrate_bps: settings.bitrate_bps, fps: settings.fps, keyframe_secs: KEYFRAME_SECS })?;
    *stats.encoder.lock().expect("stats lock") = encoder.name();
    let mut last: Option<Frame> = None;
    let mut last_sent = Instant::now();
    let mut last_keyframe = Instant::now();
    let mut last_cursor = None;
    tracing::info!(fps = settings.fps, bitrate = settings.bitrate_bps, max_width = settings.max_width, "screen capture started");

    while !stop.load(Ordering::Relaxed) {
        let tick = Instant::now();
        // Short AcquireNextFrame wait keeps cursor motion responsive even when the desktop is idle.
        let timeout_ms = interval.min(Duration::from_millis(4)).as_millis().max(1) as u32;
        let fresh = capturer.next_frame(timeout_ms)?;
        let cursor = cursor_position();
        let changed = fresh.is_some() || cursor != last_cursor;
        if let Some(f) = fresh {
            last = Some(f);
        }
        let Some(base) = last.as_mut() else { continue };

        let force_key = keyframe.swap(false, Ordering::Relaxed) || last_keyframe.elapsed() >= Duration::from_secs(KEYFRAME_SECS.into());
        if !changed && !force_key {
            continue;
        }
        last_cursor = cursor;

        // Draw cursor in-place with a tiny backup patch instead of cloning an 8+ MB frame.
        let cursor_backup = cursor.map(|(x, y)| base.draw_cursor_with_backup(x - capturer.origin.0, y - capturer.origin.1));
        let needs_transform = base.width > settings.max_width || (base.width & 1) != 0 || (base.height & 1) != 0;
        let scaled = if needs_transform {
            Some(base.clone().fit_width(settings.max_width).crop_to_even())
        } else {
            None
        };
        let to_encode: &Frame = scaled.as_ref().unwrap_or(base);

        let started = Instant::now();
        let encode_res = encoder.encode(to_encode, force_key);
        let enc_w = to_encode.width as u32;
        let enc_h = to_encode.height as u32;
        if let Some(backup) = cursor_backup {
            base.restore_cursor(backup);
        }
        let data = encode_res?;
        stats.encode_us.store(started.elapsed().as_micros() as u32, Ordering::Relaxed);
        if force_key {
            last_keyframe = Instant::now();
        }
        if data.is_empty() {
            continue;
        }
        stats.frames.fetch_add(1, Ordering::Relaxed);
        stats.bytes.fetch_add(data.len() as u64, Ordering::Relaxed);
        stats.width.store(enc_w, Ordering::Relaxed);
        stats.height.store(enc_h, Ordering::Relaxed);

        let duration = last_sent.elapsed();
        last_sent = Instant::now();
        if tx.blocking_send(EncodedFrame { data, duration }).is_err() {
            break; // receiver gone: session ended
        }

        // Pace to the frame rate, but wake immediately if remote input arrived so UI feedback is instant.
        if let Some(rest) = interval.checked_sub(tick.elapsed()) {
            wakeup.wait_timeout(rest);
        }
    }
    tracing::info!(frames = stats.frames.load(Ordering::Relaxed), "screen capture stopped");
    Ok(())
}

#[cfg(not(windows))]
fn run(
    _: Option<&str>,
    _: StreamSettings,
    _: &mpsc::Sender<EncodedFrame>,
    _: &AtomicBool,
    _: &AtomicBool,
    _: &InputWakeup,
    _: &PipelineStats,
) -> crate::error::AppResult<()> {
    Err(crate::error::AppError::Unsupported("screen capture"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_scale_quality() {
        let low = StreamSettings::for_preset(QualityPreset::LowBandwidth, 30);
        let high = StreamSettings::for_preset(QualityPreset::HighQuality, 30);
        assert!(low.bitrate_bps < high.bitrate_bps && low.fps < high.fps);
        assert_eq!(StreamSettings::for_preset(QualityPreset::Custom, 500).fps, 60);
    }

    /// End-to-end on the real desktop: capture, encode and deliver frames.
    #[cfg(windows)]
    #[test]
    fn pipeline_delivers_encoded_frames_from_the_desktop() {
        let _guard = crate::platform::capture_windows::DESKTOP_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (tx, mut rx) = mpsc::channel(4);
        let mut p = Pipeline::start(None, StreamSettings::for_preset(QualityPreset::Balanced, 30), tx);
        let first = rx.blocking_recv().expect("a frame within the capture timeout");
        assert!(first.data.starts_with(&[0, 0, 0, 1]), "Annex-B start code");
        p.stop();
        assert!(p.stats.frames.load(Ordering::Relaxed) >= 1);
        assert!(p.stats.width.load(Ordering::Relaxed) > 0);
    }
}
