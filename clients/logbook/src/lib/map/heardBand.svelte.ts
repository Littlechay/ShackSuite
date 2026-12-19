// Which band WSJT-X is on, and when it last changed band, followed for as long as the Logbook
// runs (not only while the map is open). The map uses it to clear the stations WSJT-X heard
// on the old band, and to leave out the server's older decodes when it loads them again.

import { untrack } from "svelte";
import { bandForFreq } from "@shacksuite/ui";
import { app } from "../state.svelte";

class HeardBand {
  /** The band WSJT-X is on, when it is connected and has said. */
  band = $state<string | null>(null);
  /** When it last changed band (ms), or 0 if it hasn't since the Logbook started. */
  changedAt = $state(0);
}

export const heardBand = new HeardBand();

$effect.root(() => {
  $effect(() => {
    const status = app.wsjtx?.connected ? app.wsjtx.status : null;
    const band = status && status.dial_freq_hz > 0 ? bandForFreq(status.dial_freq_hz / 1e6) : null;
    if (!band) return;
    untrack(() => {
      if (heardBand.band !== null && band !== heardBand.band) heardBand.changedAt = Date.now();
      heardBand.band = band;
    });
  });
});
