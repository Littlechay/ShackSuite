<!-- help-for: cluster -->
# DX cluster

The **DX Cluster** tab connects to a DX cluster node, shows the spots as they arrive, and marks
each one with what it means for your log: a new country, a new band, or a station you've already
worked.

The connection is held by the Shack Server, not by this window. It stays up when you switch tabs
or close the Logbook, and every program in the suite sees the same spots.

![The DX Cluster tab connected to a node, with spots marked new country, new band or mode, new call or confirmed](images/cluster.png)

## Connecting to a node

1. Choose **Node settings** to open the settings (they open by themselves the first time).
2. Fill in the node, then choose **Save**:

   | Setting | Notes |
   |---|---|
   | **Node** | A list of busy, well-known nodes. Choosing one fills in the host and port for you. Choose *Another node* to type an address yourself |
   | **Node host** | The node's address, such as `dxc.example.org` |
   | **Port** | The node's telnet port; 7300 is common, and 23 or 8000 are also seen |
   | **Log in as** | The callsign to log in with. Leave it empty to use your station callsign. Add an SSID such as `-2` if you are also logged in from another program |
   | **Keep spots for (hours)** | How long the server keeps spots: 1 to 168 hours, 24 by default |
   | **Commands to send after logging in** | One per line, sent each time the connection is made. For example `set/name Chris`, or a node's filter commands |
   | **Connect automatically when the Shack Server starts** | Reconnects without you doing anything after a restart |

3. Choose **Connect**. The status beside the title reads *Connecting to …*, then
   *Connected to … as …*.

Every node passes its spots on to the others, so whichever you choose you see the world's spots.
If one goes quiet or is unreachable, pick another from the list. The nodes listed are:

| Node | Address | Notes |
|---|---|---|
| VE7CC | `ve7cc.net`, port 23 | Canada, CC Cluster, with skimmer spots |
| W3LPL | `dxc.w3lpl.net`, port 7373 | USA, AR-Cluster, with skimmer spots |
| NC7J | `dxc.nc7j.com`, port 7300 | USA, AR-Cluster |
| WA9PIE-2 | `dxc.wa9pie.net`, port 8000 | USA, AR-Cluster, high volume |
| S50CLX | `s50clx.infrax.si`, port 41112 | Slovenia, DX Spider, with skimmer spots |
| 9M2PJU-2 | `9m2pju.hamradio.my`, port 7300 | Malaysia, DX Spider |

Changes to the settings apply the next time you connect. **Disconnect** closes the connection
and stops the server trying.

### If the connection drops

If the node closes the connection or can't be reached, the server tries again after 5 seconds,
then 10, 20, 40, and every minute after that, until it is back or you choose **Disconnect**.
Meanwhile the status reads *Reconnecting…*. A quiet connection is checked every five minutes so
that one which has silently died is noticed.

When the node replays recent spots after a reconnect, spots already stored are not shown twice.

### Connected, but no spots arrive

If the status says *Connected* and the node console shows the node's prompt but no lines
beginning `DX de`, the node is not sending you spots. Nodes remember settings against your
callsign, so one made in another program, or long ago, still applies. In the node console try:

- `set/dx` to turn spot announcements back on;
- `sh/filter` to see any spot filters you have set, and `clear/spots all` to remove them.

If spots then appear, add `set/dx` to **Commands to send after logging in** so it is sent every
time. If they still don't, try another node from the list.

## The spot list

The newest spot is at the top. The columns are:

