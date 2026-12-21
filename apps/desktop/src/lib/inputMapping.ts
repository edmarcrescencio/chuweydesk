// Converts pointer positions over the <video> element into positions on the remote
// display, normalised to 0..65535 (what the host's InputGate expects).
//
// The video may be letterboxed (object-fit: contain in "fit" mode) or shown 1:1 inside a
// scrolling area ("original" mode). In both cases the element's bounding box and the
// video's intrinsic size are enough: the picture is the largest centred rectangle with
// the video's aspect ratio that fits in the box.

export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

export const MAX = 65535;

/** Returns the normalised position, or null when the point is outside the picture. */
export function toRemote(clientX: number, clientY: number, box: Box, videoWidth: number, videoHeight: number): { x: number; y: number } | null {
  if (videoWidth <= 0 || videoHeight <= 0 || box.width <= 0 || box.height <= 0) return null;
  const scale = Math.min(box.width / videoWidth, box.height / videoHeight);
  const pictureW = videoWidth * scale;
  const pictureH = videoHeight * scale;
  const offsetX = box.left + (box.width - pictureW) / 2;
  const offsetY = box.top + (box.height - pictureH) / 2;
  const fx = (clientX - offsetX) / pictureW;
  const fy = (clientY - offsetY) / pictureH;
  if (fx < 0 || fy < 0 || fx > 1 || fy > 1) return null;
  return { x: Math.round(fx * MAX), y: Math.round(fy * MAX) };
}

/** Clamps a position that drifted just outside the picture (e.g. while dragging). */
export function toRemoteClamped(clientX: number, clientY: number, box: Box, videoWidth: number, videoHeight: number): { x: number; y: number } | null {
  if (videoWidth <= 0 || videoHeight <= 0) return null;
  const scale = Math.min(box.width / videoWidth, box.height / videoHeight);
  const pictureW = videoWidth * scale;
  const pictureH = videoHeight * scale;
  const x = Math.min(Math.max(clientX, box.left + (box.width - pictureW) / 2), box.left + (box.width + pictureW) / 2);
  const y = Math.min(Math.max(clientY, box.top + (box.height - pictureH) / 2), box.top + (box.height + pictureH) / 2);
  return toRemote(x, y, box, videoWidth, videoHeight);
}

/** Browser wheel delta → Windows wheel units (120 per notch, positive = up/away). */
export function wheelUnits(delta: number, deltaMode: number): number {
  const pixels = deltaMode === 1 ? delta * 40 : deltaMode === 2 ? delta * 800 : delta;
  const units = Math.round((-pixels * 120) / 100);
  return Math.max(-1200, Math.min(1200, units));
}
