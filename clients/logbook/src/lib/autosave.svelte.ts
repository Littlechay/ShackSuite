// Settings are saved as you go: a text box when you leave it or press Enter, a tick, list or
// button at once. One save runs at a time; changes made while it runs are saved straight after,
// so the last change always reaches the server.

export class AutoSave {
  /** What the last save did, for the "Saving…" / "Saved" beside the panel. */
  state = $state<"idle" | "saving" | "saved" | "failed">("idle");
  #save: () => Promise<boolean>;
  #current: Promise<void> | null = null;
  #again = false;
  #edits = 0;

  /** `save` sends the panel's settings and says whether the server took them. */
  constructor(save: () => Promise<boolean>) {
    this.#save = save;
  }

  /** Counts an edit. A save that finds edits made since it started leaves the form alone
   *  when it finishes, so nothing being typed is overwritten. */
  edited(): void {
    this.#edits++;
  }

  /** The edit count, to tell later whether anything changed since. */
  get edits(): number {
    return this.#edits;
  }

  /** Saves now, or straight after the save that is running. Resolves when everything
   *  changed so far has been sent. */
  request(): Promise<void> {
    if (this.#current) {
      this.#again = true;
      return this.#current;
    }
    this.#current = this.#run().finally(() => {
      this.#current = null;
    });
    return this.#current;
  }

  async #run(): Promise<void> {
    this.state = "saving";
    let ok = false;
    try {
      do {
        this.#again = false;
        ok = await this.#save();
      } while (this.#again);
    } catch {
      ok = false;
    }
    this.state = ok ? "saved" : "failed";
  }

  /** Form handlers: a committed change, or Enter, saves. */
  readonly onchange = (): void => void this.request();
  readonly onsubmit = (e: SubmitEvent): void => {
    e.preventDefault();
    void this.request();
  };
}
