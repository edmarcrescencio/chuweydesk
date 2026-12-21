import { describe, expect, it } from "vitest";
import { MAX, toRemote, toRemoteClamped, wheelUnits } from "./inputMapping";

describe("toRemote", () => {
  // A 1920×1080 remote screen shown in a 1000×1000 box at (100, 50): letterboxed,
  // picture is 1000×562.5 centred vertically (offset 218.75).
  const box = { left: 100, top: 50, width: 1000, height: 1000 };

  it("maps the picture corners to 0 and MAX", () => {
    expect(toRemote(100, 268.75, box, 1920, 1080)).toEqual({ x: 0, y: 0 });
    expect(toRemote(1100, 831.25, box, 1920, 1080)).toEqual({ x: MAX, y: MAX });
  });

  it("maps the centre to the middle", () => {
    expect(toRemote(600, 550, box, 1920, 1080)).toEqual({ x: 32768, y: 32768 });
  });

  it("ignores the letterbox bars", () => {
    expect(toRemote(600, 100, box, 1920, 1080)).toBeNull();
    expect(toRemote(600, 1000, box, 1920, 1080)).toBeNull();
  });

  it("works 1:1 in original-size mode", () => {
    const natural = { left: -300, top: 0, width: 1920, height: 1080 }; // scrolled 300px right
    expect(toRemote(660, 540, natural, 1920, 1080)).toEqual({ x: Math.round((960 / 1920) * MAX), y: Math.round((540 / 1080) * MAX) });
  });

  it("returns null before the video has a size", () => {
    expect(toRemote(1, 1, box, 0, 0)).toBeNull();
  });

  it("clamps drags that leave the picture", () => {
    expect(toRemoteClamped(5000, 100, box, 1920, 1080)).toEqual({ x: MAX, y: 0 });
  });
});

describe("wheelUnits", () => {
  it("converts one notch to 120 and inverts direction", () => {
    expect(wheelUnits(100, 0)).toBe(-120);
    expect(wheelUnits(-100, 0)).toBe(120);
    expect(wheelUnits(3, 1)).toBe(-144);
    expect(wheelUnits(100000, 0)).toBe(-1200);
  });
});
