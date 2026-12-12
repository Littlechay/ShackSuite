import { describe, expect, it } from "vitest";
import { wideEnough, windowShape } from "./layout";

describe("wideEnough", () => {
  it("puts the panel beside the screens on wide windows only", () => {
    expect(wideEnough(1920, 1080)).toBe(true); // 16:9
    expect(wideEnough(1920, 1200)).toBe(true); // 16:10
    expect(wideEnough(1600, 1200)).toBe(false); // 4:3
    expect(wideEnough(1280, 1024)).toBe(false); // 5:4
    expect(wideEnough(1200, 600)).toBe(false); // wide, but too narrow for both
  });
});

describe("windowShape", () => {
  it("picks the shape from the window's size", () => {
    expect(windowShape(1536, 864)).toBe("wide"); // 1920×1080 at 125%
    expect(windowShape(1000, 800)).toBe("mid");
    expect(windowShape(768, 864)).toBe("mid"); // half of that screen
    expect(windowShape(700, 800)).toBe("narrow");
    expect(windowShape(360, 900)).toBe("strip");
    expect(windowShape(1536, 190)).toBe("bar");
    expect(windowShape(400, 190)).toBe("strip"); // too narrow for a bar
  });

  it("waits past a step before growing, so the layout doesn't flick", () => {
    expect(windowShape(1110, 800, "mid")).toBe("mid");
    expect(windowShape(1124, 800, "mid")).toBe("wide");
    expect(windowShape(1099, 800, "wide")).toBe("mid");
    expect(windowShape(770, 800, "narrow")).toBe("narrow");
    expect(windowShape(790, 800, "narrow")).toBe("mid");
    expect(windowShape(530, 800, "strip")).toBe("strip");
    expect(windowShape(550, 800, "strip")).toBe("narrow");
    expect(windowShape(1536, 310, "bar")).toBe("bar");
    expect(windowShape(1536, 330, "bar")).toBe("wide");
    expect(windowShape(1536, 290, "wide")).toBe("bar");
  });
});
