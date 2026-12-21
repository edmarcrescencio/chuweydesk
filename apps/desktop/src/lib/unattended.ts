/**
 * Unattended access helpers for the UI. The rules that matter are enforced in Rust
 * (src-tauri/src/unattended.rs); these only give early feedback and extract values.
 */

/** `a=fingerprint:` of an SDP, normalised like the Rust side (`algo HEX`). */
export function sdpFingerprint(sdp: string | undefined | null): string | null {
  if (!sdp) return null;
  for (const raw of sdp.split(/\r?\n/)) {
    const line = raw.trim();
    if (!line.startsWith("a=fingerprint:")) continue;
    const value = line.slice("a=fingerprint:".length);
    const space = value.indexOf(" ");
    if (space < 0) continue;
    return `${value.slice(0, space).toLowerCase()} ${value.slice(space + 1).trim().toUpperCase()}`;
  }
  return null;
}

/** First problem with a new unattended password, or null. Mirrors validate_password. */
export function passwordProblem(password: string, confirm: string): string | null {
  const chars = [...password];
  if (chars.length < 12) return "Use at least 12 characters.";
  if (chars.length > 128) return "Use at most 128 characters.";
  if (chars.every((c) => c === chars[0])) return "The password can't be one repeated character.";
  const classes = [/\p{Ll}/u, /\p{Lu}/u, /[0-9]/, /[^\p{L}\p{N}]/u].filter((re) => re.test(password)).length;
  if (classes < 3 && chars.length < 20) return "Mix at least three of: lowercase, uppercase, digits, symbols — or use a passphrase of 20+ characters.";
  if (password !== confirm) return "The passwords don't match.";
  return null;
}

/** Splits the allow-list box into IDs (spaces and dashes inside an ID are ignored). */
export function parseAllowedIds(text: string): { ids: string[]; invalid: string[] } {
  const ids: string[] = [];
  const invalid: string[] = [];
  for (const part of text.split(/[\n,;]+/)) {
    const raw = part.trim();
    if (!raw) continue;
    const id = raw.replace(/[\s-]/g, "");
    if (/^[1-9][0-9]{8}$/.test(id)) {
      if (!ids.includes(id)) ids.push(id);
    } else {
      invalid.push(raw);
    }
  }
  return { ids, invalid };
}
