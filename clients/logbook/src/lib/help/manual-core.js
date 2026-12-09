// The manual's chapters: reading them, linking between them, rendering and searching them.
//
// Plain JavaScript (typed in manual-core.d.ts) so that the build check,
// scripts/check-manual.mjs, uses exactly the same rules as the Help view without a compile
// step. The chapters themselves are the Markdown files in ../../../manual; see the README
// there for how they are written.

import { Lexer, Marked } from "marked";

/** The marker on a chapter's first line naming the tab whose F1 opens it. */
const HELP_FOR = /^<!--\s*help-for:\s*([a-z-]+)\s*-->/;

/** Chapter files: a two-digit number, a name, `.md`. The number sets the order. */
export const CHAPTER_FILE = /^(\d\d-[a-z0-9-]+)\.md$/;

/**
 * A heading's anchor, by GitHub's rule, so links work the same on GitHub and in the program:
 * lower case, tags and punctuation removed, each space a hyphen.
 * @param {string} text
 */
export function slugify(text) {
  return text
    .replace(/<[^>]*>/g, "")
    .toLowerCase()
    .trim()
    .replace(/[^\p{L}\p{N}\s_-]/gu, "")
    .replace(/\s/g, "-");
}

/** Gives repeated anchors in one chapter the suffixes GitHub does: `x`, `x-1`, `x-2`. */
function slugger() {
  /** @type {Map<string, number>} */
  const seen = new Map();
  /** @param {string} text */
  return (text) => {
    const base = slugify(text);
    const n = seen.get(base) ?? 0;
    seen.set(base, n + 1);
    return n === 0 ? base : `${base}-${n}`;
  };
}

/**
 * The plain text of a token and everything in it, for search and for heading anchors.
 * @param {any} token
 * @returns {string}
 */
function plain(token) {
  if (!token) return "";
  switch (token.type) {
    case "html":
      return token.text.replace(/<!--[\s\S]*?-->/g, "").replace(/<[^>]*>/g, "");
    case "code":
    case "codespan":
      return token.text;
    case "space":
    case "hr":
      return " ";
    case "list":
      return token.items.map(plain).join(" ");
    case "table":
      return [...token.header, ...token.rows.flat()].map((cell) => plain({ tokens: cell.tokens })).join(" ");
    default:
      if (Array.isArray(token.tokens)) return token.tokens.map(plain).join("");
      return typeof token.text === "string" ? token.text : "";
  }
}

/**
 * Every token in a list, nested ones included.
 * @param {any[]} tokens
 * @param {(t: any) => void} visit
 */
function walk(tokens, visit) {
  for (const t of tokens) {
    visit(t);
    if (Array.isArray(t.tokens)) walk(t.tokens, visit);
    if (t.type === "list") walk(t.items, visit);
    if (t.type === "table") for (const cell of [...t.header, ...t.rows.flat()]) walk(cell.tokens, visit);
  }
}

/**
 * Reads a chapter file.
 * @param {string} file  The file's name, such as `05-map.md`.
 * @param {string} source  Its Markdown.
 * @returns {import("./manual-core").Chapter}
 */
export function parseChapter(file, source) {
  const id = CHAPTER_FILE.exec(file)?.[1] ?? file.replace(/\.md$/, "");
  /** @type {string[]} */
  const problems = [];
  const marker = HELP_FOR.exec(source);
  if (!marker) problems.push("the first line must be <!-- help-for: TAB --> (or none)");

  const tokens = new Lexer().lex(source);
  const slug = slugger();
  let title = "";
  let titles = 0;
  /** @type {import("./manual-core").Heading[]} */
  const headings = [];
  /** @type {import("./manual-core").Section[]} */
  const sections = [{ slug: null, heading: "", depth: 1, text: "" }];
  for (const t of tokens) {
    if (t.type === "heading") {
      const text = plain(t).trim();
      if (t.depth === 1) {
        title = text;
        titles++;
        continue;
      }
      const h = { depth: t.depth, text, slug: slug(text) };
      headings.push(h);
      sections.push({ slug: h.slug, heading: text, depth: t.depth, text: "" });
    } else {
      const section = sections[sections.length - 1];
      section.text += ` ${plain(t)}`;
    }
  }
  if (titles !== 1) problems.push(`needs exactly one "# Title" line, found ${titles}`);

  /** @type {string[]} */
  const links = [];
  /** @type {string[]} */
  const images = [];
  walk(tokens, (t) => {
    if (t.type === "link") links.push(t.href);
    if (t.type === "image") {
      images.push(t.href);
      if (!IMAGE_HREF.test(t.href)) problems.push(`image ${t.href}: pictures live in manual/images, as images/name.png`);
      if (!t.text.trim()) problems.push(`image ${t.href}: needs a description in the [brackets]`);
    }
  });

  for (const s of sections) s.text = s.text.replace(/\s+/g, " ").trim();
  return { id, file, title, helpFor: marker?.[1] ?? null, headings, sections, links, images, problems };
}

