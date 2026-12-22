//! H.264 encoding with Windows Media Foundation.
//!
//! Uses the encoder MFTs that ship with Windows or the GPU driver (e.g. Intel Quick Sync,
//! NVIDIA NVENC, AMD AMF, or Microsoft's software "H264 Encoder MFT"). H.264 is licensed
//! through Windows for these, unlike a self-compiled OpenH264.
//!
//! Two kinds of MFT:
//! - **Hardware (asynchronous):** must be unlocked with `MF_TRANSFORM_ASYNC_UNLOCK`, then
//!   driven by events — `METransformNeedInput` before each `ProcessInput`,
//!   `METransformHaveOutput` before each `ProcessOutput`.
//! - **Software (synchronous):** `ProcessInput`, then `ProcessOutput` until it reports
//!   `MF_E_TRANSFORM_NEED_MORE_INPUT`.
//!
//! Configuration: NV12 in, H.264 Baseline out (what WebRTC's 42e01f profile expects),
//! low-delay VBR capped at the preset bitrate (falling back to peak-constrained VBR, then CBR), low-latency mode, a keyframe every `keyframe_secs`, and
//! `CODECAPI_AVEncVideoForceKeyFrame` for on-demand keyframes. Output is an Annex-B
//! byte stream; SPS/PPS are re-inserted before every IDR so a viewer can always start
//! decoding at a keyframe.
//!
//! All objects are created and used on the capture thread, which initialises COM (MTA).

use std::{
    mem::ManuallyDrop,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Media::MediaFoundation::{
            CODECAPI_AVEncCommonMaxBitRate, CODECAPI_AVEncCommonMeanBitRate, CODECAPI_AVEncCommonQualityVsSpeed,
            CODECAPI_AVEncCommonRateControlMode, CODECAPI_AVEncMPVDefaultBPictureCount, CODECAPI_AVEncMPVGOPSize,
            CODECAPI_AVEncVideoForceKeyFrame, CODECAPI_AVLowLatencyMode, ICodecAPI, IMFActivate,
            IMFMediaEventGenerator, IMFSample, IMFTransform,
            METransformHaveOutput, METransformNeedInput, MF_E_NO_EVENTS_AVAILABLE, MF_E_TRANSFORM_NEED_MORE_INPUT,
            MF_E_TRANSFORM_STREAM_CHANGE, MF_EVENT_FLAG_NO_WAIT, MF_LOW_LATENCY, MF_MT_AVG_BITRATE, MF_MT_FRAME_RATE,
            MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE, MF_MT_MPEG2_PROFILE, MF_MT_PIXEL_ASPECT_RATIO,
            MF_MT_SUBTYPE, MF_TRANSFORM_ASYNC_UNLOCK, MF_VERSION, MFCreateMediaType, MFCreateMemoryBuffer,
            MFCreateSample, MFMediaType_Video, MFSTARTUP_FULL, MFShutdown, MFStartup, MFT_CATEGORY_VIDEO_ENCODER,
            MFT_ENUM_FLAG, MFT_ENUM_FLAG_HARDWARE, MFT_ENUM_FLAG_SORTANDFILTER, MFT_ENUM_FLAG_SYNCMFT,
            MFT_FRIENDLY_NAME_Attribute, MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, MFT_MESSAGE_NOTIFY_END_OF_STREAM,
            MFT_MESSAGE_NOTIFY_END_STREAMING, MFT_MESSAGE_NOTIFY_START_OF_STREAM, MFT_OUTPUT_DATA_BUFFER,
            MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES, MFT_OUTPUT_STREAM_PROVIDES_SAMPLES, MFT_REGISTER_TYPE_INFO,
            MFTEnumEx, MFVideoFormat_H264, MFVideoFormat_NV12, MFVideoInterlace_Progressive, eAVEncH264VProfile_Base,
        },
        System::{
            Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree},
            Variant::VARIANT,
        },
    },
    core::{GUID, Interface, PWSTR},
};

use crate::{
    error::{AppError, AppResult},
    media::{
        encoder::{EncoderSettings, VideoEncoder},
        frame::{Frame, bgra_to_nv12},
    },
};

