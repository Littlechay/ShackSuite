// The station's equipment: the antenna types offered when setting one up, what each needs to
// be told, and which antenna and radio are in use on a band (as the server works it out).

import type { Antenna, AntennaModel, Equipment, Ground, Radials, StationAntenna } from "./api";

export type AntennaType = AntennaModel["type"];

/** A figure an antenna type asks for. */
export interface AntennaParam {
  key: string;
  label: string;
  unit: string;
  min: number;
  max: number;
  step: number;
  value: number;
  help?: string;
}

/** An antenna type as the settings offer it. */
export interface AntennaKind {
  type: AntennaType;
  label: string;
  /** One line on what it covers. */
  hint: string;
  params: AntennaParam[];
  /** What the azimuth means: a beam's boresight, a dipole's broadside, or nothing (all round). */
  aim: "beam" | "broadside" | "none";
}

const height = (value: number, label = "Height"): AntennaParam => ({
  key: "height_m",
  label,
  unit: "m",
  min: 0.5,
  max: 300,
  step: 0.5,
  value,
  help: "Above the ground under it",
});

const elements = (value: number): AntennaParam => ({
  key: "elements",
  label: "Elements",
  unit: "",
  min: 2,
  max: 12,
  step: 1,
  value,
});

export const ANTENNA_KINDS: readonly AntennaKind[] = [
  {
    type: "dipole",
    label: "Dipole",
    hint: "Horizontal half-wave dipole; a fan or trap dipole on each of its bands",
    params: [height(10)],
    aim: "broadside",
  },
  {
    type: "inverted_v",
    label: "Inverted V",
    hint: "A dipole with its middle up a mast and the ends sloping down",
    params: [{ ...height(12, "Apex height"), key: "apex_m", min: 1 }],
    aim: "broadside",
  },
  {
    type: "end_fed",
    label: "End-fed wire",
    hint: "End-fed half-wave or random wire, run roughly level",
    params: [height(8)],
    aim: "broadside",
  },
  {
    type: "vertical",
    label: "Vertical",
    hint: "Quarter-wave vertical: on the ground with radials, or raised on a ground plane",
    params: [
      {
        key: "base_m",
        label: "Base height",
        unit: "m",
        min: 0,
        max: 100,
        step: 0.5,
        value: 0,
        help: "0 for one on the ground",
      },
    ],
    aim: "none",
  },
  { type: "yagi", label: "Yagi", hint: "A Yagi beam", params: [elements(3), height(15)], aim: "beam" },
  { type: "hex_beam", label: "Hex beam", hint: "Hexagonal beam (two elements)", params: [height(12)], aim: "beam" },
  { type: "moxon", label: "Moxon", hint: "Moxon rectangle (two elements)", params: [height(12)], aim: "beam" },
  { type: "quad", label: "Quad", hint: "Cubical quad", params: [elements(2), height(15)], aim: "beam" },
  {
    type: "mag_loop",
    label: "Magnetic loop",
    hint: "Small transmitting loop, standing upright",
    params: [
      { key: "diameter_m", label: "Diameter", unit: "m", min: 0.2, max: 5, step: 0.1, value: 1 },
      { ...height(1), min: 0 },
    ],
    aim: "beam",
  },
  {
    type: "custom",
    label: "Custom",
    hint: "Anything else, from its figures (a data sheet or a NEC model)",
    params: [
      { key: "gain_dbi", label: "Gain in free space", unit: "dBi", min: -20, max: 25, step: 0.1, value: 2.15 },
      {
        key: "beamwidth_deg",
        label: "Beamwidth",
        unit: "°",
        min: 10,
        max: 360,
        step: 1,
        value: 360,
        help: "Half-power, in azimuth; 360 for all round",
      },
      { key: "front_to_back_db", label: "Front-to-back", unit: "dB", min: 0, max: 40, step: 1, value: 0 },
      { ...height(10), min: 0 },
      { key: "loss_db", label: "Losses", unit: "dB", min: 0, max: 30, step: 0.1, value: 0, help: "Matching, feeder, traps" },
    ],
    aim: "beam",
  },
  {
    type: "reference",
    label: "Reference (2 dBi)",
    hint: "2 dBi every way: what forecasts assumed before antennas could be set",
    params: [],
    aim: "none",
  },
];

export const GROUNDS: readonly { value: Ground; label: string }[] = [
  { value: "sea_water", label: "Sea water (by the sea)" },
  { value: "wet", label: "Wet: marsh, pasture, river flats" },
  { value: "average", label: "Average: farmland, suburbs" },
  { value: "dry", label: "Dry or rocky, sand, city" },
];

