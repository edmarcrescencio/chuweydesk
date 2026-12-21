import { useEffect, useState } from "react";
import type { RemoteSession, SessionState } from "./native";

/** Seconds left until `iso`, never negative. */
export function secondsUntil(iso: string | null, now: number = Date.now()): number {
  if (!iso) return 0;
  return Math.max(0, Math.ceil((Date.parse(iso) - now) / 1000));
}

/** Re-renders every second and returns the seconds left until `iso`. */
export function useCountdown(iso: string | null): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!iso) return;
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [iso]);
  return secondsUntil(iso, now);
}

export function formatDuration(seconds: number | null): string {
  if (seconds === null) return "—";
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = seconds % 60;
  if (h > 0) return `${h}h ${m}m`;
  if (m > 0) return `${m}m ${s}s`;
  return `${s}s`;
}

export type Tone = "neutral" | "progress" | "success" | "danger";

/** What the controller sees for each state of its outgoing request. */
export function describeOutgoing(state: SessionState, errorMessage?: string | null): { title: string; tone: Tone } {
  switch (state) {
    case "resolving_device":
      return { title: "Looking up device…", tone: "progress" };
    case "requesting":
      return { title: "Sending request…", tone: "progress" };
    case "awaiting_approval":
      return { title: "Waiting for the other person to accept", tone: "progress" };
    case "approved":
      return { title: "Request accepted", tone: "success" };
    case "rejected":
      return { title: "The request was declined", tone: "danger" };
    case "expired":
      return { title: "No answer — the request expired", tone: "danger" };
    case "failed":
      return { title: errorMessage || "Could not connect", tone: "danger" };
    case "disconnecting":
      return { title: "Ending session…", tone: "progress" };
    case "disconnected":
      return { title: "Session ended", tone: "neutral" };
    default:
      return { title: "", tone: "neutral" };
  }
}

/** History-table wording for how a session ended. */
export function describeResult(s: RemoteSession): string {
  switch (s.status) {
    case "awaiting_approval":
      return "Pending";
    case "approved":
    case "connected":
      return "Active";
    case "disconnected":
      if (s.disconnectReason === "user_ended") return "Ended";
      if (s.disconnectReason === "auth_failed") return "Wrong unattended password";
      return `Ended (${(s.disconnectReason ?? "unknown").replace(/_/g, " ")})`;
    case "rejected":
      return "Declined";
    case "cancelled":
      return "Cancelled";
    case "expired":
      return "No answer";
    case "failed":
      return "Failed";
  }
}

export function permissionSummary(p: { mouse: boolean; keyboard: boolean }): string {
  if (p.mouse && p.keyboard) return "View screen, control mouse and keyboard";
  if (p.mouse) return "View screen, control mouse";
  if (p.keyboard) return "View screen, control keyboard";
  return "View screen only";
}
