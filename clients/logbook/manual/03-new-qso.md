<!-- help-for: entry -->
# New QSO and lookups

The **New QSO** tab is where you log a contact by hand. It is also where a QSO opens when you
log a spot from the DX cluster or the station WSJT-X is working, and where an existing QSO opens
for editing (see [Editing a QSO](02-log.md#editing-a-qso)).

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
  lookup card goes;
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
| **Name**, **QTH** | Free text |
| **Grid** | Maidenhead locator, 4, 6 or 8 characters. It is tidied to the usual form, `IO91wm` |
| **Country** | Free text. Filled in by a lookup |
| **Comment** | Free text, exported as ADIF `COMMENT` |

These are cleared after each QSO.

### Radio

| Field | Notes |
|---|---|
| **Band** | Chosen from the list, or *(none)* if you log only a frequency |
| **Frequency (MHz)** | For example `14.074`. Typing a frequency sets the band to match |
| **Mode** | CW, SSB, FT8 and so on. Changing it changes the default reports unless you've typed your own: 59 for phone, 599 for CW, RTTY, PSK and MFSK, and -10 (dB) for FT8, FT4 and the other WSJT modes |
| **Submode** | For example `USB` or `LSB` for SSB |
| **RST sent**, **RST received** | Signal reports |
| **Power (W)** | Your transmit power in watts |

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
- **The lookup card** under the contact fields shows what QRZ.com has: callsign, name, location,
  grid, CQ and ITU zones, IOTA, and how the station confirms QSOs (LoTW, eQSL, direct, and any
  QSL manager).

What the card can say:

| Card | Meaning |
|---|---|
| *Looking … up on QRZ…* | Waiting for QRZ.com |
| The station's details | Found. *an older saved answer: QRZ couldn't be reached* means QRZ.com didn't answer, so a saved earlier answer is shown |
| *QRZ has no record of …* | The callsign isn't on QRZ.com |
| *Set up QRZ in Settings…* | No QRZ username and password yet, or lookups are switched off |
| A message in red | Something else went wrong, such as a wrong password. See [Troubleshooting](14-troubleshooting.md#qrzcom) |

Answers are kept for 30 days, so working the same station again doesn't ask QRZ.com again.
**Refresh** on the card asks QRZ.com afresh, for example when a station has just updated its
page.

Lookups are not run while you edit an existing QSO.

## Arriving from a spot or decode

Choosing **Log** on a DX cluster spot (or double-clicking it), or **Log…** beside the station
WSJT-X is working, opens New QSO with the callsign, frequency, band and mode filled in, and the
grid if the spot carried one. The callsign is looked up straight away, the time follows the
clock, and the cursor is in the callsign box. Check the reports and press <kbd>Enter</kbd>.

## What else is recorded

Each QSO logged here also records your station callsign and grid square from Settings, and that
it was made in the Logbook. If QRZ.com upload is on, it is sent to your QRZ logbook within a few
minutes.

If the server isn't reachable, **Log QSO** is greyed out and *The server isn't reachable* is shown
beside it. Nothing is lost: what you typed stays in the form until the server is back.
