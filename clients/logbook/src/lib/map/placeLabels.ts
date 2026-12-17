// Where to write the names on the map: countries (Natural Earth, via world-atlas) and DXCC
// entities with their prefixes (tools/mapdata). Each name goes in the middle of the place's
// largest piece of land, so the United States isn't labelled somewhere in Canada between
// Alaska and the lower 48, and an island group is labelled on its main island. The size of
// that piece decides how far in the map must be zoomed before the name is written, and which
// name wins when two would overlap.

import { feature } from "topojson-client";
import type { GeometryCollection, Topology } from "topojson-specification";
import type { Feature, MultiPolygon, Polygon } from "geojson";
import { labelAnchor } from "./anchor";
import { loadEntities, loadEntityDots, loadRegions } from "./shadeData";

export interface PlaceLabel {
  /** What is written: a country's or an entity's name. */
  name: string;
  /** An entity's primary prefix (`VK`, `3D2/r`); none for a country. */
  prefix?: string;
  lat: number;
  lon: number;
  /** The area of the largest piece of land, in steradians; 0 for a place too small to have
   *  an outline at the map's scale (drawn as a dot when shading DXCC). */
  area: number;
}

/** Largest first, so that where two names would overlap the larger place keeps its name. */
const bySize = (a: PlaceLabel, b: PlaceLabel) => b.area - a.area;

type CountriesTopology = Topology<{ countries: GeometryCollection }>;

let countries: Promise<PlaceLabel[]> | undefined;
/** Country names, at Natural Earth's 1:50m (the same data as the coastline). */
export function loadCountryLabels(): Promise<PlaceLabel[]> {
  countries ??= import("world-atlas/countries-50m.json").then((m) => {
    const topology = m.default as unknown as CountriesTopology;
    const out: PlaceLabel[] = [];
    for (const g of topology.objects.countries.geometries) {
      const name = (g.properties as { name?: string } | undefined)?.name;
      if (!name) continue;
      const anchor = labelAnchor(feature(topology, g) as Feature<Polygon | MultiPolygon>);
      if (anchor) out.push({ name, ...anchor });
    }
    return out.sort(bySize);
  });
  return countries;
}

let entities: Promise<PlaceLabel[]> | undefined;
/** Every current DXCC entity: those with an outline at their largest piece of land, the rest
 *  (reefs, small islands) at Big CTY's position for them. */
export function loadEntityLabels(): Promise<PlaceLabel[]> {
  entities ??= Promise.all([loadEntities("coarse"), loadEntityDots()]).then(([set, dots]) => {
    const out: PlaceLabel[] = [];
    for (const area of set.areas) {
      const anchor = labelAnchor(area.shape);
      if (anchor) out.push({ name: area.name, prefix: area.key, ...anchor });
    }
    for (const dot of dots) out.push({ name: dot.name, prefix: dot.key, lat: dot.lat, lon: dot.lon, area: 0 });
    return out.sort(bySize);
  });
  return entities;
}

let states: Promise<PlaceLabel[]> | undefined;
/** US states, Canadian provinces and territories, Australian states and Japanese
 *  prefectures, by their codes (`NV`, `ON`, `NSW`, `JP-13` written as `13`). */
export function loadStateLabels(): Promise<PlaceLabel[]> {
  states ??= loadRegions().then((set) => {
    const out: PlaceLabel[] = [];
    for (const area of set.areas) {
      const anchor = labelAnchor(area.shape);
      if (anchor) out.push({ name: area.name, prefix: area.key.split("-")[1] ?? area.key, ...anchor });
    }
    return out.sort(bySize);
  });
  return states;
}