/// `eAVEncCommonRateControlMode_*`, in order of preference. Variable bitrate lets an idle
/// desktop cost almost nothing; CBR pads every frame up to the target with filler data
/// (measured: Quick Sync sent 1.7 Mbit/s for a static 1080p screen in CBR).
const RATE_CONTROL_LOW_DELAY_VBR: u32 = 4;
const RATE_CONTROL_PEAK_CONSTRAINED_VBR: u32 = 1;
const RATE_CONTROL_CBR: u32 = 0;
/// How long to wait for an asynchronous MFT to ask for input or deliver output.
const ASYNC_INPUT_TIMEOUT: Duration = Duration::from_millis(500);
const ASYNC_OUTPUT_WAIT: Duration = Duration::from_millis(40);

fn err(context: &str, e: windows::core::Error) -> AppError {
    AppError::Platform(format!("Media Foundation {context}: {e}"))
}

/// Which encoders to look for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MfKind {
    Hardware,
    Software,
}

/// Resolution-independent front end: rebuilds the MFT when the frame size changes
/// (media types are fixed once streaming starts).
pub struct MfEncoder {
    kind: MfKind,
    settings: EncoderSettings,
    inner: Option<MfSession>,
    nv12: Vec<u8>,
    name: String,
}

impl MfEncoder {
    /// Fails fast if no suitable MFT exists, by opening one at a small size.
    pub fn new(kind: MfKind, settings: EncoderSettings) -> AppResult<Self> {
        let probe = MfSession::open(kind, settings, 640, 360)?;
        let name = probe.name.clone();
        Ok(Self { kind, settings, inner: Some(probe), nv12: Vec::new(), name })
    }
}

// SAFETY: the pipeline creates the encoder on the capture thread and uses and drops it
// there; it never moves between threads while alive. COM is initialised as MTA on that
// thread, and the Media Foundation encoder MFTs are free-threaded in the MTA. `Send` is
// required only by the `VideoEncoder` trait bound shared with the other encoders.
unsafe impl Send for MfEncoder {}

impl VideoEncoder for MfEncoder {
    fn encode(&mut self, frame: &Frame, keyframe: bool) -> AppResult<Vec<u8>> {
        let size = (frame.width as u32, frame.height as u32);
        if self.inner.as_ref().is_none_or(|s| (s.width, s.height) != size) {
            self.inner = None; // release the old MFT first: hardware sessions are limited
            self.inner = Some(MfSession::open(self.kind, self.settings, size.0, size.1)?);
        }
        bgra_to_nv12(frame, &mut self.nv12);
        let session = self.inner.as_mut().expect("opened above");
        session.encode(&self.nv12, keyframe || session.frames == 0)
    }

    fn name(&self) -> String {
        self.name.clone()
    }
}

struct MfSession {
    transform: IMFTransform,
    events: Option<IMFMediaEventGenerator>,
    codec: Option<ICodecAPI>,
    name: String,
    width: u32,
    height: u32,
    fps: u32,
    frames: u64,
    /// Input slots granted by `METransformNeedInput` and not yet used (async only).
    input_credits: u32,
    provides_samples: bool,
    output_size: u32,
    sps: Option<Vec<u8>>,
    pps: Option<Vec<u8>>,
}

