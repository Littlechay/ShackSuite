<!-- help-for: map -->
# The world map

The **Map** tab draws the world in the Mercator projection, centred on your own longitude, with
the day and night, and plots DX cluster spots, stations WSJT-X has heard, the stations in
your log, and the stations that have reported hearing you to PSK Reporter. A propagation layer
shows, band by band, where stations are hearing each other now, or where your log worked at this
hour and time of year. Point at anything for its locator, distance and beam heading.

The coastlines and borders are built in, so the map works without an internet connection.

## Your station

Your station is drawn from the **grid square** in Settings, labelled with your callsign. It is
the start of every path and the centre of the distance rings, and the map opens centred on its
longitude. Without a grid square a yellow band asks you to add one, the map centres on 0°, and
no distances or headings are shown.

## Moving around

| To | Mouse | Keyboard (click the map first) |
|---|---|---|
| Move the map | Drag it | <kbd>←</kbd> <kbd>→</kbd> <kbd>↑</kbd> <kbd>↓</kbd>; hold <kbd>Shift</kbd> for bigger steps |
| Zoom in | Scroll up, or double-click (zooms on that spot) | <kbd>+</kbd> or <kbd>=</kbd> |
| Zoom out | Scroll down, or <kbd>Shift</kbd>+double-click | <kbd>-</kbd> |
| Go back to the default centre | **Re-centre** (⌖) | <kbd>Home</kbd> |

On a touch screen or trackpad, pinch to zoom. Dragging sideways turns the globe, so any longitude
can be put in the middle: a Pacific-centred view is as easy as a European one. The zoom runs
from the whole world (1×) to 160×, close enough to see six-character locator squares; zooming
keeps the place under the pointer where it is. From 5× in, the coastline is drawn from more
detailed data (1:10 million) with the borders between DXCC entities, so England, Scotland and
Wales, or European and Asiatic Russia, are told apart.

**Seeing the whole world on a wide screen.** At 1× the world's width just fills the map, which
on a wide screen cuts off the far north and south. Zoom out further and the map shrinks until
the whole world, from about 85° north to 85° south (as far as this kind of map goes), fits the
height, and the world repeats either side to fill the width, so a long path is never cut off
at an edge. Every copy works the same: point at or click a station in any of them.

**The toolbar** is kept to one row on a wide window, so the map keeps its height: what is
plotted and the layers are in the **Show** menu, and the three small buttons at the right are
**Re-centre** (⌖), **Set default** (the pin) and **Controls at side**. Point at a button for its
name. Each menu closes when you click elsewhere or press <kbd>Esc</kbd>.

**Controls down the side.** **Controls at side** (the last small button) moves the toolbar to a
column on the left, which leaves the map more height on a wide screen; the same button puts it
back on top. Down the side, the menus open in place rather than over the map. The choice is
remembered on this computer.

### Choosing where the map opens

- **Set default** (the pin button) opens the map centred where it is now, from now on. Its
  tooltip gives the longitude now at the middle of the map.
- **Re-centre** (or <kbd>Home</kbd>) goes back to that default, and is greyed out while you are
  already there.
