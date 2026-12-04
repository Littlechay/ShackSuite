// Coastlines and borders, from Natural Earth (public domain) via the world-atlas package.
// Both resolutions are bundled with the app, so the map works with no internet connection.
// The coarse one (110m, ~100 kB) draws while the map is moving; the detailed one (50m,
// ~750 kB) draws when it is still. Each is loaded on first use, so the app starts no slower.

import { feature, mesh } from "topojson-client";
import type { GeometryCollection, Topology } from "topojson-specification";
import type { FeatureCollection, MultiLineString, MultiPolygon, Feature } from "geojson";

export interface WorldShapes {
  land: FeatureCollection<MultiPolygon> | Feature<MultiPolygon>;
  /** Borders between countries (not coastlines). */
  borders: MultiLineString;
}

type WorldTopology = Topology<{ countries: GeometryCollection; land: GeometryCollection }>;

function shapes(topology: WorldTopology): WorldShapes {
  return {
    land: feature(topology, topology.objects.land) as WorldShapes["land"],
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
