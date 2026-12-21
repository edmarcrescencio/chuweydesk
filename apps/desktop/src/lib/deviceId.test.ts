import { describe, expect, it } from "vitest";
import { formatDeviceId, formatPartialDeviceId, parseDeviceId } from "./deviceId";

describe("parseDeviceId", () => {
  it("accepts spaced, dashed and plain forms", () => {
    expect(parseDeviceId("482 913 075")).toBe("482913075");
    expect(parseDeviceId("482-913-075")).toBe("482913075");
    expect(parseDeviceId(" 482913075 ")).toBe("482913075");
  });

  it("rejects wrong length, letters and leading zero", () => {
    expect(parseDeviceId("48291307")).toBeNull();
    expect(parseDeviceId("4829130751")).toBeNull();
    expect(parseDeviceId("48291307a")).toBeNull();
    expect(parseDeviceId("082913075")).toBeNull();
    expect(parseDeviceId("")).toBeNull();
  });
});

describe("formatting", () => {
  it("groups digits in threes", () => {
    expect(formatDeviceId("482913075")).toBe("482 913 075");
  });

  it("formats partial input and caps length", () => {
    expect(formatPartialDeviceId("48")).toBe("48");
    expect(formatPartialDeviceId("4829")).toBe("482 9");
    expect(formatPartialDeviceId("48a2-913 0751234")).toBe("482 913 075");
  });
});
