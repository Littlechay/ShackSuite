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
3. Tick **Accept UDP requests**. This is only needed for calling stations from the Logbook, but
   do it now.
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

Changes take effect as soon as you choose **Save**.

**A word on security.** The WSJT-X protocol has no password. If you listen on `0.0.0.0`,
anything on your network can add QSOs to your log. Only do that on a network you trust.

### Sharing WSJT-X with another program

Only one program can listen on a port. If something else (GridTracker, JTAlert, another logger)
already uses port 2237, the status reads that the port is in use and the server tries again
every ten seconds. Either give the Shack Server another port and point WSJT-X at it, or use
that program's own UDP forwarding to pass the messages on.

## What the tab shows

### The status line

| Status | Meaning |
|---|---|
| *Waiting for WSJT-X…* | Listening, but nothing heard from WSJT-X in the last 40 seconds |
| *… connected — 14.074 MHz FT8* | The program, its version, dial frequency and mode |
| *Listener is off* | **Listen for WSJT-X** is unticked |
| A message about the port | The server couldn't listen, usually because the port is in use |

While connected, a strip below shows whether WSJT-X is **Transmitting**, **Decoding** or
**Idle**, the dial frequency and mode, the station you are **Working** (with its grid if known),
and the message being sent. **Log…** beside the station you're working opens New QSO filled in
with it, for when you want to log a QSO by hand rather than through WSJT-X.

### Decodes

The newest decode is at the top; up to 300 are kept.

| Column | Meaning |
|---|---|
| **UTC** | When it was decoded |
| **SNR** | Signal-to-noise ratio in dB, as WSJT-X reports it |
| **DT** | Time offset in seconds |
| **Hz** | Audio frequency offset |
| **Message** | The message as decoded, such as `CQ VK2ABC QF56` or `ZL2XYZ VK2ABC -12` |
| **Country** | The country of the station that **sent** the message |
| **Status** | What the sending station would add to your log: its tier, and tags for each award it is new for. See [Station tiers](12-statuses-and-colours.md#station-tiers) |
| *(Call)* | The **Call** button |

Each row has a coloured bar at the left for the sending station's tier, and needed rows are
tinted as well.

**Show** chooses between *All decodes*, *CQ calls only*, and *Stations I need*: CQs from
stations in one of the four needed [tiers](12-statuses-and-colours.md#station-tiers).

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
  | Top | The callsign, and its latest signal report in dB |
  | Second line | Its country, and the distance from you (or its locator, if your own isn't set) |
  | Third line | What it is doing (below), its audio frequency, and how long ago it was last heard |
  | Tags | Its tier, and what it is new for |
  | Left edge | Coloured by tier; needed cards are tinted too |

  What the station is doing is judged from its latest message:

  | Shown | Message | Free to call? |
  |---|---|---|
  | **Calling you** (highlighted) | Addressed to you | Yes |
  | **Calling CQ** | `CQ …` | Yes |
  | **Signing off** | Ends with `RR73`, `RRR` or `73` | Yes, once it finishes |
  | **In a QSO** (dashed edge, greyed) | Anything else: a reply or report to someone else | No |

  A station drops off after eight periods (two minutes for FT8) without a decode, and its card
  gets a dotted edge once it hasn't been heard for two periods.

Cards can be sorted by **Most needed**, **Strongest signal**, **Furthest away**, **Audio
frequency** (which puts them in the same order as the waterfall) or **Most recently heard**.
Stations calling you always come first. Tick **Free to call only** to hide stations busy in a
QSO.

**Click a card** to call the station, as **Call** does. While the pointer is over the cards
they **stay where they are**, so a card doesn't move as you reach for it at the end of a period;
new stations are added at the end, and the order catches up when the pointer leaves.

The table suits a quiet band, when there's time to read; the cards suit a busy one. The choice
of view, row size, sort and filter is remembered on this computer.

## Calling a station

Choose **Call** on a decode, double-click the decode, or click the station's ◆ on the
[map](05-map.md#calling-a-station-from-the-map). The Logbook asks WSJT-X to do exactly what it
does when you double-click that decode in its own window.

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

## Stations calling you

When WSJT-X decodes a message addressed to you, from someone else (`ZL2ABC K1ABC FN42`,
`ZL2ABC K1ABC -14`), the Logbook alerts you, whatever screen you are on:

- A **band across the top** reads *Calling you*, with the callsign, its message, the signal
  report, the time and its country. Up to three callers are listed at once.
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
dismiss it, or two minutes after its last call. The station you are already working never sets
it off: its messages are the QSO going on.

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
