<!-- help-for: none -->
# Glossary

Terms used in the Logbook and in this manual.

### ADIF

*Amateur Data Interchange Format.* The standard file format for exchanging logs between
programs and online logbooks. Files usually end `.adi`. See
[Import and export](07-import-export.md).

### API key

A long code that lets a program use a service on your behalf without your password. QRZ.com
gives one for each logbook.

### ATNO

*All Time New One.* A DXCC entity you have never worked. See
[Spot statuses](11-statuses-and-colours.md#spot-statuses).

### Band

A range of frequencies, named by wavelength: `160m`, `20m`, `70cm`.

### Beam heading

The compass direction to point an antenna at a station, from true north. Given for the short
path (SP) and the long path (LP).

**Cluster** (DX cluster)
: A network of servers (nodes) that share spots: reports of stations heard on the air. You
connect to one node by telnet. See [DX cluster](04-dx-cluster.md).

### Confirmed

A QSO the other station has confirmed by paper QSL, LoTW or eQSL.

**Country data** (`cty.dat`, `cty.csv`)
: The Country Files project's list of callsign prefixes and the DXCC entity each belongs to.
See [Country data](04-dx-cluster.md#country-data-ctydat).

### DT

In WSJT-X, how far a signal's timing is from yours, in seconds.

### DXCC entity

A "country" as counted for the ARRL's DXCC award. Some are not countries in the everyday sense
(Alaska, Hawaii, Sardinia), and each has a number (ADIF `DXCC`).

### eQSL

eQSL.cc, an electronic QSL service.

**Grid square** (Maidenhead locator)
: A position written as letters and digits. Two letters are a *field* (`RE`, 20° by 10°); with
two digits a *square* (`RE68`, 2° by 1°); with two more letters a *subsquare* (`RE68hs`,
5 by 2.5 minutes of arc, a few kilometres across).

### Greyline

The band of twilight between day and night, along which HF signals often travel unusually
well.

### LoTW

*Logbook of The World*, the ARRL's confirmation service, accepted for DXCC.

### LP, SP

*Long path* and *short path*: the two ways round the Earth to a station. The short path is
the usual one; the long path goes the other way, the long way round.

### Mercator

The map projection the world map uses. Directions are true locally, but areas are stretched
towards the poles, so Greenland looks as large as Africa.

### Mode group

CW, phone or digital, as DXCC counts modes. See
[Mode groups](11-statuses-and-colours.md#mode-groups).

### Needed

A spot or decode that would be an ATNO, a new band or a new mode.

### Node

One server in the DX cluster network.

### PSK Reporter

pskreporter.info, by Philip Gladstone: a collection of reports from receiving stations of
every digital-mode station they decode. See [PSK Reporter](05-map.md#psk-reporter).

### QRZ.com

A website of callsign details and online logbooks. See [QRZ.com](09-qrz.md).

### QSL

Confirmation of a QSO, originally a postcard.

### QSO

A contact between two stations.

### RST

A signal report: readability, strength and (for CW) tone, such as `59` or `599`. Digital modes
use a signal-to-noise ratio in dB, such as `-10`.

### Shack Server

The background program that holds the log and the connections to the cluster, WSJT-X and
QRZ.com. See [How the pieces fit together](01-getting-started.md#how-the-pieces-fit-together).

### SNR

Signal-to-noise ratio, in dB.

### Spot

A report on the DX cluster that a station was heard, with its frequency and a comment.

### SSID

A number after a callsign, such as `-2`, to tell apart several logins from one station.

### Submode

A variety of a mode, such as `USB` for SSB, or `FT4` for MFSK.

### UTC

Coordinated Universal Time, the time used in all logs. New Zealand is UTC+12, or UTC+13 in
summer.

### WAE

*Worked All Europe*, an award with a few areas of its own (such as Sicily) that aren't DXCC
entities.

### WS

DG2YCB's digital mode suite, formerly WSJT-X Improved. It speaks the WSJT-X protocol, so
everything said about WSJT-X here applies to it.

### WSJT-X

The program for FT8, FT4 and the other weak-signal modes, by K1JT and others. See
[WSJT-X and WS](06-wsjtx.md).
