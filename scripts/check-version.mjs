// Checks that every place a version is written agrees, and (given a tag such as v0.1.0)
// that the tag matches. Prints the version. Used by the release workflow; run it by hand
// before tagging:
//
//   node scripts/check-version.mjs v0.1.0

import { readFileSync } from "node:fs";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const cargo = (path) => /^version\s*=\s*"([^"]+)"/m.exec(read(path))?.[1];

const found = {
  "Cargo.toml (workspace)": cargo("Cargo.toml"),
  "clients/logbook/src-tauri/Cargo.toml": cargo("clients/logbook/src-tauri/Cargo.toml"),
  "clients/logbook/src-tauri/tauri.conf.json": JSON.parse(read("clients/logbook/src-tauri/tauri.conf.json")).version,
  "clients/logbook/package.json": JSON.parse(read("clients/logbook/package.json")).version,
  "frontend/shack-ui/package.json": JSON.parse(read("frontend/shack-ui/package.json")).version,
};

const versions = new Set(Object.values(found));
const tag = process.argv[2];
let ok = versions.size === 1 && !versions.has(undefined);
if (!ok) {
  console.error("The versions disagree:");
  for (const [where, v] of Object.entries(found)) console.error(`  ${where}: ${v}`);
}
const [version] = versions;
if (ok && tag && tag !== `v${version}`) {
  console.error(`The tag ${tag} doesn't match the version ${version}: tag v${version}, or change the version.`);
  ok = false;
}
if (!ok) process.exit(1);
console.log(version);
