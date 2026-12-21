/**
 * Remote system audio player (Stereo IMA-ADPCM over WebRTC DataChannel -> Web Audio API).
 *
 * Matches the exact packet format produced by `src-tauri/src/media/audio.rs`:
 *   [0..2]  magic "CA"
 *   [2]     version (1)
 *   [3]     channels (2)
 *   [4..8]  sample_rate (u32 LE)
 *   [8..10] frames (u16 LE)
 *   [10..12] pred_l (i16 LE), [12] idx_l (u8), [13] pad
 *   [14..16] pred_r (i16 LE), [16] idx_r (u8), [17] pad
 *   [18..]  (frames - 1) bytes: low nibble = Left, high nibble = Right
 */

const HEADER_LEN = 18;
const INDEX_TABLE = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];
const STEP_TABLE = [
  7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107,
  118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963,
  1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894,
  6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794,
  32767,
];

export interface DecodedAudioPacket {
  sampleRate: number;
  left: Float32Array;
  right: Float32Array;
}

function clamp(v: number, min: number, max: number): number {
  return v < min ? min : v > max ? max : v;
}

export function decodeAudioPacket(buffer: ArrayBuffer | Uint8Array): DecodedAudioPacket | null {
  const bytes = buffer instanceof Uint8Array ? buffer : new Uint8Array(buffer);
  if (bytes.byteLength < HEADER_LEN) return null;
  if (bytes[0] !== 0x43 || bytes[1] !== 0x41 || bytes[2] !== 1 || bytes[3] !== 2) return null;

  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const sampleRate = view.getUint32(4, true);
  const frames = view.getUint16(8, true);
  if (sampleRate < 8000 || sampleRate > 192000 || frames === 0 || bytes.byteLength < HEADER_LEN + (frames - 1)) {
    return null;
  }

  let predL = view.getInt16(10, true);
  let idxL = clamp(bytes[12], 0, 88);
  let predR = view.getInt16(14, true);
  let idxR = clamp(bytes[16], 0, 88);

  const left = new Float32Array(frames);
  const right = new Float32Array(frames);
  left[0] = predL / 32768;
  right[0] = predR / 32768;

  for (let i = 1; i < frames; i++) {
    const packed = bytes[HEADER_LEN + i - 1];

    const codeL = packed & 0x0f;
    const stepL = STEP_TABLE[idxL];
    let diffL = stepL >> 3;
    if (codeL & 4) diffL += stepL;
    if (codeL & 2) diffL += stepL >> 1;
    if (codeL & 1) diffL += stepL >> 2;
    predL = clamp(codeL & 8 ? predL - diffL : predL + diffL, -32768, 32767);
    idxL = clamp(idxL + INDEX_TABLE[codeL], 0, 88);
    left[i] = predL / 32768;

    const codeR = (packed >> 4) & 0x0f;
    const stepR = STEP_TABLE[idxR];
    let diffR = stepR >> 3;
    if (codeR & 4) diffR += stepR;
    if (codeR & 2) diffR += stepR >> 1;
    if (codeR & 1) diffR += stepR >> 2;
    predR = clamp(codeR & 8 ? predR - diffR : predR + diffR, -32768, 32767);
    idxR = clamp(idxR + INDEX_TABLE[codeR], 0, 88);
    right[i] = predR / 32768;
  }

  return { sampleRate, left, right };
}

/**
 * Schedules decoded 20 ms stereo packets on a Web Audio AudioContext with a small
 * jitter buffer (~50 ms) and automatic drift catch-up.
 */
export class RemoteAudioPlayer {
  private ctx: AudioContext | null = null;
  private gain: GainNode | null = null;
  private nextTime = 0;
  private muted = false;
  private volume = 1;

  private ensureContext(sampleRate: number): AudioContext | null {
    if (this.ctx) return this.ctx;
    const AudioCtx = window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return null;
    this.ctx = new AudioCtx({ sampleRate, latencyHint: "interactive" });
    this.gain = this.ctx.createGain();
    this.gain.gain.value = this.muted ? 0 : this.volume;
    this.gain.connect(this.ctx.destination);
    return this.ctx;
  }

  resume(): void {
    if (this.ctx && this.ctx.state === "suspended") {
      void this.ctx.resume().catch(() => undefined);
    }
  }

  setMuted(muted: boolean): void {
    this.muted = muted;
    if (this.gain && this.ctx) {
      this.gain.gain.setTargetAtTime(muted ? 0 : this.volume, this.ctx.currentTime, 0.015);
    }
  }

  setVolume(volume: number): void {
    this.volume = clamp(volume, 0, 1);
    if (this.gain && this.ctx && !this.muted) {
      this.gain.gain.setTargetAtTime(this.volume, this.ctx.currentTime, 0.015);
    }
  }

  pushPacket(raw: ArrayBuffer | Uint8Array): void {
    if (this.muted) return;
    const decoded = decodeAudioPacket(raw);
    if (!decoded) return;
    const ctx = this.ensureContext(decoded.sampleRate);
    if (!ctx || !this.gain) return;
    if (ctx.state === "suspended") {
      void ctx.resume().catch(() => undefined);
    }

    const buf = ctx.createBuffer(2, decoded.left.length, decoded.sampleRate);
    buf.copyToChannel(new Float32Array(decoded.left), 0);
    buf.copyToChannel(new Float32Array(decoded.right), 1);

    const now = ctx.currentTime;
    // Target ~50 ms jitter buffer; snap forward if underrun or drifted > 180 ms behind.
    if (this.nextTime < now + 0.01 || this.nextTime - now > 0.18) {
      this.nextTime = now + 0.05;
    }

    const src = ctx.createBufferSource();
    src.buffer = buf;
    src.connect(this.gain);
    src.start(this.nextTime);
    this.nextTime += buf.duration;
  }

  close(): void {
    if (this.ctx) {
      void this.ctx.close().catch(() => undefined);
      this.ctx = null;
      this.gain = null;
      this.nextTime = 0;
    }
  }
}