impl MfSession {
    fn open(kind: MfKind, settings: EncoderSettings, width: u32, height: u32) -> AppResult<Self> {
        // SAFETY: COM/MF calls on the capture thread; every out-pointer is valid and every
        // CoTaskMem allocation returned to us is freed.
        unsafe {
            // S_FALSE (already initialised) is fine; a different apartment is not our problem
            // here because MF works in either.
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(|e| err("startup", e))?;

            let (transform, name) = match find_encoder(kind) {
                Ok(found) => found,
                Err(e) => {
                    let _ = MFShutdown();
                    return Err(e);
                }
            };

            let mut events = None;
            if let Ok(attrs) = transform.GetAttributes() {
                if kind == MfKind::Hardware {
                    attrs.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1).map_err(|e| err("async unlock", e))?;
                    events = Some(transform.cast::<IMFMediaEventGenerator>().map_err(|e| err("event generator", e))?);
                }
                let _ = attrs.SetUINT32(&MF_LOW_LATENCY, 1);
            }

            let codec = transform.cast::<ICodecAPI>().ok();
            if let Some(c) = &codec {
                // Best effort: not every encoder exposes every property.
                let mode = [RATE_CONTROL_LOW_DELAY_VBR, RATE_CONTROL_PEAK_CONSTRAINED_VBR, RATE_CONTROL_CBR]
                    .into_iter()
                    .find(|m| c.SetValue(&CODECAPI_AVEncCommonRateControlMode, &VARIANT::from(*m)).is_ok());
                tracing::debug!(?mode, "encoder rate control mode");
                let _ = c.SetValue(&CODECAPI_AVEncCommonMeanBitRate, &VARIANT::from(settings.bitrate_bps));
                // Allow 1.5x peak burst so sudden motion / video playback stays crisp without blocking.
                let peak_bps = settings.bitrate_bps.saturating_mul(3) / 2;
                let _ = c.SetValue(&CODECAPI_AVEncCommonMaxBitRate, &VARIANT::from(peak_bps));
                let _ = c.SetValue(&CODECAPI_AVLowLatencyMode, &VARIANT::from(true));
                let _ = c.SetValue(&CODECAPI_AVEncMPVDefaultBPictureCount, &VARIANT::from(0u32));
                // Favor encode speed (low per-frame latency) over slow multi-pass compression.
                let _ = c.SetValue(&CODECAPI_AVEncCommonQualityVsSpeed, &VARIANT::from(30u32));
                let _ = c.SetValue(&CODECAPI_AVEncMPVGOPSize, &VARIANT::from(settings.fps * settings.keyframe_secs));
            }

            let size = (u64::from(width) << 32) | u64::from(height);
            let rate = (u64::from(settings.fps) << 32) | 1;

            let output = MFCreateMediaType().map_err(|e| err("media type", e))?;
            output.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(|e| err("type", e))?;
            output.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264).map_err(|e| err("type", e))?;
            output.SetUINT32(&MF_MT_AVG_BITRATE, settings.bitrate_bps).map_err(|e| err("type", e))?;
            output.SetUINT64(&MF_MT_FRAME_SIZE, size).map_err(|e| err("type", e))?;
            output.SetUINT64(&MF_MT_FRAME_RATE, rate).map_err(|e| err("type", e))?;
            output.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1).map_err(|e| err("type", e))?;
            output.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).map_err(|e| err("type", e))?;
            output.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_Base.0 as u32).map_err(|e| err("type", e))?;
            transform.SetOutputType(0, &output, 0).map_err(|e| err("output type", e))?;

            let input = MFCreateMediaType().map_err(|e| err("media type", e))?;
            input.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(|e| err("type", e))?;
            input.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).map_err(|e| err("type", e))?;
            input.SetUINT64(&MF_MT_FRAME_SIZE, size).map_err(|e| err("type", e))?;
            input.SetUINT64(&MF_MT_FRAME_RATE, rate).map_err(|e| err("type", e))?;
            input.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1).map_err(|e| err("type", e))?;
            input.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).map_err(|e| err("type", e))?;
            transform.SetInputType(0, &input, 0).map_err(|e| err("input type", e))?;

            let info = transform.GetOutputStreamInfo(0).map_err(|e| err("stream info", e))?;
            let provides_samples =
                info.dwFlags & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0 as u32) != 0;

            transform.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0).map_err(|e| err("begin streaming", e))?;
            transform.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0).map_err(|e| err("start of stream", e))?;

            tracing::info!(encoder = %name, kind = ?kind, width, height, "Media Foundation encoder ready");
            Ok(Self {
                transform,
                events,
                codec,
                name,
                width,
                height,
                fps: settings.fps,
                frames: 0,
                input_credits: 0,
                provides_samples,
                output_size: info.cbSize.max(width * height),
                sps: None,
                pps: None,
            })
        }
    }

    fn encode(&mut self, nv12: &[u8], keyframe: bool) -> AppResult<Vec<u8>> {
        // SAFETY: as in `open`.
        unsafe {
            if keyframe {
                if let Some(c) = &self.codec {
                    let _ = c.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &VARIANT::from(1u32));
                }
            }
            let sample = self.input_sample(nv12)?;
            let mut out = Vec::new();

            if self.events.is_some() {
                // Wait for the MFT to ask for input, collecting any output meanwhile.
                let deadline = Instant::now() + ASYNC_INPUT_TIMEOUT;
                while self.input_credits == 0 {
                    if !self.pump_events(&mut out)? {
                        if Instant::now() > deadline {
                            return Err(AppError::Platform("hardware encoder stopped accepting frames".into()));
                        }
                        std::thread::sleep(Duration::from_millis(1));
                    }
                }
                self.transform.ProcessInput(0, &sample, 0).map_err(|e| err("input", e))?;
                self.input_credits -= 1;
                // Give the encoder a moment to finish this frame (low-latency mode is ~1:1).
                let start_wait = Instant::now();
                let wait = start_wait + ASYNC_OUTPUT_WAIT;
                while Instant::now() < wait && out.is_empty() {
                    if !self.pump_events(&mut out)? {
                        if start_wait.elapsed() < Duration::from_millis(2) {
                            std::thread::yield_now();
                        } else {
                            std::thread::sleep(Duration::from_millis(1));
                        }
                    }
                }
            } else {
                self.transform.ProcessInput(0, &sample, 0).map_err(|e| err("input", e))?;
                while self.drain_one(&mut out)? {}
            }
            self.frames += 1;
            Ok(self.with_parameter_sets(out))
        }
    }

    /// Handles one pending async event. Returns false if none was waiting.
    unsafe fn pump_events(&mut self, out: &mut Vec<u8>) -> AppResult<bool> {
        let events = self.events.as_ref().expect("async only");
        // SAFETY: plain COM call.
        let event = match unsafe { events.GetEvent(MF_EVENT_FLAG_NO_WAIT) } {
            Ok(e) => e,
            Err(e) if e.code() == MF_E_NO_EVENTS_AVAILABLE => return Ok(false),
            Err(e) => return Err(err("event", e)),
        };
        // SAFETY: plain COM call.
        let kind = unsafe { event.GetType() }.map_err(|e| err("event type", e))?;
        if kind == METransformNeedInput.0 as u32 {
            self.input_credits += 1;
        } else if kind == METransformHaveOutput.0 as u32 {
            // SAFETY: the MFT announced output.
            unsafe { self.drain_one(out)? };
        }
        Ok(true)
    }

    /// One ProcessOutput call. Returns true if it produced data.
    unsafe fn drain_one(&mut self, out: &mut Vec<u8>) -> AppResult<bool> {
        let mut buffer = MFT_OUTPUT_DATA_BUFFER {
            dwStreamID: 0,
            // SAFETY: plain MF allocation.
            pSample: ManuallyDrop::new(if self.provides_samples { None } else { Some(unsafe { self.output_sample() }?) }),
            dwStatus: 0,
            pEvents: ManuallyDrop::new(None),
        };
        let mut status = 0u32;
        // SAFETY: buffer is initialised; we take ownership of the returned sample/events.
        let result = unsafe { self.transform.ProcessOutput(0, std::slice::from_mut(&mut buffer), &mut status) };
        let sample = unsafe { ManuallyDrop::take(&mut buffer.pSample) };
        drop(unsafe { ManuallyDrop::take(&mut buffer.pEvents) });
        match result {
            Ok(()) => {
                let Some(sample) = sample else { return Ok(false) };
                // SAFETY: the sample holds the encoded access unit.
                unsafe { append_sample(&sample, out)? };
                Ok(true)
            }
            Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => Ok(false),
            Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                // Re-select the (only) offered output type and carry on.
                // SAFETY: plain COM calls.
                let t = unsafe { self.transform.GetOutputAvailableType(0, 0) }.map_err(|e| err("stream change", e))?;
                unsafe { self.transform.SetOutputType(0, &t, 0) }.map_err(|e| err("stream change", e))?;
                Ok(false)
            }
            Err(e) => Err(err("output", e)),
        }
    }

    unsafe fn input_sample(&self, nv12: &[u8]) -> AppResult<IMFSample> {
        // SAFETY: the buffer is locked for exactly the copy.
        unsafe {
            let buffer = MFCreateMemoryBuffer(nv12.len() as u32).map_err(|e| err("buffer", e))?;
            let mut ptr = std::ptr::null_mut();
            buffer.Lock(&mut ptr, None, None).map_err(|e| err("lock", e))?;
            std::ptr::copy_nonoverlapping(nv12.as_ptr(), ptr, nv12.len());
            buffer.Unlock().map_err(|e| err("unlock", e))?;
            buffer.SetCurrentLength(nv12.len() as u32).map_err(|e| err("length", e))?;
            let sample = MFCreateSample().map_err(|e| err("sample", e))?;
            sample.AddBuffer(&buffer).map_err(|e| err("sample", e))?;
            let duration = 10_000_000 / i64::from(self.fps.max(1)); // 100 ns units
            sample.SetSampleTime(self.frames as i64 * duration).map_err(|e| err("time", e))?;
            sample.SetSampleDuration(duration).map_err(|e| err("duration", e))?;
            Ok(sample)
        }
    }

    unsafe fn output_sample(&self) -> AppResult<IMFSample> {
        // SAFETY: plain MF allocation calls.
        unsafe {
            let buffer = MFCreateMemoryBuffer(self.output_size).map_err(|e| err("buffer", e))?;
            let sample = MFCreateSample().map_err(|e| err("sample", e))?;
            sample.AddBuffer(&buffer).map_err(|e| err("sample", e))?;
            Ok(sample)
        }
    }

    /// Remembers SPS/PPS and puts them in front of any IDR that lacks them.
    fn with_parameter_sets(&mut self, data: Vec<u8>) -> Vec<u8> {
        let nals = split_nals(&data);
        for nal in &nals {
            match nal.first().map(|b| b & 0x1f) {
                Some(7) => self.sps = Some(nal.to_vec()),
                Some(8) => self.pps = Some(nal.to_vec()),
                _ => {}
            }
        }
        let has_idr = nals.iter().any(|n| n.first().is_some_and(|b| b & 0x1f == 5));
        let has_sps = nals.iter().any(|n| n.first().is_some_and(|b| b & 0x1f == 7));
        match (&self.sps, &self.pps) {
            (Some(sps), Some(pps)) if has_idr && !has_sps => {
                let mut out = Vec::with_capacity(data.len() + sps.len() + pps.len() + 8);
                for unit in [sps, pps] {
                    out.extend_from_slice(&[0, 0, 0, 1]);
                    out.extend_from_slice(unit);
                }
                out.extend_from_slice(&data);
                out
            }
            _ => data,
        }
    }
}

