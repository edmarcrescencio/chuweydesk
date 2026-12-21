//! OpenH264 software encoder — opt-in comparison reference (`--features openh264`).
//!
//! Licensing: Cisco's H.264 patent coverage applies only to binaries Cisco distributes;
//! this crate compiles OpenH264 from source, so release builds leave it out and use
//! Windows Media Foundation instead.

use openh264::{
    OpenH264API,
    encoder::{BitRate, Encoder, EncoderConfig, FrameRate, IntraFramePeriod, RateControlMode, UsageType},
    formats::{BgraSliceU8, YUVBuffer, YUVSource},
};

use super::{
    encoder::{EncoderSettings, VideoEncoder},
    frame::Frame,
};
use crate::error::{AppError, AppResult};

pub struct OpenH264Encoder {
    encoder: Encoder,
    yuv: Option<YUVBuffer>,
}

impl OpenH264Encoder {
    pub fn new(settings: EncoderSettings) -> AppResult<Self> {
        let config = EncoderConfig::new()
            .usage_type(UsageType::ScreenContentRealTime)
            .rate_control_mode(RateControlMode::Bitrate)
            .bitrate(BitRate::from_bps(settings.bitrate_bps))
            .max_frame_rate(FrameRate::from_hz(settings.fps as f32))
            .intra_frame_period(IntraFramePeriod::from_num_frames(settings.fps * settings.keyframe_secs))
            // OpenH264 can only hold the target bitrate if it may skip frames; a skipped
            // frame returns an empty bitstream, which the pipeline ignores.
            .skip_frames(true);
        let encoder = Encoder::with_api_config(OpenH264API::from_source(), config)
            .map_err(|e| AppError::Platform(format!("H.264 encoder: {e}")))?;
        Ok(Self { encoder, yuv: None })
    }
}

impl VideoEncoder for OpenH264Encoder {
    fn encode(&mut self, frame: &Frame, keyframe: bool) -> AppResult<Vec<u8>> {
        let yuv = match &mut self.yuv {
            Some(y) if y.dimensions() == (frame.width, frame.height) => y,
            slot => slot.insert(YUVBuffer::new(frame.width, frame.height)),
        };
        yuv.read_bgra8(BgraSliceU8::new(&frame.data, (frame.width, frame.height)));
        if keyframe {
            self.encoder.force_intra_frame();
        }
        let bitstream = self
            .encoder
            .encode(&*yuv)
            .map_err(|e| AppError::Platform(format!("H.264 encode: {e}")))?;
        Ok(bitstream.to_vec())
    }

    fn name(&self) -> String {
        "OpenH264 (software, built from source)".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> EncoderSettings {
        EncoderSettings { bitrate_bps: 2_000_000, fps: 30, keyframe_secs: 2 }
    }

    /// Finds NAL unit types in an Annex-B stream.
    fn nal_types(stream: &[u8]) -> Vec<u8> {
        let mut types = Vec::new();
        let mut i = 0;
        while i + 3 < stream.len() {
            if stream[i..i + 3] == [0, 0, 1] {
                types.push(stream[i + 3] & 0x1f);
                i += 3;
            } else {
                i += 1;
            }
        }
        types
    }

    #[test]
    fn first_frame_is_an_idr_with_parameter_sets() {
        let mut enc = OpenH264Encoder::new(settings()).unwrap();
        let out = enc.encode(&Frame::new(320, 240), false).unwrap();
        let types = nal_types(&out);
        assert!(types.contains(&7), "SPS missing: {types:?}");
        assert!(types.contains(&8), "PPS missing: {types:?}");
        assert!(types.contains(&5), "IDR slice missing: {types:?}");
    }

    #[test]
    fn forced_keyframe_produces_an_idr() {
        let mut enc = OpenH264Encoder::new(settings()).unwrap();
        let mut f = Frame::new(320, 240);
        enc.encode(&f, false).unwrap();
        f.data[0] = 200;
        let p = enc.encode(&f, false).unwrap();
        assert!(!nal_types(&p).contains(&5), "second frame should not be IDR");
        let k = enc.encode(&f, true).unwrap();
        assert!(nal_types(&k).contains(&5));
    }

    #[test]
    fn handles_resolution_changes() {
        let mut enc = OpenH264Encoder::new(settings()).unwrap();
        enc.encode(&Frame::new(320, 240), false).unwrap();
        let out = enc.encode(&Frame::new(640, 360), false).unwrap();
        assert!(nal_types(&out).contains(&7));
    }
}

#[cfg(all(test, windows))]
mod bench {
    use std::time::Instant;

    use super::*;
    use crate::platform::capture_windows::DxgiCapturer;

    /// `cargo test --release --features openh264 encode_benchmark -- --ignored --nocapture`
    #[test]
    #[ignore = "benchmark; run manually"]
    fn encode_benchmark() {
        let _guard = crate::platform::capture_windows::DESKTOP_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut cap = DxgiCapturer::open(None).unwrap();
        let frame = loop {
            if let Some(f) = cap.next_frame(100).unwrap() {
                break f;
            }
        };
        for threads in [1u16, 4] {
            let cfg = EncoderConfig::new()
                .usage_type(UsageType::ScreenContentRealTime)
                .rate_control_mode(RateControlMode::Bitrate)
                .bitrate(BitRate::from_bps(2_500_000))
                .max_frame_rate(FrameRate::from_hz(30.0))
                .num_threads(threads)
                .skip_frames(true);
            let mut enc = Encoder::with_api_config(OpenH264API::from_source(), cfg).unwrap();
            let mut yuv = YUVBuffer::new(frame.width, frame.height);
            let (mut conv, mut code) = (0u128, 0u128);
            let mut f = frame.clone();
            for i in 0..30 {
                let idx = (i * 4096) % f.data.len();
                f.data[idx] ^= 0xff; // small change each frame
                let t = Instant::now();
                yuv.read_bgra8(BgraSliceU8::new(&f.data, (f.width, f.height)));
                conv += t.elapsed().as_micros();
                let t = Instant::now();
                let _ = enc.encode(&yuv).unwrap().to_vec();
                code += t.elapsed().as_micros();
            }
            println!("{}x{} threads={threads}: convert {:.1} ms, encode {:.1} ms per frame", f.width, f.height, conv as f64 / 30000.0, code as f64 / 30000.0);
        }
    }
}
