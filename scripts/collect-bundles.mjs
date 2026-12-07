// Copies the installers Tauri made into one folder with tidy names for a release:
// "Shack Suite Logbook_0.1.0_x64-setup.exe" becomes "ShackSuite-Logbook_0.1.0_x64-setup.exe",
// "Shack Suite_0.1.0_amd64.deb" becomes "ShackSuite_0.1.0_amd64.deb", and so on.
//
//   node scripts/collect-bundles.mjs <tauri bundle folder> <output folder>

import { copyFileSync, mkdirSync, readdirSync, statSync } from "node:fs";
import { basename, join } from "node:path";

const [from, to] = process.argv.slice(2);
if (!from || !to) {
  console.error("usage: node scripts/collect-bundles.mjs <bundle folder> <output folder>");
  process.exit(2);
}
const KEEP = /\.(exe|msi|deb|rpm|AppImage|dmg)$/;

function* files(dir) {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    const st = statSync(path);
    // A macOS .app is a folder; the .dmg holds it, so it isn't walked.
    if (st.isDirectory() && !name.endsWith(".app")) yield* files(path);
    else if (st.isFile()) yield path;
  }
}

export function tidy(name) {
  return name
    .replace(/^Shack Suite Logbook/, "ShackSuite-Logbook")
    .replace(/^Shack Suite/, "ShackSuite")
    .replace(/\s+/g, "-");
}

mkdirSync(to, { recursive: true });
let n = 0;
for (const path of files(from)) {
  if (!KEEP.test(path)) continue;
  const out = join(to, tidy(basename(path)));
  copyFileSync(path, out);
  console.log(`${path} -> ${out}`);
  n += 1;
}
if (n === 0) {
  console.error(`No installers found under ${from}`);
  process.exit(1);
}
