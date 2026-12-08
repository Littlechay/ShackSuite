<!-- help-for: awards -->
# Awards and LoTW

The **Awards** tab shows how far your log has got towards the big awards. It counts your own
progress, from your own log, with whatever confirmations you count. It doesn't apply for awards
or keep track of what a sponsor has credited.

## The awards

| Award | Counts | Out of |
|---|---|---|
| **DXCC** | DXCC entities (countries on the DXCC list) | The entities in the country data |
| **DXCC Challenge** | Each entity once per band, 160 m to 6 m (not 60 m) | Ten bands for each entity |
| **Worked All Zones** | The 40 CQ zones | 40 |
| **ITU zones** | ITU zones 1 to 90 | 90 |
| **Worked All States** | The 50 US states (USA, Alaska and Hawaii, from the QSO's state) | 50 |
| **Worked All Continents** | Africa, Asia, Europe, North America, Oceania, South America | 6 |
| **WPX prefixes** | Callsign prefixes, by the CQ WPX rules | No limit |
| **IOTA islands** | IOTA references logged with the QSO | No limit |
| **POTA parks** | Parks logged with the QSO (each park of a two-park activation counts) | No limit |
| **SOTA summits** | Summits logged with the QSO | No limit |
| **Grid squares** | Four-character Maidenhead squares | No limit |

Countries, zones and continents come from the country data (see
[Country data](15-glossary.md#country-data-ctydat-ctycsv)), so the Awards tab needs it loaded;
zones logged with a QSO (from LoTW or an import) take precedence. States, references and grid
squares come from the QSO's own fields: QRZ.com lookups and LoTW downloads fill them in.

## The award cards

Each award has a card:

- **The rings**: the outer ring (amber) is how many you have worked, the inner ring (green) how many
  are confirmed, each against the whole (or the next milestone, for awards without a limit). The
  number in the middle is the share confirmed, or the count.
- **Confirmed** and **worked** counts.
- **To go**: how many more confirmations reach the next milestone (DXCC 100, 150, 200…; WAZ 10, 20,
  30, 40 and so on), and how many you have worked that are still waiting for a confirmation.
- **Latest**: the newest targets worked for the first time.
- **★ Complete** once every one is confirmed.

**Band** and **Mode** at the top narrow every card to one band or mode group: *DXCC on 40 m*, or
*WAZ on CW*. **Counts** chooses which confirmations count; it is the same switch as on the Log (see
[What counts as confirmed](02-log.md#what-counts-as-confirmed)).

When you open the Awards tab after reaching a milestone, a banner at the top says so.

## One award in full

Click a card to see every target, worked or not:

- **All**, **Not worked**, **Worked, not confirmed** and **Confirmed** choose which to list, each with
  its count. **Find** narrows the list by name or reference.
- One column per band worked, and one each for CW, phone and digital: **C** confirmed (green),
  **W** worked, empty not worked. This is where to look for *new band* and *new mode* slots.
- How many QSOs count, and when it was first worked.
- For DXCC, prefixes, islands, parks, summits and grid squares, click a worked row to show its QSOs
  on the Log (DXCC finds them by the country logged with each QSO).

DXCC Challenge shows worked and confirmed band by band instead.

**‹ All awards** goes back to the cards.

## Logbook of the World

The Logbook talks to ARRL's Logbook of the World (LoTW) by itself: it downloads your confirmations,
and uploads new QSOs through TQSL. Set it up under **Settings**, **Logbook of the World (LoTW)**.

### Downloading confirmations

Downloading needs only your **LoTW username and password** (the website login, not your certificate).
Enter them and choose **Save LoTW settings**, then **Check login and TQSL** to try them.

**Download confirmations now** asks LoTW for every confirmation received since the last download (the
first time, all of them). Each one is matched to the QSO in your log as LoTW matches them: the same
callsign, band and mode group, within 30 minutes. A matched QSO is:

- marked confirmed on LoTW, with LoTW's date, and marked uploaded if it wasn't;
- given the grid, state, county, IOTA, DXCC number, continent and zones LoTW knows, where your log
  has none. Nothing already in the log is replaced.

Nothing is added to the log. Confirmations that match nothing are listed under *Confirmations that
match nothing in the log*: usually a time, band or callsign logged differently from the other
station. Correct the QSO if it's yours that's wrong, then choose **Download everything again**.

If LoTW is busy or down for maintenance (it answers *HTTP 503*), the Logbook asks twice more over
about 40 seconds, then says so and changes nothing. Try again later; LoTW is often slow at weekends
and after big contests.

Tick **Download new confirmations every few hours** to have it done by itself. New confirmations
appear on the Log's colours at once, and the latest are listed at the top of the Awards tab.

### Uploading with TQSL

Uploading signs your QSOs with your callsign certificate, which only ARRL's **TQSL** program can do.
Install TQSL, get your certificate and set up a **Station Location** in it as ARRL describes. Then,
in the Logbook's settings:

- **TQSL program**: leave it empty to use TQSL where it is normally installed (it is found
  by itself), or enter the full path of `tqsl.exe`.
- **TQSL Station Location**: the name of the Station Location to sign with, exactly as in TQSL.
- **Upload QSOs made as**: only QSOs made with this callsign (or with no callsign recorded) are sent.
  Empty means the callsign in your station settings.
- **Upload QSOs made on or after**: QSOs before this date are never sent. Switching upload on for
  the first time sets it to today, so years of history aren't sent by surprise; choose an earlier
  date to send older QSOs.
- **Certificate password**: only if your callsign certificate has one. It is stored encrypted, but
  it is handed to TQSL on its command line while it runs.

**Upload now** gives every QSO waiting (not yet marked uploaded) to TQSL, which signs them and sends them
to LoTW. When TQSL reports success, or that they were already there, they are marked uploaded with
today's date. If it fails, nothing is marked, the reason is shown, and *What TQSL said* has its last
lines.

Tick **Upload new QSOs to LoTW by themselves** to have new QSOs sent a minute after they are logged
(by hand or from WSJT-X) and every 15 minutes while any are waiting.

To send a QSO again (after correcting it, say), choose **Mark not uploaded** for it on the Log.

### Where things stand

The status under the settings says how many QSOs are confirmed on LoTW, uploaded and waiting, and
waiting to be uploaded, with what the last download and upload did. The **LoTW: waiting** and
**LoTW: not uploaded** views on the Log list the QSOs themselves.
