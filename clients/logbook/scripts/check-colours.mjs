// Checks the Logbook's colours for legibility and for colour blindness, in every theme.
//
//   node scripts/check-colours.mjs            (or: npm run check:colours)
//
// Exits non-zero if any check fails. Run it after changing a colour in src/app.css.
//
// What is checked, and against what:
//  - Text: WCAG 2 AA, 4.5:1 against every surface it appears on.
//  - Map marks and other non-text marks: WCAG 2 non-text contrast, 3:1 against the ring
//    each mark sits on.
//  - Colours that must be told apart: distance in OKLab (×100, so "ΔE 8" means 0.08) under
//    normal vision and under simulated protanopia, deuteranopia and tritanopia (Machado,
//    Oliveira and Fernandes 2009, full severity). Pairs told apart by colour alone need
//    ΔE ≥ 8 for every kind of colour blindness; pairs that also differ in shape or carry a
//    word or symbol need ≥ 6. All pairs need ΔE ≥ 15 for normal vision, except where noted.

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const cssPath = fileURLToPath(new URL("../src/app.css", import.meta.url));
// Line endings made plain, so the blocks are found the same on Windows (where Git may check
// files out with CRLF) as elsewhere.
const css = readFileSync(cssPath, "utf8").replace(/\r\n/g, "\n");

// ---------------------------------------------------------------------------------------------
// Colour maths

const srgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
const toLinear = (c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const linear = (hex) => srgb(hex).map(toLinear);
const luminance = (hex) => {
  const [r, g, b] = linear(hex);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
/** WCAG 2 contrast ratio. */
const contrast = (a, b) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};
/** OKLab from linear sRGB (Björn Ottosson, 2020). */
function oklab([r, g, b]) {
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}
/** Colour-vision deficiency simulation matrices, severity 1.0, applied in linear RGB. */
const CVD = {
  protanopia: [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
  deuteranopia: [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.01182, 0.04294, 0.968881]],
  tritanopia: [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.3039]],
};
const simulate = (rgb, M) => M.map((row) => Math.min(1, Math.max(0, row[0] * rgb[0] + row[1] * rgb[1] + row[2] * rgb[2])));
const distance = (a, b, kind) => {
  const [x, y] = [linear(a), linear(b)].map((c) => oklab(kind ? simulate(c, CVD[kind]) : c));
  return 100 * Math.hypot(x[0] - y[0], x[1] - y[1], x[2] - y[2]);
};
/** Alpha-blends an rgba() colour over a hex one. */
function over(hex, rgba) {
  const [r, g, b, a] = rgba.match(/[\d.]+/g).map(Number);
  const base = srgb(hex).map((c) => c * 255);
  return "#" + [r, g, b].map((c, i) => Math.round(base[i] * (1 - a) + c * a).toString(16).padStart(2, "0")).join("");
}

// ---------------------------------------------------------------------------------------------
// The three themes, read from app.css (high contrast is the dark theme with its own overrides)

function themes() {
  const varsIn = (text) => Object.fromEntries([...text.matchAll(/--([\w-]+):\s*([^;]+);/g)].map((m) => [m[1], m[2].trim()]));
  const start = css.indexOf(':root[data-theme="light"]');
  const dark = varsIn(css.slice(0, start));
  const light = { ...dark, ...varsIn(css.slice(start, css.indexOf("\n}\n", start))) };
  const hc = css.indexOf(':root[data-theme="contrast"]');
  const contrast = { ...dark, ...varsIn(css.slice(hc, css.indexOf("\n}\n", hc))) };
  return { dark, light, "high contrast": contrast };
}

// ---------------------------------------------------------------------------------------------
// Checks

let failures = 0;
function report(pass, text) {
  if (!pass) failures++;
  console.log(`  ${pass ? "pass" : "FAIL"}  ${text}`);
}
function textOn(v, name, surfaces, min = 4.5) {
  const worst = Math.min(...surfaces.map((s) => contrast(v[name], v[s])));
  report(worst >= min, `--${name} on ${surfaces.map((s) => `--${s}`).join(", ")}: ${worst.toFixed(2)}:1 (needs ${min}:1)`);
}
function apart(label, colours, cvdMin, normalMin = 15) {
  const names = Object.keys(colours);
  for (let i = 0; i < names.length; i++) {
    for (let j = i + 1; j < names.length; j++) {
      const [a, b] = [colours[names[i]], colours[names[j]]];
      const normal = distance(a, b);
      const kinds = Object.keys(CVD).map((k) => [k, distance(a, b, k)]);
      const [worstKind, worst] = kinds.reduce((m, k) => (k[1] < m[1] ? k : m));
      report(
        normal >= normalMin && worst >= cvdMin,
        `${label}: ${names[i]} vs ${names[j]}: ΔE ${normal.toFixed(1)} normal, ${worst.toFixed(1)} worst (${worstKind}); needs ${normalMin} and ${cvdMin}`,
      );
    }
  }
}

