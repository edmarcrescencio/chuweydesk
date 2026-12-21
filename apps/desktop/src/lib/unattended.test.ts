import { describe, expect, it } from "vitest";
import { parseAllowedIds, passwordProblem, sdpFingerprint } from "./unattended";

describe("sdpFingerprint", () => {
  it("normalises like the Rust side", () => {
    expect(sdpFingerprint("v=0\r\na=fingerprint:SHA-256 ab:cd:EF\r\nm=video 9\r\n")).toBe("sha-256 AB:CD:EF");
  });
  it("returns null without a fingerprint", () => {
    expect(sdpFingerprint("v=0\r\n")).toBeNull();
    expect(sdpFingerprint(undefined)).toBeNull();
  });
});

describe("passwordProblem", () => {
  it("accepts a strong password or a long passphrase", () => {
    expect(passwordProblem("Correct-Horse-42", "Correct-Horse-42")).toBeNull();
    expect(passwordProblem("all lowercase but long enough", "all lowercase but long enough")).toBeNull();
  });
  it("rejects weak or mismatched passwords", () => {
    expect(passwordProblem("short1A!", "short1A!")).toMatch(/12 characters/);
    expect(passwordProblem("aaaaaaaaaaaaaa", "aaaaaaaaaaaaaa")).toMatch(/repeated/);
    expect(passwordProblem("alllowercaseletters", "alllowercaseletters")).toMatch(/three of/);
    expect(passwordProblem("Correct-Horse-42", "Correct-Horse-43")).toMatch(/match/);
  });
});

describe("parseAllowedIds", () => {
  it("accepts formatted IDs, drops duplicates and reports junk", () => {
    expect(parseAllowedIds("733 308 937\n733-308-937, 397254995\nabc\n\n")).toEqual({ ids: ["733308937", "397254995"], invalid: ["abc"] });
  });
});