/**
 * Where a link in the manual goes.
 * @param {string} href
 * @param {string} from  The chapter the link is in, for links within it.
 * @returns {import("./manual-core").Target}
 */
export function resolveHref(href, from) {
  if (/^[a-z][a-z0-9+.-]*:/i.test(href)) return { kind: "external", href };
  const [path, anchor = ""] = href.split("#", 2);
  const chapter = path === "" ? from : (CHAPTER_FILE.exec(path.replace(/^\.\//, ""))?.[1] ?? null);
  return chapter ? { kind: "chapter", chapter, anchor: anchor || null } : { kind: "broken", href };
}

/** How a chapter names a picture: a PNG in manual/images, lower case. */
export const IMAGE_HREF = /^images\/[a-z0-9-]+\.png$/;

/** @param {string} s */
const escape = (s) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

/** The prefix on heading ids in the program, so they can't clash with the rest of the page. */
export const ANCHOR_PREFIX = "help-";

/**
 * A chapter as HTML for the Help view. Headings get ids; links to chapters carry
 * `data-chapter` and `data-anchor` for the view to follow; other links open outside.
 * Pictures are shown full width, or as their description if `imageUrl` doesn't know them.
 * @param {import("./manual-core").Chapter} chapter
 * @param {string} source
 * @param {(href: string) => string | undefined} [imageUrl]  Where the program keeps a picture.
 */
export function renderChapter(chapter, source, imageUrl = () => undefined) {
  const slug = slugger();
  const marked = new Marked({
    gfm: true,
    renderer: {
      heading({ tokens, depth }) {
        const inner = this.parser.parseInline(tokens);
        if (depth === 1) return `<h1>${inner}</h1>\n`;
        const id = ANCHOR_PREFIX + slug(plain({ tokens }).trim());
        return `<h${depth} id="${escape(id)}">${inner}</h${depth}>\n`;
      },
      image({ href, title, text }) {
        const url = imageUrl(href);
        if (!url) return `<span class="broken-link">[${escape(text)}]</span>`;
        const t = title ? ` title="${escape(title)}"` : "";
        return `<img class="shot" src="${escape(url)}" alt="${escape(text)}"${t} loading="lazy">`;
      },
      link({ href, title, tokens }) {
        const inner = this.parser.parseInline(tokens);
        const t = title ? ` title="${escape(title)}"` : "";
        const target = resolveHref(href, chapter.id);
        if (target.kind === "external") {
          return `<a href="${escape(href)}"${t} target="_blank" rel="noopener noreferrer">${inner}</a>`;
        }
        if (target.kind === "broken") return `<span class="broken-link">${inner}</span>`;
        return (
          `<a href="#" data-chapter="${escape(target.chapter)}"` +
          ` data-anchor="${escape(target.anchor ?? "")}"${t}>${inner}</a>`
        );
      },
    },
  });
  // Tables can be wider than the page: let them scroll on their own.
  return marked
    .parse(source.replace(HELP_FOR, ""), { async: false })
    .replace(/<table>/g, '<div class="table-scroll"><table>')
    .replace(/<\/table>/g, "</table></div>");
}

/**
 * The search words in a query: lower case, at least one character, without duplicates.
 * @param {string} query
 */
export function searchWords(query) {
  return [...new Set(query.toLowerCase().split(/[^\p{L}\p{N}./+#-]+/u).filter(Boolean))];
}

/**
 * Sections of the manual containing every word of the query, best first.
 * @param {import("./manual-core").Chapter[]} chapters
 * @param {string} query
 * @param {number} [limit]
 * @returns {import("./manual-core").SearchHit[]}
 */
export function searchManual(chapters, query, limit = 40) {
  const words = searchWords(query);
  if (words.length === 0) return [];
  /** @type {import("./manual-core").SearchHit[]} */
  const hits = [];
  for (const chapter of chapters) {
    for (const section of chapter.sections) {
      const heading = (section.heading || chapter.title).toLowerCase();
      const body = section.text.toLowerCase();
      const all = `${chapter.title.toLowerCase()} ${heading} ${body}`;
      if (!words.every((w) => all.includes(w))) continue;
      let score = 0;
      for (const w of words) {
        if (heading.includes(w)) score += 10;
        if (chapter.title.toLowerCase().includes(w)) score += 4;
        score += Math.min(5, body.split(w).length - 1);
      }
      hits.push({
        chapter: chapter.id,
        chapterTitle: chapter.title,
        anchor: section.slug,
        heading: section.heading || chapter.title,
        snippet: snippet(section.text, words),
        score,
      });
    }
  }
  return hits.sort((a, b) => b.score - a.score).slice(0, limit);
}

/**
 * About 160 characters of text around the first match, as HTML with the words marked.
 * @param {string} text
 * @param {string[]} words
 */
export function snippet(text, words) {
  const lower = text.toLowerCase();
  const first = Math.min(...words.map((w) => lower.indexOf(w)).filter((i) => i >= 0), text.length);
  let start = Math.max(0, first - 60);
  let end = Math.min(text.length, start + 160);
  if (start > 0) start = text.indexOf(" ", start) + 1 || start;
  if (end < text.length) end = text.lastIndexOf(" ", end) > start ? text.lastIndexOf(" ", end) : end;
  const piece = text.slice(start, end);
  const pattern = new RegExp(
    words
      .slice()
      .sort((a, b) => b.length - a.length)
      .map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"))
      .join("|"),
    "gi",
  );
  let html = "";
  let last = 0;
  for (const m of piece.matchAll(pattern)) {
    html += escape(piece.slice(last, m.index)) + `<mark>${escape(m[0])}</mark>`;
    last = (m.index ?? 0) + m[0].length;
  }
  html += escape(piece.slice(last));
  return (start > 0 ? "… " : "") + html + (end < text.length ? " …" : "");
}

/**
 * Problems with the manual as a whole: in chapters, in links between them, and tabs without
 * a chapter. Empty when all is well.
 * @param {import("./manual-core").Chapter[]} chapters
 * @param {readonly string[]} tabs  Every tab of the Logbook.
 * @returns {string[]}
 */
export function checkManual(chapters, tabs) {
  const out = [];
  const byId = new Map(chapters.map((c) => [c.id, c]));
  for (const c of chapters) {
    for (const p of c.problems) out.push(`${c.file}: ${p}`);
    if (c.helpFor && c.helpFor !== "none" && !tabs.includes(c.helpFor)) {
      out.push(`${c.file}: help-for names "${c.helpFor}", which is not a tab`);
    }
    for (const href of c.links) {
      const target = resolveHref(href, c.id);
      if (target.kind === "external") continue;
      if (target.kind === "broken") {
        out.push(`${c.file}: link "${href}" doesn't name a chapter file`);
        continue;
      }
      const to = byId.get(target.chapter);
      if (!to) out.push(`${c.file}: link "${href}" goes to a chapter that doesn't exist`);
      else if (target.anchor && !to.headings.some((h) => h.slug === target.anchor)) {
        out.push(`${c.file}: link "${href}": ${to.file} has no heading with anchor #${target.anchor}`);
      }
    }
  }
  for (const tab of tabs) {
    const n = chapters.filter((c) => c.helpFor === tab).length;
    if (n !== 1) out.push(`tab "${tab}" needs exactly one chapter marked help-for: ${tab}, found ${n}`);
  }
  return out;
}