for (const [mode, v] of Object.entries(themes())) {
  console.log(`\n${mode} theme`);
  const surfaces = ["bg", "panel", "panel-2"];

  console.log(" Text");
  for (const name of ["text", "muted", "accent", "ok", "warn", "bad", "focus"]) textOn(v, name, surfaces);
  textOn(v, "accent-text", ["accent"]); // selected chips, primary buttons
  textOn(v, "bg", ["ok"]); // the ATNO tag
  textOn(v, "bg", ["bad"]); // the danger button
  textOn(v, "text", ["map-halo"]); // map labels
  textOn(v, "map-grid-label", ["map-halo"]);
  textOn(v, "map-ring", ["map-halo"]);
  for (const name of ["map-place", "map-prefix", "map-parallel", "map-zone", "map-magnetic", "map-iaru"]) textOn(v, name, ["map-halo"]); // map labels
  textOn(v, "map-compass", ["bg"]); // the azimuthal map's bearing ring and its figures
  textOn(v, "map-muf", ["map-halo"]); // MUF contour figures
  textOn(v, "map-ionosonde", ["map-halo"]); // ionosonde readings

  console.log(" Map marks against the ring they sit on (3:1)");
  for (const name of [
    "map-needed", "map-new-call", "map-worked", "map-log", "map-psk", "accent",
    "tier-dxcc", "tier-dxcc-unconfirmed", "tier-slot", "tier-award", "tier-new-call", "tier-worked",
    "shade-confirmed", "shade-worked", "map-muf", "map-ionosonde",
  ]) {
    const ratio = contrast(v[name], v["map-halo"]);
    report(ratio >= 3, `--${name} on --map-halo: ${ratio.toFixed(2)}:1`);
  }
  // The ring itself must show against the map, at least where most marks sit (sea and land
  // by day). At night the ring and mark together still stand out from the shading.
  let night = v["map-sea-bottom"];
  for (let i = 0; i < 4; i++) night = over(night, v["map-night"]);
  const ringWorst = Math.min(...[v["map-sea-top"], v["map-sea-bottom"], v["map-land"], night].map((b) => contrast(v["map-halo"], b)));
  console.log(`  info  ring against the map: ${ringWorst.toFixed(2)}:1 at worst (the mark inside it carries the 3:1)`);

  console.log(" Told apart by colour and size alone");
  apart("spots", { needed: v["map-needed"], "new call": v["map-new-call"], worked: v["map-worked"] }, 8);
  console.log(" Told apart by colour and shape (log squares beside spot circles and diamonds)");
  apart("map", { log: v["map-log"], needed: v["map-needed"], "new call": v["map-new-call"] }, 6);
  // Spots and stations heard are coloured by tier on the map, beside the log's and PSK
  // Reporter's marks (which also differ in shape).
  for (const t of ["dxcc", "dxcc-unconfirmed", "slot", "award", "new-call"]) {
    apart(`map ${t}`, { [t]: v[`tier-${t}`], log: v["map-log"], psk: v["map-psk"] }, 6);
  }
  // The log mark and the grey "worked" mark are both cool and mid-light, so they are closer
  // for normal vision; shape always separates them.
  apart("map", { log: v["map-log"], worked: v["map-worked"] }, 6, 13);
  console.log(" Told apart by colour and shape (PSK Reporter triangles beside everything else)");
  for (const other of ["map-needed", "map-new-call", "map-worked", "map-log"]) {
    apart("psk", { psk: v["map-psk"], [other.slice(4)]: v[other] }, 6);
  }
  console.log(" Station tiers: bars beside rows and cards (3:1 against the panels)");
  const tiers = ["dxcc", "dxcc-unconfirmed", "slot", "award", "new-call", "worked"];
  for (const t of tiers) {
    const ratio = Math.min(...surfaces.map((s) => contrast(v[`tier-${t}`], v[s])));
    report(ratio >= 3, `--tier-${t} on the panels: ${ratio.toFixed(2)}:1`);
  }
  console.log(" Station tiers told apart (a word always goes with them)");
  apart("tier", Object.fromEntries(tiers.map((t) => [t, v[`tier-${t}`]])), 8);
  // Tinted rows and cards show muted text (country, distance) in --text instead.
  console.log(" Text on tinted rows and cards (up to 20% of the tier colour)");
  for (const t of tiers.slice(0, 4)) {
    const [r, g, b] = srgb(v[`tier-${t}`]).map((c) => Math.round(c * 255));
    for (const base of ["panel", "panel-2"]) {
      const tinted = over(v[base], `rgba(${r}, ${g}, ${b}, 0.2)`);
      for (const name of ["text"]) {
        const ratio = contrast(v[name], tinted);
        report(ratio >= 4.5, `--${name} on --${base} tinted ${t}: ${ratio.toFixed(2)}:1`);
      }
    }
  }
  console.log(" Map shading: confirmed (solid) and worked (hatched) areas");
  // The two also differ in pattern, so ΔE 6 under colour blindness is enough; each must
  // show against the land and sea, and slot cells against the panel (3:1).
  apart("shade", { confirmed: v["shade-confirmed"], worked: v["shade-worked"] }, 6);
  for (const name of ["shade-confirmed", "shade-worked"]) {
    for (const ground of ["map-land", "map-sea-bottom", "panel"]) {
      const ratio = contrast(v[name], v[ground]);
      report(ratio >= 1.8, `--${name} on --${ground}: ${ratio.toFixed(2)}:1 (fill, needs 1.8:1; the hatching and outlines carry the rest)`);
    }
  }
  console.log(" Aurora forecast: a striped fill over land, sea and night, and its key swatch");
  {
    let night = v["map-sea-bottom"];
    for (let i = 0; i < 4; i++) night = over(night, v["map-night"]);
    for (const ground of ["map-land", "map-sea-bottom"]) {
      const ratio = contrast(v["map-aurora"], v[ground]);
      report(ratio >= 1.8, `--map-aurora on --${ground}: ${ratio.toFixed(2)}:1 (fill, needs 1.8:1; the stripes carry the rest)`);
    }
    const dark = contrast(v["map-aurora"], night);
    report(dark >= 1.8, `--map-aurora at night: ${dark.toFixed(2)}:1 (fill, needs 1.8:1)`);
    const key = Math.min(...surfaces.map((s) => contrast(v["map-aurora"], v[s])));
    report(key >= 3, `--map-aurora on the panels (key): ${key.toFixed(2)}:1`);
  }
  console.log(" Forecast fields: absorption and coverage fills over land, sea and night, and their key swatches");
  {
    let night = v["map-sea-bottom"];
    for (let i = 0; i < 4; i++) night = over(night, v["map-night"]);
    for (const name of ["map-absorption", "map-coverage"]) {
      for (const [label, ground] of [["land", v["map-land"]], ["sea", v["map-sea-bottom"]], ["night", night]]) {
        const ratio = contrast(v[name], ground);
        report(ratio >= 1.8, `--${name} on ${label}: ${ratio.toFixed(2)}:1 (fill at full strength, needs 1.8:1)`);
      }
      const key = Math.min(...surfaces.map((s) => contrast(v[name], v[s])));
      report(key >= 3, `--${name} on the panels (key): ${key.toFixed(2)}:1`);
    }
    // Both can be on at once: they differ in hue and lightness, and the readout names them.
    apart("forecast", { absorption: v["map-absorption"], coverage: v["map-coverage"] }, 6);
  }
  console.log(" Propagation bands: on the map (3:1 against the ring) and beside their neighbours");
  // Twelve colours can't all be kept apart; neighbouring bands, which are watched together
  // most, are. The band is always named in the chips, the key and the readout, so ΔE 6
  // under colour blindness is enough.
  const bands = ["160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m", "6m", "2m"];
  for (const b of bands) {
    const ratio = contrast(v[`band-${b}`], v["map-halo"]);
    report(ratio >= 3, `--band-${b} on --map-halo: ${ratio.toFixed(2)}:1`);
  }
  for (const b of bands) textOn(v, `band-ink-${b}`, [`band-${b}`]); // numbers in the band strip
  for (let i = 1; i < bands.length; i++) {
    apart("band", { [bands[i - 1]]: v[`band-${bands[i - 1]}`], [bands[i]]: v[`band-${bands[i]}`] }, 6);
  }
  console.log(" Status colours (always shown with a word or symbol)");
  apart("status", { ok: v.ok, warn: v.warn, bad: v.bad }, 6, 14);
}

console.log(failures ? `\n${failures} check(s) failed` : "\nAll colour checks passed");
process.exitCode = failures ? 1 : 0;
