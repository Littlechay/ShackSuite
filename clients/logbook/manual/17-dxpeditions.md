<!-- help-for: dxped -->
# DXpeditions

The **DXpeditions** tab shows the DXpeditions on the air right now that someone has actually
heard: one row for each call, band and mode reported within the window you choose. An
announcement on its own never makes a row. Each row says where the signal is being heard,
whether your own station heard it, and how the built-in propagation model rates the path from
the DXpedition to you on that band.

## Switching it on

The tab is off until you press **Switch on**. Once on, the Shack Server:

- reads NG3K's *Announced DX Operations* every six hours, and Club Log's list of expedition
  logs every 30 minutes (with its Live Streams every ten);
- works out which operations are on now, and follows their calls;
- collects every report of a followed call from four sources (below), keeping three hours of
  them in memory.

Connections to PSK Reporter and the Reverse Beacon Network are made only while at least one
call is followed. Only the DXpeditions' callsigns are asked for; your callsign is sent to log
in to the RBN. Nothing is added to your log.

## Which operations are followed

An operation is **on now**, and followed, when:

- today falls between its announced dates (with a day's grace at the end, because operations
  often run late and announced dates are local), or
- its Club Log expedition log has a QSO from the last 36 hours (this catches operations nobody
  announced), or
- you added it yourself with no dates.

Open **All operations** to see the full list, including what is coming up. **Hide** stops a
call being followed even when it is announced; **Show** brings it back. To follow a call that
isn't listed, fill in **Add a call**: with dates it is followed between them, without dates
until you remove it.

## Where the reports come from

| Source | What it is | Shown as |
|---|---|---|
| **Heard here** | Your own WSJT-X (or WS) decoded the DXpedition itself transmitting: its CQs and replies, and its Fox messages. Stations calling it name it too, but hearing them isn't hearing it, so they don't count | Here, and ★ Heard here |
| **Cluster** | A person spotted it on the DX cluster you are connected to on the [DX Cluster](04-dx-cluster.md) tab | Clu |
| **Skimmers** | Reverse Beacon Network skimmers: CW and RTTY, and FT8, read directly from the RBN; skimmer spots passed on by your cluster node count here too | RBN |
| **PSK Reporter** | Stations running WSJT-X, JTDX and the like reporting what they decoded | PSK |

The source buttons above the table show only those sources; with none chosen, all are shown.

## The table

- **Call**: the DXpedition, its entity and QSL route. *Also* lists other forms it was reported
  as, such as `/P`.
- **Band · mode**: spots that don't give a mode join the row of the same call and band within
  3 kHz, so a cluster spot of an FT8 Fox off the usual frequencies doesn't make a row of its own.
- **kHz**: the latest frequency reported, with the latest cluster comment underneath (often
  *UP 2* or *QSX*), which says where to call.
- **Last heard**: how long ago, the UTC time, how many reports and stations, and which sources.
- **Where heard**: continents with the number of stations hearing it there (hover for the
  report count and best signal), and the nearest station to you that heard it, with its
  distance and signal. A row your station heard has a bar on its left edge and says
  *Heard here*.
- **Forecast to you**: the chance of a usable signal now on that band, in words (Good, Fair,
  Poor, Closed) and as a percentage, with the predicted signal-to-noise ratio, the chance at
  each of the next six hours, and either a greyline window or the best hour in the next day.
  The model uses the row's mode (FT8 and FT4 as FT8, CW and RTTY as CW, everything else as
  SSB). The DXpedition is placed by the locator it sent when there is one, otherwise at the
  middle of its entity, marked ≈ after the distance and heading.

**Tune** sets the radio to the row's frequency when the radio is connected. It isn't offered
for FT8 and FT4: a Fox's Hounds call elsewhere, which WSJT-X's Hound mode looks after. Use the
[WSJT-X](06-wsjtx.md) tab for those.

## Windows and filters

Choose how far back to look: **15 min**, **30 min**, **1 h** or **3 h**. The mode buttons pick
CW, phone or digital; the band buttons pick one or more bands (the bands chosen under your
station settings, or all HF bands). Your choices are remembered on this computer.

Below the table, **Not heard in this window** lists the calls being followed that nobody
reported in the window, with when each was last heard if that was in the last three hours.

## Sources and settings

Open **Sources** to see how each source is doing, switch any of them off, fetch the lists
again now, or switch the whole tab off.

| Data | From |
|---|---|
| Announcements | NG3K's *Announced DX Operations*, by W.B. Feidt, NG3K |
| Expedition activity and Live Streams | Club Log, by Michael Wells, G7VJR |
| Skimmer spots | The Reverse Beacon Network |
| Reception reports | PSK Reporter, by Philip Gladstone, through the live feed run by Tom Fanning, M0LTE |

## When nothing shows

- **No rows, but calls are followed**: nobody reported them in the window. Try a longer
  window, or check the filters.
- **Nothing followed**: no announced operation is on today and none is active in Club Log, or
  the lists couldn't be fetched (see **Sources**). Add a call by hand to follow it anyway.
- **No forecasts**: set your grid square under [Settings](09-settings.md), Station.
- **RBN waiting**: the RBN needs your station callsign to log in.
