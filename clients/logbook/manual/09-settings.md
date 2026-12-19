<!-- help-for: settings -->
# Settings

The **Settings** tab has fourteen sections: Layout and appearance (first, so it is quick to
reach), Server, Station, Equipment, QRZ.com, PSK Reporter, Awards, Logbook of the World, eQSL,
Club Log, QRZ.com background work, Alerts, Watch list and Map.

**Everything is saved as you change it**; there are no Save buttons. A box is saved when you
leave it (Tab, or click elsewhere) or press <kbd>Enter</kbd>; a tick, a list or a button at once.
*Saving…* and then *Saved* show at the foot of the section. If the server won't take a change
(a callsign that isn't one, a height below the ground), it says why in red there, and the change
isn't kept until it is put right. Only the **Server** address waits for **Save and test**, since
changing it moves the Logbook to another server.

Station, Equipment, QRZ.com (and its background work), PSK Reporter, Awards, LoTW, eQSL, Club
Log and the watch list are kept by the Shack Server, so every program in the suite shares them. Server,
Alerts, Layout and appearance, and Map are choices for this computer and are kept by the Logbook itself.

The radio's settings are on the **Radio** tab, under **Radio settings** (see
[The radio](07-radio.md#all-the-settings)), and so are the push-to-talk key settings.

## Layout and appearance

The first section, so it is quick to reach: how the Logbook sits on your screen and how it
looks.

![Settings, Appearance: the colour theme and where the operating panel goes](images/settings-appearance.png)

**Layout profiles** keep whole setups under a name, such as *Home shack* and *Portable*. Type a
name and click **Save the layout now** to keep the layout as it is: the window's place and size
(or that it is docked as a strip or a bar), the size of controls and text, the colour theme and
the operating panel. **Use** puts all of that back at once, **Update** saves the layout now over
that profile, and **Delete** removes it. The profile in use has an outline. If a profile's
window was on a screen that isn't connected now, the rest is applied and the window stays where
it is; a docked profile docks on whichever screen the window is on.

**Window** (in the Logbook's own window, not a browser):

- **Side strip** makes the window a narrow strip down the right of the screen, and **Log bar** a
  short bar along the bottom, both kept on top of other windows, for sharing one screen with
  WSJT-X. **Normal window** (or **Full window** in the top bar) puts it back where it was, at the
  size it was.
- **Keep the Logbook on top of other windows** does just that, docked or not.

**Size of controls** sets how big buttons and fields are, and the space between them. Text stays
the same size.

- **Automatic** uses Compact with a mouse and Comfy on a touch screen, and follows a 2-in-1
  laptop as it changes between the two. The note underneath says which is in use.
- **Compact** fits more on a small screen.
- **Comfy** makes every button and field at least a fingertip high.

**Text size** makes everything larger or smaller, from 80% to 150%. <kbd>Ctrl</kbd>+<kbd>+</kbd>
and <kbd>Ctrl</kbd>+<kbd>−</kbd> do the same on any screen, and <kbd>Ctrl</kbd>+<kbd>0</kbd> goes
back to 100%. The Logbook remembers it. A larger size leaves less room, so the window may take a
narrower shape (see [Small screens and sharing the screen](01-getting-started.md#small-screens-and-sharing-the-screen)).

**Colour theme** chooses how the Logbook looks:

- **System** follows your computer's light or dark setting, and changes when it does. The note
  underneath says which it is showing now.
- **Light** or **Dark** stays that way whatever your computer is set to.
- **High contrast** is white on black, with stronger lines and brighter colours, for bright
  daylight on a laptop screen or for tired eyes.

Every theme uses the same checked colours, so statuses and map marks are as easy to tell apart
in any of them. See [Colours and accessibility](12-statuses-and-colours.md#colours-and-accessibility).

**Operating panel** shows or hides the panel with the log form, the radio and the clock (also
<kbd>F2</kbd>, or **Panel** in the top bar), and chooses where it goes: **Automatic** (beside the
screens on a wide window, below them on a squarer one), **Right**, **Left**, **Above** or
**Below**. See [The operating panel](03-new-qso.md#the-operating-panel).

Below the lists on the DX Cluster and WSJT-X screens, **Key and notes** folds the colour key and
the notes away to one line, giving the list the height; whether each is open is remembered.

## Server

**Shack Server address** is where the Logbook finds the server. It is normally
`http://127.0.0.1:8731`, the server on this computer. Change it only if you have started the
server on another port (with `SHACK_SERVER_PORT`, see
[Data, files and privacy](13-data-and-privacy.md#settings-for-the-server-itself)).

- **Save and test** saves the address and connects to it at once.
- **Reset** puts back the usual address; choose **Save and test** afterwards.

Underneath, the Logbook says whether it is connected, and to which server and API version.

## Station

Your own station. Only the callsign is required, but the grid square matters a great deal.

![Settings, Station: your callsign, grid, country and the bands you work](images/settings-station.png)

| Setting | Used for |
|---|---|
| **Callsign** | Shown in the top bar; recorded on each QSO as the station callsign; used to log in to the DX cluster unless you give another; left out of the WSJT-X stations on the map; followed on PSK Reporter |
| **Grid square** | Your position: the map's centre and your mark on it, distances, beam headings and the distance rings. Recorded on each QSO as your grid. 4, 6 or 8 characters, such as `RE68` or `RE68hs` |
| **QTH** | Your town or location, for your own records |
| **Country** | Your country, for your own records |
| **DXCC entity number** | Your entity's ADIF number (for example 170 for New Zealand, 223 for England) |
| **Time zone** | Your local time zone, such as `Pacific/Auckland`. Recorded for later use; times in the log are always UTC |
| **Station name** | A friendly name for the station, such as *Home* or *Club shack* |

Each is saved as you change it. Until a callsign is saved, a yellow band asks for one.

**Portable, mobile and maritime mobile.** Under the grid square:

- **Use this computer's position** fills in the grid square (six characters) from the computer's
  position, and saves it.
- **Keep it up to date** follows the position: whenever you move into another six-character
  square, the station's grid square is changed and saved by itself, so the map, distances and
  new QSOs follow you, and the server passes it on to WSJT-X (see
  [Your locator](06-wsjtx.md#your-locator-portable-mobile-and-maritime-mobile)). The grid box is
  greyed out while following. The choice is remembered on this computer.

The position comes from the computer's location service (Windows: *Settings, Privacy and
security, Location*, which uses a GPS if the computer has one, otherwise Wi-Fi). A GPS that only
talks NMEA over a serial port isn't read yet. A GPS can take a minute or two to find its
position outdoors.

Changing these doesn't change QSOs already in the log.

### Bands you work

Under **Bands you work**, pick the bands your station is on: LF to HF in one row, VHF and up in
the next. Then everywhere a band is offered or charted, only those appear:

- the band lists on **New QSO** and the operating panel, and the **Band** filter on the Log
- the band chips on the **DX Cluster**; with none picked there, it lists spots on your bands only
- the **Band** choice on the Awards tab
- the band and mode slots in a station's details, the **Forecast now** bands, the day chart and
  the greyline times
- on the Map, the **Shade** band list, the forecast band and the propagation band strip

The propagation forecasts cover 160 m to 6 m. If you pick only VHF bands, they show every HF band
rather than nothing. A band you're on (set by the radio, say) is always shown, even if it isn't one
of yours.

Nothing is hidden from the log itself: QSOs on other bands stay in it, count towards awards, and
can be found by typing `band:160m` in the log's search box. Choose **Show every band** to go back
to every band. The choice is kept by the server, so every Logbook connected to it uses it.

## Equipment

Your radios and antennas. The propagation forecasts use them, and QSOs record them. Until you
add one, the operating panel and New QSO show **Set up radios and antennas**, which brings you
here. A new radio or antenna starts with a name such as *Radio 2*; change it to how it is to
appear in the log.

**Radios.** A name as it is to go in the log (*IC-7300*, *K3 + KPA500*) and the power you usually
run with it. The power in use starts at that and can be changed in the operating panel or on New
QSO.

**Antennas.** For each: a name as it is to go in the log, its type, the figures the type needs,
the ground under it, which way it points, and the bands it is used on (none chosen: any band).
The types:

| Type | Asks for | Notes |
|---|---|---|
| **Dipole** | height | Horizontal half-wave; a fan or trap dipole on each of its bands. *Broadside* is the direction at right angles to the wire |
| **Inverted V** | apex height | Lower in effect than the apex, and fuller off the ends than a dipole |
| **End-fed wire** | height | End-fed half-wave or random wire, run roughly level |
| **Vertical** | base height, radials | Quarter-wave; base 0 for one on the ground. The ground matters most for these: by the sea it is several dB up at low angles on one on dry ground |
| **Yagi**, **Quad** | elements, height | Typical gain, beamwidth and front-to-back for the number of elements |
| **Hex beam**, **Moxon** | height | Two-element beams |
| **Magnetic loop** | diameter, height | Upright. Its efficiency falls steeply as the band gets lower: a 1 m loop loses about 9 dB on 40 m and 2 dB on 20 m |
| **Custom** | gain, beamwidth, front-to-back, height, losses, polarisation | Anything else, from a data sheet or a NEC model. A beamwidth of 360 is all round |
| **Reference** | nothing | 2 dBi every way, what forecasts assumed before antennas could be set |

The height is above the ground under the antenna, and the gain the model works out depends on it
at each angle: a dipole half a wavelength up radiates best at about 30°, a low one straight up
(good for nearby stations, poor for DX). A beam **on a rotator** is taken to be turned towards
each path; a fixed one counts the direction it points.

The ground is taken as flat all round for now. Hills, and slopes down to the sea, are to come.

**The station at the other end** is what forecasts assume of the station you work: its power and
antenna, averaged all round as which way it points isn't known. **Both ways must work** makes the
forecast count the weaker of your signal there and theirs here.

Choose which radio, antenna and power are in use in the operating panel or on New QSO. The
antenna is remembered for each band, so going back to 20 m brings back the beam. Equipment is kept
by the server, so every Logbook connected to it shares it.

## QRZ.com

Your QRZ.com username, password and logbook API key, for callsign lookups and uploading your
log. This section has its own chapter: [QRZ.com](10-qrz.md).

## PSK Reporter

**Show who hears my signal on the map, from PSK Reporter's live feed** switches the server's
link to PSK Reporter on or off. It takes effect at once; there is no Save button.

The line underneath says how the link stands:

| Status | Meaning |
|---|---|
| *Off.* | Switched off |
| *Waiting for your callsign* | Switched on, but there is no station callsign above |
| *Connecting to PSK Reporter for …* | Opening the link |
| *Connected, following …* | Working. It also says how many reports have come in during the last two hours, and when the latest arrived |
| *Can't reach PSK Reporter: …* | The feed couldn't be reached (no internet, or the feed is down). It tries again by itself |

The credit line underneath is the one PSK Reporter and its live feed ask to be shown with the
data. What the reports look like on the map is described in
[PSK Reporter](05-map.md#psk-reporter).

## Awards

Which awards spots and decodes are checked against, and which confirmations count. Changes are
saved as soon as you tick or untick a box, and spots and decodes use them from then on.

- **Look for**: DXCC, WAZ (CQ zones), ITU zones, WAS (US states), grid squares, WPX (prefixes),
  IOTA (islands), SOTA (summits) and POTA (parks). All are ticked to start with. Untick the ones
  you don't want: their tags go, and they no longer make a station *needed*.
- **A QSO counts as confirmed by**: LoTW and QSL cards (ticked to start with, as DXCC accepts
  only those), eQSL, and QRZ Logbook. This is the same choice as **Counts** on the Log and the
  Awards tab, and applies everywhere: the log's colours, award progress, and spots and decodes.

See [Station tiers](12-statuses-and-colours.md#station-tiers) for what the tiers and tags mean.

## Logbook of the World (LoTW)

Your LoTW login for downloading confirmations, and TQSL, the Station Location and the start date for
uploading, each of which can run by itself. See [Logbook of the World](16-awards-and-lotw.md#logbook-of-the-world).

## eQSL

Your eQSL login (and QTH nickname, if you have more than one), and the callsign and start date for
uploading. Uploading and downloading can each run by itself. See [eQSL](16-awards-and-lotw.md#eqsl).

## Club Log

The callsign of your Club Log log and the API token you made on Club Log, and the start date for
uploading. Uploading and downloading matches can each run by itself. See
[Club Log](16-awards-and-lotw.md#club-log).

## QRZ.com background work

Automatic lookups of stations on the air, downloading confirmations, and the fix for countries
taken from QSL addresses. See [Background work](10-qrz.md#background-work).

## Alerts

Four sounds, each with its own **On** box, **Volume** slider and **Test** button:

| Sound | When | Starts |
|---|---|---|
| Two rising tones | A station calls you in WSJT-X or WS (once per caller) | On |
| Four rising tones | A **new country** is heard in WSJT-X or spotted on the cluster | On |
| Two tones, a fifth apart | **Another country need**: an unconfirmed country, or a country new on the band or mode | Off |
| Two-tone warble | A station on your **watch list** is heard or spotted | On |

A station that is both on the watch list and a new country plays the watch-list sound. Each
station sounds at most once per band in 15 minutes, however often it is decoded or spotted, and
never for the station you are working or for yourself. The sounds are only for spots and decodes
arriving while the Logbook is open. With a sound off, everything on screen still shows: the
calling band, the ring on the map, the tier colours and tags. These choices are kept on this
computer. Sound may not play until you have clicked somewhere in the Logbook once.

## Watch list

Stations to look out for, kept by the server. Each entry is:

- a **callsign or prefix**, matching every callsign that starts with it (`VP8` matches `VP8LP`
  and `VP8/G4ABC`), or a **pattern** with `*` (any run of characters) and `?` (any one character)
  that must match the whole callsign (`*/MM` for maritime mobile, `3Y0?`);
- an optional **note**, shown with the station (`Bouvet DXpedition`);
- **On**, to pause an entry without deleting it.

Spots and decodes from a station on the list get a **★** tag with the note, and can sound the
watch-list alert.

## Map

**Centre the world map on** sets where the map opens:

- **My station's longitude**, worked out from your grid square. Without a grid square the map
  opens on 0° (Greenwich) until you add one.
- **A fixed longitude**, typed in degrees: east positive, west negative, from -180 to 180. For
  example `-75` for North America, `150` for the Pacific. The longitude is shown in words
  beside the box once it is valid.

The map's own **Set default** button (the pin) sets a fixed longitude to wherever the map is at the time.
See [Choosing where the map opens](05-map.md#choosing-where-the-map-opens).

The map's sources, layers and shading, and where its key is, are chosen on the map itself and
remembered there.
