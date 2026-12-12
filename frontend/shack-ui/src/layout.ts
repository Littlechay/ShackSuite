// Window layout rules shared by the clients.

/** The window is wide enough for the panel beside the views: 3:2 or wider (16:10, 16:9),
 *  and room for both. On a squarer window (4:3, 5:4) `auto` puts it below. */
export function wideEnough(width: number, height: number): boolean {
  return width >= 1280 && width / Math.max(height, 1) >= 1.5;
}

/**
 * How the window is laid out, by its size:
 * - `wide`: everything in the top bar, the app's name included (1100 pixels and over);
 * - `mid`: the name, your callsign and the date go, and the tabs' names get shorter;
 * - `narrow`: the clock goes too (below 760, such as half of a laptop screen);
 * - `strip`: a narrow companion strip with a switcher instead of tabs (below 520);
 * - `bar`: a short log bar along the bottom of the screen (under 300 high, 520 or more wide).
 */
export type WindowShape = "wide" | "mid" | "narrow" | "strip" | "bar";

/** The widths and height the shape changes at, in the page's pixels. */
export const SHAPE_STEPS = { wide: 1100, mid: 760, narrow: 520, barHeight: 300 } as const;

/** How far past a step the window must go back before the shape changes back, so a window
 *  left at a step, or dragged across one, doesn't flick between two layouts. */
export const SHAPE_SLACK = 24;

function rank(shape: WindowShape): number {
  return shape === "wide" ? 3 : shape === "mid" ? 2 : shape === "narrow" ? 1 : 0;
}

function shapeFor(width: number, height: number, slack: { w: number; h: number }): WindowShape {
  if (width >= SHAPE_STEPS.narrow + slack.w && height < SHAPE_STEPS.barHeight + slack.h) return "bar";
  if (width < SHAPE_STEPS.narrow + slack.w) return "strip";
  if (width < SHAPE_STEPS.mid + slack.w) return "narrow";
  if (width < SHAPE_STEPS.wide + slack.w) return "mid";
  return "wide";
}

/**
 * The window's shape for its size, given the shape it had. Growing, a step must be passed by
 * SHAPE_SLACK before the larger shape is used; shrinking, the smaller shape comes at the step.
 */
export function windowShape(width: number, height: number, before: WindowShape | null = null): WindowShape {
  const plain = shapeFor(width, height, { w: 0, h: 0 });
  if (before === null || plain === before) return plain;
  // Growing out of the bar needs the extra height; shrinking into it doesn't wait.
  if (before === "bar" && height < SHAPE_STEPS.barHeight + SHAPE_SLACK && width >= SHAPE_STEPS.narrow) return "bar";
  if (plain === "bar") return plain;
  // A wider shape than before must clear the step by the slack; a narrower one comes at once.
  if (before !== "bar" && rank(plain) > rank(before)) {
    const held = shapeFor(width - SHAPE_SLACK, height, { w: 0, h: 0 });
    return rank(held) > rank(before) ? held : before;
  }
  return plain;
}
