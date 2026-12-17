// The map's award areas: DXCC entities, CQ and ITU zones, and states, provinces and
// prefectures, built by tools/mapdata from Natural Earth (public domain), HB9HIL's zone
// outlines (MIT) and Big CTY. Bundled with the app, so they work with no internet
// connection, and each is loaded the first time it is needed.

import { feature, mesh } from "topojson-client";
import { geoBounds } from "d3-geo";
import type { GeometryCollection, Topology } from "topojson-specification";
import type { Feature, FeatureCollection, MultiLineString, MultiPolygon, Polygon } from "geojson";
import { ituRegionOf } from "@shacksuite/ui";
import { labelAnchor } from "./anchor";

// The files are fetched as assets rather than imported as modules, so they are neither parsed
// as code nor type-checked, and each loads only when first needed.
import entityPointsUrl from "./data/entity-points.json?url";
import entitiesCoarseUrl from "./data/entities-coarse.json?url";
import entitiesDetailUrl from "./data/entities-detail.json?url";
import zonesUrl from "./data/zones.json?url";
import zoneLabelsUrl from "./data/zone-labels.json?url";
import regionsUrl from "./data/regions.json?url";

/** One shaded area: its key (an entity's primary prefix, a zone number, `US-NV`), a name
 *  for the readout, and its bounds for skipping what is off screen. */
export interface Area {
  key: string;
  name: string;
  shape: Feature<Polygon | MultiPolygon>;
  /** West, south, east, north (east < west when it crosses 180°). */
  bounds: [number, number, number, number];
}

export interface AreaSet {
  areas: Area[];
  /** Every boundary, drawn as one set of lines. */
  outlines: MultiLineString;
}

/** A DXCC entity with no land at the map's scale, drawn as a dot. */
export interface EntityDot {
  key: string;
  name: string;
  lat: number;
  lon: number;
}

/** A land outline for zoomed-in views: coast and DXCC borders. */
export interface FineWorld {
  land: Feature<MultiPolygon> | { type: "FeatureCollection"; features: Feature[] };
  coast: MultiLineString;
  borders: MultiLineString;
  /** The same land, piece by piece with the box round each, so a moving map need draw only
   *  the pieces in view. */
  parts: FinePart[];
}

export interface FinePart {
  shape: Polygon;
  /** West, south, east, north in degrees; west is greater than east across the date line. */
  box: [number, number, number, number];
}


interface EntityPoint {
  n: number;
  p: string;
  name: string;
  lat: number;
  lon: number;
  shape: boolean;
}

type Topo = Topology<Record<string, GeometryCollection>>;


async function getJson<T>(url: string): Promise<T> {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`map data ${url}: ${response.status}`);
  return (await response.json()) as T;
}

function bounds(f: Feature): [number, number, number, number] {
  const [[w, s], [e, n]] = geoBounds(f);
  return [w, s, e, n];
}

let points: Promise<EntityPoint[]> | undefined;
function entityPoints(): Promise<EntityPoint[]> {
  points ??= getJson<EntityPoint[]>(entityPointsUrl);
  return points;
}

async function entityAreas(topology: Topo): Promise<AreaSet> {
  const byNumber = new Map((await entityPoints()).map((e) => [e.n, e]));
  const object = topology.objects.entities!;
  const areas: Area[] = [];
  for (const g of object.geometries) {
    const e = byNumber.get(Number((g.properties as { e: number }).e));
    if (!e) continue;
    const shape = feature(topology, g) as Feature<Polygon | MultiPolygon>;
    areas.push({ key: e.p, name: e.name, shape, bounds: bounds(shape) });
  }
  return { areas, outlines: mesh(topology, object, (a, b) => a !== b) };
}

const cache = new Map<string, Promise<unknown>>();
function once<T>(key: string, load: () => Promise<T>): Promise<T> {
  let p = cache.get(key) as Promise<T> | undefined;
  if (!p) {
    p = load();
    cache.set(key, p);
  }
  return p;
}

/** DXCC entities: `coarse` for the world view and while the map moves, `detail` when it is
 *  still and zoomed in. */
export function loadEntities(level: "coarse" | "detail"): Promise<AreaSet> {
  return once(`entities-${level}`, async () => {
    return entityAreas(await getJson<Topo>(level === "coarse" ? entitiesCoarseUrl : entitiesDetailUrl));
  });
}

