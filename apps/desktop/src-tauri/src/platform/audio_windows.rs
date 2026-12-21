//! Windows system audio capture using WASAPI Loopback.
//!
//! Captures the default playback mix (music, YouTube, videos, app audio) on a dedicated
//! OS thread, resamples to 48 kHz stereo, encodes self-contained 20 ms IMA-ADPCM packets,
//! and sends them over a bounded channel to the WebRTC host.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};

use tokio::sync::mpsc;
use windows::Win32::{
    Media::{
        Audio::{
            AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_E_DEVICE_INVALIDATED, AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
            MMDeviceEnumerator, WAVE_FORMAT_PCM, WAVEFORMATEX, WAVEFORMATEXTENSIBLE, eConsole, eRender,
        },
        Multimedia::KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
    },
    System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize},
};
use windows::core::GUID;

use crate::{
    error::{AppError, AppResult},
    media::audio::{PACKET_FRAMES, TARGET_SAMPLE_RATE, encode_stereo_packet, is_silent, resample_stereo},
};

const WAVE_FORMAT_IEEE_FLOAT_TAG: u16 = 3;
const WAVE_FORMAT_EXTENSIBLE_TAG: u16 = 0xFFFE;
/// Standard Windows `KSDATAFORMAT_SUBTYPE_PCM` GUID (`00000001-0000-0010-8000-00aa00389b71`).
const KSDATAFORMAT_SUBTYPE_PCM: GUID = GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);

pub struct AudioCapture {
    stop: Arc<AtomicBool>,
    muted: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl AudioCapture {
    pub fn start(tx: mpsc::Sender<Vec<u8>>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let muted = Arc::new(AtomicBool::new(false));
        let thread = {
            let (stop, muted) = (Arc::clone(&stop), Arc::clone(&muted));
            std::thread::Builder::new()
                .name("chuweydesk-audio".into())
                .spawn(move || run_thread(tx, &stop, &muted))
                .expect("spawn audio capture thread")
        };
        Self { stop, muted, thread: Some(thread) }
    }

    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for AudioCapture {
    fn drop(&mut self) {
        self.stop();
    }
}

#[derive(Clone, Copy)]
enum SampleFormat {
    Float32,
    Pcm16,
}

fn run_thread(tx: mpsc::Sender<Vec<u8>>, stop: &AtomicBool, muted: &AtomicBool) {
    // SAFETY: COM init/uninit paired on this OS thread.
    let com_ok = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };

    while !stop.load(Ordering::Relaxed) {
        match capture_loop(&tx, stop, muted) {
            Ok(()) => break,
            Err(e) => {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                tracing::warn!("WASAPI loopback capture interrupted ({e}); retrying in 1s");
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    }

    if com_ok {
        unsafe { CoUninitialize() };
    }
}

fn detect_format(wf: *const WAVEFORMATEX) -> AppResult<(SampleFormat, u32, usize)> {
    // SAFETY: `wf` was returned by `GetMixFormat`.
    let base = unsafe { *wf };
    let sample_rate = base.nSamplesPerSec;
    let channels = base.nChannels.max(1) as usize;
    let tag = base.wFormatTag;
    let bits = base.wBitsPerSample;

    let fmt = if tag == WAVE_FORMAT_IEEE_FLOAT_TAG {
        SampleFormat::Float32
    } else if tag == WAVE_FORMAT_PCM as u16 && bits == 16 {
        SampleFormat::Pcm16
    } else if tag == WAVE_FORMAT_EXTENSIBLE_TAG {
        let ext = unsafe { *(wf as *const WAVEFORMATEXTENSIBLE) };
        let sub = ext.SubFormat;
        if sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT {
            SampleFormat::Float32
        } else if sub == KSDATAFORMAT_SUBTYPE_PCM && bits == 16 {
            SampleFormat::Pcm16
        } else {
            return Err(AppError::Platform(format!("unsupported WASAPI extensible format (bits={bits})")));
        }
    } else {
        return Err(AppError::Platform(format!("unsupported WASAPI format tag={tag} bits={bits}")));
    };

    Ok((fmt, sample_rate, channels))
}

fn capture_loop(tx: &mpsc::Sender<Vec<u8>>, stop: &AtomicBool, muted: &AtomicBool) -> AppResult<()> {
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(|e| AppError::Platform(format!("MMDeviceEnumerator: {e}")))?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| AppError::Platform(format!("GetDefaultAudioEndpoint: {e}")))?;
        let client: IAudioClient = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| AppError::Platform(format!("Activate IAudioClient: {e}")))?;

        let mix_ptr = client
            .GetMixFormat()
            .map_err(|e| AppError::Platform(format!("GetMixFormat: {e}")))?;
        let format_res = detect_format(mix_ptr);
        // 100 ms buffer in 100-ns units.
        let init_res = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 1_000_000, 0, mix_ptr, None);
        CoTaskMemFree(Some(mix_ptr.cast()));

