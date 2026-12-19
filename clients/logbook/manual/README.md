# Shack Suite Logbook manual

This folder is the Logbook's user manual. The same files are shown inside the Logbook on its
**Help** tab (press F1), so they are written for operators, not developers.

1. [Getting started](01-getting-started.md)
2. [The log](02-log.md)
3. [New QSO and lookups](03-new-qso.md)
4. [DX cluster](04-dx-cluster.md)
5. [The world map](05-map.md)
6. [WSJT-X and WS](06-wsjtx.md)
7. [The radio (CAT control)](07-radio.md)
8. [Import and export](08-import-export.md)
9. [Settings](09-settings.md)
10. [QRZ.com](10-qrz.md)
11. [Keyboard and mouse](11-keyboard-and-mouse.md)
12. [Statuses and colours](12-statuses-and-colours.md)
13. [Data, files and privacy](13-data-and-privacy.md)
14. [Troubleshooting](14-troubleshooting.md)
15. [Glossary](15-glossary.md)
16. [Awards and LoTW](16-awards-and-lotw.md)
17. [DXpeditions](17-dxpeditions.md)
18. [Propagation: a working reference](18-propagation-guide.md)

## Keeping it up to date

The manual is part of the program. **A change that alters what the operator sees or does, such
as a new button, a new key, a changed message or a new setting, updates the manual in the same
pull request.** Reviewers check for it.

How it is put together:

- Each chapter is one Markdown file whose name starts with a two-digit number, which sets its
  place in the contents. This README is not shown in the program.
- The first line of a chapter is `<!-- help-for: TAB -->`, naming the Logbook tab whose
  <kbd>F1</kbd> opens it (`log`, `entry`, `cluster`, `map`, `wsjtx`, `radio`, `adif`,
  `settings`, `help`), or `none`. Every tab must have exactly one chapter.
- Then one `# Title`, then `##` sections (listed in the contents) and `###` subsections.
- Link to other chapters by file name, with a section anchor if wanted:
  `[Country data](04-dx-cluster.md#country-data-ctydat)`. Anchors follow GitHub's rule: the
  heading in lower case, punctuation removed, spaces turned into hyphens. Links work the same
  on GitHub and in the program.
- Write keys as `<kbd>F1</kbd>`. Plain Markdown otherwise; no other HTML.
- British English, plain words, and the names of buttons and fields exactly as the program
  shows them, in **bold**.

`npm run check` (in `clients/logbook`, and in CI) runs `scripts/check-manual.mjs`, which fails if
a chapter is malformed, a link or anchor doesn't resolve, or a tab has no chapter.
