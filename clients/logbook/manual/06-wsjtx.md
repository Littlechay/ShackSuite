<!-- help-for: wsjtx -->
# WSJT-X and WS

The **WSJT-X** tab links the Logbook to WSJT-X, or to any program that speaks its network
protocol: **WS** (DG2YCB's digital mode suite, formerly WSJT-X Improved), JTDX, MSHV and others.
This manual says WSJT-X for all of them.

With the link set up:

- contacts you log in WSJT-X go into the Log by themselves;
- the tab shows what WSJT-X is doing and every message it decodes, each marked with what that
  station means for your log;
- the stations it hears can be plotted on the map;
- you can call a station from the Logbook, as if you had double-clicked it in WSJT-X.

The link is held by the Shack Server, so contacts are logged even while the Logbook is closed.

## Setting up

WSJT-X sends its messages over UDP to an address and port you give it. The Shack Server listens
on `127.0.0.1` port `2237` by default, which is also WSJT-X's default, so usually only the
**Accept UDP requests** box needs ticking.

In WSJT-X (or WS):

1. Open **File → Settings** and the **Reporting** tab.
2. Under **UDP Server**, set the address to `127.0.0.1` and the port to `2237`.
3. Tick **Accept UDP requests**. This is needed for everything the Logbook asks of WSJT-X:
   calling a station, stopping a transmission, colouring stations and setting the
   locator (see [Controlling WSJT-X from the Logbook](#controlling-wsjt-x-from-the-logbook)).
4. Choose **OK**.

The status beside the tab's title changes from *Waiting for WSJT-X…* to, for example,
*WS 3.2.1 connected — 14.074 MHz FT8*.

Rig control stays where it is: if WSJT-X controls your radio, it carries on doing so, and the
frequency it reports is what is logged.

### Listener settings

**Listener settings** on the tab sets where the server listens:

| Setting | Notes |
|---|---|
| **Listen for WSJT-X** | Untick to stop listening altogether |
| **Listen on address** | `127.0.0.1` accepts WSJT-X on this computer only. `0.0.0.0` accepts it from other computers on your network as well |
| **UDP port** | Must match the port in WSJT-X's Reporting settings |
| **Colour these stations in its Band Activity window** | New countries, countries not yet confirmed, countries new on the band or in the mode, things new for another award, and the watch list: each chosen kind is coloured in WSJT-X itself. See [Colours in WSJT-X](#colours-in-wsjt-xs-band-activity-window) |
| **Keep its locator the same as the station's** | Sends WSJT-X the station's grid square when they differ, for portable and mobile operating. See [Your locator](#your-locator-portable-mobile-and-maritime-mobile) |

Changes take effect as soon as you choose **Save**.

**A word on security.** The WSJT-X protocol has no password. If you listen on `0.0.0.0`,
anything on your network can add QSOs to your log. Only do that on a network you trust.

### Sharing WSJT-X with another program

Only one program can listen on a port. If something else (GridTracker, JTAlert, another logger)
already uses port 2237, the status reads that the port is in use and the server tries again
every ten seconds. Either give the Shack Server another port and point WSJT-X at it, or use
that program's own UDP forwarding to pass the messages on.

## What the tab shows

![The WSJT-X tab: the link's state and the decodes, each marked with what the station means for your log](images/wsjtx.png)

### The status line

| Status | Meaning |
|---|---|
| *Waiting for WSJT-X…* | Listening, but nothing heard from WSJT-X in the last 40 seconds |
| *… connected — 14.074 MHz FT8* | The program, its version, dial frequency and mode |
| *Listener is off* | **Listen for WSJT-X** is unticked |
| A message about the port | The server couldn't listen, usually because the port is in use |

What WSJT-X is doing is in the transmit strip under the top bar, on every screen (see
[The transmit strip](01-getting-started.md#the-transmit-strip)): whether it is transmitting
(**TX**), has **Tx enabled** (it will transmit next period), is **Decoding** or is **Idle**, the dial
frequency and mode, the station you are **Working** (with its grid if known), and the message
being sent. **Log…** beside the station you're working puts it in the log form, for when you
want to log a QSO by hand rather than through WSJT-X.

### Stopping a transmission

While WSJT-X is transmitting, or has Tx enabled, two buttons show at the right of the transmit
strip, on every screen. Their place is kept while they are not needed, so they always appear in
the same spot:

- **Stop TX** stops at once, as WSJT-X's **Halt Tx** button does, and turns **Enable Tx** off.
- **After this one** lets the current transmission finish, then sends no more: it turns
  **Enable Tx** off.

Like calling, this needs **Accept UDP requests** ticked in WSJT-X's Settings, Reporting; WSJT-X
doesn't say whether it acted, so check its window if it carries on.

### Decodes

The newest decode is at the top; up to 300 are kept.

| Column | Meaning |
|---|---|
| **UTC** | When it was decoded |
| **SNR** | Signal-to-noise ratio in dB, as WSJT-X reports it |
| **DT** | Time offset in seconds |
| **Hz** | Audio frequency offset |
| **Message** | The message as decoded, such as `CQ VK2ABC QF56` or `ZL2XYZ VK2ABC -12` |
| **Country** | The country of the station that **sent** the message, with long official names shortened (point at one for the full name) |
| **Status** | What the sending station would add to your log: its tier, and tags for each award it is new for. See [Station tiers](12-statuses-and-colours.md#station-tiers) |
| *(Call)* | The **Call** button |

Each row has a coloured bar at the left for the sending station's tier, and needed rows are
tinted as well.

Two filters above the list choose what is shown. They work the same way on the table and on
the station cards below, so switching between the two shows the same stations:

- **Show**, by what the sending station would add: *Everything*, *Needed* (one of the four
  needed [tiers](12-statuses-and-colours.md#station-tiers)), *Country needs* (a new or
  unconfirmed country, or one new on this band or mode), *New countries only*, or *Not yet
  confirmed*. These are the same choices as on the DX Cluster tab.
- **Doing**, by what the station is doing (see the table under
  [Busy bands](#busy-bands-compact-rows-and-station-cards)): *Anything*, *Free to call*
  (calling CQ, signing off or calling you), or *Calling CQ*.

A decode whose sender can't be made out (free text, for instance) shows only when both are set
to show everything. The station you are working is marked **Working**.

Messages sent by your own station don't get a Call button.

## Busy bands: compact rows and station cards

On a busy FT8 band forty or more stations can be decoded in each period. Two switches at the
right, above the list, help:

- **Compact rows** shrinks each row to about half its height, so roughly twice as many decodes
  fit on screen, with shorter tier names (*ATNO* for *New country*).
- **Stations** shows a **card for each station heard** instead of a row for each decode. A card
  stands for the station's latest decode, and shows:

  | Where | What |
  |---|---|
  | Top | The callsign, its signal over time (below), and its latest signal report in dB |
  | Second line | Its country, and the distance from you (or its locator, if your own isn't set) |
  | Third line | What it is doing (below), its audio frequency, and how long ago it was last heard |
  | Forecast | The chance your signal reaches it now on this band, and **● heard** if the band has been heard on the path in the last 30 minutes. See [the forecast line](04-dx-cluster.md#busy-bands-compact-rows-and-station-cards) |
  | Tags | Its tier, and what it is new for |
  | Left edge | Coloured by tier; needed cards are tinted too |

  What the station is doing is judged from its latest message:

  | Shown | Message | Free to call? |
  |---|---|---|
  | **Calling you** (highlighted) | Addressed to you, within the last three periods | Yes |
  | **Called you** | Addressed to you, but not repeated for three periods: it has stopped | Yes |
  | **Calling CQ** | `CQ …` | Yes |
  | **Signing off** | Ends with `RR73`, `RRR` or `73`, to you or anyone else | Yes, once it finishes |
  | **In a QSO** (dashed edge, greyed) | Anything else: a reply or report to someone else | No |

  A station you have just worked (in the last ten minutes) isn't shown as calling you: its
  last messages to you are the contact ending.

  The table lists every decode, so it shows a station once for each message heard; the cards
show each station once. A station drops off the cards after eight periods (two minutes for FT8) without a decode, and its card
  gets a dotted edge once it hasn't been heard for two periods.

  The **small line between the callsign and the signal report** traces the station's signal for
  as long as you have been hearing it on this band: time runs left to right, louder is higher, and
  the dot at the right end is the latest report. A gap in the line is a few periods without a
  decode. Hover over it for the figures (how long it has been heard, the weakest and strongest
  reports, and whether it is rising, falling or steady). A station heard once shows just the dot.
  The line is scaled to each station, at least 10 dB top to bottom, so a steady signal stays
  flat; compare stations by their reports, not by the height of their lines. The history
  starts afresh when you change band, and for a station not heard for 15 minutes. It is kept
  while the Logbook is open, whichever tab you are on, and filled in from the server's recent
  decodes when the Logbook starts.

Cards can be sorted by **Most needed**, **Strongest signal**, **Furthest away**, **Audio
frequency** (which puts them in the same order as the waterfall) or **Most recently heard**.
The station you are working (the DX Call in WSJT-X) always comes first, marked **Working** and
outlined, whatever the filters say; stations calling you come next. Set **Doing** to *Free to
call* to hide stations busy in a QSO.

**Click a card** to call the station, as **Call** does. While the pointer is over the cards
they **stay where they are**, so a card doesn't move as you reach for it at the end of a period;
new stations are added at the end, and the order catches up when the pointer leaves.

The table suits a quiet band, when there's time to read; the cards suit a busy one. The choice
of view, row size, sort and filter is remembered on this computer.

Only the list or the cards scroll. **Key and notes**, below them, opens the colour key and a note
on calling, and folds them away again.

## Calling a station

Choose **Call** on a decode, double-click the decode, or click the station's ◆ on the
[map](05-map.md#calling-a-station-from-the-map). The Logbook asks WSJT-X to do exactly what it
does when you double-click that decode in its own window.

To look at a station without calling it, **right-click** its card or decode for the
[station menu](05-map.md#the-station-menu-and-the-propagation-card) and its propagation card.

- **If the station is calling CQ** (or QRZ), WSJT-X sets up the reply and starts transmitting
  in the next period. A message says *Asked WS to call …*.
- **If the station isn't calling CQ** (it is in a QSO with someone else, or answering you),
  WSJT-X sets up the reply but does not start transmitting. That is WSJT-X's own rule, and the
  Logbook can't change it. A message says so; choose **Enable Tx** in WSJT-X to send it.

Nothing happens in WSJT-X? Check that **Accept UDP requests** is ticked (step 3 of
[Setting up](#setting-up)). See also [Troubleshooting](14-troubleshooting.md#wsjt-x-and-ws).

WSJT-X answers by matching the decode against the ones it still holds, so calling a decode from
several periods ago, or after its Band Activity window has been cleared, may do nothing. Call
promptly, as you would in WSJT-X itself.

## Controlling WSJT-X from the Logbook

Besides calling a station and stopping a transmission, the Logbook can do the following in
WSJT-X (or WS). Each needs **Accept UDP requests** ticked in its Settings, Reporting. WSJT-X
doesn't say whether it acted, so if nothing happens, check that box first.

### Clearing the station being worked

WSJT-X can't be told to forget its *DX Call*: the protocol has no way to empty it. So **Clear**
in the Logbook, with the station being worked in the form, clears the form and leaves it clear:
that station isn't put back until WSJT-X moves on to another. The same happens once WSJT-X logs
the QSO. To empty WSJT-X's own box, right-click its **DX Call** button, or in WS tick **Clear DX
Call after QSO**.

### Calling CQ

Call CQ from WSJT-X itself. Its network protocol can put a message in the free-text box but
can't turn **Enable Tx** on, so a CQ button in the Logbook would only half work.

### Colours in WSJT-X's Band Activity window

With the kinds chosen under **Listener settings**, the server colours each station heard in
WSJT-X's own Band Activity window, so needs are visible there as well:

| Colour | Kind |
|---|---|
| Red, white text | A new country |
| Orange, white text | A country worked but not yet confirmed |
| Yellow | A country new on this band or in this mode |
| Light blue | New for another award (a zone, state, square, prefix or reference) |
| Purple, white text | On the watch list |

A new country wins over the watch list, and the watch list over the other needs. A colour
changes when what the station would add changes (once you work it, say), and comes off ten
minutes after the station was last heard, or when you untick that kind. At most 90 stations are
coloured at once. These colours replace WSJT-X's own for those callsigns; its own colouring
carries on for everything else.

### Your locator: portable, mobile and maritime mobile

With **Keep its locator the same as the station's** ticked (the default), whenever WSJT-X
reports a different locator from the station's grid square in
[Settings, Station](09-settings.md#station), the server sends it the station's. WSJT-X uses it
until it is restarted (it doesn't change WSJT-X's own settings), and the server sends it again
after a restart. A less precise locator counts as the same (`RE78` against WSJT-X's `RE78ir`).

So to operate portable, change the station's grid square, or have it follow this computer's
position (see [Station](09-settings.md#station)): WSJT-X's CQs, reports and PSK Reporter spots
then carry the right square, and so do the map, distances and the QSOs you log.

### Setting WSJT-X up from a spot

For an **FT8 or FT4** spot on the DX Cluster tab, while WSJT-X is connected, the row's
button (named after the program, such as **WS**) sets everything up to work the station:

- the radio goes to the usual FT8 or FT4 dial frequency for the band (if it is connected to the
  Logbook);
- WSJT-X changes to the mode, takes the station as its *DX Call* with its messages made up, and
  puts its Rx frequency on the station's signal (the spot's frequency less the dial frequency).

Then choose **Enable Tx** in WSJT-X to call. Clicking such a spot's card does the same. This
works for spots up to 3 kHz above the usual dial frequency; others are tuned as usual.

## Stations calling you

When WSJT-X decodes a message addressed to you, from someone else (`ZL2ABC K1ABC FN42`,
`ZL2ABC K1ABC -14`), the Logbook alerts you, whatever screen you are on:

- A **card at the top right**, floating over the screen so nothing moves, reads *Calling you*,
  with the callsign, its message, the signal report, the time and its country. Up to three
  callers are listed at once.
- **Answer** replies in WSJT-X, exactly as double-clicking that message there would. WSJT-X sets
  up the reply; whether it starts transmitting by itself depends on WSJT-X's own settings (see
  [Calling a station](#calling-a-station)). **Show on map** goes to the map, and **×** dismisses
  the alert.
- A **sound** plays: two short rising tones, once per caller. It can be switched off in
  [Settings, Alerts](09-settings.md#alerts).
- On the **map** the caller gets a pulsing ring (see
  [The station you are working](05-map.md#the-station-you-are-working-and-stations-calling-you)).
- In the **decode list** on this tab its messages are marked *Calling you* and stand out in bold.

The alert for a station goes when you start working it (it becomes WSJT-X's DX Call), when you
dismiss it, or two minutes after its last call.

**During a contact** (WSJT-X has a DX Call and Tx enabled) the card and the sound wait: a station
that calls meanwhile is shown once the contact is over, if it called within the last two
minutes. On the map it is ringed straight away.

These never set the alert off, because they are a contact going on or ending rather than a call:

- messages from the station you are working, with or without a prefix or suffix
  (`K1ABC/P` when the DX Call is `K1ABC`);
- messages from a station worked or logged in the last ten minutes, such as its repeated
  *RR73* after you have moved on;
- sign-offs: *RR73*, *RRR* and *73*.

"You" means the callsign WSJT-X is using (its *My Call*), or, until WSJT-X has said, the
station callsign in Settings. Messages from your own station never count.

## How contacts are logged

When you log a contact in WSJT-X (its **Log QSO** window), WSJT-X sends it to the server, which
adds it to the log and shows a message such as *Logged VK2ABC (20m FT8) from WSJT-X*. The Log,
DX Cluster and Map tabs update at once.

- WSJT-X sends a full ADIF record. That is what is logged, so everything WSJT-X records (reports,
  grid, power, comments, your operator callsign) arrives intact.
- If the same contact is already in the log (you logged it by hand as well, or WSJT-X sent it
  twice), the two are **merged** rather than duplicated, exactly as an
  [ADIF import in Update mode](08-import-export.md#if-a-qso-is-already-in-the-log) would.
- FT4 is recorded as mode `MFSK` with submode `FT4`, as ADIF requires. The log shows `FT4`.
- If QRZ.com lookups are set up, the callsign is looked up straight away and the **name**,
  **QTH**, **grid** and **country** are filled in where WSJT-X left them empty, just as in
  [New QSO](03-new-qso.md#callsign-lookups). Anything WSJT-X recorded, such as the grid from the
  exchange, is kept. The Log shows the details a moment after the contact appears.
- If QRZ.com upload is on, the contact is uploaded about 20 seconds later, with those details.

Logging a contact in WSJT-X is the only thing that adds it; decodes and calls on their own never
touch the log.
