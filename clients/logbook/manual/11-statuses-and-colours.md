<!-- help-for: none -->
# Statuses and colours

## Spot statuses

Every DX cluster spot and every station WSJT-X hears is given a **status**:
what working that station would mean for your log. The statuses are worked out afresh from the
log every time, so they are always up to date, and they are never stored.

The first that applies is the one shown:

| Status | Means | Needed? |
|---|---|---|
| **ATNO** | *All Time New One*: you have never worked this DXCC entity, on any band or mode | Yes |
| **New band** | You have worked the entity, but not on this band | Yes |
| **New mode** | You have worked the entity on this band, but never in this **mode group** (see below), on any band | Yes |
| **New call** | Nothing new for the entity, but this station isn't in your log | No |
| **Confirmed** | This station is in your log, and a QSO with it is confirmed | No |
| **Worked** | This station is in your log, not yet confirmed | No |

**Needed** statuses (ATNO, New band, New mode) are the ones the DX Cluster and WSJT-X filters
mean by *needed*, and the ones drawn largest on the map.

### Mode groups

DXCC counts modes in three groups, and so does the Logbook:

| Group | Includes |
|---|---|
| **CW** | CW |
| **Phone** | SSB (USB, LSB), AM and FM |
| **Digital** | Everything else: FT8, FT4, RTTY, PSK31, JS8 and so on |

So if you have worked Japan on 20 m FT8, a 20 m RTTY spot of a JA station is not *New mode*;
a 20 m CW spot is.

### What counts as confirmed

A QSO is confirmed when it has been confirmed by **paper QSL**, **LoTW** or **eQSL**, that is
when `qsl_rcvd`, `lotw_qsl_rcvd` or `eqsl_qsl_rcvd` is `Y` (or `V`, verified). Bring
confirmations into the log by importing an ADIF download from the service; see
[Import and export](07-import-export.md).

### How the entity is found

The entity of each spotted or logged callsign is found from the [country data](04-dx-cluster.md#country-data-ctydat),
by running the callsign through it, not from the country typed on a QSO. That means a QSO
logged without a country still counts for its entity, and a typo in the country doesn't
matter.

**Without country data** there is nothing to say which entity a callsign belongs to, so the
statuses are judged by callsign alone. Then only *New call*, *Worked* and *Confirmed* appear.

### Things to be aware of

- **Callsigns are compared exactly.** `G4ABC/P` and `G4ABC` are different stations for *Worked*
  and *New call* (although they are the same entity).
- **Modes are compared as written** for *Worked*. A spot's `FT4` doesn't match a QSO logged as
  `MFSK` with submode `FT4`. Mode groups (above) are not affected.
- **A spot with no mode** can't be *New mode*: the Logbook doesn't guess the mode, so it
  skips that test.
- **States, counties and zones** are not tracked yet.
- WAE-only areas (such as Sicily or Shetland) aren't DXCC entities, so they never show as ATNO.

## Colours and accessibility

Nothing in the Logbook is shown by colour alone.

- **Statuses** are always written as a word (*ATNO*, *New band*…) as well as coloured, and needed
  rows are emphasised.
- **Map marks** differ in **shape** (circle, diamond, square for cluster, WSJT-X and log), in
  **size** (larger for more needed) and in **fill** (solid for confirmed, hollow for not yet
  confirmed), and a **dashed ring** marks a station placed by country only. The colours repeat
  that information rather than carry it alone.
- **Text** meets the WCAG 2 AA contrast level (4.5 to 1) against every background it appears on,
  in both themes.
- **Map marks** meet the 3 to 1 contrast level for non-text graphics against the ring they sit
  on.
- **Colours that must be told apart**, such as needed and worked, or confirmed and unconfirmed,
  are checked to stay distinct for people with each of the three common kinds of colour
  blindness (protanopia, deuteranopia and tritanopia) as well as for normal vision.

These checks run automatically whenever the program is built, so a colour change that makes
anything harder to read is caught. If you still find two things hard to tell apart, please
report it: that is a bug.

The **dark theme** uses its own colours, checked in the same way, rather than simply inverting
the light ones. See [Appearance](08-settings.md#appearance).
