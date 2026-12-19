<!-- help-for: none -->
# QRZ.com

The Logbook uses QRZ.com for two separate things, each with its own login:

- **Callsign lookups** fill in a station's name, QTH, grid and country as you type its callsign.
  They use your QRZ.com **username and password**, and need a QRZ.com subscription that includes
  XML data (the free account gives only a little).
- **Logbook upload** sends your QSOs to your logbook on QRZ.com. It uses your logbook's **API
  key**. Uploading with the API needs a QRZ.com subscription too.

Both are done by the Shack Server, so they carry on while the Logbook is closed, and every
program in the suite shares one login and one set of saved answers.

## Setting up

Open **Settings** and find the **QRZ.com** section.

![Settings, QRZ.com: the login for lookups and the logbook API key for uploads](images/settings-qrz.png)

### Callsign lookups

| Setting | Notes |
|---|---|
| **Username** | Your QRZ.com username, usually your callsign |
| **Password** | Your QRZ.com password |
| **Look callsigns up on QRZ as I type them in New QSO** | Untick to stop lookups without forgetting the login |

### Logbook upload

| Setting | Notes |
|---|---|
| **Logbook API key** | On QRZ.com, open your logbook, then its **Settings**; the key is shown there, in the form `XXXX-XXXX-XXXX-XXXX`. If you keep several logbooks on QRZ.com, each has its own key: use the one for the callsign you log as here |
| **Upload QSOs made on or after** | The earliest QSO date to upload, `YYYY-MM-DD`. When you first switch upload on with this empty, it is set to today, so your existing log isn't sent unless you ask. Set an earlier date to send older QSOs |
| **Upload QSOs to my QRZ logbook** | Switches upload on or off |

Each setting is saved as you change it (see [Settings](09-settings.md)). Then choose **Test**. Test checks both: it logs in for lookups and asks
the logbook for its status, and reports each with a ✓ or ✕ and what QRZ.com said: for lookups, when your subscription
runs to; for the logbook, which logbook the key belongs to and how many QSOs it holds. (A change
still in its box is saved first, so Test tries what you see.)

### What happens to the password and key

The password and API key are **never shown again** once saved. Their boxes stay empty, with
*Stored; type to change* as a reminder. To change one, type the new one: it is saved when you
leave the box. To remove it, choose **Forget it** beside *A password is stored* or *A key is
stored*. An empty box keeps what is stored.

