<!-- help-for: none -->
# Troubleshooting

Problems are grouped by where you notice them. Most messages in the Logbook say what went wrong
in plain words; this chapter says what to do about them.

## The server is not reachable

### The top bar reads *Server not reachable*, and a red band says so on every screen

- **Is the server running?** At this stage it is started by hand, with `cargo run -p
  shack-server` in the project folder. Leave that window open. The Logbook notices it within five
  seconds; there's nothing else to do.
- **Did it start?** Look at the server's window for an error. *Address already in use* means a
  copy is already running, or another program has port 8731; close it, or start the server on
  another port (see [Settings for the server itself](12-data-and-privacy.md#settings-for-the-server-itself)).
- **Is the address right?** Settings, Server should normally be `http://127.0.0.1:8731`. Choose
  **Reset**, then **Save and test**.
- **A message about the database or `machine.key`** in the server's window means a file couldn't
  be opened. Check the folder in [Where your data is](12-data-and-privacy.md#where-your-data-is)
  exists and isn't read-only. A damaged `machine.key` can be deleted: a new one is made, and the
  QRZ.com password and key need entering again.

## Logging

### A red box says *Couldn't log this QSO* with a list

Each line is one problem. The usual ones:

- *callsign is required*, *mode is required*: fill them in.
- *band or freq is required*: choose a band, or type a frequency.
- *grid must be a 4, 6 or 8 character Maidenhead locator*: correct the grid, or clear it.
- A date or time problem: dates are `YYYY-MM-DD` (or `20260214`), times `HH:MM` (or `1432`), in UTC.

### The time is wrong

All times are UTC. If the date and time have stopped following the clock
(because you typed in them), choose **Use current time**. If the UTC clock in the top bar is
wrong, your computer's clock or time zone is wrong.

### Log QSO is greyed out

The server isn't reachable; see above. What you've typed is kept.

## QRZ.com

### The lookup card says *Set up QRZ in Settings*

No username and password are saved, or
lookups are switched off. See [Setting up](09-qrz.md#setting-up).

### A lookup error in red, or Test shows ✕ for lookups

- *Username/password incorrect*: re-type the password in Settings, save, and Test.
- *without an XML subscription*: QRZ.com gives full lookups only with a subscription that
  includes XML data. Without one, only a little is returned.
- *QRZ couldn't be reached*: your internet connection, or QRZ.com, is down. Saved answers are
  still used for callsigns looked up in the last 30 days.

### Test shows ✕ for the logbook

- *Invalid API key* or similar: copy the key again from your logbook's Settings page on QRZ.com.
  Make sure it is the key for the logbook of the callsign you log as.
- Uploading through the API needs a QRZ.com subscription.

### QSOs aren't uploading

- Is **Upload QSOs to my QRZ logbook** ticked and saved?
- Are they dated before **Upload QSOs made on or after**? Older QSOs aren't sent.
- Look at the upload panel: *Upload stopped* gives the reason, and **QSOs refused by QRZ** lists
  any QRZ.com rejected, with its reason. Fix the QSO (or choose **Retry**).
- Upload runs every five minutes; **Upload now** runs it at once.

### A QSO appears twice on QRZ.com

It was probably logged there another way as well (another
logger, or QRZ.com's own form). The Logbook replaces its own uploads when you edit them, but it
can't know about copies made elsewhere. Delete the extra one on QRZ.com.

## DX cluster

### It won't connect, or keeps *Reconnecting…*

Open the **Node console**: the node's own
messages are there.

- Check the host and port. Nodes move and close; try another from a current list.
- Some nodes refuse a callsign that's already logged in. Use an SSID in **Log in as**, such as
  `ZL2ABC-2`.
- A firewall may block the port. Try a node on port 23 or 8000.

### Connected, but no spots

Spots only arrive when someone spots something, so a quiet node can
be quiet for minutes. Send `sh/dx 20` in the console to see recent ones. Also check the filters:
**From the last** and the band and mode chips can hide everything. Login commands that set node
filters (`accept/spots`, `reject/spots`) apply on the node itself.

### No countries, and no ATNO

Load the [country data](04-dx-cluster.md#country-data-ctydat).

### A spot shows *Worked* but I need it on this band

*Worked* means you have worked that
station, and the entity on that band and in that mode group. If you think it's wrong, check how
the QSO was logged: the band, and the exact callsign (`/P` counts as a different station).

### The mode is empty on many spots

The Logbook only fills in the mode when the comment or the
frequency makes it clear; it doesn't guess. Spots with no mode are hidden while any mode chip is
selected.

## WSJT-X and WS

### The tab stays at *Waiting for WSJT-X…*

- In WSJT-X, **File → Settings → Reporting → UDP Server** must be `127.0.0.1` and the port the
  same as **Listener settings** here (2237 by default).
- WSJT-X must be running and decoding (or at least monitoring).
- **Another program has the port.** If the status mentions the port being in use, GridTracker,
  JTAlert or a second logger is already listening on it. See
  [Sharing WSJT-X with another program](06-wsjtx.md#sharing-wsjt-x-with-another-program).

### Call does nothing in WSJT-X

- Tick **Accept UDP requests** in WSJT-X's Settings, Reporting.
- If the station isn't calling CQ, WSJT-X only sets up the reply; press **Enable Tx** there.
- The decode may be too old for WSJT-X to match; call a fresh one.

### No alert when a station calls me

The alert needs the message to start with the callsign WSJT-X is using (its *My Call*). A
station calling a different form of your callsign (`ZL2ABC/P` when WSJT-X uses `ZL2ABC`) won't
set it off. If the band appears but there's no sound, check **Settings, Alerts**, choose
**Play it now**, and check the computer's volume. A browser may not play sound until you have
clicked somewhere in the window once.

### Contacts logged in WSJT-X don't appear in the Log

Check the tab shows *connected* when you
log. If the contact was already in the log, it was merged rather than added: look for the
existing QSO.

## PSK Reporter

### The map shows no PSK Reporter stations

- Is it switched on? **Settings, PSK Reporter** should say *Connected, following* your callsign.
- Have you transmitted in the time chosen on the map? Reports only come when someone decodes
  you, and arrive a few minutes after a transmission.
- Is the callsign right? It follows the **station callsign** in Settings exactly: if WSJT-X
  sends `ZL2ABC/P` but Settings says `ZL2ABC`, the reports are under the other one.
- Check the band and time lists beside the source: *All bands* and *last 2 h* show everything
  held.
- Stations reporting no locator are placed by country, which needs the
  [country data](04-dx-cluster.md#country-data-ctydat); without it they can't be placed.

### Can't reach PSK Reporter

The server needs to reach mqtt.pskreporter.info on port 1883. Check the internet connection,
and that a firewall isn't blocking that port. The feed is run by volunteers and is
occasionally down; the server keeps trying by itself.

## Import

### Many records are *unusable*

Open **Messages** in the report. Usually the file lacks a band
or frequency, or uses a date format that isn't ADIF's. Files that aren't ADIF at all (CSV,
Cabrillo) can't be imported.

### Imported QSOs appear twice

The times in the file differ from the log's by more than the
matching tolerance, or the mode is written differently (`USB` against `SSB`). Delete the
duplicates, then import again with a larger tolerance under **Matching**, and the *Update* choice.

### Names with accents look wrong

Export from the other program as UTF-8 if it offers it. The
importer copes with both UTF-8 and the older Windows encoding, but not with every encoding.

## The map

### Everything is in the wrong place, or there's no station mark

Set your grid square in
Settings, Station.

### Some stations aren't on the map

They are counted as *… not placed* in the key. They have no locator, and their
country can't be found because the country data isn't loaded.

### The map doesn't respond to keys

Click it first, so it has the focus.

## Still stuck?

Note what you did, what you expected, and the exact message, and the version shown in the top
bar, and report it on the project's issue tracker.