        let (sample_fmt, in_rate, in_channels) = format_res?;
        init_res.map_err(|e| AppError::Platform(format!("IAudioClient::Initialize: {e}")))?;

        let capture: IAudioCaptureClient = client
            .GetService()
            .map_err(|e| AppError::Platform(format!("GetService IAudioCaptureClient: {e}")))?;
        client
            .Start()
            .map_err(|e| AppError::Platform(format!("IAudioClient::Start: {e}")))?;

        tracing::info!(in_rate, in_channels, "host: WASAPI loopback audio capture started");

        let mut pending: Vec<i16> = Vec::with_capacity(PACKET_FRAMES * 4);
        let chunk_samples = PACKET_FRAMES * 2;

        while !stop.load(Ordering::Relaxed) {
            let packet_frames = match capture.GetNextPacketSize() {
                Ok(n) => n,
                Err(e) if e.code() == AUDCLNT_E_DEVICE_INVALIDATED => {
                    let _ = client.Stop();
                    return Err(AppError::Platform("audio output device changed".into()));
                }
                Err(e) => {
                    let _ = client.Stop();
                    return Err(AppError::Platform(format!("GetNextPacketSize: {e}")));
                }
            };

            if packet_frames == 0 {
                std::thread::sleep(Duration::from_millis(8));
                continue;
            }

            let mut data_ptr = std::ptr::null_mut();
            let mut frames_avail = 0u32;
            let mut flags = 0u32;
            match capture.GetBuffer(&mut data_ptr, &mut frames_avail, &mut flags, None, None) {
                Ok(()) => {}
                Err(e) if e.code() == AUDCLNT_E_DEVICE_INVALIDATED => {
                    let _ = client.Stop();
                    return Err(AppError::Platform("audio output device changed".into()));
                }
                Err(e) => {
                    let _ = client.Stop();
                    return Err(AppError::Platform(format!("GetBuffer: {e}")));
                }
            }

            let is_flag_silent = (flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)) != 0 || data_ptr.is_null();
            if frames_avail > 0 && !muted.load(Ordering::Relaxed) && !is_flag_silent {
                let stereo = convert_to_stereo_i16(data_ptr, frames_avail as usize, in_channels, sample_fmt);
                let resampled = resample_stereo(&stereo, in_rate, TARGET_SAMPLE_RATE);
                pending.extend_from_slice(&resampled);
            } else if muted.load(Ordering::Relaxed) {
                pending.clear();
            }

            let _ = capture.ReleaseBuffer(frames_avail);

            while pending.len() >= chunk_samples {
                let chunk: Vec<i16> = pending.drain(..chunk_samples).collect();
                if !is_silent(&chunk) {
                    let pkt = encode_stereo_packet(&chunk, TARGET_SAMPLE_RATE);
                    // Drop under backpressure so audio latency never builds up.
                    let _ = tx.try_send(pkt);
                }
            }
        }

        let _ = client.Stop();
        tracing::info!("host: WASAPI loopback audio capture stopped");
        Ok(())
    }
}

unsafe fn convert_to_stereo_i16(ptr: *const u8, frames: usize, channels: usize, fmt: SampleFormat) -> Vec<i16> {
    let mut out = Vec::with_capacity(frames * 2);
    match fmt {
        SampleFormat::Float32 => {
            let slice = unsafe { std::slice::from_raw_parts(ptr.cast::<f32>(), frames * channels) };
            for f in 0..frames {
                let base = f * channels;
                let l = (slice[base].clamp(-1.0, 1.0) * 32767.0) as i16;
                let r = if channels >= 2 {
                    (slice[base + 1].clamp(-1.0, 1.0) * 32767.0) as i16
                } else {
                    l
                };
                out.push(l);
                out.push(r);
            }
        }
        SampleFormat::Pcm16 => {
            let slice = unsafe { std::slice::from_raw_parts(ptr.cast::<i16>(), frames * channels) };
            for f in 0..frames {
                let base = f * channels;
                let l = slice[base];
                let r = if channels >= 2 { slice[base + 1] } else { l };
                out.push(l);
                out.push(r);
            }
        }
    }
    out
}
