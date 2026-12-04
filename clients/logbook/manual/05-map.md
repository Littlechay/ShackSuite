<!-- help-for: map -->
# The world map

The **Map** tab draws the world in the Mercator projection, centred on your own longitude, with
the day and night, and plots DX cluster spots, stations WSJT-X has heard, the stations in
your log, and the stations that have reported hearing you to PSK Reporter. Point at anything for its locator, distance and beam heading.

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
| Go back to the default centre | **Re-centre** | <kbd>Home</kbd> |

On a touch screen or trackpad, pinch to zoom. Dragging sideways turns the globe, so any longitude
can be put in the middle: a Pacific-centred view is as easy as a European one. The zoom runs
from the whole world (1×) to 12×; zooming keeps the place under the pointer where it is.

**Centre** in the toolbar shows the longitude at the middle of the map.

### Choosing where the map opens

- **Make default** opens the map centred where it is now, from now on.
- **Re-centre** (or <kbd>Home</kbd>) goes back to that default, and is greyed out while you are
  already there.
- **Settings, Map** switches between your station's longitude and a fixed longitude typed in.
  See [Map settings](09-settings.md#map).

Making a default doesn't save the zoom: the map always opens showing the whole world.

## What is plotted

The four buttons with shapes choose what is plotted. Any combination can be on, and each shows
how many it is plotting, such as *Cluster spots (42)*.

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

A station is placed at its **locator** when one is known: from the spot, the WSJT-X message, the
log, or a QRZ.com lookup. Otherwise it is placed in the **middle of its country**, if
[country data](04-dx-cluster.md#country-data-ctydat) is loaded, and drawn with a **dashed ring**
round it so you can tell its position is only approximate. Stations that can be placed neither
way are counted at the bottom of the key, as *… not placed*.

### Reading the marks

The marks are designed to be told apart without relying on colour. See also
[Colours and accessibility](12-statuses-and-colours.md#colours-and-accessibility).

- **Shape** tells you the source: circle, diamond, square or triangle.
- **Size** tells you how much you need a spot or heard station: largest for a **new entity, band
  or mode**, then **new call**, smallest for **worked** or confirmed.
- **Fill** tells you about a logged station: **solid** if a QSO with it is confirmed, **hollow**
  if not.
- **PSK Reporter triangles** are all one colour, and sized by how strongly you were heard:
  largest for 0 dB or better, then down to -12 dB, smallest below that.
- **A dashed ring** means the station is placed by country only.
- **Colour** repeats the same information: one colour for needed, one for a new call and a quiet
  one for worked; and for the log, one for confirmed and another for unconfirmed.
- Every mark sits on a ring of the background colour, so marks stay distinct where they overlap.
- **A ring in the highlight colour** picks out a station calling you (pulsing) or the station
  you are working (with a bold path). See
  [The station you are working](#the-station-you-are-working-and-stations-calling-you).

The **key** in the corner lists only what is on the map at the moment.

Callsigns are written beside the marks. When there are many marks, the less important ones lose
their labels until you zoom in past about 2.5×, so the needed ones stay readable.

## Layers

The plain buttons in the toolbar switch the map's layers on and off.

| Layer | Shows |
|---|---|
| **Greyline** | Night, in four steps of darkness (below the horizon, and below civil, nautical and astronomical twilight), and the day/night line. It moves with the sun and is redrawn every minute. With the layer off, the sun's position is still given in the readout |
| **Grid squares** | Maidenhead fields (`IO`, `RE` and so on). Zoom in and the squares (`IO91`) are drawn too |
| **Distance rings** | Circles 2,500, 5,000, 10,000 and 15,000 km from your station, drawn as true great circles (so they look stretched in Mercator) |
| **Paths** | Great-circle paths from your station to each spot and heard station. Needed stations are drawn more strongly |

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
- **Over anywhere else:** the 6-character locator and the latitude and longitude.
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
- turn on the **PSK Reporter** source on the map, and choose **Switch it on** in the yellow
  band that appears.

It follows your **station callsign** from Settings, exactly as it is (so `ZL2ABC/P` and
`ZL2ABC` are different). Change the callsign and it follows the new one.

### Reading it

- **You need to be transmitting.** Reports come from other stations decoding you, usually
  within a few minutes of a transmission, as their programs upload in batches.
- **Band:** the list beside the source buttons chooses *All bands* or one band. It lists the
  bands there are reports on. With *All bands*, each station is drawn once, at its latest
  report, and the readout lists any other bands it heard you on.
- **Time:** the second list shows the *last 15 min*, *30 min*, *1 h* or *2 h*. The server keeps
  two hours of reports; older ones drop off.
- **Size:** larger triangles are stronger signals (see [Reading the marks](#reading-the-marks)).
- **Paths:** with the Paths layer on, a great-circle path is drawn to each station, stronger for
  strong signals. Together with the greyline this shows which paths are open.

A count beside the source shows how many stations are plotted. Your band and time choices are
remembered on this computer.

### Where the data comes from

The reports come live from the feed at mqtt.pskreporter.info, run by Tom Fanning, M0LTE, from
PSK Reporter by Philip Gladstone; the key credits both while the source is shown. The feed
is free, volunteer-run and without guarantee. The server keeps one connection to it and asks
only for reports of your callsign, as its operators request. Nothing about your log is sent.

If the feed can't be reached, a yellow band says so and the server tries again by itself,
waiting a little longer each time (up to two minutes).

## The station you are working, and stations calling you

The map follows what WSJT-X (or WS) is doing, whichever sources are switched on:

- **While you work a station** (it is WSJT-X's *DX Call*), a **bold path** is drawn from you to
  it, its dashes moving towards the station, with a ring round the station and its callsign in
  bold. A box at the top left says *Working K1ABC* with the short-path distance and beam
  heading. The path is drawn even with the Paths layer off. It goes when WSJT-X's DX Call is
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