- **Settings, Map** switches between your station's longitude and a fixed longitude typed in.
  See [Map settings](09-settings.md#map).

Making a default doesn't save the zoom: the map always opens showing the whole world.

## What is plotted

**Show**, at the left of the toolbar, chooses what is plotted. Any combination can be on. Its
button shows the shapes of the sources that are on and how many sources and layers are on,
such as *Show ● ▲ 2 sources · 2 layers*. In the menu, each source that is on shows how many it
is plotting.

| Source | Mark | What it shows |
|---|---|---|
| **Cluster spots** | ● circle | DX cluster spots from the last 30 minutes. Only the latest spot of each station is drawn |
| **WSJT-X** | ◆ diamond | Every station WSJT-X or WS has decoded in the last 15 minutes, at any point in its exchange, not only CQs. Your own callsign is left out |
| **Log** | ■ square | Every station in your log, one mark per callsign, up to the 5,000 worked most recently. The count then reads, for example, *5000 of 7,312* |
| **PSK Reporter** | ▲ triangle | Every station that has reported hearing your signal, one mark per station, from the last 15 minutes to 2 hours. See [PSK Reporter](#psk-reporter) |

Spots and heard stations appear and move as they arrive, and drop off once they are older than
30 or 15 minutes. The log reloads when you log, edit or import QSOs.

Which sources are on, and which layers, are remembered on this computer.

### Where a station is placed

A station is placed at its **locator** when one is known: from the WSJT-X message, the log, or
its QRZ.com entry. A spot line carries the spotter's locator, not the station's, so a spotted
station is placed at its QRZ.com locator when one has been looked up (the readout then says *at
its QRZ locator*), as long as it isn't signing portable somewhere else (`/MM`, `VP8/…`).
Switching on [automatic lookups](10-qrz.md#background-work) looks up the stations that matter
as they appear. Otherwise it is placed in the **middle of its country**, if
[country data](04-dx-cluster.md#country-data-ctydat) is loaded, and drawn with a **dashed ring**
round it so you can tell its position is only approximate. Stations that can be placed neither
way are counted at the bottom of the key, as *… not placed*.

### Reading the marks

The marks are designed to be told apart without relying on colour. See also
[Colours and accessibility](12-statuses-and-colours.md#colours-and-accessibility).

- **Shape** tells you the source: circle, diamond, square or triangle.
- **Size** tells you how much you need a spot or heard station: largest for a **new country**,
  then an unconfirmed country or a new band or mode, then something new for another award or a
  new call, smallest for **worked** or confirmed.
- **Fill** tells you about a logged station: **solid** if a QSO with it is confirmed, **hollow**
  if not.
- **PSK Reporter triangles** are all one colour, and sized by how strongly you were heard:
  largest for 0 dB or better, then down to -12 dB, smallest below that.
- **A dashed ring** means the station is placed by country only.
- **Colour** for spots and stations heard is their [tier](12-statuses-and-colours.md#station-tiers),
  the same colours as the bars on the DX Cluster and WSJT-X tabs: red for a new country, orange
  unconfirmed, yellow a new band or mode, blue for an award, green a new call, grey worked (darker
  versions of these in the light theme). Logged stations are near-white squares (near-black in the
  light theme), and PSK Reporter triangles are orchid (violet in the light theme).
- Every mark sits on a ring of the background colour, so marks stay distinct where they overlap.
- **A ring in the highlight colour** picks out a station calling you (pulsing) or the station
  you are working (with a bold path). See
  [The station you are working](#the-station-you-are-working-and-stations-calling-you).
  While WSJT-X is transmitting, the *Working* label at the top left has a **Stop TX** button.

The **key** in the corner lists only what is on the map at the moment. **Hide** folds it to its
title and **Show** opens it again. To move it, drag it by its handle (⠿) anywhere on the map, or
<kbd>Tab</kbd> to the handle and use the arrow keys; double-clicking its title (or <kbd>Home</kbd>
on the handle) puts it back in its corner. Where it is, and whether it is open, is remembered on
this computer. Callsigns are never written under the key, the *Working* label, the readout or
your own station's callsign: a label that would be moves to the other side of its mark, or is
left out.

Callsigns are written beside the marks. When there are many marks, the less important ones lose
their labels until you zoom in past about 2.5×, so the needed ones stay readable.

## Layers

The **Layers** part of the **Show** menu switches the map's layers on and off.

| Layer | Shows |
|---|---|
| **Greyline** | Night, in four steps of darkness (below the horizon, and below civil, nautical and astronomical twilight), and the day/night line. It moves with the sun and is redrawn every minute. With the layer off, the sun's position is still given in the readout |
| **Grid squares** | Maidenhead fields (`IO`, `RE` and so on). Zoom in and the squares (`IO91`) are drawn too |
| **Distance rings** | Circles 2,500, 5,000, 10,000 and 15,000 km from your station, drawn as true great circles (so they look stretched in Mercator) |
| **Paths** | Great-circle paths from your station to each spot and heard station. Needed stations are drawn more strongly |

## Shading what you have worked

**Shade**, in the toolbar, colours the map by what your log has worked and confirmed. Choose what
to shade, then a band and a mode (or **All bands** and **All modes**):

| Shade | Shows |
|---|---|
| **DXCC entities** | Each entity worked. Entities too small for the map (reefs, small atolls, the UN in New York) are dots |
| **CQ zones** | The 40 CQ zones, numbered |
| **ITU zones** | The 90 ITU zones, numbered |
| **US states, VE, VK, JA** | US states, Canadian provinces and territories, Australian states and Japanese prefectures, from each QSO's *state* field. Their codes are written in once you zoom in |
| **Grid squares** | Four-character squares worked (a six-character locator counts for its square). Zoom in and the six-character squares worked show inside them, with their grid |
| **IOTA islands** | Each island reference worked, as a dot where the QSO was |

**Confirmed** areas are filled solid green; **worked but not confirmed** ones are hatched amber.
The pattern tells them apart as well as the colour. Not worked is left plain. The key gives the
counts, for example *Confirmed: 141 of 340*. Confirmed means confirmed by the sources chosen
under [Awards](09-settings.md#awards), as everywhere else.

The **mode** can be a DXCC mode group (**CW**, **Phone**, **Digital**) or one mode as logged
(**FT8**, **FT4**, **RTTY**…). The band and mode count only for the shading; spots and heard
stations are plotted as usual. The shading is brought up to date whenever the log changes.

Point anywhere to read what is shaded there, for example *Japan: confirmed* or *JN78: not
worked · JN78qi: not worked*.

Things to know:

- **Entities** are found from each QSO's callsign with the loaded Country Files data, as for
  the lists, so the *country* written in a QSO doesn't matter. A WAE-only area counts for its
  DXCC entity: a QSO with Sicily shades Italy.
- **States** come only from QSOs with the *state* field filled in (WSJT-X doesn't send it;
  [QRZ.com lookups](10-qrz.md) fill it).
- **Six-character squares** come only from QSOs logged with a six-character locator. FT8 sends
  four characters, so most FT8 QSOs count for the square only.
- **Islands** have no outlines: each is a dot where the first QSO with it was (the locator,
  or the middle of the country).

The outlines are built into the program, so shading works with no internet connection. See
[Map data](13-data-and-privacy.md#map-data).

## The readout

The strip below the map describes whatever is under the pointer:

- **Over a station:** its callsign and details, *(placed by country)* if it is approximate, and
  *Click to call* for WSJT-X stations. The great-circle path to it is drawn. The details are:
  - for a spot, the frequency and mode, its status, country, and who spotted it when;
  - for a WSJT-X station, the message it sent, its signal report in dB, status, grid and
    country;
  - for a logged station, how many QSOs and on which bands, the date of the latest, whether it
    is confirmed, and its country;
  - for a PSK Reporter station, the band and mode it heard you on, how strongly, when (UTC), any
    other bands it also heard you on, its locator and its country.
- **Over anywhere else:** the 6-character locator and the latitude and longitude, and with
  shading on, what is shaded there.
- **In both cases**, if your grid square is set: **SP**, the short-path distance and beam
  heading, and **LP**, the long-path distance and heading. Headings are from true north, as
  you'd set a rotator.
- **With the pointer off the map:** where the sun is overhead.

## PSK Reporter

[PSK Reporter](https://pskreporter.info) collects reports from stations running WSJT-X, WS,
JTDX, fldigi and similar programs: each reports every station it decodes. The **PSK Reporter**
source shows the stations that have reported hearing **you**, which is a direct picture of
where your signal is getting to, band by band.

### Switching it on

The Shack Server has to follow the reports, so the source needs switching on once:

- in **Settings, PSK Reporter**, tick **Show who hears my signal on the map** (see
  [PSK Reporter settings](09-settings.md#psk-reporter)); or
- tick **PSK Reporter** in the map's **Show** menu, and choose **Switch it on** in the yellow
  band that appears.

It follows your **station callsign** from Settings, exactly as it is (so `ZL2ABC/P` and
`ZL2ABC` are different). Change the callsign and it follows the new one.

### Reading it

- **You need to be transmitting.** Reports come from other stations decoding you, usually
  within a few minutes of a transmission, as their programs upload in batches.
- **Band:** with **PSK Reporter** ticked in the **Show** menu, the first list under it chooses *All bands* or one band. It lists the
  bands there are reports on. With *All bands*, each station is drawn once, at its latest
  report, and the readout lists any other bands it heard you on.
- **Time:** the second list shows the *last 15 min*, *30 min*, *1 h* or *2 h*. The server keeps
  two hours of reports; older ones drop off.
- **Size:** larger triangles are stronger signals (see [Reading the marks](#reading-the-marks)).
- **Paths:** with the Paths layer on, a great-circle path is drawn to each station, stronger for
  strong signals. Together with the greyline this shows which paths are open.

The count beside it in the menu shows how many stations are plotted. Your band and time choices are
remembered on this computer.

### Where the data comes from

The reports come live from the feed at mqtt.pskreporter.info, run by Tom Fanning, M0LTE, from
PSK Reporter by Philip Gladstone; the key credits both while the source is shown. The feed
is free, volunteer-run and without guarantee. The server keeps one connection to it and asks
only for reports of your callsign, as its operators request. Nothing about your log is sent.

If the feed can't be reached, a yellow band says so and the server tries again by itself,
waiting a little longer each time (up to two minutes).

## Propagation

**Propagation**, in the toolbar, lays a glow over the map where stations are hearing each other,
coloured by band. It answers *which bands are open, and to where, right now?* at a glance. Choose:

| Propagation | Shows |
|---|---|
| **Off** | Nothing (the default) |
| **Live reports** | Stations reported hearing each other in the chosen time |
| **From my log** | Where your log worked at this time of day and time of year, in past years |

### Bands

The band strip beside it (**All**, **160**, **80** … **2**) chooses which bands to show. Each
band has its colour: long waves red and orange, the middle bands yellow and green, the short
bands blue and violet, with neighbouring bands also alternating dark and light so they stay
apart. A band that is shown is **filled** with its colour; one that is hidden keeps a thin bar of
its colour underneath, so the strip is also the colour key.

- **All** shows every band (all are filled).
- With **All** on, clicking a band shows **only** that band. Click more bands to add them, and
  a filled band again to hide it.

A wide choice shows where the bands are open around the world; one band at a time shows it
clearly. The band is always named in the key and the readout as well as coloured.

### Live reports

Each report of one station hearing another adds a glow at **both** ends: the station heard and
the station hearing. A glow is **brighter for a stronger report and fades as it ages**, to
nothing at the end of the time chosen. Reports between the same two grid squares on the same
band count once, at their best signal and newest time.

- **Time:** the list after the band strip chooses how far back reports count: 15 or 30
  minutes, or 1, 2 or 3 hours. A longer time fills the map but blurs the moment.
- **Lines:** stations heard in the **last 3 minutes** are joined by a great-circle line in the
  band's colour, thicker for a stronger signal. The busier the map, the fainter each line, so a
  busy band reads as a web rather than a tangle; the freshest 600 are drawn. A line with an
  **outline** joins two stations seen **in QSO** with each other (see below).
- **Sources:** the menu after the time (*All sources* until you change it) chooses where reports
  come from:
  - **Cluster**: DX cluster spots. The spotter heard the DX station; the spotter is placed by
    its locator if the node sends one, or else by its country. A signal strength in the
    comment (*12 dB*, as skimmers send) is used.
  - **WSJT-X**: every station you decode is heard by **you**. And when you decode two other
    stations working each other (*K1ABC JA1XYZ R-12*), that is a QSO between them, at the
    report one gave the other.
  - **PSK Reporter**: stations that heard **you**, if PSK Reporter is switched on (see
    [PSK Reporter](#psk-reporter)), and with the worldwide feed on, everyone.
- **Worldwide feed** follows everything PSK Reporter hears around the world on the chosen bands (all
  of them if *All* is chosen), not just reports of you. This is the best picture of conditions,
  and it is busy: thousands of reports a minute on the main bands, so it uses some network and
  memory on the server. It is off until you switch it on, at the bottom of the sources menu,
  and the server remembers the choice. While it is on, a green tag on the menu shows the rate it
  is arriving at (*World 1.8k/min*: 1,800 reports a minute).

Your own station's reception appears too: with WSJT-X running, your decodes put glows around
you and at each station you hear.

### From my log

This looks back through your log for QSOs made **within an hour of the time now (UTC)** and
**within a month either side of today's date, in any year**, band by band, and glows where they
were (by the grid square logged, or the middle of the country). More QSOs, and QSOs in more
different years, glow brighter. With few enough places, faint lines join them to your station.

It shows what has worked for you at this hour and season before: on a quiet band, a good guide
to where to point and when to call CQ. It is worked out again every ten minutes and whenever the
log changes. It needs your QSOs to have their times and, for the best placing, grid squares.

### Reading it

- **The key** lists the bands shown, with the number of paths (or QSOs) on each.
- **Pointing at a glow** adds, in the readout, the bands heard there, how many reports, and the
  best signal, such as *20m 6 (−1 dB)*.
- **Your choices** of mode, bands, time and sources are remembered on this computer.

The glows sit under the map's marks, so spots and stations heard stay readable over them. See
also [Sun and band conditions](03-new-qso.md#sun-and-band-conditions), shown in the operating
panel.

## The station you are working, and stations calling you

The map follows what WSJT-X (or WS) is doing, whichever sources are switched on:

- **While you work a station** (it is WSJT-X's *DX Call*), a **bold path** is drawn from you to
  it, its dashes moving towards the station, with a ring round the station and its callsign in
  bold. A box at the top left says *Working K1ABC* with the short-path distance and beam
  heading, the same figures as the operating panel's station check (with **≈** when it is
  placed by country). The path is drawn even with the Paths layer off. It goes when WSJT-X's DX Call is
  cleared, normally after logging.
- **When a station calls you** (its message starts with your callsign, such as
  `ZL2ABC K1ABC FN42`), it gets a **pulsing ring** and the label *K1ABC calling*. The ring goes
  when you start working it, or two minutes after it stops calling. See
  [Stations calling you](06-wsjtx.md#stations-calling-you) for the alert that comes with it.

If your computer is set to reduce motion (Windows: *Settings, Accessibility, Visual effects,
Animation effects* off), the path and rings are drawn standing still: the path solid and the
ring doubled.

The station's position comes from what WSJT-X has heard of it, or the locator WSJT-X has for
the DX station. If neither says, the box reads *(position not known)* and no path is drawn.

## Calling a station from the map

Click a **diamond** (a station WSJT-X has heard) to ask WSJT-X or WS to call it, exactly like
**Call** on the WSJT-X tab. See [Calling a station](06-wsjtx.md#calling-a-station). A click is a
press and release without moving; if you move the mouse while pressed, it's a drag.

Clicking a spot, a logged station or a PSK Reporter station does nothing yet.