They are stored **encrypted** in the database, with a key kept in a file called `machine.key` on
this computer. A copy of the database alone, without that file, doesn't reveal them. See
[machine.key](13-data-and-privacy.md#machinekey).

## Lookups in use

Lookups happen in two places:

- in **New QSO** as you type a callsign;
- for **contacts logged by WSJT-X or WS**, which are completed the same way as soon as they
  arrive (see [How contacts are logged](06-wsjtx.md#how-contacts-are-logged)); and
- in the **Log**, where **Look up on QRZ** in a QSO's details fills in what that QSO lacks and asks
  you about anything that disagrees. See
  [Looking a QSO up on QRZ.com](02-log.md#looking-a-qso-up-on-qrzcom).

Everything about lookups in New QSO is described in
[Callsign lookups](03-new-qso.md#callsign-lookups). In short:

- they fill in name, QTH, grid and country without overwriting anything you typed. The
  country is the DXCC country of the callsign (QRZ's `land`), not the country of the QSL
  address, which for a DXpedition or a station with a QSL manager is somewhere else;
- New QSO shows where the details came from, IOTA and how the station QSLs;
- answers are kept for 30 days, and **Refresh** (beside grid and country on New QSO) asks again;
- if QRZ.com can't be reached, an earlier saved answer is used and New QSO says so; with none, the details come from your log.

## Upload to your QRZ logbook

With upload switched on, the server sends:

- **new QSOs** dated on or after your start date, and
- **QSOs you have changed** since they were uploaded. These replace the copy on QRZ.com.

It runs every five minutes, and about 20 seconds after a QSO is logged (by you, or by WSJT-X),
so QSOs arrive in batches rather than one request each. Each QSO is marked as uploaded once
QRZ.com has it (see `qrz_upload_status` in [A QSO's details](02-log.md#a-qsos-details)).

### The upload panel

While upload is on, a panel under the settings shows:

- how many QSOs are **waiting**;
- when it **last ran**, and what happened;
- **Upload now**, which runs it at once and reports, for example, *12 uploaded, 1 already on
  QRZ*;
- **Upload stopped: …** if the last run couldn't go on, for example because the key is wrong or
  QRZ.com is down. Nothing is lost: it tries again at the next run, so once the key is
  corrected (or QRZ.com is back) the waiting QSOs go;
- **QSOs refused by QRZ**: QSOs QRZ.com wouldn't accept, each with QRZ.com's reason (often a
  missing band or an invalid callsign). They aren't tried again until you change them, or until
  you choose **Retry**.

The panel refreshes itself every 15 seconds.

*Already on QRZ* means QRZ.com already had that QSO (you logged it there some other way); it is
marked as uploaded and left alone.

### What upload doesn't do (yet)

- **Confirmations come back separately**: see [Downloading confirmations](#downloading-confirmations).
- **Deleting** a QSO here doesn't delete it on QRZ.com.
- QSOs from before the start date are never sent, even if you change them.

## Background work

**Settings, QRZ.com: background work** has three jobs the server does by itself, with the
Logbook open or not. Lookups are made at most one a second, and every answer is kept for 30
days, so nothing is asked twice in that time.

### Looking up stations on the air

With **Look up stations heard in WSJT-X or spotted on the cluster** ticked, the server looks up
stations that may be new for one of the awards you follow (any of the four needed
[tiers](12-statuses-and-colours.md#station-tiers)), and, if you follow WAS, every station in
the USA, Alaska and Hawaii. Awards you don't follow (see [Awards](09-settings.md#awards)) are no
reason to look anyone up: with WAS off, a US station already worked and confirmed isn't looked
up just for its state. A lookup is how a station's **state** becomes known for WAS, and its
exact zones, grid square and position:
decodes and spots don't carry them. The tags are right from the next decode or spot of the
station. A station signing portable elsewhere (`/7`, `VP8/`) isn't looked up, since its callbook
entry describes its home. Each station is tried at most once a day; at most 300 wait at a time,
and the oldest are dropped first on a very busy band. Off to start with.

### Downloading confirmations

With **Download confirmations from my QRZ logbook every 6 hours** ticked (or **Download now**),
the server fetches the QSOs your QRZ logbook marks as confirmed, 250 at a time, and marks the
matching QSOs in this log as confirmed by QRZ. It matches them as an
[import](08-import-export.md) does (callsign, band, mode and start time within 5 minutes).

- QSOs on QRZ that aren't in this log are **not added**; the result says how many there were.
- Nothing else in the QSO changes, so it isn't sent back to QRZ as changed.
- The first download fetches every confirmation; after that only what changed since the day
  before the last download.
- It needs the **Logbook API key**. Whether QRZ confirmations count towards awards is set under
  [Settings, Awards](09-settings.md#awards).

The line beside **Download now** gives the time and result of the last download.

### Fixing countries taken from QSL addresses

QRZ.com gives two countries for a callsign: the callsign's own DXCC country, and the country of
its QSL mailing address. Before 5 December 2026 lookups filled in the address's, which is wrong
for a DXpedition or a station with a QSL manager abroad (5W1SA, Samoa, came out as Japan) and for
Hawaii and Alaska (as *United States*).

**Check the log** looks up every callsign in the log that has a country, and where a QSO's country
is the QSL address's and that differs from the callsign's, changes it to the callsign's. A
country you typed that is neither is left alone, and nothing else is changed.

- It goes at most one lookup a second: a log with 4,000 different callsigns takes a little over
  an hour the first time. The progress bar and the estimate show how far it has got.
- **Stop** stops it after the lookup in progress; changes made stay. Run it again to carry on:
  callsigns already looked up go quickly, from the saved answers.
- It stops by itself if lookups aren't set up, or if QRZ fails five times in a row.
- When it finishes, **… callsigns corrected** lists each change: the callsign, the old and new
  country, and how many QSOs.

Awards never used the country in the log (they work it out from the callsign), so this changes
what the Log shows, not your award counts.
