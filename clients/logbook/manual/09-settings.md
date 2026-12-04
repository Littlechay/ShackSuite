<!-- help-for: settings -->
# Settings

The **Settings** tab has eight sections: Server, Station, QRZ.com, PSK Reporter, Awards,
Alerts, Appearance and Map.

Station, QRZ.com, PSK Reporter and Awards settings are kept by the Shack Server, so every program in the suite shares
them. Server, Alerts, Appearance and Map are choices for this computer and are kept by the
Logbook itself.

The radio's settings are on the **Radio** tab, under **Radio settings** (see
[The radio](07-radio.md#all-the-settings)), and so are the push-to-talk key settings.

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

| Setting | Used for |
|---|---|
| **Callsign** | Shown in the top bar; recorded on each QSO as the station callsign; used to log in to the DX cluster unless you give another; left out of the WSJT-X stations on the map; followed on PSK Reporter |
| **Grid square** | Your position: the map's centre and your mark on it, distances, beam headings and the distance rings. Recorded on each QSO as your grid. 4, 6 or 8 characters, such as `RE68` or `RE68hs` |
| **QTH** | Your town or location, for your own records |
| **Country** | Your country, for your own records |
| **DXCC entity number** | Your entity's ADIF number (for example 170 for New Zealand, 223 for England) |
| **Time zone** | Your local time zone, such as `Pacific/Auckland`. Recorded for later use; times in the log are always UTC |
| **Station name** | A friendly name for the station, such as *Home* or *Club shack* |

Choose **Save station settings**. Until a callsign is saved, a yellow band asks for one.

Changing these doesn't change QSOs already in the log.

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
  only those), eQSL, and QRZ Logbook.

See [Station tiers](12-statuses-and-colours.md#station-tiers) for what the tiers and tags mean.

## Alerts

**Play a sound when a station calls me** plays two short rising tones when a station calls you
in WSJT-X or WS, once per caller. **Play it now** lets you hear it, and set your computer's
volume. With it off, the alert band and the ring on the map still appear. See
[Stations calling you](06-wsjtx.md#stations-calling-you).

## Appearance

**Colour theme** chooses how the Logbook looks:

- **System** follows your computer's light or dark setting, and changes when it does. The note
  underneath says which it is showing now.
- **Light** or **Dark** stays that way whatever your computer is set to.

Both themes use the same checked colours, so statuses and map marks are as easy to tell apart in
either. See [Colours and accessibility](12-statuses-and-colours.md#colours-and-accessibility).

## Map

**Centre the world map on** sets where the map opens:

- **My station's longitude**, worked out from your grid square. Without a grid square the map
  opens on 0° (Greenwich) until you add one.
- **A fixed longitude**, typed in degrees: east positive, west negative, from -180 to 180. For
  example `-75` for North America, `150` for the Pacific. The longitude is shown in words
  beside the box once it is valid.

The map's own **Make default** button sets a fixed longitude to wherever the map is at the time.
See [Choosing where the map opens](05-map.md#choosing-where-the-map-opens).

The map's sources and layers are chosen on the map itself and remembered there.
