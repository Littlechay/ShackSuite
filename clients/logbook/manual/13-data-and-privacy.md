<!-- help-for: none -->
# Data, files and privacy

## Where your data is

Everything the Shack Server keeps is in one database file, **`shack.db`**: the log, station
settings, DX cluster, WSJT-X, radio, PSK Reporter and award settings, the watch list, the QRZ.com background-work settings, recent spots, the country data, QRZ.com settings and
saved lookups, and the upload queue.

It is in your per-user data folder:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\ShackSuite\data` (for example `C:\Users\Chris\AppData\Roaming\ShackSuite\data`) |
| macOS | `~/Library/Application Support/ShackSuite` |
| Linux | `~/.local/share/shacksuite` |

To open the Windows folder, type `%APPDATA%\ShackSuite\data` into the address bar of File
Explorer.

The same folder holds `server.log`: what a server started by the Logbook (in Shack Suite) has
been doing, for when something goes wrong. Once it passes 5 MB it is renamed `server.old.log`
and a new one is started.

The file is created the first time the server starts. When a new version of the server needs
the database laid out differently, it updates the file by itself as it starts; there is nothing
to do.

### machine.key

Next to the database is **`machine.key`**. It is the key that encrypts your QRZ.com password and
API key inside the database (and later, passwords for other services).

- **Keep it private.** Anyone with both `shack.db` and `machine.key` can recover those secrets.
- If you **copy the database to another computer**, copy `machine.key` with it to keep the QRZ.com
  login; without it, the log is complete but you'll need to enter the password and key again.
- If it is **lost or deleted**, a new one is made, and the stored password and key can no longer
  be read: just enter them again in Settings.

### What the Logbook keeps on this computer

A few choices belong to this window rather than to the server, and are kept by the Logbook
itself:

- the **server address** (Settings, Server);
- the **colour theme**, the **size of controls and text**, the **window layout** and the
  **layout profiles** (Settings, Layout and appearance);
- the **map's default centre, sources and layers**;
- the **push-to-talk key**, and whether it is on;
- which **alert sounds** play, and how loud;
- for the DX Cluster and WSJT-X tabs, **table or station cards**, **compact rows**, the card
  sort, and the **Show** and **Doing** filters;
- whether the **map's controls** are above it or down the side, the **map's shading**, band
  and mode, and where its **key** is and whether it is open;
- whether the **operating panel** is shown, and where;
- whether **Key and notes** is open below each list;
- the **filters** on the Log, DX Cluster and WSJT-X screens.

## Backups

The simplest backup is an **ADIF export** (Import / Export, **Export the log**). It holds every
QSO with every field, including the Logbook's own bookkeeping, and importing it into an empty log
reproduces the log exactly. It is plain text, readable by any logging program, and small. See
[Exporting the log](08-import-export.md#exporting-the-log).

An export holds only the log. To keep **everything** (settings, country data, the QRZ.com upload
state), stop the server and copy `shack.db` and `machine.key` somewhere safe. Copying the
database while the server is running may catch it part-way through a change.

To **restore** an ADIF backup, import it with *Update existing QSOs*: QSOs already in the log are
matched, and anything missing is put back.

## What leaves your computer

The Logbook itself only talks to the Shack Server on this computer. The server connects out to:

| Where | When | What is sent |
|---|---|---|
| Your **DX cluster node** | While connected | Your login callsign and the commands you send |
| **QRZ.com** lookups | When a callsign is looked up | Your QRZ.com username and password (over HTTPS), and the callsign |
| **QRZ.com** logbook | While upload is on | Your API key and your QSOs (over HTTPS) |
| **PSK Reporter** live feed (mqtt.pskreporter.info) | While switched on | Your station callsign, to ask for its reports, in a connection named `ShackSuite-` and your callsign. The feed is public, so this connection is not encrypted; there is nothing secret in it |
| **PSK Reporter** worldwide feed (the same server) | While **Worldwide** is on, on the map's propagation layer | Only which bands to follow, in a second connection named `ShackSuite-prop-` and a random number |
| **NOAA SWPC** (services.swpc.noaa.gov) | Every 15 minutes, once the Logbook has asked for the sun figures; the aurora and absorption maps every 10 and 5 minutes while those map layers are on | Nothing: public files are fetched over HTTPS (solar flux, sunspot number and its prediction, K and A indices, X-rays, the aurora forecast, the D-region absorption map). The figures are public domain, from the US National Oceanic and Atmospheric Administration |
| **KC2G** (prop.kc2g.com) | Every 10 minutes, once the map's Ionosondes or MUF layer, or a forecast, has been asked for | Nothing: one public file with the ionosondes' latest readings is fetched over HTTPS. The readings come from the GIRO network and the stations' operators |

**This computer's position**, if you choose **Use this computer's position** or **Keep it up
to date** in Settings, Station, is read from the computer's own location service and turned into
a six-character grid square, which is all that is kept: as the station's grid square, and sent
to WSJT-X on this computer. The latitude and longitude aren't stored or sent anywhere.

Nothing else is sent anywhere: no usage statistics, no update checks. The map is drawn from data
built into the program, and the country data is a file you load yourself.

The server only accepts connections from this computer, and only from the Logbook's own window
(not from web pages you happen to have open in a browser).

## Map data

The map needs no internet connection: its outlines are part of the program (about 3 MB in all,
loaded the first time each is needed).

| What | From | Licence |
|---|---|---|
| Coastlines and country borders, world view | [Natural Earth](https://www.naturalearthdata.com) 1:110m and 1:50m, via the world-atlas package | Public domain |
| Detailed coastline, DXCC entity outlines, states and provinces | Natural Earth 1:10m states and provinces, regrouped into DXCC entities | Public domain |
| CQ and ITU zones | [HB9HIL's hamradio-zones-geojson](https://github.com/HB9HIL/hamradio-zones-geojson) | MIT |
| Which entities belong to which country | [k0swe's dxcc-json](https://github.com/k0swe/dxcc-json) | Apache 2.0 |
| Entity prefixes, names and positions | Big CTY, by AD1C ([country-files.com](https://www.country-files.com)) | Free to use |

Natural Earth has countries and their states and provinces, not DXCC entities, so the entity
outlines are made by giving each piece of land to the entity it belongs to: by its state or
province where an entity is one (Alaska, the Azores, Asiatic Russia), by a box around an island
entity's islands (the Canaries, Lord Howe), and otherwise to its country's main entity. About ten
entities have no land at this scale (Mellish Reef, the UN in New York, Scarborough Reef and the
like); the map shows them as dots. The outlines are drawn for operating, not surveying: at
1:10 million the smallest islands are simplified or left out.

The program that builds the data is in `tools/mapdata` in the source; it can be run again when a
source is updated.

## Settings for the server itself

A few settings are given to the server when it starts, as environment variables:

| Variable | Default | Does |
|---|---|---|
| `SHACK_DB_PATH` | the file in the data folder above | Use another database file. Handy for a test log |
| `SHACK_SERVER_PORT` | `8731` | Listen on another port. Change the Logbook's server address to match |
| `SHACK_PSKR_MQTT` | `mqtt.pskreporter.info:1883` | Where PSK Reporter's live feed is. Only for testing |

For example, in PowerShell:

```
$env:SHACK_DB_PATH = "C:\Logs\test.db"; cargo run -p shack-server
```
