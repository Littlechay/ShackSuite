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

Choose **Save QRZ settings**, then **Test**. Test checks both: it logs in for lookups and asks
the logbook for its status, and reports each with a ✓ or ✕ and what QRZ.com said: for lookups, when your subscription
runs to; for the logbook, which logbook the key belongs to and how many QSOs it holds. (Test is greyed out while you have unsaved changes:
save first.)

### What happens to the password and key

The password and API key are **never shown again** once saved. Their boxes stay empty, with
*Stored; type to change* as a reminder. To change one, type the new one and save; to remove it,
choose **Forget it** beside *A password is stored* or *A key is stored*. Leaving a box empty
when you save keeps what is stored.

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

- they fill in name, QTH, grid and country without overwriting anything you typed;
- a card shows the station's details, zones, IOTA and how it QSLs;
- answers are kept for 30 days, and **Refresh** on the card asks again;
- if QRZ.com can't be reached, an earlier saved answer is used and the card says so.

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

- **Confirmations are not brought back.** To bring QRZ.com confirmations into your log, download
  your log from QRZ.com as ADIF and [import it](08-import-export.md) with *Update existing QSOs*.
- **Deleting** a QSO here doesn't delete it on QRZ.com.
- QSOs from before the start date are never sent, even if you change them.
