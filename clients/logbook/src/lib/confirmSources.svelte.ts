import { untrack } from "svelte";
import type { AwardSettings, QslService } from "@shacksuite/ui";
import { app } from "./state.svelte";

/**
 * Which confirmations count: LoTW, QSL cards, eQSL, QRZ, Club Log. One choice for the whole program,
 * kept on the server as part of the award settings, so the log's colours, the Awards tab and
 * the colours of spots and decodes all agree.
 */
class ConfirmSources {
  settings = $state<AwardSettings | null>(null);
  problem = $state<string | null>(null);

  constructor() {
    $effect.root(() => {
      $effect(() => {
        void app.serverUrl;
        if (app.connected) untrack(() => void this.load());
      });
    });
  }

  async load(): Promise<void> {
    const api = app.api;
    try {
      const s = await api.getAwardSettings();
      if (api === app.api) this.settings = s;
      this.problem = null;
    } catch (e) {
      this.problem = e instanceof Error ? e.message : String(e);
    }
  }

  /** The sources that count, in the order the log shows them. */
  get list(): QslService[] {
    const c = this.settings?.confirm;
    if (!c) return ["lotw", "card"];
    return (["lotw", "card", "eqsl", "qrz", "clublog"] as const).filter((s) => c[s]);
  }

  has(s: QslService): boolean {
    return this.list.includes(s);
  }

  /** Switches one source on or off, for the whole program. */
  async toggle(s: QslService): Promise<void> {
    const before = this.settings;
    if (!before) return;
    const next: AwardSettings = { ...before, confirm: { ...before.confirm, [s]: !before.confirm[s] } };
    this.settings = next;
    try {
      this.settings = await app.api.putAwardSettings(next);
      app.bumpLog();
    } catch (e) {
      this.settings = before;
      app.showNotice(`Couldn't change what counts: ${e instanceof Error ? e.message : String(e)}`, 10, true);
    }
  }
}

export const confirmSources = new ConfirmSources();
