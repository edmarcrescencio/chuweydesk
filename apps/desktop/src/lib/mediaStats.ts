// Turns RTCPeerConnection.getStats() into the numbers the session toolbar shows.
// Pure functions over plain objects so they can be unit-tested without a browser.

export interface MediaStats {
  fps: number | null;
  /** Received video bitrate in kilobits per second. */
  bitrateKbps: number | null;
  /** Round-trip time in milliseconds (selected candidate pair). */
  rttMs: number | null;
  /** Packets lost as a percentage of packets expected since the previous sample. */
  lossPercent: number | null;
  /** "direct" (host/srflx/prflx) or "relay" (through TURN). */
  path: "direct" | "relay" | null;
  width: number | null;
  height: number | null;
}

export interface StatsSample {
  timestamp: number;
  bytesReceived: number;
  packetsReceived: number;
  packetsLost: number;
}

type Report = { type: string; [k: string]: unknown };

/** Computes current stats from a getStats() report and the previous sample. */
export function summarize(reports: Report[], prev: StatsSample | null): { stats: MediaStats; sample: StatsSample | null } {
  const byId = new Map(reports.map((r) => [r.id as string, r]));
  const inbound = reports.find((r) => r.type === "inbound-rtp" && r.kind === "video");
  const pair = reports.find((r) => r.type === "candidate-pair" && (r.nominated || r.selected) && r.state === "succeeded");

  let path: MediaStats["path"] = null;
  if (pair) {
    const local = byId.get(pair.localCandidateId as string);
    const remote = byId.get(pair.remoteCandidateId as string);
    path = local?.candidateType === "relay" || remote?.candidateType === "relay" ? "relay" : "direct";
  }

  const stats: MediaStats = {
    fps: num(inbound?.framesPerSecond),
    bitrateKbps: null,
    rttMs: pair && typeof pair.currentRoundTripTime === "number" ? Math.round(pair.currentRoundTripTime * 1000) : null,
    lossPercent: null,
    path,
    width: num(inbound?.frameWidth),
    height: num(inbound?.frameHeight),
  };

  if (!inbound) return { stats, sample: prev };
  const sample: StatsSample = {
    timestamp: Number(inbound.timestamp),
    bytesReceived: Number(inbound.bytesReceived ?? 0),
    packetsReceived: Number(inbound.packetsReceived ?? 0),
    packetsLost: Number(inbound.packetsLost ?? 0),
  };
  if (prev && sample.timestamp > prev.timestamp) {
    const seconds = (sample.timestamp - prev.timestamp) / 1000;
    stats.bitrateKbps = Math.round(((sample.bytesReceived - prev.bytesReceived) * 8) / 1000 / seconds);
    const lost = Math.max(0, sample.packetsLost - prev.packetsLost);
    const received = Math.max(0, sample.packetsReceived - prev.packetsReceived);
    stats.lossPercent = lost + received > 0 ? Math.round((lost / (lost + received)) * 1000) / 10 : 0;
  }
  return { stats, sample };
}

export type Quality = "good" | "fair" | "poor" | "unknown";

/** Overall connection quality for the indicator. */
export function rateQuality(s: MediaStats): Quality {
  if (s.rttMs === null && s.lossPercent === null) return "unknown";
  const rtt = s.rttMs ?? 0;
  const loss = s.lossPercent ?? 0;
  if (rtt > 300 || loss > 5) return "poor";
  if (rtt > 120 || loss > 1) return "fair";
  return "good";
}

function num(v: unknown): number | null {
  return typeof v === "number" && Number.isFinite(v) ? v : null;
}
