import { describe, expect, it } from "vitest";
import { rateQuality, summarize } from "./mediaStats";

const reports = (bytes: number, received: number, lost: number, ts: number, relay = false) => [
  { id: "in", type: "inbound-rtp", kind: "video", timestamp: ts, bytesReceived: bytes, packetsReceived: received, packetsLost: lost, framesPerSecond: 30, frameWidth: 1920, frameHeight: 1080 },
  { id: "pair", type: "candidate-pair", nominated: true, state: "succeeded", localCandidateId: "l", remoteCandidateId: "r", currentRoundTripTime: 0.012 },
  { id: "l", type: "local-candidate", candidateType: relay ? "relay" : "host" },
  { id: "r", type: "remote-candidate", candidateType: "host" },
];

describe("summarize", () => {
  it("computes bitrate and loss between samples", () => {
    const first = summarize(reports(0, 0, 0, 1000), null);
    expect(first.stats.bitrateKbps).toBeNull();
    const second = summarize(reports(250_000, 990, 10, 2000), first.sample);
    expect(second.stats.bitrateKbps).toBe(2000);
    expect(second.stats.lossPercent).toBe(1);
    expect(second.stats.rttMs).toBe(12);
    expect(second.stats.fps).toBe(30);
    expect(second.stats.path).toBe("direct");
    expect([second.stats.width, second.stats.height]).toEqual([1920, 1080]);
  });

  it("detects a TURN relay path", () => {
    expect(summarize(reports(0, 0, 0, 1000, true), null).stats.path).toBe("relay");
  });

  it("handles reports without video yet", () => {
    const { stats } = summarize([], null);
    expect(stats.fps).toBeNull();
    expect(rateQuality(stats)).toBe("unknown");
  });
});

describe("rateQuality", () => {
  const base = { fps: 30, bitrateKbps: 2000, path: "direct" as const, width: 1, height: 1 };
  it("grades by RTT and loss", () => {
    expect(rateQuality({ ...base, rttMs: 20, lossPercent: 0 })).toBe("good");
    expect(rateQuality({ ...base, rttMs: 150, lossPercent: 0 })).toBe("fair");
    expect(rateQuality({ ...base, rttMs: 20, lossPercent: 8 })).toBe("poor");
  });
});