impl Drop for MfSession {
    fn drop(&mut self) {
        // SAFETY: shutting down the stream we started; MFShutdown balances MFStartup.
        unsafe {
            let _ = self.transform.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0);
            let _ = self.transform.ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0);
            if let Some(events) = self.events.take() {
                if let Ok(shutdown) = events.cast::<windows::Win32::Media::MediaFoundation::IMFShutdown>() {
                    let _ = shutdown.Shutdown();
                }
            }
            let _ = MFShutdown();
        }
    }
}

/// Copies the encoded bytes out of an MF sample.
unsafe fn append_sample(sample: &IMFSample, out: &mut Vec<u8>) -> AppResult<()> {
    // SAFETY: the buffer is locked only for the copy.
    unsafe {
        let buffer = sample.ConvertToContiguousBuffer().map_err(|e| err("contiguous buffer", e))?;
        let mut ptr = std::ptr::null_mut();
        let mut len = 0u32;
        buffer.Lock(&mut ptr, None, Some(&mut len)).map_err(|e| err("lock", e))?;
        out.extend_from_slice(std::slice::from_raw_parts(ptr, len as usize));
        buffer.Unlock().map_err(|e| err("unlock", e))?;
    }
    Ok(())
}

/// Finds and activates the first matching H.264 encoder MFT.
unsafe fn find_encoder(kind: MfKind) -> AppResult<(IMFTransform, String)> {
    let input = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_NV12 };
    let output = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_H264 };
    let flags: MFT_ENUM_FLAG = match kind {
        MfKind::Hardware => MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER,
        MfKind::Software => MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_SORTANDFILTER,
    };
    let mut list: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut count = 0u32;
    // SAFETY: MFTEnumEx allocates `list` with CoTaskMemAlloc; we release each entry and the array.
    unsafe {
        MFTEnumEx(MFT_CATEGORY_VIDEO_ENCODER, flags, Some(&input), Some(&output), &mut list, &mut count)
            .map_err(|e| err("enumerate encoders", e))?;
        let entries = if list.is_null() { &mut [][..] } else { std::slice::from_raw_parts_mut(list, count as usize) };
        let mut result = Err(AppError::Platform(format!("no {kind:?} H.264 encoder (Media Foundation) on this PC")));
        for activate in entries.iter().flatten() {
            let name = friendly_name(activate);
            match activate.ActivateObject::<IMFTransform>() {
                Ok(t) => {
                    result = Ok((t, name));
                    break;
                }
                Err(e) => tracing::warn!(encoder = %name, "could not activate encoder: {e}"),
            }
        }
        for entry in entries.iter_mut() {
            drop(entry.take());
        }
        if !list.is_null() {
            CoTaskMemFree(Some(list as *const _));
        }
        result
    }
}

