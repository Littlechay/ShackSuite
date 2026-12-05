// Coastlines and borders, from Natural Earth (public domain) via the world-atlas package.
// Both resolutions are bundled with the app, so the map works with no internet connection.
// The coarse one (110m, ~100 kB) draws while the map is moving; the detailed one (50m,
// ~750 kB) draws when it is still. Each is loaded on first use, so the app starts no slower.

import { feature, mesh } from "topojson-client";
import type { GeometryCollection, Topology } from "topojson-specification";
import type { FeatureCollection, MultiLineString, MultiPolygon, Feature } from "geojson";

export interface WorldShapes {
  land: FeatureCollection<MultiPolygon> | Feature<MultiPolygon>;
  /** The coastline, as lines. Stroking the land shapes instead would also draw the edges
   *  Natural Earth adds along the 180° meridian and the South Pole (Antarctica, Chukotka),
   *  which show as lines across the map where it repeats. */
  coast: MultiLineString;
  /** Borders between countries (not coastlines). */
  borders: MultiLineString;
}

type WorldTopology = Topology<{ countries: GeometryCollection; land: GeometryCollection }>;

/** True for a segment along the 180° meridian or the pole: an edge of the data, not a coast. */
function artificial(a: number[], b: number[]): boolean {
  const onMeridian = (p: number[]) => Math.abs(Math.abs(p[0] ?? 0) - 180) < 1e-6;
  const atPole = (p: number[]) => (p[1] ?? 0) < -89.999;
  return (onMeridian(a) && onMeridian(b)) || (atPole(a) && atPole(b));
}

/** The lines without their artificial segments, split where those were. */
function coastline(lines: MultiLineString): MultiLineString {
  const out: number[][][] = [];
  for (const line of lines.coordinates) {
    let run: number[][] = [];
    for (let i = 0; i < line.length; i++) {
      const point = line[i]!;
      const prev = line[i - 1];
      if (prev && artificial(prev, point)) {
        if (run.length > 1) out.push(run);
        run = [];
      }
      run.push(point);
    }
    if (run.length > 1) out.push(run);
  }
  return { type: "MultiLineString", coordinates: out };
}

function shapes(topology: WorldTopology): WorldShapes {
  return {
    land: feature(topology, topology.objects.land) as WorldShapes["land"],
    coast: coastline(mesh(topology, topology.objects.land)),
    borders: mesh(topology, topology.objects.countries, (a, b) => a !== b),
  };
}

let coarse: Promise<WorldShapes> | undefined;
let detailed: Promise<WorldShapes> | undefined;

export function loadCoarseWorld(): Promise<WorldShapes> {
  coarse ??= import("world-atlas/countries-110m.json").then((m) =>
    shapes(m.default as unknown as WorldTopology),
  );
  return coarse;
}

export function loadDetailedWorld(): Promise<WorldShapes> {
  detailed ??= import("world-atlas/countries-50m.json").then((m) =>
    shapes(m.default as unknown as WorldTopology),
  );
  return detailed;
}
