<!--
  The manual: contents and search on the left, the chapter on the right.

  Chapters are the Markdown files in clients/logbook/manual, bundled with the program. Links
  between them are followed here, with a Back button (and Alt+Left) to return. "/" jumps to
  the search box. F1, handled by App, goes back to the tab Help was opened from.
-->
<script lang="ts">
  import { tick } from "svelte";
  import { app, type HelpPlace } from "./state.svelte";
  import { chapters, chapterById, imageUrl, sources, FIRST_CHAPTER } from "./help/chapters";
  import BrandMark from "./BrandMark.svelte";
  import { ANCHOR_PREFIX, renderChapter, searchManual } from "./help/manual-core";

  /** Where Help is open; falls back to the first chapter. */
  const place = $derived<HelpPlace>(
    app.help && chapterById(app.help.chapter) ? app.help : { chapter: FIRST_CHAPTER, anchor: null },
  );
  const chapter = $derived(chapterById(place.chapter));
  const index = $derived(chapters.findIndex((c) => c.id === place.chapter));
  const html = $derived(chapter ? renderChapter(chapter, sources.get(chapter.id) ?? "", imageUrl) : "");
  /** The sections listed under the open chapter in the contents. */
  const sections = $derived(chapter?.headings.filter((h) => h.depth === 2) ?? []);

  let query = $state("");
  const hits = $derived(searchManual(chapters, query));

  /** Places to go Back to, most recent last. */
  let history = $state<HelpPlace[]>([]);
  let article: HTMLElement | undefined = $state();
  let searchBox: HTMLInputElement | undefined = $state();

  function go(chapterId: string, anchor: string | null = null, remember = true) {
    if (remember && (chapterId !== place.chapter || anchor !== place.anchor)) {
      history = [...history.slice(-49), place];
    }
    app.help = { chapter: chapterId, anchor };
  }

  function back() {
    const previous = history.at(-1);
    if (!previous) return;
    history = history.slice(0, -1);
    go(previous.chapter, previous.anchor, false);
  }

  // Show the place: scroll to the heading, or to the top of a new chapter. The `place` object
  // changes on every move, even back to the same heading, so this runs each time.
  $effect(() => {
    const target = place;
    void html;
    void tick().then(() => {
      if (!article) return;
      const heading = target.anchor ? article.querySelector<HTMLElement>(`#${CSS.escape(ANCHOR_PREFIX + target.anchor)}`) : null;
      if (heading) {
        heading.scrollIntoView({ block: "start" });
        heading.classList.remove("flash");
        void heading.offsetWidth; // restart the animation
        heading.classList.add("flash");
      } else {
        article.scrollTop = 0;
      }
    });
  });

  /** Follows links between chapters inside Help; other links open outside. */
  function clicked(event: MouseEvent) {
    const link = (event.target as HTMLElement).closest<HTMLAnchorElement>("a[data-chapter]");
    if (!link) return;
    event.preventDefault();
    go(link.dataset.chapter ?? FIRST_CHAPTER, link.dataset.anchor || null);
  }

  function keydown(event: KeyboardEvent) {
    const typing = event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement;
    if (event.key === "/" && !typing) {
      event.preventDefault();
      searchBox?.focus();
      searchBox?.select();
    } else if (event.key === "ArrowLeft" && event.altKey) {
      event.preventDefault();
      back();
    }
  }

  function searchKey(event: KeyboardEvent) {
    if (event.key === "Escape" && query) {
      event.preventDefault();
      query = "";
    } else if (event.key === "Enter" && hits[0]) {
      event.preventDefault();
      go(hits[0].chapter, hits[0].anchor);
    }
  }
</script>

<svelte:window onkeydown={keydown} />

<section class="panel help-panel">
  <nav class="help-nav" aria-label="Manual">
    <div class="help-brand">
      <BrandMark height={40} label="Shack Suite" />
      <div>
        <div class="help-brand-name">Shack Suite</div>
        <div class="help-brand-sub">Logbook manual</div>
      </div>
    </div>
    <input
      class="help-search"
      type="search"
      bind:this={searchBox}
      bind:value={query}
      onkeydown={searchKey}
      placeholder="Search the manual  ( / )"
      aria-label="Search the manual"
      autocomplete="off"
      spellcheck="false"
    />
    {#if query.trim()}
      <p class="muted help-count" aria-live="polite">
        {hits.length === 0 ? "Nothing found" : `${hits.length}${hits.length === 40 ? "+" : ""} found`}
      </p>
      <ul class="help-hits">
        {#each hits as hit (`${hit.chapter}#${hit.anchor}`)}
          <li>
            <button
              class="help-hit"
              class:current={hit.chapter === place.chapter && hit.anchor === place.anchor}
              onclick={() => go(hit.chapter, hit.anchor)}
            >
              <span class="hit-heading">{hit.heading}</span>
              <span class="hit-chapter muted">{hit.chapterTitle}</span>
              <span class="hit-snippet">{@html hit.snippet}</span>
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      <ol class="help-contents">
        {#each chapters as c, i (c.id)}
          <li>
            <button
              class="help-chapter"
              class:current={c.id === place.chapter}
              aria-current={c.id === place.chapter ? "page" : undefined}
              onclick={() => go(c.id)}
            >
              <span class="num">{i + 1}</span>{c.title}
            </button>
            {#if c.id === place.chapter && sections.length > 0}
              <ul class="help-sections">
                {#each sections as h (h.slug)}
                  <li>
                    <button class:current={place.anchor === h.slug} onclick={() => go(c.id, h.slug)}>{h.text}</button>
                  </li>
                {/each}
              </ul>
            {/if}
          </li>
        {/each}
      </ol>
    {/if}
  </nav>

  <div class="help-main">
    <div class="help-bar">
      <button onclick={back} disabled={history.length === 0} title="Back to where you were (Alt+Left)">‹ Back</button>
      <span class="muted">Chapter {index + 1} of {chapters.length}</span>
      <span class="grow"></span>
      {#if app.helpReturn !== "help"}
        <button onclick={() => app.closeHelp()} title="Back to the screen you came from (F1)">Close help</button>
      {/if}
    </div>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions
         (the clicks handled are on links, which are keyboard reachable themselves) -->
    <article class="manual" bind:this={article} onclick={clicked}>
      {@html html}
      <nav class="help-pager" aria-label="Chapters">
        {#if index > 0}
          <button class="link" onclick={() => go(chapters[index - 1].id)}>‹ {chapters[index - 1].title}</button>
        {/if}
        <span class="grow"></span>
        {#if index < chapters.length - 1}
          <button class="link" onclick={() => go(chapters[index + 1].id)}>{chapters[index + 1].title} ›</button>
        {/if}
      </nav>
    </article>
  </div>
</section>
