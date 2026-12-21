import { describe, expect, it } from "vitest";
import { decodeAudioPacket } from "./audioPlayer";

function makePacket(frames: number, predL: number, predR: number, nibbles: number[]): Uint8Array {
  const buf = new Uint8Array(18 + frames - 1);
  const view = new DataView(buf.buffer);
  buf[0] = 0x43; // 'C'
  buf[1] = 0x41; // 'A'
  buf[2] = 1; // version
  buf[3] = 2; // stereo
  view.setUint32(4, 48000, true);
  view.setUint16(8, frames, true);
  view.setInt16(10, predL, true);
  buf[12] = 0;
  view.setInt16(14, predR, true);
  buf[16] = 0;
  for (let i = 0; i < nibbles.length; i++) {
    buf[18 + i] = nibbles[i];
  }
  return buf;
}

describe("decodeAudioPacket", () => {
  it("decodes a valid stereo IMA-ADPCM packet", () => {
    // 4 frames: first sample from header, 3 nibble bytes following
    const pkt = makePacket(4, 16384, -16384, [0x00, 0x80, 0x08]);
    const decoded = decodeAudioPacket(pkt);
    expect(decoded).not.toBeNull();
    expect(decoded!.sampleRate).toBe(48000);
    expect(decoded!.left.length).toBe(4);
    expect(decoded!.right.length).toBe(4);
    expect(decoded!.left[0]).toBeCloseTo(0.5, 4);
    expect(decoded!.right[0]).toBeCloseTo(-0.5, 4);
  });

  it("rejects malformed or truncated packets", () => {
    expect(decodeAudioPacket(new Uint8Array(4))).toBeNull();
    const badMagic = makePacket(4, 0, 0, [0, 0, 0]);
    badMagic[0] = 0x00;
    expect(decodeAudioPacket(badMagic)).toBeNull();
    const truncated = makePacket(10, 0, 0, [0, 0]).slice(0, 20);
    expect(decodeAudioPacket(truncated)).toBeNull();
  });
});
