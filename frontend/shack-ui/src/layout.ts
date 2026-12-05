// Window layout rules shared by the clients.

/** The window is wide enough for the panel beside the views: 3:2 or wider (16:10, 16:9),
 *  and room for both. On a squarer window (4:3, 5:4) `auto` puts it below. */
export function wideEnough(width: number, height: number): boolean {
  return width >= 1280 && width / Math.max(height, 1) >= 1.5;
}
