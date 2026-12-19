<!-- help-for: entry -->
# New QSO and lookups

The **New QSO** tab is where you log a contact by hand, with every field. Most contacts can be
logged from the [operating panel](#the-operating-panel) instead, which stays in view beside
whichever screen is open. The two share one QSO: what you type in either shows in the other.
An existing QSO opens here for editing (see [Editing a QSO](02-log.md#editing-a-qso)).

## The screen

- **Top left, the station:** its country, zones, distance and heading, what it would add, and
  its country's band and mode slots. It is always there (empty until a callsign is typed), so
  the form doesn't move as it fills. See [Checked against your log](#checked-against-your-log).
- **Top right, the contact:** callsign, name and QTH on the first row; **RST sent**, **RST
  received** and comment on the second; grid and country on the third, with where the details
  came from beside them.
- **Worked before:** every earlier QSO with the station, one line each (see
  [Worked before](#worked-before)).
- **Radio** and **Time (UTC)** side by side, then **Log QSO** and **Clear**.

![New QSO with a callsign typed: the station and its forecast on the left, the contact, and the QSOs already logged with it](images/new-qso.png)

**Fast entry from the keyboard.** <kbd>Tab</kbd> goes from the callsign to **RST sent**, to
**RST received**, then straight to **Log QSO**; <kbd>Enter</kbd> anywhere logs, and the cursor
goes back to the callsign for the next one. For a CW or SSB run: callsign, <kbd>Tab</kbd>,
report, <kbd>Tab</kbd>, report, <kbd>Enter</kbd>. The other boxes are a click away, and
<kbd>Shift</kbd>+<kbd>Tab</kbd> goes back. The operating panel's form works the same way.

## Logging a contact

1. Type the **callsign**. It is put into capitals as you type. If QRZ.com is set up, the station
   is looked up as soon as you pause (see [Callsign lookups](#callsign-lookups)).
2. Check the **band**, **frequency**, **mode** and **reports**. These stay as they were for the
   last QSO, so on a run you usually only need the callsign.
3. Press <kbd>Enter</kbd> or choose **Log QSO**.

A green message confirms it, for example *Logged DL1XX on 20m CW at 14:32 UTC*. The contact
fields are cleared and the cursor goes back to the callsign, ready for the next one. If something
is wrong, nothing is logged and a red box lists every problem.

A QSO needs at least a **callsign**, a **mode**, a **date**, a **time**, and a **band or a
frequency**. Everything else is optional.

## Clearing the form

Often you fill in a callsign while waiting to work a station, and the contact never happens.
**Clear** (beside **Log QSO**), or <kbd>Esc</kbd> in any box of the form, abandons it and gets
the form ready for the next QSO:

- the **callsign**, **name**, **QTH**, **grid**, **country** and **comment** are emptied, and the
  lookup line goes;
- the **reports** go back to the usual ones for the mode, in case you'd typed some for this
  station;
- the **date and time** follow the clock again, if you'd typed in them;
- the cursor goes back to the callsign.

The **band**, **frequency**, **mode**, **submode** and **power** stay as they are, just as they do
after logging. Nothing is logged and nothing is asked: there is no undo, but there's nothing
in the log to lose either.

While editing a logged QSO there is no Clear; **Cancel** leaves the edit instead.

## The fields

### Contact

| Field | Notes |
|---|---|
| **Callsign** | Required. Portable and prefixed forms are fine: `G4ABC/P`, `VP8/G4ABC` |
| **RST sent**, **RST received** | Signal reports. Changing the mode changes them to the usual ones for it, unless you've typed your own: 59 for phone, 599 for CW, RTTY, PSK and MFSK, and -10 (dB) for FT8, FT4 and the other WSJT modes. Kept from one QSO to the next |
| **Name**, **QTH** | Free text |
| **Grid** | Maidenhead locator, 4, 6 or 8 characters. It is tidied to the usual form, `IO91wm` |
| **Country** | Free text. Filled in by a lookup, from the log, or from the country files |
| **Comment** | Free text, exported as ADIF `COMMENT` |

These are cleared after each QSO.

### Radio

| Field | Notes |
|---|---|
| **Band** | Chosen from the list, or *(none)* if you log only a frequency |
| **Frequency (MHz)** | For example `14.074`. Typing a frequency sets the band to match |
| **Mode** | CW, SSB, FT8 and so on. Changing it changes the default reports (see Contact) |
| **Submode** | For example `USB` or `LSB` for SSB |
| **Power (W)** | This QSO's power in watts. Leave it empty for the power in use, shown greyed in the box |
| **Radio**, **Antenna on** *band*, **Power in use (W)** | The equipment in use, when you have set some up (see [Equipment](09-settings.md#equipment)). The antenna list offers those used on the band, and is remembered for each band. Changing any of these changes it for every Logbook and for the forecasts |

These are kept from one QSO to the next.

### Following the radio

With the radio connected (see [The radio](07-radio.md)), the **band**, **frequency** and
**mode** follow it: tune the radio and they change, and the Radio heading says *following the
radio*.

- SSB, CW, AM and FM on the radio set the log's mode (and USB or LSB as the submode). A data
  mode on the radio (PKTUSB, or USB used for FT8) can't say *which* data mode, so the log's mode
  is left as you chose it: choose FT8 once and it stays FT8 as you change band.
- Changing the band, frequency, mode or submode by hand stops the following, so what you typed
  stands. **Follow the radio** beside the heading starts it again, and so do **Clear** and logging
  a QSO.
- Logging a spot or the station WSJT-X is working fills in the spot's frequency and mode and
  stops the following for that QSO.
- While editing a logged QSO the radio is never followed.
- With no radio connected but WSJT-X (or WS) running, the band, frequency and mode follow
  WSJT-X's dial instead, in the same way; the operating panel says *following WS*.

### Time (UTC)

The **date** and **time** follow the UTC clock, so they show the moment you press
<kbd>Enter</kbd>. As soon as you type in either box they stop following the clock, which is how
you log a contact from earlier. **Use current time** sets them following the clock again; while
they are, the button reads *Following the clock*.

Dates are `YYYY-MM-DD` and times `HH:MM` (seconds optional). `20260214`, `1432` and `143205`
are accepted and tidied.

## Callsign lookups

With QRZ.com set up (see [QRZ.com](10-qrz.md)), the Logbook looks up the callsign you type:

- **When:** 0.7 seconds after you stop typing, or when you leave the callsign box. Only things
  that look like callsigns are looked up (at least three characters, with a letter and a
  digit), and the same callsign isn't looked up twice in a row.
- **What it fills in:** **name**, **QTH**, **grid** and **country**, but only boxes that are
  empty or that an earlier lookup filled. Anything you typed yourself is never replaced. If you
  change the callsign, the details from the previous lookup are replaced by the new ones.
- **Beside grid and country** a line says where the details came from (*From QRZ.com*), how the
  station confirms QSOs (LoTW, eQSL, direct, and any QSL manager) and its IOTA reference, with
  **Refresh**.

What the line can say:

| Line | Meaning |
|---|---|
| *Looking … up on QRZ…* | Waiting for QRZ.com |
| The station's details | Found. *an older saved answer: QRZ couldn't be reached* means QRZ.com didn't answer, so a saved earlier answer is shown |
| *QRZ has no record of …* | The callsign isn't on QRZ.com |
| *QRZ isn't set up (Settings)* | No QRZ username and password yet, or lookups are switched off |
| A message in red | Something else went wrong, such as a wrong password. See [Troubleshooting](14-troubleshooting.md#qrzcom) |

**Without QRZ.com** (not set up, the internet down, or QRZ.com doesn't know the station), the
details come from **your log** instead: for each of name, QTH, grid and country, the newest
earlier QSO with the station that has it. A box filled this way has a dashed border, and the
line beside grid and country says so, such as *Name, QTH, Grid from your log*. If nothing knows
the country, it comes from the [country files](04-dx-cluster.md#country-data-ctydat). A
QRZ.com answer that arrives later replaces them; anything you typed is never replaced. A grid
from WSJT-X or a spot is kept when QRZ.com has no answer.

Answers are kept for 30 days, so working the same station again doesn't ask QRZ.com again.
**Refresh** asks QRZ.com afresh, for example when a station has just updated its
page.

Lookups are not run while you edit an existing QSO.

## Arriving from a spot or decode

Choosing **Log** on a DX cluster spot (or double-clicking it or its card), or **Log…** beside
the station WSJT-X is working, starts a QSO with the callsign, frequency, band and mode filled
in, and the grid if the spot carried one. With the operating panel shown it starts there, so the
list stays in view; with the panel hidden, New QSO opens. Either way the callsign is looked up
straight away, the time follows the clock, and the cursor is in the callsign box. Check the
reports and press <kbd>Enter</kbd>.

## Checked against your log

As soon as a callsign is typed (or arrives from a spot), it is checked against the log for the
band and mode in the form. A card shows:

- the **country**, its CQ and ITU zones, and the **distance and beam heading** from your station.
  The station is placed exactly as the map places it, so the figures agree everywhere: by the
  locator it sent in WSJT-X, or its QRZ.com locator, then the locator in the form (or WSJT-X's
  DX Grid for the station being worked), and otherwise the middle of its country, when the
  distance is marked **≈** as approximate;
- what the station would add, with the same coloured tags as the DX Cluster and WSJT-X screens
  (see [Station tiers](12-statuses-and-colours.md#station-tiers));
- the country's **slots**: a small grid of bands across and CW, phone and digital down. A solid
  green cell is confirmed, a hatched amber one worked but not confirmed, an empty one not
  worked. The column for the band in the form is outlined;
- earlier QSOs with the **callsign itself**: how many, and the latest, or *First QSO with…*;
- how many QSOs there are with the **country**, or *never worked*;
- the **forecast** for the path from your station, from the built-in propagation model (see
  [Forecast](05-map.md#forecast)).

The check follows the band and mode as they change, and is made again when a QSO is logged.

### The path forecast

**Forecast now** gives the bands most likely to work the station at the moment, with the
chance of a usable signal on each (*15m 85%*), and the path's **MUF** and **LUF** (the highest
and lowest frequencies likely to work). Choose **SSB**, **CW** or **FT8** beside it: FT8 gets
through on much weaker signals.

The bands are buttons. The band you are on is picked to start with; click another to see its
**next 24 hours** in the strip underneath, from now (outlined) on the left to the same time
tomorrow on the right, each cell as strong as the chance that hour. Clicking a band only changes
what is shown: it never retunes the radio or WSJT-X.

The **day chart** (**Day chart** opens it) shows the whole UTC day:
bands up the side, hours along the top, each cell as strong as the chance on that band at that
hour. Point at a cell for the figure and the expected signal-to-noise ratio. The current hour is
outlined; a **dot** in it marks a band someone near you was heard on to (or from) near the
station in the last 30 minutes, so you can see whether the forecast is right today.

**Greyline windows.** On the low bands the best moments are often short: a few minutes on
160 m, 10 to 20 on 80 m, up to an hour on 40 m, when the sun rises or sets at one end of a path
that is otherwise dark. Signals can come up 6 to 10 dB, towards the west at sunrise and towards
the east at sunset. Whole hours miss these, so the forecast finds them separately and lists
those in the next 24 hours that make a real difference (at least 5 points more chance):

- beside the bands, **Greyline now** with the band and lift while one is open, otherwise
  **Greyline** with the band and the time (UTC) the next one opens;
- under the day chart, each window: band, UTC times, whose sunrise or sunset it is (yours, the
  station's, or **both ends on the greyline**, the best of all), the lift in dB, and the chance
  without and with it (*69→93%*). One open now is in bold;
- in the chart, a **corner notch** in each hour a window touches. Point at the cell for the
  details.

A window can't open a band whose MUF is too low, and on paths that work anyway (FT8 to a
neighbouring country at night) there may be none worth listing. The greyline is already part of
the chances in the chart and on the map's forecast.

You don't need to start a QSO to see it: **right-click** any station on the cluster, WSJT-X or
map screens and choose **Propagation and forecast…** for its
[propagation card](05-map.md#the-station-menu-and-the-propagation-card).

It takes your power and, on each band, the antenna in use there (see
[Equipment](09-settings.md#equipment)): its gain at the angle and on the heading the path needs,
so a beam pointing the other way, or a low dipole on a long path, counts against you. The other
station is assumed as set there (by default 100 W into a simple antenna). Unless you turn it off,
**both ways must work**: the chance is for the weaker of your signal at their end and theirs at
yours, each against the noise where it is heard. Point at a cell for both signal-to-noise
ratios: with a small station you may hear them well and not be heard.

With no equipment set up it is for a 100 W station with simple antennas, and for your signal at
their end only.

It tries the long path as well as the short, and near your antipode (the far side of the
world) every heading. For each band it says which carries it, **SP**, **LP** or **Skew** (a
heading off the great circle that the ionosphere bends round to the station), with the heading
to point a beam. **VOACAP Online** under the chart opens VOACAP's own predictions.

## Worked before

Below the contact, every earlier QSO with exactly this callsign (`G4ABC/P` counts as another
station), newest first, one line each: date, UTC time, band, mode, reports sent and received,
name, grid, and which services have confirmed it (LoTW, Card, eQSL, QRZ). QSOs on the band and
mode in the form are in bold. A QSO **today on the same band and mode** shows an amber
**Dupe** tag: logging again would be a duplicate. The list scrolls when it is long, and is
brought up to date when a QSO is logged.

## The operating panel

The operating panel is an optional strip that stays in view whichever screen is open, so you can
watch the cluster, the decodes or the map and log without changing screens. It has:

- **the time**: UTC, large, with the date, and your local time and time zone (with the local
  date too when it isn't the same day as UTC);
- **the sun and band conditions** on one line below the time (see
  [Sun and band conditions](#sun-and-band-conditions));
- **the radio**: the frequency, mode and band, a meter, and *TX* in red while transmitting.
  The meter shows signal strength receiving and, transmitting, how long this transmission has
  lasted with the power, SWR and ALC the radio reports (see
  [The meter](07-radio.md#the-meter)); it stays in place either way, so the panel doesn't jump. Click the frequency for the Radio screen. With no radio connected but WSJT-X
  running, WSJT-X's dial frequency is shown instead. (**Stop TX** is in the transmit strip under
  the top bar; see [The transmit strip](01-getting-started.md#the-transmit-strip).);
- **a compact log form**: callsign, reports sent and received, name, QTH, grid, comment, and
  band, frequency and mode, with the radio, antenna and power in use underneath (the antenna is
  remembered for each band). With no equipment set up yet, **Set up radios and antennas** is
  there instead and opens Settings at Equipment. <kbd>Enter</kbd> logs, <kbd>Esc</kbd> clears, **More fields** opens
  New QSO with the same QSO for power, submode, date and time;
- **the check against your log** described above, with the QRZ.com name and QTH below it. The
  details are filled from your log too, as on New QSO, when QRZ.com can't.

**Working a station in WSJT-X or WS.** When WSJT-X has a *DX Call* (the station you are
working), it goes into the form, here and on New QSO, as long as the form is free (empty, or
holding the station WSJT-X was working before): QRZ.com fills in name, QTH, grid and country, and
the check shows what it would add, its slots and the distance. **In WS** (or *In WSJT-X*)
above the form says so.
WSJT-X logs the QSO itself, so while it works the station the form is **read-only**, there just
for its details, and **Log** is off: logging it here too would put it in the log twice. When
WSJT-X logs it, the form is cleared by itself. **Clear** empties the form and keeps it empty
for that station until WSJT-X moves on to another. Anything you have typed for another contact
is left alone.

On a wide window (3:2 or wider, such as 16:9 or 16:10) it sits at the right; on a squarer one
(4:3 or 5:4) it is a strip below the screens, laid out left to right as the check against your
log, the log form, then the time above the radio. **Settings, Layout and appearance** can put it at either side,
above or below instead, or hide it (see [Layout and appearance](09-settings.md#layout-and-appearance)). <kbd>F2</kbd>,
or **Panel** in the top bar, shows or hides it at any time. While it is shown, the top bar leaves
out the radio and the clock, which the panel has.

### Sun and band conditions

The line below the time gives the latest figures from NOAA's Space Weather Prediction Center,
for example **SFI 142 · SSN 118 · A 27 · K 4.7 · X-ray M1.3**:

| Figure | What it means |
|---|---|
| **SFI** | Solar flux at 10.7 cm. Higher opens the higher bands: below about 90 they are often poor, above about 150 good |
| **SSN** | Sunspot number: the same story as SFI, counted on the sun |
| **A** | The planetary A index for the last 24 hours. Low (under about 10) is quiet; 30 or more is a disturbed day |
| **K** | The planetary K index for the last three hours, 0 to 9. 0 to 2 is quiet, 3 to 4 unsettled, 5 or more a geomagnetic storm: high-latitude paths and the low bands suffer first |
| **X-ray** | The sun's X-ray output, as a flare class: A, B and C are normal; an **M** or **X** flare blacks out HF on the daylit side of the Earth for minutes to hours |

A **K of 5 or more**, an **A of 30 or more**, and **M or X** X-rays are shown in orange and
marked *disturbed* for screen readers. Point at the line for when the figures were fetched;
point at a figure for what it means. The server fetches them every 15 minutes and the line
updates by itself. If a figure can't be fetched it is left out and the rest are shown.

## What else is recorded

Each QSO logged here also records your station callsign and grid square from Settings, and that
it was made in the Logbook. With equipment set up, it records the radio, the antenna in use on the
band and the power too (ADIF `MY_RIG`, `MY_ANTENNA` and `TX_PWR`), unless you typed a power for
the QSO. QSOs WSJT-X logs get them as well, where WSJT-X didn't give them. If QRZ.com upload is on, it is sent to your QRZ logbook within a few
minutes.

If the server isn't reachable, **Log QSO** is greyed out and *The server isn't reachable* is shown
beside it. Nothing is lost: what you typed stays in the form until the server is back.
