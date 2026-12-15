<!-- help-for: map -->
# The world map

The **Map** tab draws the world with the day and night, either as the familiar flat (Mercator)
map, centred on your own longitude, or as an **azimuthal** map centred on your station, where
beam headings read straight off it (see [The azimuthal map](#the-azimuthal-map)). It plots DX
cluster spots, stations WSJT-X has heard, the stations in
your log, and the stations that have reported hearing you to PSK Reporter. A propagation layer
shows, band by band, where stations are hearing each other now, or where your log worked at this
hour and time of year, or a forecast for one band from the built-in propagation model, checked
against what is being heard. Further layers show the MUF around the world, NOAA's absorption and
aurora maps, and the ionosondes' latest readings. Point at anything for its locator, distance
and beam heading.

The coastlines and borders are built in, so the map works without an internet connection.

On a narrow screen (under 760 pixels, such as half of a laptop screen or the companion strip)
the **Shade** and **Propagation** controls fold into one button above the map, **Shade ·
propagation**, so the map gets the room; click it for them. The controls always go above the map
there, even if they are set to go down the side.

![The world map with DX cluster spots, the greyline, the key and the readout](images/map.png)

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
plotted and the layers are in the **Show** menu, and the small buttons at the right are the
**Mercator** and **Azimuthal** switch (a flat grid, and a disc with rings), **Re-centre** (⌖),
**Set default** (the pin) and **Controls at side**. Point at a button for its name. Each menu closes when you click elsewhere or press <kbd>Esc</kbd>.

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

## The azimuthal map

The **Azimuthal** button (the disc with rings, beside the Mercator grid) redraws the map as an
azimuthal equidistant projection centred on your station, the kind of map hams have long pinned
up beside the rotator control. It needs your grid square in Settings; without one the button is
greyed out. The map remembers which of the two you chose.

- **Your station is in the middle**, north is up, and every place is drawn at its true distance
  and beam heading from you.
- **Great circles from you are straight lines** out from the middle: the short path to a station
  is a straight line to it, and the long path carries straight on through the middle and out
  the other side.
- **The bearing ring** round the edge is marked every 5°, with figures every 30° and N, E, S and
  W, so the heading to anywhere reads straight off it: lay a line from the middle through the
  place to the ring.
- **The edge of the world is your antipode**, the point exactly opposite you, about 20,000 km
  away. Places near it are stretched round the edge.
- **Distance rings** are always drawn, at round distances for the zoom (every 2,500 km for the
  whole world, closer together as you zoom in), with spokes every 30°.
- **Zoom** with the scroll wheel, a double-click, or <kbd>+</kbd> and <kbd>-</kbd>, always about
  your station, from the whole world (1×) to 80×. **Whole world** (⌖) or <kbd>Home</kbd> zooms
  back out. The map can't be dragged: it stays centred on you.
- **Everything else works as on the flat map:** the same marks, paths, layers, shading,
  propagation and aurora, the readout with its short- and long-path headings, and clicking a
  WSJT-X station to call it.

### The beam

Once rotator control is added to Shack Suite, the beam is drawn where the antenna points: a
wedge out from your station on the azimuthal map, or the great circle along its heading on the
flat map, labelled with the heading (*Beam 045°*). Nothing reports the heading yet, so it isn't
drawn today.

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
  **Stop TX** is in the transmit strip above the map, as on every screen.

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
| **Distance rings** | Circles 2,500, 5,000, 10,000 and 15,000 km from your station, drawn as true great circles (so they look stretched in Mercator). The azimuthal map always has its own |
| **Paths** | Great-circle paths from your station to each spot and heard station. Needed stations are drawn more strongly |
| **Aurora** | NOAA's aurora forecast: where aurora may be seen overhead in the next half hour or so. See [Aurora](#aurora) |
| **MUF map** | The highest frequency reaching 3000 km in one hop, as a line at the bottom of each band. See [MUF map](#muf-map) |
| **Absorption** | NOAA's D-region absorption map: where solar flares and proton events are absorbing the lower bands. See [Absorption](#absorption) |
| **Ionosondes** | The ionosondes around the world, with their latest foF2. See [Ionosondes](#ionosondes) |
| **Reports vs forecast** | With **Propagation** set to **Forecast** and **Now**: the last half hour's reports set against the forecast. See [Against live reports](#against-live-reports) |

### Aurora

The **Aurora** layer shows NOAA's aurora forecast from its OVATION model: for each degree of
latitude and longitude, the chance of seeing aurora overhead in the next half hour or so. It
glows in teal, brighter where the chance is higher, and is **striped like curtains** where aurora
is likely (10% or more), so it can't be taken for a propagation glow. Pointing at it gives the
chance there in the readout (*Aurora 35%*).

The aurora matters on the radio as well as in the sky: when it is strong, HF paths that cross
the oval (Europe to North America or Japan, for example) are weakened or lost, while VHF signals
can be reflected off it. The oval moves towards the equator as the K index rises.

The server fetches the forecast every ten minutes once the layer is first switched on; the key
gives the time it is for, the highest chance anywhere, and says so if it can't be fetched.

### MUF map

The **MUF map** shows the **maximum usable frequency** for a 3000 km hop, MUF(3000), around the
world: the highest frequency the F2 layer will return to earth 3000 km away. It is drawn as
lines at the bottom edge of each band from 40 m to 10 m, labelled with the band: **inside the
20m line, 20 m reaches 3000 km in one hop**; outside it, signals on 20 m go out into space.
Pointing anywhere gives the MUF there in the readout (*MUF 23.4 MHz*).

A path is open on a band where the MUF is above it at the path's middle (or, for a long path,
a hop in from each end). Watch the lines move west with the sun through the day, and the 10 m
and 12 m lines appear around midday in the sunlit hemisphere.

It comes from the built-in model (see [Forecast](#forecast)), corrected by the latest ionosonde
readings near each place. The key says how many readings corrected it. With **Propagation** on
**Forecast**, the map follows the forecast's hours ahead; the further ahead, the less the
readings count and the more it is the month's median. It is worked out again every ten minutes.

### Absorption

The **Absorption** layer is NOAA's **D-Region Absorption Prediction (D-RAP)**: for every 2° of
latitude and 4° of longitude, the highest frequency that loses 1 dB to absorption in the
ionosphere's D layer. It is drawn in red, stronger the higher the absorption reaches, and the
readout gives the figure where you point (*Absorbing up to 9.9 MHz*).

On a quiet day there is a little over the sunlit side, a few MHz at most. A **solar flare**
spreads it over the whole sunlit hemisphere within minutes, wiping out the lower bands first (a
"short-wave fade-out"); a **proton event** covers the polar caps for days. The key gives NOAA's
words on the X-ray and proton levels and, after a big event, the expected recovery time.
The server fetches the map every five minutes while the layer is on.

### Ionosondes

**Ionosondes** are radars that sound the ionosphere straight up every few minutes. Each is drawn
as a ring with a dot, with its latest **foF2** beside it: the highest frequency the F2 layer
returns straight up, in MHz. Pointing near one gives its name, foF2, MUF(3000) and how old the
reading is.

Only stations that have reported in the **last 90 minutes** are shown. The list the server
fetches keeps every station's last reading however old, so one that went off the air years ago
would otherwise still appear with a figure. The key says how many are reporting and how many are
silent. Silent stations don't correct the model either.

The readings are measured by the stations' operators and gathered by the Lowell GIRO network;
the server fetches the latest from each station every ten minutes, from KC2G's propagation
site. They are also what corrects the [MUF map](#muf-map) and the [forecast](#forecast).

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
- **With the Aurora layer on:** the forecast chance of aurora where you are pointing, if any.
- **With the MUF map, Absorption or Ionosondes on:** the MUF there, how high absorption reaches
  there, and the nearest ionosonde's latest reading.
- **With Propagation on Forecast:** the chance of a usable signal there on the band forecast,
  in figures and in words (*20m FT8 85%, likely*).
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
- **Band:** with **PSK Reporter** ticked in the **Show** menu, the first list under it chooses *All bands* or one band. It lists your
  bands (every common band if you haven't chosen yours), and any other band there are reports on. With *All bands*, each station is drawn once, at its latest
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
| **Forecast** | Where one band should reach from your station, from the built-in model, with live reports set against it |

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

### Forecast

**Forecast** shades the map by the chance of a **usable signal** from your station on one band:
the stronger the blue, the more days of the month the band should get through to there. It needs
your grid square to be set. Beside it, choose:

- the **band** (160 m to 6 m);
- the **kind of signal**: **SSB**, **CW** or **FT8**. FT8 gets through on much weaker signals,
  so the same band reaches further;
- **when**: **Now**, or 1, 2, 3, 6 or 12 hours ahead.

It comes from the program's own propagation model. For each place it works out the MUF and the
signal a 100 W station with simple antennas would put there, from:

- the ITU's monthly maps of the ionosphere (the CCIR maps of foF2 and M(3000)F2 behind ITU-R
  P.1239, which VOACAP uses too), for this month and NOAA's predicted sunspot number;
- the latest **ionosonde** readings, which pull the maps towards what is being measured now
  (more for now, less for hours ahead);
- the hops the path needs, and absorption where the signal passes through the sunlit D layer;
- the short lift on the low bands at **sunrise and sunset** at either end of a dark path (see
  [Greyline windows](03-new-qso.md#the-path-forecast));
- the **radio noise where you are heard**, from the ITU's maps of noise (ITU-R P.372): noise
  from thunderstorms for that place, season and time of day, as well as the noise of a quiet
  country location and from space. Storm noise is what makes 160 m to 40 m hard at night,
  above all in the tropics and in summer, so the same band can reach a quiet place well and a
  noisy one poorly.

It is a guide to **which bands, when, and roughly how well**, not to signal strengths to the
decibel. For more detailed predictions, choose **More detail: VOACAP Online** in the key.

#### Against live reports

With **Now** chosen, the forecast is checked against what is actually being heard. Every report
in the last 30 minutes on the band that links a station within 1,000 km of you with one further
away is drawn at the far end:

- a **filled dot** where the forecast had the band open (50% or more);
- a **hollow ring with a cross** where it was heard although the forecast had it closed.

They come from every report the server has: DX cluster spots, your WSJT-X decodes, and PSK
Reporter's worldwide feed if it is on. **Point at one** to see who heard whom, the signal report,
how long ago, where the report came from, and the forecast there. **Right-click** it for the
[station menu](#the-station-menu-and-the-propagation-card). Switch the marks off with **Reports
vs forecast** under **Layers** in the **Show** menu; they are drawn only with the forecast for
**Now**, whatever the **Plot** ticks say.

The key counts them: *12 of 15 heard where forecast open (80%)*. Many crosses mean the band is
better than the model says; few reports where the map is strongly shaded may mean it is worse,
or just that nobody near you is on. With the PSK Reporter worldwide feed on (see
[Live reports](#live-reports)), there are far more reports to check against.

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

Clicking a spot, a logged station or a PSK Reporter station does nothing yet. **Right-click**
any of them, diamonds included, for the [station menu](#the-station-menu-and-the-propagation-card).
**Right-click anywhere else on the map**, land or sea, for the same menu for that place: see
[A place with no station](#a-place-with-no-station).

## The station menu and the propagation card

**Right-click a station** anywhere it appears, and a small menu opens. Nothing in it calls the
station, tunes the radio or touches WSJT-X. It works on:

- a point on the map (a spot, a station heard, a logged station, a PSK Reporter station);
- a station card or a row on the [DX Cluster](04-dx-cluster.md) screen;
- a station card or a decode on the [WSJT-X](06-wsjtx.md) screen.

With the keyboard, <kbd>Tab</kbd> to a card or row and press the menu key (or
<kbd>Shift</kbd>+<kbd>F10</kbd>). Move through the menu with <kbd>↑</kbd> and <kbd>↓</kbd>, choose
with <kbd>Enter</kbd>, and close it with <kbd>Esc</kbd>.

- **Propagation and forecast…** opens the propagation card (below).
- **Copy callsign** puts the callsign on the clipboard.

The **propagation card** floats at the top right over whichever screen is open, so you can keep
looking at the cluster, the decodes or the map while it is open. It shows:

- the station's country, zones, distance and short-path heading, and what it would add;
- the [path forecast](03-new-qso.md#the-path-forecast) now, and the **day chart** for the whole
  UTC day, from the built-in model. In the current hour, a **dot** marks each band someone near
  you was heard on to (or from) near the station in the last 30 minutes, so you can see whether
  the forecast is right today;
- the band and mode slots for its country, and your earlier QSOs with it;
- **Forecast map** for the band it was spotted or heard on: it opens the map with the
  [Forecast](#forecast) on that band, **Now**, checked [against live reports](#against-live-reports).

Choose **×** or press <kbd>Esc</kbd> to close it. Right-click another station to show that one
instead.

### A place with no station

Right-click an empty part of the map, where there is no station, and the menu is for that
place instead, headed with its locator and position (*NM13mm · 33.5°N 83.0°E*):

- **Propagation forecast to here…** opens the propagation card for the place: the short and
  long path from your station, the [path forecast](03-new-qso.md#the-path-forecast) now and the
  **day chart**, with the greyline windows. There is no country, slots or QSOs, as there is no
  station. Use it to see when a path is likely to open before anyone is there: a DXpedition's
  island, say, before it is on the air.
- **Copy locator** puts the place's six-character locator on the clipboard.

On the azimuthal map the place is wherever you click inside the disc.

### Checking the forecast against what is heard

There are two places to compare the forecast with what is actually happening:

- **For one path**, the day chart in the propagation card (or in the operating panel while you
  work a station). The dots in the current hour are bands heard on the path in the last half
  hour. A band forecast closed but marked with a dot is better than the model says.
- **For everywhere from you**, the map's [Forecast](#forecast) with **Now** chosen. Live reports
  are drawn over it, filled where the forecast had the band open and crossed where it didn't,
  and the key counts how many agree.

Both need reports to compare with. Switch on PSK Reporter's worldwide feed (see
[Live reports](#live-reports)) for many more of them.
