// The manual's chapters, bundled into the program so Help works offline.

import { CHAPTER_FILE, parseChapter, type Chapter } from "./manual-core";

const files = import.meta.glob("../../../manual/[0-9][0-9]-*.md", {
  query: "?raw",
  import: "default",
  eager: true,
}) as Record<string, string>;

// The pictures, bundled too: chapters name them as images/name.png.
const pictures = import.meta.glob("../../../manual/images/*.png", {
  query: "?url",
  import: "default",
  eager: true,
}) as Record<string, string>;
const pictureUrls = new Map(Object.entries(pictures).map(([path, url]) => [`images/${path.split("/").pop()}`, url]));

/** Where the program keeps a picture the manual names. */
export function imageUrl(href: string): string | undefined {
  return pictureUrls.get(href);
}

/** Each chapter's Markdown, by chapter id. */
export const sources = new Map<string, string>();

/** The chapters in order. */
export const chapters: Chapter[] = Object.entries(files)
  .map(([path, text]) => {
    const file = path.split("/").pop() ?? path;
    sources.set(CHAPTER_FILE.exec(file)?.[1] ?? file, text);
    return parseChapter(file, text);
  })
  .sort((a, b) => a.id.localeCompare(b.id));

/** The first chapter, shown when Help is opened from the tab bar for the first time. */
export const FIRST_CHAPTER = chapters[0]?.id ?? "";

/** The chapter whose F1 belongs to a tab. */
export function chapterForTab(tab: string): string {
  return chapters.find((c) => c.helpFor === tab)?.id ?? FIRST_CHAPTER;
}

export function chapterById(id: string): Chapter | undefined {
  return chapters.find((c) => c.id === id);
}
