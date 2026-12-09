// Types for manual-core.js.

export interface Heading {
  depth: number;
  text: string;
  slug: string;
}

/** A stretch of a chapter under one heading, as plain text for searching. */
export interface Section {
  /** The heading's anchor, or null for the text before the first `##` heading. */
  slug: string | null;
  heading: string;
  depth: number;
  text: string;
}

export interface Chapter {
  /** The file name without `.md`, such as `05-map`. */
  id: string;
  file: string;
  title: string;
  /** The tab whose F1 opens this chapter, `none`, or null if the marker is missing. */
  helpFor: string | null;
  /** Headings below the title, in order. */
  headings: Heading[];
  sections: Section[];
  /** Every link target, as written. */
  links: string[];
  /** Every picture, as written (images/name.png). */
  images: string[];
  /** What is wrong with the chapter's form, if anything. */
  problems: string[];
}

export type Target =
  | { kind: "external"; href: string }
  | { kind: "chapter"; chapter: string; anchor: string | null }
  | { kind: "broken"; href: string };

export interface SearchHit {
  chapter: string;
  chapterTitle: string;
  anchor: string | null;
  heading: string;
  /** HTML: escaped text with the matched words in `<mark>`. */
  snippet: string;
  score: number;
}

export const CHAPTER_FILE: RegExp;
export const ANCHOR_PREFIX: string;
export function slugify(text: string): string;
export function parseChapter(file: string, source: string): Chapter;
export function resolveHref(href: string, from: string): Target;
export const IMAGE_HREF: RegExp;
export function renderChapter(
  chapter: Chapter,
  source: string,
  imageUrl?: (href: string) => string | undefined,
): string;
export function searchWords(query: string): string[];
export function searchManual(chapters: Chapter[], query: string, limit?: number): SearchHit[];
export function snippet(text: string, words: string[]): string;
export function checkManual(chapters: Chapter[], tabs: readonly string[]): string[];
