import { describe, expect, it } from "vitest";
import type { RemoteSession } from "./native";
import { describeOutgoing, describeResult, formatDuration, permissionSummary, secondsUntil } from "./sessions";

const base: RemoteSession = {
  sessionId: "s",
  status: "disconnected",
  role: "requester",
  accessMode: "attended",
  remoteDevice: null,
  permissions: { viewScreen: true, mouse: false, keyboard: false },
  requestedAt: null,
  expiresAt: null,
  approvedAt: null,
  startedAt: null,
  endedAt: null,
  durationSeconds: null,
  disconnectReason: "user_ended",
};

describe("secondsUntil", () => {
  it("counts down and never goes negative", () => {
    const now = Date.parse("2026-12-19T10:00:00Z");
    expect(secondsUntil("2026-12-19T10:00:30Z", now)).toBe(30);
    expect(secondsUntil("2026-12-19T09:59:00Z", now)).toBe(0);
    expect(secondsUntil(null, now)).toBe(0);
  });
});

describe("formatDuration", () => {
  it("formats seconds, minutes and hours", () => {
    expect(formatDuration(42)).toBe("42s");
    expect(formatDuration(125)).toBe("2m 5s");
    expect(formatDuration(3720)).toBe("1h 2m");
    expect(formatDuration(null)).toBe("—");
  });
});

describe("descriptions", () => {
  it("shows the server's message for failures", () => {
    expect(describeOutgoing("failed", "The device is offline.")).toEqual({ title: "The device is offline.", tone: "danger" });
    expect(describeOutgoing("rejected").tone).toBe("danger");
    expect(describeOutgoing("approved").tone).toBe("success");
  });

  it("describes how sessions ended", () => {
    expect(describeResult(base)).toBe("Ended");
    expect(describeResult({ ...base, disconnectReason: "network_lost" })).toBe("Ended (network lost)");
    expect(describeResult({ ...base, disconnectReason: "media_timeout" })).toBe("Ended (media timeout)");
    expect(describeResult({ ...base, accessMode: "unattended", disconnectReason: "auth_failed" })).toBe("Wrong unattended password");
    expect(describeResult({ ...base, status: "expired" })).toBe("No answer");
    expect(describeResult({ ...base, status: "rejected" })).toBe("Declined");
  });

  it("summarizes permissions", () => {
    expect(permissionSummary({ mouse: true, keyboard: true })).toBe("View screen, control mouse and keyboard");
    expect(permissionSummary({ mouse: false, keyboard: false })).toBe("View screen only");
  });
});