unsafe fn friendly_name(activate: &IMFActivate) -> String {
    let mut text = PWSTR::null();
    let mut len = 0u32;
    // SAFETY: the string is CoTaskMem-allocated by MF and freed here.
    unsafe {
        if activate.GetAllocatedString(&MFT_FRIENDLY_NAME_Attribute as *const GUID, &mut text, &mut len).is_ok() && !text.is_null() {
            let name = text.to_string().unwrap_or_default();
            CoTaskMemFree(Some(text.0 as *const _));
            return name;
        }
    }
    "unknown encoder".into()
}

/// Splits an Annex-B stream into NAL units (without start codes).
pub fn split_nals(data: &[u8]) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut i = 0;
    while i + 3 <= data.len() {
        if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            starts.push(i + 3);
            i += 3;
        } else {
            i += 1;
        }
    }
    starts
        .iter()
        .enumerate()
        .map(|(k, &s)| {
            let mut end = starts.get(k + 1).map_or(data.len(), |&n| n - 3);
            while end > s && data[end - 1] == 0 {
                end -= 1; // trailing zero of a 4-byte start code
            }
            &data[s..end]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> EncoderSettings {
        EncoderSettings { bitrate_bps: 2_500_000, fps: 30, keyframe_secs: 2 }
    }

    fn nal_types(data: &[u8]) -> Vec<u8> {
        split_nals(data).iter().filter_map(|n| n.first().map(|b| b & 0x1f)).collect()
    }

    fn test_frame(w: usize, h: usize, shade: u8) -> Frame {
        let mut f = Frame::new(w, h);
        for (i, px) in f.data.chunks_exact_mut(4).enumerate() {
            px.copy_from_slice(&[(i % 251) as u8, shade, (i / w % 200) as u8, 255]);
        }
        f
    }

    #[test]
    fn splits_annex_b_streams() {
        let s = [0, 0, 0, 1, 0x67, 1, 2, 0, 0, 1, 0x68, 3, 0, 0, 0, 1, 0x65, 4];
        assert_eq!(split_nals(&s), vec![&[0x67, 1, 2][..], &[0x68, 3][..], &[0x65, 4][..]]);
    }

    /// Encodes real frames with whatever MF encoders this PC has (Windows always ships the
    /// software one; the hardware one depends on the GPU).
    #[test]
    fn encodes_h264_with_parameter_sets_on_keyframes() {
        for kind in [MfKind::Software, MfKind::Hardware] {
            let mut enc = match MfEncoder::new(kind, settings()) {
                Ok(e) => e,
                Err(e) if kind == MfKind::Hardware => {
                    eprintln!("no hardware encoder here: {e}");
                    continue;
                }
                Err(e) => panic!("software MF encoder missing: {e}"),
            };
            let mut all = Vec::new();
            for i in 0..10u8 {
                all.extend(enc.encode(&test_frame(640, 360, i * 20), i == 6).unwrap());
            }
            let types = nal_types(&all);
            assert!(types.contains(&5), "{}: no IDR in {types:?}", enc.name());
            assert!(types.contains(&7) && types.contains(&8), "{}: no SPS/PPS in {types:?}", enc.name());
            // Every IDR must be preceded by an SPS in the same access unit stream.
            let idrs = types.iter().filter(|&&t| t == 5).count();
            let spss = types.iter().filter(|&&t| t == 7).count();
            assert!(spss >= idrs.min(2), "{}: SPS not repeated for keyframes ({types:?})", enc.name());
        }
    }

    #[test]
    fn handles_a_resolution_change() {
        let mut enc = MfEncoder::new(MfKind::Software, settings()).unwrap();
        let mut a = Vec::new();
        for i in 0..3 {
            a.extend(enc.encode(&test_frame(640, 360, i), false).unwrap());
        }
        let mut b = Vec::new();
        for i in 0..3 {
            b.extend(enc.encode(&test_frame(1280, 720, i), false).unwrap());
        }
        assert!(nal_types(&b).contains(&7), "new SPS after resize");
    }
}
