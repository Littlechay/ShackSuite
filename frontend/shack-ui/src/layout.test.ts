import { describe, expect, it } from "vitest";
import { wideEnough } from "./layout";

describe("wideEnough", () => {
  it("puts the panel beside the screens on wide windows only", () => {
    expect(wideEnough(1920, 1080)).toBe(true); // 16:9
    expect(wideEnough(1920, 1200)).toBe(true); // 16:10
    expect(wideEnough(1600, 1200)).toBe(false); // 4:3
    expect(wideEnough(1280, 1024)).toBe(false); // 5:4
    expect(wideEnough(1200, 600)).toBe(false); // wide, but too narrow for both
  });
});
