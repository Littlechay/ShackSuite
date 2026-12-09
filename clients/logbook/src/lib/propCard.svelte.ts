// The station menu (a right-click on a station anywhere: a card, a list row, a point on the
// map, or an empty place on the map) and the propagation card it opens. Both are drawn once, by the app, over every screen;
// screens only say which station and where the pointer was.

import { latLonToLocator, type Position } from "@shacksuite/ui";

/** A station to look at, with what the screen it came from knows about it; or, with `spot`
 *  and no call, a place on the map with no station there. */
export interface PropTarget {
  call: string;
  /** A place right-clicked on the map, when no station was under the pointer. */
  spot?: { lat: number; lon: number } | null;
  /** Where the screen placed it (a decode's or spot's position, a point on the map). */
  heard?: Position | null;
  /** Its locator, if known. */
  grid?: string | null;
  /** The band it was heard or spotted on, for the slots and the forecast map. */
  band?: string | null;
  mode?: string | null;
}

class PropCardState {
  /** The station the propagation card shows, if it is open. */
  target = $state.raw<PropTarget | null>(null);
  /** The open station menu: where (window pixels) and for which station. */
  menu = $state.raw<{ x: number; y: number; target: PropTarget } | null>(null);
  /** What had the focus when the menu opened, to give it back when the menu closes. */
  #returnFocus: HTMLElement | null = null;

  /** Opens the station menu for a right-click (or the keyboard's menu key) on a station. */
  openMenu(event: MouseEvent, target: PropTarget): void {
    if (!target.call && !target.spot) return;
    event.preventDefault();
    event.stopPropagation();
    this.#returnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    let { clientX: x, clientY: y } = event;
    // The menu key and Shift+F10 give no pointer position: open by the focused element.
    if (x === 0 && y === 0 && event.target instanceof Element) {
      const r = event.target.getBoundingClientRect();
      x = r.left + 12;
      y = r.bottom;
    }
    this.menu = { x, y, target };
  }

  closeMenu(restoreFocus = true): void {
    this.menu = null;
    if (restoreFocus) this.#returnFocus?.focus();
    this.#returnFocus = null;
  }

  show(target: PropTarget): void {
    this.target = target;
  }

  close(): void {
    this.target = null;
  }
}

export const propCard = new PropCardState();

/** The position of a point the map drew, as the card wants it. */
export function mapPosition(p: { lat: number; lon: number; approximate: boolean }): Position {
  return { lat: p.lat, lon: p.lon, source: p.approximate ? "dxcc" : "grid" };
}

/** A place with no station, as the menu and card name it: "RF73lr · 41.3°S 173.2°E". */
export function placeName(p: { lat: number; lon: number }): string {
  const lat = `${Math.abs(p.lat).toFixed(1)}°${p.lat < 0 ? "S" : "N"}`;
  const lon = `${Math.abs(p.lon).toFixed(1)}°${p.lon < 0 ? "W" : "E"}`;
  return `${latLonToLocator(p.lat, p.lon, 6)} · ${lat} ${lon}`;
}