export const RADIALS: readonly { value: Radials; label: string }[] = [
  { value: "few", label: "Four or fewer, or a ground rod" },
  { value: "some", label: "Eight to sixteen" },
  { value: "many", label: "Thirty-two or more, or elevated" },
];

export function antennaKind(type: AntennaType): AntennaKind {
  return ANTENNA_KINDS.find((k) => k.type === type) ?? ANTENNA_KINDS[ANTENNA_KINDS.length - 1]!;
}

/** A new model of a type, with its usual figures. */
export function defaultModel(type: AntennaType): AntennaModel {
  const kind = antennaKind(type);
  const model: Record<string, unknown> = { type };
  for (const p of kind.params) model[p.key] = p.value;
  if (type === "vertical") model.radials = "some";
  if (type === "custom") model.polarisation = "horizontal";
  return model as AntennaModel;
}

/** A new antenna of a type: pointing north, on average ground. */
export function defaultAntenna(type: AntennaType = "dipole"): Antenna {
  return { model: defaultModel(type), azimuth_deg: 0, rotatable: type === "yagi", ground: "average" };
}

/** An antenna in a few words: "3-el Yagi at 15 m". */
export function describeAntenna(antenna: Antenna): string {
  const m = antenna.model as Record<string, unknown> & { type: AntennaType };
  const kind = antennaKind(m.type);
  const n = (key: string) => (typeof m[key] === "number" ? (m[key] as number) : undefined);
  const at = (key: string) => (n(key) !== undefined ? ` at ${n(key)} m` : "");
  switch (m.type) {
    case "yagi":
    case "quad":
      return `${n("elements")}-el ${kind.label}${at("height_m")}`;
    case "vertical":
      return n("base_m") ? `Vertical, base at ${n("base_m")} m` : "Ground-mounted vertical";
    case "inverted_v":
      return `Inverted V, apex${at("apex_m")}`;
    case "mag_loop":
      return `${n("diameter_m")} m magnetic loop`;
    case "custom":
      return `Custom, ${n("gain_dbi")} dBi${at("height_m")}`;
    case "reference":
      return kind.label;
    default:
      return `${kind.label}${at("height_m")}`;
  }
}

const bandsOf = (a: StationAntenna) => a.bands ?? [];
const covers = (a: StationAntenna, band: string) => bandsOf(a).length === 0 || bandsOf(a).includes(band);

/** The antennas that can be used on a band. */
export function antennasFor(equipment: Equipment | null | undefined, band: string): StationAntenna[] {
  return (equipment?.antennas ?? []).filter((a) => !band || covers(a, band));
}

/** The antenna in use on a band, as the server works it out: the one last chosen there, else
 *  the first listing the band, else the first for any band. */
export function antennaFor(equipment: Equipment | null | undefined, band: string): StationAntenna | null {
  if (!equipment) return null;
  const chosen = equipment.in_use?.antennas?.[band];
  const list = equipment.antennas ?? [];
  return (
    list.find((a) => a.id === chosen && covers(a, band)) ??
    list.find((a) => bandsOf(a).includes(band)) ??
    list.find((a) => bandsOf(a).length === 0) ??
    null
  );
}

/** The radio in use: the one chosen, else the first. */
export function radioInUse(equipment: Equipment | null | undefined) {
  const radios = equipment?.radios ?? [];
  return radios.find((r) => r.id === equipment?.in_use?.radio) ?? radios[0] ?? null;
}

/** The power in use (W): as set, else the radio's usual power. */
export function powerInUse(equipment: Equipment | null | undefined): number | null {
  return equipment?.in_use?.power_w ?? radioInUse(equipment)?.power_w ?? null;
}

/** What a QSO on a band records: ADIF MY_RIG, MY_ANTENNA, TX_PWR. */
export function qsoEquipment(equipment: Equipment | null | undefined, band: string) {
  return {
    rig: radioInUse(equipment)?.name ?? null,
    antenna: antennaFor(equipment, band)?.name ?? null,
    power: powerInUse(equipment),
  };
}

/** A short id for a new radio or antenna. */
export function newId(prefix: string, taken: readonly { id: string }[]): string {
  let i = taken.length + 1;
  while (taken.some((t) => t.id === `${prefix}${i}`)) i++;
  return `${prefix}${i}`;
}
