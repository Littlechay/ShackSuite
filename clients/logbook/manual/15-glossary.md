<!-- help-for: none -->
# Glossary

Terms used in the Logbook and in this manual.

### A index

A day's measure of disturbance in the Earth's magnetic field, from 0 upwards, worked out from
the K index. Under about 10 is quiet; 30 or more is a disturbed day, hard on high-latitude paths.
See [Sun and band conditions](03-new-qso.md#sun-and-band-conditions).

### ADIF

*Amateur Data Interchange Format.* The standard file format for exchanging logs between
programs and online logbooks. Files usually end `.adi`. See
[Import and export](08-import-export.md).

### Antipode

The point on the exact opposite side of the world from your station. Every great circle from you
passes through it, so signals there are focused and can arrive from any direction. See
[Near your antipode](18-propagation-guide.md#near-your-antipode).

### API key

A long code that lets a program use a service on your behalf without your password. QRZ.com
gives one for each logbook.

### ATNO

*All Time New One.* A DXCC entity you have never worked. Shown as the *New country* tier. See
[Station tiers](12-statuses-and-colours.md#station-tiers).

### Award

A certificate for working a set of places or stations: every country (DXCC), zone (WAZ), US
state (WAS) and so on. The Logbook checks spots and decodes against the standard ones; see
[The awards](12-statuses-and-colours.md#the-awards).

### Band

A range of frequencies, named by wavelength: `160m`, `20m`, `70cm`.

### Beam heading

The compass direction to point an antenna at a station, from true north. Given for the short
path (SP) and the long path (LP).

### CAT

*Computer Aided Transceiver*: a radio's control port, through which a computer reads and sets
its frequency and mode and keys it. See [The radio](07-radio.md).

### Cluster (DX cluster)

A network of servers (nodes) that share spots: reports of stations heard on the air. You
connect to one node by telnet. See [DX cluster](04-dx-cluster.md).

### Confirmed

A QSO the other station has confirmed, by a source you count: LoTW and paper QSL cards to start
with, and eQSL or QRZ Logbook if you tick them under [Settings, Awards](09-settings.md#awards).

### Country data (`cty.dat`, `cty.csv`)

The Country Files project's list of callsign prefixes and the DXCC entity each belongs to.
See [Country data](04-dx-cluster.md#country-data-ctydat).

### D-RAP

NOAA's *D-Region Absorption Prediction*: a world map of the highest frequency losing 1 dB to
absorption in the ionosphere's lowest (D) layer. It rises over the sunlit side during a solar
flare and over the poles during a proton event. Shown by the map's
[Absorption](05-map.md#absorption) layer.

### DT

In WSJT-X, how far a signal's timing is from yours, in seconds.

### DXCC entity

A "country" as counted for the ARRL's DXCC award. Some are not countries in the everyday sense
(Alaska, Hawaii, Sardinia), and each has a number (ADIF `DXCC`).

### eQSL

eQSL.cc, an electronic QSL service.

### foF2

The highest frequency the ionosphere's F2 layer reflects straight back down, in MHz: its
*critical frequency*. Oblique paths work well above it; the MUF for a 3000 km hop is about three
times foF2. Measured by ionosondes.

### Grid square (Maidenhead locator)

A position written as letters and digits. Two letters are a *field* (`RE`, 20° by 10°); with
two digits a *square* (`RE68`, 2° by 1°); with two more letters a *subsquare* (`RE68hs`,
5 by 2.5 minutes of arc, a few kilometres across).

### Greyline

The band of twilight between day and night, along which HF signals often travel unusually
well.

### Greyline window

A spell of minutes to an hour at sunrise or sunset at one end of a dark path when the low bands
come up by several dB. The path forecast lists them; see
[The path forecast](03-new-qso.md#the-path-forecast).

### Ionosonde

A radar that sounds the ionosphere straight up, sweeping through the HF spectrum every few
minutes, to measure foF2 and the height of the layers. Shown on the map's
[Ionosondes](05-map.md#ionosondes) layer.

### IOTA

*Islands On The Air.* An award for island groups, each with a reference such as `OC-036`.

### K index

How disturbed the Earth's magnetic field has been over the last three hours, from 0 (quiet) to 9.
5 or more is a geomagnetic storm.

### LoTW

*Logbook of The World*, the ARRL's confirmation service, accepted for DXCC. Uploads are signed
with [TQSL](#tqsl). See [Logbook of the World](16-awards-and-lotw.md#logbook-of-the-world).

### LP, SP

*Long path* and *short path*: the two ways round the Earth to a station. The short path is
the usual one; the long path goes the other way, the long way round.

### LUF

*Lowest usable frequency.* Below it, absorption and noise leave too weak a signal for the mode
being used. It rises with the sun and falls at night.

### Hamlib, rigctld

Hamlib is the free library that controls several hundred radio models; rigctld is its small
program that holds a radio's port and lets several programs share it. See
[How it works](07-radio.md#how-it-works).

### Mercator

The map projection the world map uses. Directions are true locally, but areas are stretched
towards the poles, so Greenland looks as large as Africa.

### Mode group

CW, phone or digital, as DXCC counts modes. See
[Mode groups](12-statuses-and-colours.md#mode-groups).

### MUF

*Maximum usable frequency.* The highest frequency that will travel a given path by the
ionosphere; above it, signals go out into space. MUF(3000) is the MUF for a 3000 km hop. It
changes through the day and from day to day; the forecasts use the monthly median.

### Needed

A spot or decode in one of the four needed tiers: a new country, an unconfirmed country, a
country new on this band or mode, or something new for another award. See
[Station tiers](12-statuses-and-colours.md#station-tiers).

### Node

One server in the DX cluster network.

### NVIS

Near Vertical Incidence Skywave: signals sent almost straight up and returned by the F2 layer,
covering the 0–500 km that ground wave and ordinary skip miss. It needs a band below the
ionosonde's **foF2** and a low antenna. See
[Ionosondes: what is being measured now](18-propagation-guide.md#ionosondes-what-is-being-measured-now).

### Operating panel

The optional strip with the time, the radio, a compact log form and the station checked against
your log, which stays in view whichever screen is open. See
[The operating panel](03-new-qso.md#the-operating-panel).

### POTA

*Parks On The Air.* Operating from (activating) or working parks, each with a reference such
as `K-1234` or `ZL-0123`.

### PTT

*Push to talk*: keying the transmitter. See [Push to talk](07-radio.md#push-to-talk).

### PSK Reporter

pskreporter.info, by Philip Gladstone: a collection of reports from receiving stations of
every digital-mode station they decode. See [PSK Reporter](05-map.md#psk-reporter).

### QRZ.com

A website of callsign details and online logbooks. See [QRZ.com](10-qrz.md).

### QSL

Confirmation of a QSO, originally a postcard.

### QSO

A contact between two stations.

### R12 (smoothed sunspot number)

The sunspot number averaged over 12 months. The ionosphere's monthly behaviour follows it more
closely than any day's count, so propagation models such as VOACAP's, and the built-in forecast,
use it; NOAA predicts it month by month.

### RST

A signal report: readability, strength and (for CW) tone, such as `59` or `599`. Digital modes
use a signal-to-noise ratio in dB, such as `-10`.

### Shack Server

The background program that holds the log and the connections to the cluster, WSJT-X and
QRZ.com. See [How the pieces fit together](01-getting-started.md#how-the-pieces-fit-together).

### SOTA

*Summits On The Air.* Operating from or working summits, each with a reference such as
`W6/CT-001`.

### SFI (solar flux)

The sun's radio output at 10.7 cm (2,800 MHz), in solar flux units. It tracks how much the sun
ionises the upper atmosphere: higher SFI opens the higher HF bands. Around 65 at the bottom of a
solar cycle, 150 to 250 near its top.

### SNR

Signal-to-noise ratio, in dB.

### Slot

A DXCC entity on one band, or in one mode group. *New band or mode* is a new slot. The station
check shows an entity's slots as a grid of bands and mode groups.

### Skimmer (RBN)

A receiver that decodes CW and RTTY by itself and spots every station it hears to the
Reverse Beacon Network, and so to many DX clusters. Its spots have `-#` after the spotter's
callsign. Skimmers sometimes mishear callsigns; see
[Possibly misread callsigns](04-dx-cluster.md#possibly-misread-callsigns).

### Sporadic E

Dense patches in the E layer, mostly in late spring and summer, that reflect 10 m, 6 m and
sometimes 2 m over 1,000 to 2,300 km. Unpredictable, so not in the forecast. See
[What the model doesn't cover](18-propagation-guide.md#what-the-model-doesnt-cover).

### SSN (sunspot number)

How many sunspots there are, counted in a standard way. It rises and falls over the roughly
11-year solar cycle, with SFI.

### Spot

A report on the DX cluster that a station was heard, with its frequency and a comment.

### S-meter, S units

A receiver's signal-strength scale: S1 to S9 in steps of about 6 dB, then decibels above S9,
such as *S9+20*.

### SSID

A number after a callsign, such as `-2`, to tell apart several logins from one station.

### Submode

A variety of a mode, such as `USB` for SSB, or `FT4` for MFSK.

### TEP

Trans-equatorial propagation: single hops of 4,000 to 9,000 km across the magnetic equator, on
10 m, 6 m and sometimes 2 m, in the afternoon and evening, best near the equinoxes. See
[The magnetic equator and TEP](18-propagation-guide.md#the-magnetic-equator-and-tep).

### Tier

What a spotted or heard station would add to your log, summed up in one of seven steps from
*New country* to *Confirmed*, and shown as a coloured bar and a word. See
[Station tiers](12-statuses-and-colours.md#station-tiers).

### TQSL

*TrustedQSL*, ARRL's program that signs QSOs with your callsign certificate before they go to
[LoTW](#lotw). The Logbook runs it to upload. A **Station Location** in TQSL says where you
operated from and which certificate signs.

### UTC

Coordinated Universal Time, the time used in all logs. New Zealand is UTC+12, or UTC+13 in
summer.

### VFO

*Variable-frequency oscillator*: one of a radio's tuning dials. Many radios have two, A and B.

### WAE

*Worked All Europe*, an award with a few areas of its own (such as Sicily) that aren't DXCC
entities. A QSO with one counts for the DXCC entity it is part of (Sicily for Italy).

### WAS

*Worked All States.* An award for working all 50 US states.

### Watch list

Stations you want to hear about: their spots and decodes are tagged ★ and can sound an alert.
See [Watch list](09-settings.md#watch-list).

### WAZ

*Worked All Zones.* An award for working all 40 CQ zones.

### WPX

The CQ *Worked All Prefixes* award and contest, which count callsign prefixes: `WB8` for
`WB8IMY`, `PA0` for `PA/N8BJQ`.

### WS

DG2YCB's digital mode suite, formerly WSJT-X Improved. It speaks the WSJT-X protocol, so
everything said about WSJT-X here applies to it.

### WSJT-X

The program for FT8, FT4 and the other weak-signal modes, by K1JT and others. See
[WSJT-X and WS](06-wsjtx.md).
