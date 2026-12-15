<!-- help-for: help -->
# Getting started

Shack Suite is a set of amateur radio programs that share one log and one set of station
settings. The Logbook, described in this manual, is the first of them. It keeps your log,
looks callsigns up on QRZ.com, shows DX cluster spots and WSJT-X decodes, plots stations on a
world map, and imports and exports ADIF.

This manual is both a guide and a reference. Read this chapter first; after that, dip into the
chapter for whatever you are doing. Press <kbd>F1</kbd> on any screen to open the chapter about
that screen.

## How the pieces fit together

Two programs work together:

- **The Shack Server** runs in the background. It is the only program that touches the database
  (your log) and the outside world: the DX cluster, WSJT-X, the radio, QRZ.com, LoTW and PSK
  Reporter. Installed as part of **Shack Suite**, it starts when the Logbook opens and stops when
  the Logbook closes. Run on its own, it keeps running until you stop it.
- **The Logbook** is the window you use. It asks the server for everything it shows and sends
  everything you do to the server.

Because of this split, several programs (and later, several computers) can share one log. A QSO
logged by WSJT-X appears in the Logbook's log within a second, and a spot that arrives from the
cluster appears in the DX Cluster tab and on the map at the same moment.

For now the server only accepts connections from the same computer. Networked and
multi-operator use come later.

## Installing

Download from the project's Releases page on GitHub (github.com/littlechay/rustlogger):

| Download | What it is |
|---|---|
| **Shack Suite** (`ShackSuite_…`) | The Shack Server and the Logbook together. Most people want this |
| **Shack Suite Logbook** (`ShackSuite-Logbook_…`) | The Logbook on its own, for a server run separately |
| **Shack Suite Server** (`ShackSuite-Server_…`) | The server on its own, for a computer without a screen |

Install Shack Suite or the Logbook on its own, not both. On Windows run the `-setup.exe`; the
installers aren't signed yet, so if Windows says *Windows protected your PC*, choose **More info**
and **Run anyway**. On a Mac, the first time, right-click the app in Applications and choose
**Open**. On Linux use the `.deb`, `.rpm` or `.AppImage`.

