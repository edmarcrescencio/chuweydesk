//! Media pipeline for the controlled computer: capture → encode → WebRTC.
//! See WINDOWS_NATIVE_INTEGRATION.md and WEBRTC_IMPLEMENTATION.md.

pub mod audio;
pub mod encoder;
pub mod frame;

pub mod host;
pub mod input;
#[cfg(feature = "openh264")]
pub mod openh264_encoder;
pub mod pipeline;
