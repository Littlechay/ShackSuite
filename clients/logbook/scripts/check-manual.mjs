// Checks the manual in ../manual: each chapter's form, every link and anchor between chapters
// (and from the README), and that every tab of the Logbook has a chapter for F1 to open.
//
//   node scripts/check-manual.mjs            (or: npm run check:manual)
//
// Exits non-zero if anything is wrong. Uses the same rules as the Help view
// (src/lib/help/manual-core.js), so what passes here works in the program and on GitHub.

import { existsSync, readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { CHAPTER_FILE, checkManual, parseChapter } from "../src/lib/help/manual-core.js";

const dir = fileURLToPath(new URL("../manual/", import.meta.url));
const read = (name) => readFileSync(dir + name, "utf8");

const files = readdirSync(dir).filter((f) => f.endsWith(".md"));
const chapters = files.filter((f) => CHAPTER_FILE.test(f)).sort().map((f) => parseChapter(f, read(f)));
const strays = files.filter((f) => !CHAPTER_FILE.test(f) && f !== "README.md");

// The tabs, from the TabId type the app itself uses.
const state = readFileSync(fileURLToPath(new URL("../src/lib/state.svelte.ts", import.meta.url)), "utf8");
const union = /export type TabId\s*=\s*([^;]+);/.exec(state)?.[1] ?? "";
const tabs = [...union.matchAll(/"([a-z-]+)"/g)].map((m) => m[1]);

const problems = checkManual(chapters, tabs);
if (tabs.length === 0) problems.push("couldn't find the TabId type in src/lib/state.svelte.ts");
for (const f of strays) problems.push(`${f}: chapter files are named NN-name.md (lower case); this one is ignored`);

// The README is for GitHub only, but its links must work too. Give it a stand-in marker and
// title so only its links are judged.
const readme = parseChapter("README.md", read("README.md"));
problems.push(...checkManual([...chapters, readme], []).filter((p) => p.startsWith("README.md: link")));

// Every picture a chapter names must be there, and every picture there should be used.
const used = new Set(chapters.flatMap((c) => c.images));
for (const c of chapters) {
  for (const href of c.images) if (!existsSync(dir + href)) problems.push(`${c.file}: picture ${href} isn't in manual/images`);
}
if (existsSync(dir + "images")) {
  for (const f of readdirSync(dir + "images")) {
    if (!used.has(`images/${f}`)) problems.push(`images/${f}: no chapter shows this picture`);
  }
}

// Help links in the screens: app.openHelp("chapter", "anchor").
const src = fileURLToPath(new URL("../src/", import.meta.url));
const byId = new Map(chapters.map((c) => [c.id, c]));
for (const entry of readdirSync(src, { recursive: true })) {
  const name = String(entry);
  if (!/\.(svelte|ts)$/.test(name)) continue;
  const text = readFileSync(src + name, "utf8");
  for (const m of text.matchAll(/openHelp\("([\w-]+)"(?:,\s*"([\w-]+)")?\)/g)) {
    const c = byId.get(m[1]);
    if (!c) problems.push(`src/${name}: openHelp names chapter "${m[1]}", which doesn't exist`);
    else if (m[2] && !c.headings.some((h) => h.slug === m[2])) {
      problems.push(`src/${name}: openHelp("${m[1]}", "${m[2]}"): no heading with that anchor`);
    }
  }
}

// Two chapters with one number: usually an old file left behind after renumbering.
const byNumber = new Map();
for (const c of chapters) {
  const n = c.id.slice(0, 2);
  if (byNumber.has(n)) {
    problems.push(`${byNumber.get(n)} and ${c.file} share the number ${n}: delete whichever is the old one`);
  } else byNumber.set(n, c.file);
}

// Numbers must run 01, 02, 03… so the contents has no gaps.
chapters.forEach((c, i) => {
  const n = Number(c.id.slice(0, 2));
  if (n !== i + 1) problems.push(`${c.file}: expected chapter number ${String(i + 1).padStart(2, "0")}`);
});

console.log(`Manual: ${chapters.length} chapters, ${chapters.reduce((n, c) => n + c.links.length, 0)} links, ${tabs.length} tabs`);
if (problems.length > 0) {
  for (const p of problems) console.log(`  FAIL  ${p}`);
  console.log(`\n${problems.length} problem${problems.length === 1 ? "" : "s"} in the manual.`);
  process.exit(1);
}
console.log("  pass  every chapter, link, anchor and tab");
