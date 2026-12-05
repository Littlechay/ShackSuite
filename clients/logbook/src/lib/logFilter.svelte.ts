import type { QsoFilter } from "@shacksuite/ui";

const KEY = "shacksuite.logFilter";

/** The Log's filters, remembered on this computer, so leaving the tab, restarting the program
 *  or updating it keeps them. "Clear filters" shows whenever any is set. */
class LogFilter {
  call = $state("");
  band = $state("");
  mode = $state("");
  from = $state("");
  to = $state("");
  country = $state("");
  /** "", "yes" or "no". */
  confirmed = $state<"" | "yes" | "no">("");
  text = $state("");

  /** The filter as the API takes it. */
  get value(): QsoFilter {
    return {
      call: this.call,
      bands: this.band ? [this.band] : [],
      modes: this.mode ? [this.mode] : [],
      from: this.from,
      to: this.to,
      country: this.country,
      confirmed: this.confirmed === "" ? null : this.confirmed === "yes",
      text: this.text,
    };
  }

  constructor() {
    try {
      const saved = JSON.parse(localStorage.getItem(KEY) ?? "null") as Record<string, unknown> | null;
      const text = (k: string) => (typeof saved?.[k] === "string" ? (saved[k] as string) : "");
      this.call = text("call");
      this.band = text("band");
      this.mode = text("mode");
      this.from = text("from");
      this.to = text("to");
      this.country = text("country");
      this.text = text("text");
      const c = text("confirmed");
      this.confirmed = c === "yes" || c === "no" ? c : "";
    } catch {
      // Nothing saved, or storage unavailable.
    }
    $effect.root(() => {
      $effect(() => {
        const saved = {
          call: this.call,
          band: this.band,
          mode: this.mode,
          from: this.from,
          to: this.to,
          country: this.country,
          confirmed: this.confirmed,
          text: this.text,
        };
        try {
          localStorage.setItem(KEY, JSON.stringify(saved));
        } catch {
          // Not saved; it still applies until the program is closed.
        }
      });
    });
  }

  clear() {
    this.call = this.band = this.mode = this.from = this.to = this.country = this.text = "";
    this.confirmed = "";
  }
}

export const logFilter = new LogFilter();