/** Entities with no land at this scale (reefs, small islands, the UN in New York). */
export function loadEntityDots(): Promise<EntityDot[]> {
  return once("dots", async () =>
    (await entityPoints())
      .filter((e) => !e.shape)
      .map((e) => ({ key: e.p, name: e.name, lat: e.lat, lon: e.lon })),
  );
}

/** Land, coast and DXCC borders from the detailed entities, for zoomed-in views, where the
 *  usual 1:50m coastline runs out of detail. */
export function loadFineWorld(): Promise<FineWorld> {
  return once("fine", async () => {
    const t = await getJson<Topo>(entitiesDetailUrl);
    const o = t.objects.entities!;
    const land = feature(t, o) as FineWorld["land"];
    const parts: FinePart[] = [];
    const features = "features" in land ? land.features : [land];
    for (const f of features) {
      const g = f.geometry;
      const polygons = g?.type === "Polygon" ? [g.coordinates] : g?.type === "MultiPolygon" ? g.coordinates : [];
      for (const coordinates of polygons) {
        const shape: Polygon = { type: "Polygon", coordinates };
        const [[w, s], [e, n]] = geoBounds(shape);
        parts.push({ shape, box: [w, s, e, n] });
      }
    }
    return {
      land,
      coast: mesh(t, o, (a, b) => a === b),
      borders: mesh(t, o, (a, b) => a !== b),
      parts,
    };
  });
}

export interface ZoneSets {
  cq: AreaSet;
  itu: AreaSet;
  /** Where each zone's number goes. */
  labels: { cq: Record<string, [number, number]>; itu: Record<string, [number, number]> };
}

export function loadZones(): Promise<ZoneSets> {
  return once("zones", async () => {
    const [t, labels] = await Promise.all([
      getJson<Topo>(zonesUrl),
      getJson<ZoneSets["labels"]>(zoneLabelsUrl),
    ]);
    const set = (name: "cq" | "itu"): AreaSet => {
      const object = t.objects[name]!;
      const areas = object.geometries.map((g) => {
        const shape = feature(t, g) as Feature<Polygon | MultiPolygon>;
        const z = String((g.properties as { z: number }).z);
        return { key: z, name: `${name === "cq" ? "CQ" : "ITU"} zone ${z}`, shape, bounds: bounds(shape) };
      });
      return { areas, outlines: mesh(t, object) };
    };
    return { cq: set("cq"), itu: set("itu"), labels };
  });
}

/** US states, Canadian provinces and territories, Australian states and Japanese prefectures,
 *  keyed as ISO 3166-2 (`US-NV`), as the server reports them worked. */
export function loadRegions(): Promise<AreaSet> {
  return once("regions", async () => {
    const t = await getJson<Topo>(regionsUrl);
    const object = t.objects.regions!;
    const areas = object.geometries.map((g) => {
      const shape = feature(t, g) as Feature<Polygon | MultiPolygon>;
      const p = g.properties as { r: string; n: string };
      return { key: p.r, name: p.n, shape, bounds: bounds(shape) };
    });
    return { areas, outlines: mesh(t, object) };
  });
}

/** The IARU (ITU) regions on land: the borders between DXCC entities in different regions,
 *  and the land itself (less Antarctica, which all three regions share), for keeping the
 *  regions' sea lines off it. */
export interface IaruLand {
  borders: MultiLineString;
  land: FeatureCollection<Polygon | MultiPolygon>;
}

export function loadIaruLand(): Promise<IaruLand> {
  return once("iaru", async () => {
    const [t, points] = await Promise.all([getJson<Topo>(entitiesCoarseUrl), entityPoints()]);
    const byNumber = new Map(points.map((e) => [e.n, e]));
    const object = t.objects.entities!;
    const region = new Map<unknown, number>();
    const land: Feature<Polygon | MultiPolygon>[] = [];
    for (const g of object.geometries) {
      const e = byNumber.get(Number((g.properties as { e: number }).e));
      const shape = feature(t, g) as Feature<Polygon | MultiPolygon>;
      const at = labelAnchor(shape);
      region.set(g, e && at ? ituRegionOf(at.lat, at.lon, e.p) : 0);
      if (e?.p !== "CE9") land.push(shape);
    }
    const borders = mesh(t, object, (a, b) => {
      const ra = region.get(a);
      const rb = region.get(b);
      return a !== b && !!ra && !!rb && ra !== rb;
    });
    return { borders, land: { type: "FeatureCollection", features: land } };
  });
}

export { boundsMeet } from "@shacksuite/ui";
