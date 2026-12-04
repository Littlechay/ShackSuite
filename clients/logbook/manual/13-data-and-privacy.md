<!-- help-for: none -->
# Data, files and privacy

## Where your data is

Everything the Shack Server keeps is in one database file, **`shack.db`**: the log, station
settings, DX cluster, WSJT-X, radio, PSK Reporter and award settings, recent spots, the country data, QRZ.com settings and
saved lookups, and the upload queue.

It is in your per-user data folder:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\ShackSuite\data` (for example `C:\Users\Chris\AppData\Roaming\ShackSuite\data`) |
| macOS | `~/Library/Application Support/ShackSuite` |
| Linux | `~/.local/share/shacksuite` |

To open the Windows folder, type `%APPDATA%\ShackSuite\data` into the address bar of File
Explorer.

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
- the **colour theme** (Settings, Appearance);
- the **map's default centre, sources and layers**;
- the **push-to-talk key**, and whether it is on;
- whether the **alert sound** plays;
- for the DX Cluster and WSJT-X tabs, **table or station cards**, **compact rows**, and the
  card sort and filter.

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

Nothing else is sent anywhere: no usage statistics, no update checks. The map is drawn from data
built into the program, and the country data is a file you load yourself.

The server only accepts connections from this computer, and only from the Logbook's own window
(not from web pages you happen to have open in a browser).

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