Your log lives in your own data folder, not where the program is installed, so updating or
removing the program leaves it alone (see [Where your data is](13-data-and-privacy.md#where-your-data-is)).

Radio control needs [Hamlib](https://hamlib.github.io), which isn't included. On Windows the
Logbook can install it for you from the radio settings (see
[Choosing Hamlib](07-radio.md#choosing-hamlib)).

## First run

1. **Start the Shack Server.** With **Shack Suite** there's nothing to do: opening the Logbook
   starts it. Otherwise run `shack-server` (from the server download), or, when working on the
   program itself, `cargo run -p shack-server` in the project folder. It creates its database the
   first time (see [Data, files and privacy](13-data-and-privacy.md)).
2. **Start the Logbook.** The coloured dot at the top right turns green and reads
   *Server* followed by its version once the Logbook has found the server. If it reads
   *Server not reachable*, see [Troubleshooting](14-troubleshooting.md#the-server-is-not-reachable).
3. **Enter your station details.** Open **Settings** and fill in at least your callsign and
   your grid square. The grid square puts you on the map and is used for distances and beam
   headings. See [Settings](09-settings.md#station).
4. **Load country data.** On the **DX Cluster** tab, load Big CTY (`cty.dat` or `cty.csv` from
   country-files.com). Without it there are no country names and no ATNO marks. See
   [Country data](04-dx-cluster.md#country-data-ctydat).
5. **Optional: set up QRZ.com** for callsign lookups and logbook upload. See
   [QRZ.com](10-qrz.md).
6. **Optional: connect WSJT-X or WS** so FT8 and FT4 contacts are logged automatically. See
   [WSJT-X and WS](06-wsjtx.md#setting-up).
7. **Optional: connect the radio** so the Logbook knows the frequency and mode, can tune to
   spots, and can key the transmitter. See [The radio](07-radio.md#setting-up).
8. **Optional: switch on PSK Reporter** to see on the map who is hearing you. See
   [PSK Reporter](05-map.md#psk-reporter).
9. **Optional: bring in your existing log** from another program as an ADIF file. See
   [Import and export](08-import-export.md).

## The window

![The Logbook window: the tabs across the top, the transmit strip below them, the Awards screen, and the operating panel on the right](images/awards.png)

### The top bar

From left to right:

- **Shack Suite Logbook**, the program's name.
- **The tabs**: Log, New QSO, DX Cluster, Map, Awards, WSJT-X, Radio, Import / Export,
  Settings and Help. Click one to change screen, or press <kbd>Ctrl</kbd>+<kbd>1</kbd> to
  <kbd>Ctrl</kbd>+<kbd>9</kbd> for the first nine. When they don't all fit, the last ones go into
  **More** at the end of the row, and come back as the window widens. The screen you are on is
  always in the row.
- **The radio**, once rig control is set up: its frequency and mode, and **TX** while
  transmitting. Click it to go to the Radio tab.
- **Your callsign**, once it has been set in Settings.
- **The UTC clock**, showing date and time in UTC. Everything in the log is in UTC.
- **The server status**: a green dot and *Server* with its version when connected; *Connecting…*
  while it is looking; a red dot and *Server not reachable* when it cannot be found. Point at it
  to see the server's address or the error.

### Small screens and sharing the screen

The Logbook fits itself to the size of its window, so it works on a laptop beside WSJT-X as well
as full screen on a big monitor. Snap it to half the screen (<kbd>Win</kbd>+<kbd>←</kbd> or
<kbd>→</kbd> on Windows), or drag its edge, and it changes shape as it goes:

| Window | What changes |
|---|---|
| 1100 pixels wide and over | Everything shows in the top bar |
| 760 to 1100 | The program's name, your callsign and the date go, and the tabs get shorter names (*QSO*, *Cluster*, *Import*) |
| 520 to 760 (half of a laptop screen) | The clock goes from the top bar (the operating panel has it). The DX Cluster's mode and band chips, and the map's shading and propagation controls, fold into one button each. The transmit strip drops the message being sent |
| Under 520 | The **companion strip**: a narrow window for beside WSJT-X. A row of buttons (QSO, Spots, Map, WSJT-X, Log, More) changes what it shows; **QSO** is the operating panel, filling the strip |
| Under 300 high, 520 or more wide | The **log bar**: a short window, for along the bottom of the screen under WSJT-X. It is the log form in one row, the radio beside it and, on a wide screen, the station against your log |

The shape changes a little past each width when the window grows, so a window left at one of
these widths doesn't flick between two layouts. **Stop TX** stays in view at every size.

**Settings, Layout and appearance** can dock the window as a side strip or a log bar for you,
kept on top of WSJT-X, and put it back afterwards; it also has the size of the controls and the
text, and layout profiles that keep whole setups (*Home shack*, *Portable*) under a name. See
[Layout and appearance](09-settings.md#layout-and-appearance).

### Screens in windows of their own

The **Map**, **DX Cluster** and **WSJT-X** screens each have a button at the top right (a square
with an arrow) that opens that screen in a window of its own, to put on a second screen or beside
the Logbook. Click it again to bring that window to the front. The window shows just that screen,
with the radio, the UTC time and the transmit strip, and keeps itself up to date from the server
as the main window does. Double-clicking a spot or card there starts the QSO in the main window's
log form. Alerts sound from the main window only, so you don't hear them twice.

### The transmit strip

A slim strip under the top bar, on every screen, shows what the transmitter is doing. It is
always there and always the same height, so nothing on the screen moves when you start or stop
transmitting. From the left:

- **The state**: **TX** in a filled block while transmitting (with how long, when the radio is
  connected), **Tx enabled** in an outline when WSJT-X will transmit next period, and
  *Decoding*, *Idle* or *RX* in plain text otherwise. With nothing linked it says so.
- **The dial frequency and mode** from WSJT-X, or the radio's when WSJT-X isn't connected.
- **The station you are working** in WSJT-X, with its grid, and **Log…**, which puts it in the
  log form for logging by hand.
- **The message being sent.**
- **Stop TX** and **After this one** at the right, while WSJT-X is transmitting or has Tx enabled.
  See [Stopping a transmission](06-wsjtx.md#stopping-a-transmission).

### Messages

Short messages appear in a small card at the top right, floating over the screen so nothing
moves: for example *Logged VK2ABC (20m FT8) from WSJT-X* when WSJT-X logs a contact. They
disappear by themselves after a few seconds, or click **×** to close one sooner. Messages
reporting a problem are marked ✕ in the error colour and stay a little longer.

If the server cannot be reached, a red band under the top bar says so on every screen until it
comes back. The Logbook checks again every five seconds, so starting the server is enough; there
is nothing to reconnect.

## The screens at a glance

| Tab | What it is for | Chapter |
|---|---|---|
| **Log** | Look after the log: views, filters, confirmations, cards and LoTW, changes to many QSOs at once | [The log](02-log.md) |
| **New QSO** | Log a contact by hand, with QRZ lookups | [New QSO and lookups](03-new-qso.md) |
| **DX Cluster** | Connect to a cluster node and hunt spots | [DX cluster](04-dx-cluster.md) |
| **Map** | World map of spots, decodes, logged stations and who hears you | [The world map](05-map.md) |
| **Awards** | Progress towards DXCC, WAZ, WAS, WPX, IOTA, POTA and more | [Awards and LoTW](16-awards-and-lotw.md) |
| **WSJT-X** | What WSJT-X or WS is doing, its decodes, and calling stations | [WSJT-X and WS](06-wsjtx.md) |
| **Radio** | The radio's frequency, mode and meters; tuning; push to talk | [The radio](07-radio.md) |
| **Import / Export** | Bring ADIF files in, and export the log | [Import and export](08-import-export.md) |
| **Settings** | Server, station, QRZ.com, LoTW, appearance and map | [Settings](09-settings.md) |
| **Help** | This manual | [Using this manual](#using-this-manual) |

## Using this manual

The **Help** tab shows the manual. Press <kbd>F1</kbd> anywhere to open the chapter for the
screen you are on, and <kbd>F1</kbd> again to go back to where you were.

![Help: the chapters and their sections on the left, the chapter on the right](images/help.png)

- The **contents** down the left lists every chapter. The chapter you are reading is expanded
  to show its sections; click any of them to go there.
- **Search** at the top of the contents finds every section that contains all the words you
  type, with the matching words highlighted. Press <kbd>/</kbd> to jump to the search box, and
  <kbd>Esc</kbd> to clear it.
- Links between chapters work like a web page. **Back** (or <kbd>Alt</kbd>+<kbd>←</kbd>)
  returns to where you were.
- Keys are shown like this: <kbd>Shift</kbd>+<kbd>↑</kbd>. All the keys and mouse actions are
  collected in [Keyboard and mouse](11-keyboard-and-mouse.md).

The same chapters are plain text files in the project's `clients/logbook/manual` folder, so the
manual can also be read on GitHub or in any text editor.
