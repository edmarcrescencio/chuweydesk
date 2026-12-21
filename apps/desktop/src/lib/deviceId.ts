// ChuweyDesk IDs are 9-digit numbers assigned by the backend, shown in groups of three
// ("482 913 075"). Users may type them with spaces or dashes.

export const DEVICE_ID_LENGTH = 9;

/** Strips separators. Returns null if the input is not a well-formed ID. */
export function parseDeviceId(input: string): string | null {
  const digits = input.replace(/[\s-]/g, "");
  if (!/^\d+$/.test(digits) || digits.length !== DEVICE_ID_LENGTH) return null;
  if (digits.startsWith("0")) return null; // the backend never issues a leading zero
  return digits;
}

export function formatDeviceId(id: string): string {
  return id.replace(/(\d{3})(?=\d)/g, "$1 ");
}

/** Formats partial input as the user types, keeping only digits. */
export function formatPartialDeviceId(input: string): string {
  return formatDeviceId(input.replace(/\D/g, "").slice(0, DEVICE_ID_LENGTH));
}
