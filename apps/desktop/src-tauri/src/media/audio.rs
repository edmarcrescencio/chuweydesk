//! Stereo IMA-ADPCM audio framing and resampling for remote desktop system audio.
//!
//! Each packet is self-contained (20 ms = 960 stereo frames at 48 kHz), carrying its own
//! left/right predictor and step-index header so a dropped UDP/SCTP packet never corrupts
//! subsequent packets.

pub const TARGET_SAMPLE_RATE: u32 = 48_000;
pub const TARGET_CHANNELS: u8 = 2;
/// 20 ms at 48 kHz.
pub const PACKET_FRAMES: usize = 960;
pub const PACKET_MAGIC: [u8; 2] = *b"CA";
pub const PACKET_VERSION: u8 = 1;
pub const HEADER_LEN: usize = 18;

const INDEX_TABLE: [i8; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];

const STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107,
    118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963,
    1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894,
    6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794,
    32767,
];

#[derive(Debug, Clone, Copy, Default)]
struct ImaState {
    predictor: i32,
    index: i32,
}

impl ImaState {
    fn encode_nibble(&mut self, sample: i16) -> u8 {
        let step = STEP_TABLE[self.index as usize];
        let mut diff = i32::from(sample) - self.predictor;
        let mut code: u8 = 0;
        if diff < 0 {
            code = 8;
            diff = -diff;
        }
        let mut vpdiff = step >> 3;
        if diff >= step {
            code |= 4;
            diff -= step;
            vpdiff += step;
        }
        if diff >= (step >> 1) {
            code |= 2;
            diff -= step >> 1;
            vpdiff += step >> 1;
        }
        if diff >= (step >> 2) {
            code |= 1;
            vpdiff += step >> 2;
        }
        if (code & 8) != 0 {
            self.predictor -= vpdiff;
        } else {
            self.predictor += vpdiff;
        }
        self.predictor = self.predictor.clamp(-32768, 32767);
        self.index = (self.index + i32::from(INDEX_TABLE[code as usize])).clamp(0, 88);
        code & 0x0f
    }

    #[cfg(test)]
    fn decode_nibble(&mut self, code: u8) -> i16 {
        let step = STEP_TABLE[self.index as usize];
        let mut vpdiff = step >> 3;
        if (code & 4) != 0 {
            vpdiff += step;
        }
        if (code & 2) != 0 {
            vpdiff += step >> 1;
        }
        if (code & 1) != 0 {
            vpdiff += step >> 2;
        }
        if (code & 8) != 0 {
            self.predictor -= vpdiff;
        } else {
            self.predictor += vpdiff;
        }
        self.predictor = self.predictor.clamp(-32768, 32767);
        self.index = (self.index + i32::from(INDEX_TABLE[(code & 0x0f) as usize])).clamp(0, 88);
        self.predictor as i16
    }
}

/// Returns true when the interleaved stereo PCM chunk is effectively silent.
pub fn is_silent(interleaved_stereo: &[i16]) -> bool {
    const THRESHOLD: i32 = 16;
    interleaved_stereo.iter().all(|&s| i32::from(s).abs() < THRESHOLD)
}

/// Picks the optimal initial IMA-ADPCM step index from the first sample delta so the
/// block avoids slope-overload ramp-up on loud audio.
fn initial_index(delta: i32) -> u8 {
    let target = delta.abs();
    STEP_TABLE
        .iter()
        .position(|&s| s >= target)
        .unwrap_or(STEP_TABLE.len() - 1) as u8
}

/// Encodes interleaved stereo `i16` PCM (`frames * 2` samples) into one self-contained
/// Stereo IMA-ADPCM packet.
pub fn encode_stereo_packet(interleaved_stereo: &[i16], sample_rate: u32) -> Vec<u8> {
    let frames = interleaved_stereo.len() / 2;
    if frames == 0 {
        return Vec::new();
    }
    let encoded_frames = frames - 1;
    let mut out = Vec::with_capacity(HEADER_LEN + encoded_frames);

    let first_l = interleaved_stereo[0];
    let first_r = interleaved_stereo[1];
    let idx_l = if frames > 1 { initial_index(i32::from(interleaved_stereo[2]) - i32::from(first_l)) } else { 0 };
    let idx_r = if frames > 1 { initial_index(i32::from(interleaved_stereo[3]) - i32::from(first_r)) } else { 0 };
    let mut st_l = ImaState { predictor: i32::from(first_l), index: i32::from(idx_l) };
    let mut st_r = ImaState { predictor: i32::from(first_r), index: i32::from(idx_r) };

    out.extend_from_slice(&PACKET_MAGIC);
    out.push(PACKET_VERSION);
    out.push(TARGET_CHANNELS);
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(frames as u16).to_le_bytes());
    out.extend_from_slice(&first_l.to_le_bytes());
    out.push(idx_l);
    out.push(0); // reserved
    out.extend_from_slice(&first_r.to_le_bytes());
    out.push(idx_r);
    out.push(0); // reserved

    // Each byte packs one stereo frame: low nibble = Left, high nibble = Right.
    for i in 1..frames {
        let nl = st_l.encode_nibble(interleaved_stereo[i * 2]);
        let nr = st_r.encode_nibble(interleaved_stereo[i * 2 + 1]);
        out.push((nl & 0x0f) | ((nr & 0x0f) << 4));
    }
    out
}

