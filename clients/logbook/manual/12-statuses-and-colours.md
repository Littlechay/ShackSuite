<!-- help-for: none -->
# Statuses and colours

## The log

On the Log, each row is tinted by its confirmations, counting the sources switched on under
**Counts** (see [What counts as confirmed](02-log.md#what-counts-as-confirmed)): pastel green for
confirmed, pastel blue for confirmed with award credit, and an orange mark on the left edge for a
card sent (or confirmation asked for) with nothing back yet. The **QSL** column says the same per
service, in letters: **L** LoTW, **C** card, **E** eQSL, **Q** QRZ, **CL** Club Log; faint for nothing sent, outlined
for sent, orange for a card to send or asked for, solid green for confirmed, solid blue for credit
granted. The QSO's panel says it in words too. See
[Confirmation colours and the QSL column](02-log.md#confirmation-colours-and-the-qsl-column).

## Station tiers

Every DX cluster spot and every station heard in WSJT-X or WS is checked against your log for
the standard awards, and summed up in a **tier**: what working that station would add. The tier
gives the coloured bar at the left of each row or card, and is written as a word beside it. The
tags after it say exactly what is new.

The most wanted tier that applies is the one shown:

| Tier | Short name | Colour | Means |
|---|---|---|---|
| **New country** | ATNO | Red (wine in the light theme) | *All Time New One*: a DXCC entity you have never worked, on any band or mode |
| **Unconfirmed country** | Unconfirmed | Orange | You have worked the entity, but no QSO with it is confirmed. Another QSO is another chance at a confirmation |
| **New band or mode** | Band/mode | Yellow (brown in the light theme) | The entity is confirmed or worked, but not on this band, or not in this [mode group](#mode-groups) |
| **New for an award** | Award | Blue (purple in the light theme) | Nothing new for DXCC, but something new for another award: a zone, state, grid square, prefix, island, summit or park |
| **New call** | New call | Green | Nothing new for any award, but this station isn't in your log |
| **Worked** | Worked | Grey | This station is in your log, not yet confirmed |
| **Confirmed** | Confirmed | Grey | This station is in your log, and a QSO with it is confirmed |

The first four are **needed**: they are tinted as well as barred, and they are what the
*needed* filters on the DX Cluster and WSJT-X tabs show. A stronger need always wins: a new
country that is also a new grid square shows as *New country*, with the grid square among its
tags.

### The awards

| Award | What is new | Tag |
|---|---|---|
| **DXCC** | The DXCC entity (country), or the entity on this band or in this mode group | *ATNO*, *Unconfirmed*, *New on 20m*, *New on digital* |
| **WAZ** | The CQ zone (1 to 40) | *WAZ 25* |
| **ITU zones** | The ITU zone (1 to 90) | *ITU 45* |
| **WAS** | The US state, for stations in the USA, Alaska and Hawaii | *WAS NV* |
| **Grid squares** | The four-character Maidenhead square (as VUCC and FFMA count them) | *PM74* |
| **WPX** | The callsign prefix, by the CQ WPX rules (`WB8IMY` is `WB8`, `PA/N8BJQ` is `PA0`, `N8BJQ/7` is `N7`) | *WPX JA3* |
| **IOTA** | The island group reference | *IOTA OC-036* |
| **SOTA** | The summit reference | *SOTA W6/CT-001* |
| **POTA** | The park reference | *POTA K-1234* |

Only DXCC has *new band*, *new mode* and *unconfirmed*; the other awards are counted once each,
on any band and mode. Choose which awards to look for under
[Settings, Awards](09-settings.md#awards). With an award unticked its tags disappear and it no
longer raises the tier.

### Where the details come from

A decode or a spot carries little more than a callsign, so the rest is gathered:

- **Country, CQ zone and ITU zone** come from the [country data](04-dx-cluster.md#country-data-ctydat),
  which gives the zones for each prefix where a country has several (Canada, Russia, the USA
  and so on).
- **The locator** comes from the message itself (a CQ or a reply such as `CQ JA1XYZ PM95`), or
  from an earlier message of the same station.
- **State, and more exact zones and locator**, come from QRZ.com answers already saved on the
  server: no lookup is made for a decode, but any station you have looked up (by typing its
  callsign in New QSO, logging it, or **Look up on QRZ** in the Log) is known. These are used only for a
  station at home: not for one signing `/7` or `VP8/` somewhere else.
- **IOTA, SOTA and POTA references** are read from spot comments (`POTA K-1234`,
  `SOTA W6/CT-001`, `IOTA OC-036`). A station heard in WSJT-X picks up the reference from any
  spot of it in the last hour, so an activator spotted on the cluster shows the park in the
  decode list too.
- **Your log** is read the same way: the entity, zones and prefix come from each QSO's
  callsign (or from the `CQZ`, `ITUZ` and `PFX` fields if an imported QSO has them), and the
  state, grid, IOTA, SOTA and POTA references from those fields of the QSO. A POTA field
  holding several parks (`K-0001, K-0002`) counts each of them.

The locator some cluster nodes add at the end of a spot line is the **spotter's**, not the
spotted station's, so it isn't used for either.

### What counts as confirmed

A QSO is confirmed when one of the sources ticked under
[Settings, Awards](09-settings.md#awards) says so. By default those are **LoTW** and **QSL
cards**, the two DXCC accepts. **eQSL** and **QRZ Logbook** confirmations can be ticked too.

In the log these are the `lotw_qsl_rcvd`, `qsl_rcvd` and `eqsl_qsl_rcvd` fields being `Y` (or
`V`, verified), and for QRZ the `APP_QRZLOG_STATUS` field being `C`, which a QRZ Logbook ADIF
download sets. Bring confirmations into the log by importing an ADIF download from the
service; see [Import and export](08-import-export.md).

### The watch list

A station on your [watch list](09-settings.md#watch-list) gets a **★** tag with your note (or
the pattern it matched) first among its tags, and its card an outline in the highlight colour,
whatever its tier. It can also sound an alert: see [Alerts](09-settings.md#alerts).

## Spot statuses

Behind the tier, each station also has a simpler **status**, worked out from DXCC and the
callsign alone. It decides the size of a mark on the map (the tier decides its colour). The first
that applies is the one given:

| Status | Means |
|---|---|
| **ATNO** | You have never worked this DXCC entity |
| **New band** | You have worked the entity, but not on this band |
| **New mode** | You have worked the entity, but never in this mode group |
| **New call** | Nothing new for the entity, but this station isn't in your log |
| **Confirmed** | This station is in your log, and a QSO with it is confirmed |
| **Worked** | This station is in your log, not yet confirmed |

### Mode groups

DXCC counts modes in three groups, and so does the Logbook:

| Group | Includes |
|---|---|
| **CW** | CW |
| **Phone** | SSB (USB, LSB), AM and FM |
| **Digital** | Everything else: FT8, FT4, RTTY, PSK31, JS8 and so on |

So if you have worked Japan on 20 m FT8, a 20 m RTTY spot of a JA station is not *New mode*;
a 20 m CW spot is.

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
- **A state is only known** for a station QRZ.com has been asked about (see
  [Where the details come from](#where-the-details-come-from)). Counties aren't tracked.
- **A grid square is only known** when the station sends it (FT8 and FT4 CQs and replies do;
  most cluster spots don't) or QRZ.com has it.
- WAE-only areas (such as Sicily or Shetland) aren't DXCC entities, so they never show as ATNO.

## Colours and accessibility

Nothing in the Logbook is shown by colour alone.

- **Tiers and statuses** are always written as a word (*ATNO*, *Unconfirmed*, *WAZ 25*…) as well
  as coloured, and needed rows and cards are tinted and barred.
- **The tier colours** are chosen to stay apart from one another for each common kind of colour
  blindness even without the words, and the bars meet the 3 to 1 contrast level against the
  panels. On a tinted row or card, text that is grey elsewhere is shown in the full text colour so
  it stays easy to read.
- **Map marks** differ in **shape** (circle, diamond, square and triangle for cluster, WSJT-X,
  log and PSK Reporter), are coloured by tier as in the lists, differ in **size** (larger for more
  needed) and in **fill** (solid for confirmed, hollow for not yet
  confirmed), and a **dashed ring** marks a station placed by country only. The colours repeat
  that information rather than carry it alone.
- **Map shading** and the **slots** grid of the station check fill confirmed areas solid green
  and worked-but-unconfirmed ones with amber **hatching**, so the pattern tells them apart even
  where the colours are hard to; the counts are written in the key.
- **Map labels and their lines** are told apart by their **line style** and their **words** as
  well as their colour: the equator, tropics and polar circles are dash-dot and named, the date
  line short dashes, IARU region boundaries long dashes, CQ zone boundaries medium dashes and ITU
  zone boundaries dots, with each number written as *CQ 32* or *ITU 60*; the magnetic equator is
  the only solid line; prefixes are bold capitals above the entity's name. Every label meets the 4.5 to 1
  text contrast level against the ring of colour it is written on.
- **Propagation bands** each have a colour, and twelve colours can't all be kept apart for
  everyone. Neighbouring bands, which are most often shown together, are kept apart for each
  kind of colour blindness by alternating dark and light as well as changing hue; the band is
  always named in the toolbar, the key and the readout, and showing one or two bands at a time
  removes any doubt.
- **Text** meets the WCAG 2 AA contrast level (4.5 to 1) against every background it appears on,
  in every theme.
- **Map marks** meet the 3 to 1 contrast level for non-text graphics against the ring they sit
  on.
- **Colours that must be told apart**, such as needed and worked, or confirmed and unconfirmed,
  are checked to stay distinct for people with each of the three common kinds of colour
  blindness (protanopia, deuteranopia and tritanopia) as well as for normal vision.

These checks run automatically whenever the program is built, so a colour change that makes
anything harder to read is caught. If you still find two things hard to tell apart, please
report it: that is a bug.

The **dark theme** uses its own colours, checked in the same way, rather than simply inverting
the light ones, and the **high contrast** theme is checked the same way too. See [Layout and appearance](09-settings.md#layout-and-appearance).