| Column | Meaning |
|---|---|
| **UTC** | The time on the spot, `HH:MM` |
| **DX** | The spotted station |
| **Country** | Its DXCC entity, once [country data](#country-data-ctydat) is loaded. Long official names are shortened (*Germany* for *Fed. Rep. of Germany*, *USA*); point at one for the full name |
| **Freq (kHz)** | The frequency spotted |
| **Band** | Worked out from the frequency |
| **Mode** | Read from the comment (CW, FT8, USB and so on) or from the FT8/FT4 calling frequencies. Often empty: the Logbook doesn't guess |
| **Spotter** | Who spotted it |
| **Comment** | The spotter's comment |
| **Status** | What the station would add to your log: its tier, and tags for each award it is new for. See [Station tiers](12-statuses-and-colours.md#station-tiers) |
| *(Tune, Log)* | **Tune** puts the radio on the spot (shown only while the radio is connected; see [Tuning](07-radio.md#tuning)). For an FT8 or FT4 spot while WSJT-X is connected, a button named after it (such as **WS**) sets WSJT-X up to work the station instead (see [Setting WSJT-X up from a spot](06-wsjtx.md#setting-wsjt-x-up-from-a-spot)). **Log** starts a QSO with the station |

Each row has a coloured bar at the left for its tier, and rows that are **needed** (a new or
unconfirmed country, a new band or mode, or something new for another award) are tinted as
well. The tier and each need are written out as words, so nothing depends on colour alone.
Hover over the tags to see every need spelled out.

**To tune to a spot**, choose **Tune**: the radio goes to the spot's frequency, in a mode that
suits the spot's mode (USB or LSB for SSB, CW, or the data mode for FT8 and the like).

**To log a spotted station**, double-click the row or choose **Log**. New QSO opens with the
callsign, frequency, band and mode filled in. See
[Arriving from a spot or decode](03-new-qso.md#arriving-from-a-spot-or-decode).

The tiers are worked out afresh against the log each time the list loads, so as soon as you
log a station its other spots change from *New country* to *Worked* (or to *Unconfirmed
country*, until the QSO is confirmed).

Up to 500 spots are kept on screen; older ones drop off the bottom as new ones arrive.

## Busy bands: compact rows and station cards

Two switches at the right of the filters help when there are many spots:

- **Compact rows** shrinks each row to about half its height, so roughly twice as many fit on
  screen, with shorter tier names (*ATNO* for *New country*).
- **Table** and **Stations** switch between the list and **station cards**: one small card per
  station and band, showing the latest spot of it. Each card has the callsign and frequency, the
  country and distance from you, the band, mode and time (and how many spots of it there have
  been), the forecast, and the tier and need tags. Its left edge is coloured by tier, and needed
  cards are tinted.

  The **forecast line** gives the chance that your signal reaches the station now, on the band and
  mode it was spotted in, from the built-in model (see
  [Forecast](05-map.md#forecast)): a short bar and *Forecast 83%*. **● heard** at the end means
  the band has been heard between stations near you and stations near it in the last 30 minutes,
  whatever the forecast says. Point at the line for the figure in words. The line is missing
  when your grid square isn't set, the band is one the model doesn't cover (2 m and up), or the
  station couldn't be placed.

Cards can be sorted by **Most needed** (then by tier, then by how many needs), **Frequency**,
**Furthest away** or **Most recently spotted**. The **Show** filter applies to cards too.

**Click a card** to tune the radio to it (or, with no radio connected, to start a QSO);
**double-click** to start a QSO. **Right-click** a card (or a row in the table) for the
[station menu](05-map.md#the-station-menu-and-the-propagation-card): its propagation card shows
the forecast for the path without tuning the radio. While the pointer is over the cards they **stay where they
are**, so a card doesn't move as you reach for it; new ones are added at the end, and the order
catches up when the pointer leaves.

The choice of view, row size and sort, and the filters (mode and band chips, callsign, time
and **Show**), are remembered on this computer, so they stay set across tabs, restarts and
updates.

Only the list scrolls; the filters above it stay put. Below it, **Key and notes** opens the
colour key, a note on what the colours mean, the country data line and the node console, and
folds them away again to give the list the height. With no country data loaded a warning shows
beside it even when folded.

## Filtering spots

The filters above the list combine: a spot is shown only if it passes all of them.

- **Mode chips** (CW, SSB, FT8, FT4, FT2, RTTY, JS8, PSK31): click to show only those modes;
  click again to turn one off. With none chosen, every mode is shown, including spots whose mode
  isn't known. With any chosen, spots with no known mode are hidden.
- **Band chips** (160m to 70cm): the same, for bands.

  On a narrow screen, such as half of a laptop screen or the companion strip, the mode and band
  chips fold into one button, **Filters**, which says how many of each are chosen (*Filters ·
  3 modes · 6 bands*). Click it for the chips. The spotter and comment columns are left out of
  the table there, so the rest fits.
- **Callsign**: a callsign or pattern. Without wildcards it matches the start, so `VP8` finds
  `VP8LP` and `VP8/G4ABC`. `*` matches any run of characters and `?` any single character; with
  a wildcard the whole callsign must match, so `*/P` finds portables and `G?ABC` finds `G4ABC`
  and `G3ABC`.
- **From the last**: 15 minutes, 30 minutes, 1, 3, 6 or 24 hours.
- **Show** (the same choices as on the WSJT-X tab, for rows and cards alike):
  - *Everything*
  - *Needed (new for any award)*: the four needed [tiers](12-statuses-and-colours.md#station-tiers)
  - *Country needs*: a new country, an unconfirmed country, or a country new on this band or mode
  - *New countries only*
  - *Not yet confirmed*: everything except stations you have a confirmed QSO with.

## Possibly misread callsigns

Skimmers (the Reverse Beacon Network's automatic CW and RTTY decoders, whose spotter callsigns
end in `-#`) sometimes mishear a callsign, or run two together. Such a spot can look like a
rare new country. Two kinds are marked with a dashed **Check call** tag (**Busted?** on cards and
compact rows), and the callsign is lightly struck through:

- a callsign that **can't be a real one**, such as `K9MAN8II` (letters, then digits, then more
  letters, with nothing after them, is the shape every callsign has);
- a station that would be a **new country** but that **only one skimmer** has reported in the
  last 15 minutes, and no one else.

A marked spot is treated as a new call: it isn't tinted, doesn't sound an alert and doesn't
sort to the top, so it doesn't pull you away from real needs. Its tags still say what it would
be if it is real, and the tooltip says why it was marked. A second skimmer or a human spotting
it clears the second kind on the next update.

## Distances

Cards and the operating panel give the distance to each station from your grid square. Most
spots have no locator for the station, so the distance is to its QRZ.com locator if it has been
looked up, and otherwise to the middle of its country, shown with **≈** (*≈12,998 km*), which can
be thousands of kilometres out for a large country.

## Country data (cty.dat)

Countries, ATNO and *new band* or *new mode* all depend on knowing which DXCC entity each
callsign belongs to. That comes from the Country Files project's data, which you load once and
refresh now and then (it is updated every few weeks, and for DXpeditions).

1. Download **Big CTY** from country-files.com: `cty.dat` or `cty.csv`. Either works; only
   `cty.csv` carries the ADIF DXCC entity numbers.
2. At the bottom of the DX Cluster tab, open **Key and notes**, choose **Load cty.dat or
   cty.csv…** and pick the file.

The line above the button then reads *DXCC data: 340 entities, loaded …* (the number varies).
Choose **Replace cty data…** to load a newer file. The data is stored by the server, so you only
load it once, and the map, the WSJT-X tab and the spot list all use it.

Without it, stations are judged by callsign alone: you'll see *New call*, *Worked* and
*Confirmed*, and award needs that don't depend on the country (grid squares, prefixes, and
IOTA, SOTA and POTA references), but no countries or zones.

Callsigns are matched first as whole callsigns listed in the file, then by their longest
matching prefix. Portable forms such as `G4ABC/P` and `VP8/G4ABC` are understood. WAE-only areas
(marked `*` in the file) are not DXCC entities and never count as ATNO.

## The node console

**Node console** at the bottom opens what the node is sending, line by line (the last 300
lines), and a box for sending commands to it. Type a command such as `sh/dx 20` and press
<kbd>Enter</kbd> or choose **Send**. Your commands are shown with `>` in front. Commands can only
be sent while connected.

Useful commands vary between node software (DX Spider, AR-Cluster, CC Cluster). Common ones:

| Command | Does |
|---|---|
| `sh/dx 20` | Shows the last 20 spots |
| `sh/dx VP8` | Shows recent spots of a callsign or prefix |
| `set/name Chris` | Sets your name on the node |
| `set/qth Nelson` | Sets your QTH on the node |
| `sh/filter` | Shows the filters you have set on the node |

The answers appear in the console. The spots a node lists in answer to `sh/dx` also go into the
spot list and the station cards, in their place by time, with the date and time the node gives.
A spot you have already seen live is not added twice. Listed spots older than the **From the
last** period are kept by the server but not shown, and they don't sound an alert: they are
history, not news.