/// Decodes a packet produced by [`encode_stereo_packet`] back to interleaved stereo `i16`.
#[cfg(test)]
pub fn decode_stereo_packet(packet: &[u8]) -> Option<(u32, Vec<i16>)> {
    if packet.len() < HEADER_LEN || packet[0..2] != PACKET_MAGIC || packet[2] != PACKET_VERSION || packet[3] != 2 {
        return None;
    }
    let sample_rate = u32::from_le_bytes(packet[4..8].try_into().ok()?);
    let frames = u16::from_le_bytes(packet[8..10].try_into().ok()?) as usize;
    if frames == 0 || packet.len() < HEADER_LEN + (frames - 1) {
        return None;
    }
    let pred_l = i16::from_le_bytes(packet[10..12].try_into().ok()?);
    let idx_l = (packet[12] as i32).clamp(0, 88);
    let pred_r = i16::from_le_bytes(packet[14..16].try_into().ok()?);
    let idx_r = (packet[16] as i32).clamp(0, 88);

    let mut st_l = ImaState { predictor: i32::from(pred_l), index: idx_l };
    let mut st_r = ImaState { predictor: i32::from(pred_r), index: idx_r };

    let mut pcm = Vec::with_capacity(frames * 2);
    pcm.push(pred_l);
    pcm.push(pred_r);
    for &byte in &packet[HEADER_LEN..HEADER_LEN + (frames - 1)] {
        pcm.push(st_l.decode_nibble(byte & 0x0f));
        pcm.push(st_r.decode_nibble((byte >> 4) & 0x0f));
    }
    Some((sample_rate, pcm))
}

/// Linearly resamples interleaved stereo `i16` from `in_rate` to `out_rate`.
pub fn resample_stereo(input: &[i16], in_rate: u32, out_rate: u32) -> Vec<i16> {
    let in_frames = input.len() / 2;
    if in_frames == 0 {
        return Vec::new();
    }
    if in_rate == out_rate {
        return input[..in_frames * 2].to_vec();
    }
    let out_frames = ((in_frames as u64 * u64::from(out_rate)) / u64::from(in_rate)).max(1) as usize;
    let ratio = f64::from(in_rate) / f64::from(out_rate);
    let mut out = Vec::with_capacity(out_frames * 2);
    for i in 0..out_frames {
        let pos = i as f64 * ratio;
        let idx = (pos.floor() as usize).min(in_frames - 1);
        let next = (idx + 1).min(in_frames - 1);
        let frac = pos - idx as f64;
        for ch in 0..2 {
            let a = f64::from(input[idx * 2 + ch]);
            let b = f64::from(input[next * 2 + ch]);
            let sample = (a + (b - a) * frac).round().clamp(-32768.0, 32767.0) as i16;
            out.push(sample);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adpcm_round_trip_preserves_stereo_sine_signal() {
        let mut pcm = Vec::with_capacity(PACKET_FRAMES * 2);
        for i in 0..PACKET_FRAMES {
            let t = i as f64 / f64::from(TARGET_SAMPLE_RATE);
            let l = (f64::sin(2.0 * std::f64::consts::PI * 440.0 * t) * 20_000.0) as i16;
            let r = (f64::sin(2.0 * std::f64::consts::PI * 660.0 * t) * 18_000.0) as i16;
            pcm.push(l);
            pcm.push(r);
        }

        assert!(!is_silent(&pcm));
        let pkt = encode_stereo_packet(&pcm, TARGET_SAMPLE_RATE);
        assert_eq!(pkt.len(), HEADER_LEN + PACKET_FRAMES - 1);

        let (rate, decoded) = decode_stereo_packet(&pkt).unwrap();
        assert_eq!(rate, TARGET_SAMPLE_RATE);
        assert_eq!(decoded.len(), pcm.len());

        // Compute SNR (should easily exceed 30 dB for IMA-ADPCM on sine waves).
        let sig_power: f64 = pcm.iter().map(|&s| f64::from(s).powi(2)).sum();
        let err_power: f64 = pcm
            .iter()
            .zip(decoded.iter())
            .map(|(&a, &b)| (f64::from(a) - f64::from(b)).powi(2))
            .sum();
        let snr_db = 10.0 * (sig_power / err_power.max(1.0)).log10();
        assert!(snr_db > 30.0, "expected SNR > 30 dB, got {snr_db:.1} dB");
    }

    #[test]
    fn silence_gate_detects_silent_chunks() {
        assert!(is_silent(&vec![0i16; PACKET_FRAMES * 2]));
        assert!(is_silent(&vec![5i16; PACKET_FRAMES * 2]));
        let mut loud = vec![0i16; PACKET_FRAMES * 2];
        loud[100] = 500;
        assert!(!is_silent(&loud));
    }

    #[test]
    fn resamples_44100_to_48000() {
        let input = vec![1000i16; 441 * 2];
        let out = resample_stereo(&input, 44_100, 48_000);
        assert_eq!(out.len(), 480 * 2);
        assert_eq!(out[0], 1000);
        assert_eq!(*out.last().unwrap(), 1000);
    }
}
