<!-- help-for: none -->
# Troubleshooting

Problems are grouped by where you notice them. Most messages in the Logbook say what went wrong
in plain words; this chapter says what to do about them.

## The server is not reachable

### The top bar reads *Server not reachable*, and a red band says so on every screen

- **Is the server running?** With **Shack Suite** installed, the Logbook starts it: close the
  Logbook and open it again. With the server run on its own, start `shack-server` and leave it
  running. The Logbook notices it within five seconds; there's nothing else to do.
- **Did it start?** A server the Logbook starts writes what it does to `server.log` in your data
  folder (see [Where your data is](13-data-and-privacy.md#where-your-data-is)); one you start
  yourself shows it in its own window. Look there for an error. *Address already in use* means a
  copy is already running, or another program has port 8731; close it, or start the server on
  another port (see [Settings for the server itself](13-data-and-privacy.md#settings-for-the-server-itself)).
- **Is the address right?** Settings, Server should normally be `http://127.0.0.1:8731`. Choose
  **Reset**, then **Save and test**.
- **A message about the database or `machine.key`** in the server's window means a file couldn't
  be opened. Check the folder in [Where your data is](13-data-and-privacy.md#where-your-data-is)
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
lookups are switched off. See [Setting up](10-qrz.md#setting-up).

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

### No countries, no zones and no *New country*

Load the [country data](04-dx-cluster.md#country-data-ctydat).

### A spot shows *Worked* but I need it on this band

*Worked* means you have worked that
station, and the entity on that band and in that mode group. If you think it's wrong, check how
the QSO was logged: the band, and the exact callsign (`/P` counts as a different station).

### Countries I have confirmed show as *Unconfirmed country*

Only the confirmations ticked under [Settings, Awards](09-settings.md#awards) count: LoTW and
QSL cards to start with. A country confirmed only by eQSL or on QRZ.com stays *Unconfirmed*
until you tick that source. The log must also hold the confirmation: import an ADIF download
from LoTW (or the other service) to bring confirmations in; see
[Import and export](08-import-export.md).

### Almost everything is *New for an award*

On a new or small log most zones, grid squares and prefixes are new, so most stations are. Untick
the awards you don't follow under [Settings, Awards](09-settings.md#awards); stations then drop
to *New call* unless something you do follow is new.

### No *WAS* tags, or few grid squares

A station's state is only known once QRZ.com has been asked about it, and a grid square only
when the station sends one or QRZ.com has it. Tick **Look up stations heard in WSJT-X or spotted
on the cluster** under [QRZ.com background work](10-qrz.md#looking-up-stations-on-the-air) and
the server finds them for you. See
[Where the details come from](12-statuses-and-colours.md#where-the-details-come-from).

### A spot says *Check call* or *Busted?*

The callsign may be a skimmer's misreading: it either can't be a real callsign, or only one
skimmer has reported it and it would be a new country. Listen before chasing it. See
[Possibly misread callsigns](04-dx-cluster.md#possibly-misread-callsigns).

### Every station in a country shows the same distance

Without a locator a station is measured to the middle of its country (marked **≈**). Switch on
automatic lookups in **Settings, QRZ.com background work** and stations are placed at their QRZ
locators instead. See [Distances](04-dx-cluster.md#distances).

### The mode is empty on many spots

The Logbook only fills in the mode when the comment or the
frequency makes it clear; it doesn't guess. Spots with no mode are hidden while any mode chip is
selected.

### No alert sounds

Check the sound is **On** and its volume above nothing under [Settings, Alerts](09-settings.md#alerts),
and press **Test**. Sound may not play until you have clicked somewhere in the Logbook once
after starting it. A station sounds only once per band in 15 minutes, never for the station you
are working, and only for spots and decodes that arrive while the Logbook is open.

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

### Stop TX doesn't stop WSJT-X

As with calling, WSJT-X acts on it only if **Accept UDP requests** is ticked in its Settings,
Reporting, and doesn't say whether it did. Use WSJT-X's own **Halt Tx** (or <kbd>Esc</kbd> in its
window) if it carries on.

## The radio

### *rigctld wasn't found*

Hamlib isn't installed, or not where the server looks. On Windows, open **Radio settings** and
install it under **Hamlib**, or choose a rigctld found on the computer, such as WS's copy (see
[Choosing Hamlib](07-radio.md#choosing-hamlib)). You can also give rigctld's full path in the
settings, such as `C:\Program Files\hamlib-w64-4.7.2\bin\rigctld.exe`.

### A control I expected isn't on the Radio tab

The Radio tab shows only the controls Hamlib can reach on your radio, in the Hamlib version in
use (see [The radio's controls](07-radio.md#the-radios-controls)). A newer Hamlib may add more:
install one, or choose a newer copy, under **Hamlib** in the radio settings.

### A dashed control doesn't match the radio

Dashed controls are ones the radio can't report, so they show what the Logbook last set. If
you changed the setting on the radio itself, set it again from the Logbook to bring the two
back in step.

### *Transmit time-out: let go of the key before transmitting again*

A transmission keyed from the Logbook reached **Longest transmission** and was stopped. Let go
of the PTT key (or the button), then press it again.

### *Not connected* and a message about the port

- **Access is denied**, **port busy** or **bus busy**: another program has the radio's serial
  port, most likely WS controlling the radio directly. Set WS to use rigctld instead: see
  [Sharing the radio with WS](07-radio.md#sharing-the-radio-with-ws). Close WS first, save the
  Radio settings so rigctld starts, then start WS.
- **No such file** or **cannot open**: the serial port name is wrong. Check it in Windows' Device
  Manager, under *Ports (COM & LPT)*, with the radio's interface plugged in.

### *rigctld is running, but the radio isn't answering*

rigctld started but the radio doesn't reply:

- Is the radio on, and the CAT cable plugged in?
- Is the **Speed** the same as the radio's CAT speed (on the FT-857, menu 14 *CAT RATE*)?
- Is the **Radio model** right? A similar model often isn't close enough.
- Some interfaces need the RTS or DTR line held off: try **Extra rigctld options**
  `--set-conf=rts_state=OFF,dtr_state=OFF`.

### The frequency shown lags behind the radio

The radio is read once a second by default. Lower **Read the radio every** for a quicker
display, or raise it for an old radio at a slow serial speed that struggles to keep up.

### The PTT key does nothing

- Is the radio connected? The key does nothing (and says so) when it isn't.
- Is **Hold a key to transmit** ticked on the Radio tab, and is the key the one you think?
- Does the radio key from CAT at all? With the FT-857 it does. If your interface keys the radio
  on RTS or DTR rather than by CAT command, rigctld needs to be told: for example
  **Extra rigctld options** `--ptt-type=RTS`.

### Transmitting stopped by itself

The Radio tab says why: *Transmit time-out* after **Longest transmission**, or that the key
stopped being held (the window lost focus, or the Logbook lost the server). Both are there to
stop the radio being left transmitting.

## PSK Reporter

### The map shows no PSK Reporter stations

- Is it switched on? **Settings, PSK Reporter** should say *Connected, following* your callsign.
- Have you transmitted in the time chosen on the map? Reports only come when someone decodes
  you, and arrive a few minutes after a transmission.
- Is the callsign right? It follows the **station callsign** in Settings exactly: if WSJT-X
  sends `ZL2ABC/P` but Settings says `ZL2ABC`, the reports are under the other one.
- Check the map's [filter](05-map.md#the-filter): *All bands*, *All modes* and *PSK: 2 h* show
  everything held. With **Follow radio** on, only the radio's band and mode are shown.
- Stations reporting no locator are placed by country, which needs the
  [country data](04-dx-cluster.md#country-data-ctydat); without it they can't be placed.

### Can't reach PSK Reporter

The server needs to reach mqtt.pskreporter.info on port 1883. Check the internet connection,
and that a firewall isn't blocking that port. The feed is run by volunteers and is
occasionally down; the server keeps trying by itself.

## The Log

### A country in the Log is wrong, such as *Japan* for 5W1SA

QSOs completed by a QRZ.com lookup before 5 December 2026 may have the country of the
station's QSL address rather than of its callsign: a DXpedition or a station with a QSL manager
abroad, or a Hawaiian station shown as *United States*. Lookups now use the callsign's country.
Open the QSO in the Log and choose **Look up on QRZ**: it shows the corrected country beside the
old one, for you to choose. Saved QRZ answers were cleared when the server was updated, so the
lookup asks QRZ afresh.

The country in the Log is not used for awards, so these QSOs already counted for the right
country.

### Download confirmations says some QSOs are *not in this log*

Those QSOs are confirmed on QRZ.com but couldn't be matched to one here: logged with another
callsign (a `/P`), band or mode, more than 5 minutes apart, or simply never logged here. They
aren't added. To bring in QSOs that are only on QRZ.com, download your log there as ADIF and
[import](08-import-export.md) it.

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

### The map shading shows nothing, or too little

- **Nothing at all:** check **Shade** isn't set to *Nothing*, and that the band and mode it
  counts are ones you have worked. With **Follow the filter** ticked those are the
  [filter's](05-map.md#the-filter) (and the radio's, while it follows the radio).
- **No DXCC entities shaded:** load the country data (see
  [Country data](04-dx-cluster.md#country-data-ctydat)). Entities are found from callsigns with
  it, not from the country written in each QSO.
- **Few states:** only QSOs with the *state* field filled in count. Looking QSOs up on QRZ.com
  fills it (see [Background work](10-qrz.md#background-work)).
- **No six-character squares:** only QSOs logged with a six-character locator count; FT8
  sends four. Zoom in on a square to see the six-character ones inside it.

### The propagation layer shows nothing

- **Live reports, nothing at all:** check the time chosen, and that the bands chosen are ones in
  use (with **Follow the filter** ticked, the filter's band and mode). Cluster spots need the cluster connected; WSJT-X needs WSJT-X running; PSK Reporter
  reports of you need PSK Reporter switched on and you transmitting. The **Worldwide feed** (in
  the Propagation card) fills the map within a minute.
- **Few glows, all at country centres:** stations with no locator are placed by their country.
  Load the country data (see [Country data](04-dx-cluster.md#country-data-ctydat)).
- **From my log, nothing:** the log has no QSOs within an hour of this time of day and a month
  of today's date in earlier years, on the bands chosen.

### The sun figures are missing from the panel

The server fetches them from NOAA SWPC over the internet. Point at the line for when they were
last fetched and anything that failed; with no internet connection there is no line. The server
tries again after two minutes.

### The operating panel takes too much room

Press <kbd>F2</kbd> (or **Panel** in the top bar) to hide it, and again to bring it back. On a
squarer screen **Settings, Layout and appearance** can put it at a side instead of below, or the other way
round. See [The operating panel](03-new-qso.md#the-operating-panel).

## Still stuck?

Note what you did, what you expected, and the exact message, and the version shown in the top
bar, and report it on the project's issue tracker.
