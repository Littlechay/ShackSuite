// The colour theme: follow the system, or always light, or always dark. Kept in local storage
// like the server address, since it is a choice for this computer.
//
// The chosen theme is applied as `data-theme="light"`, `"dark"` or `"contrast"` (high
// contrast) on the <html> element; app.css keys its colours on that. public/theme-init.js applies it before the first
// paint, and this module keeps it up to date afterwards, including when the system switches
// between light and dark while "System" is chosen.

export type ThemeChoice = "system" | "light" | "dark" | "contrast";

const KEY = "shacksuite.theme";

function load(): ThemeChoice {
  try {
    const stored = localStorage.getItem(KEY);
    return stored === "light" || stored === "dark" || stored === "contrast" ? stored : "system";
  } catch {
    return "system";
  }
}

class Theme {
  choice = $state<ThemeChoice>(load());
  #system = window.matchMedia("(prefers-color-scheme: light)");
  /** Whether the system is set to light, kept as state so the display follows it. */
  #systemLight = $state(this.#system.matches);

  constructor() {
    this.#system.addEventListener("change", (e) => {
      this.#systemLight = e.matches;
      this.apply();
    });
    this.apply();
  }

  /** The theme actually shown. */
  get resolved(): "light" | "dark" | "contrast" {
    if (this.choice !== "system") return this.choice;
    return this.#systemLight ? "light" : "dark";
  }

  set(choice: ThemeChoice): void {
    this.choice = choice;
    try {
      localStorage.setItem(KEY, choice);
    } catch {
      // Storage unavailable: the choice lasts until the app closes.
    }
    this.apply();
  }

  apply(): void {
    document.documentElement.dataset.theme = this.resolved;
  }
}

export const theme = new Theme();
