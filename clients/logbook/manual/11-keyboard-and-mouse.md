<!-- help-for: none -->
# Keyboard and mouse

Everything the Logbook does with keys and the mouse, screen by screen. <kbd>Tab</kbd> and
<kbd>Shift</kbd>+<kbd>Tab</kbd> move between fields and buttons everywhere, and <kbd>Space</kbd>
or <kbd>Enter</kbd> presses the button that has the focus.

## Everywhere

| Key | Does |
|---|---|
| <kbd>F1</kbd> | Opens the manual at the chapter for the screen you are on. Pressed in the manual, goes back to that screen |
| <kbd>F2</kbd> | Shows or hides the operating panel (log form, radio and clock). On the Log it is hidden to start with. See [The operating panel](03-new-qso.md#the-operating-panel) |
| <kbd>F11</kbd> | Full screen: the Logbook fills the screen, with no title bar or taskbar. <kbd>F11</kbd> again goes back to a window |
| <kbd>Ctrl</kbd>+<kbd>1</kbd> to <kbd>Ctrl</kbd>+<kbd>9</kbd> | The screens in the order of the tabs: <kbd>1</kbd> the Log, <kbd>2</kbd> New QSO, and so on, even those in **More**. In the companion strip, the strip's own buttons |
| <kbd>Ctrl</kbd>+<kbd>+</kbd>, <kbd>Ctrl</kbd>+<kbd>−</kbd> | Text larger or smaller. See [Layout and appearance](09-settings.md#layout-and-appearance) |
| <kbd>Ctrl</kbd>+<kbd>0</kbd> | Text back to 100% |
| <kbd>`</kbd> (held) | Push to talk: transmits while held, once the radio is connected. The key can be changed or switched off on the Radio tab. See [Push to talk](07-radio.md#push-to-talk) |

## Log

| Key or action | Does |
|---|---|
| Click a row | Opens the QSO beside the list, or closes it |
| <kbd>↑</kbd> <kbd>↓</kbd>, <kbd>Page Up</kbd> <kbd>Page Down</kbd>, <kbd>Home</kbd> <kbd>End</kbd> | Move through the list (click it first). With a QSO open, it follows |
| <kbd>Enter</kbd> | Opens or closes the QSO with the focus |
| <kbd>Esc</kbd> | Closes the QSO; pressed again, clears the selection |
| <kbd>Space</kbd>, <kbd>Ctrl</kbd>+click, <kbd>Shift</kbd>+click | Selects QSOs: one, one more, or a run |
| <kbd>S</kbd> / <kbd>D</kbd> / <kbd>Q</kbd> / <kbd>R</kbd> / <kbd>L</kbd> | Card sent via the bureau / sent direct / queued / received; LoTW confirmed. For the selection, or the QSO with the focus |
| <kbd>/</kbd> | Jumps to the search box |
| Click a column heading | Sorts by it; again, the other way |
| **Undo** under the list | Undoes the last change to confirmations |
| **Look up on QRZ** beside the list | Fills in what the QSO lacks from QRZ.com, and asks where they disagree |

## Awards

| Action | Does |
|---|---|
| Click an award's card | Lists every target, band by band |
| Click a worked row | Shows its QSOs on the Log (DXCC, prefixes, islands, parks, summits, grid squares) |

## New QSO

| Key or action | Does |
|---|---|
| <kbd>Enter</kbd> | Logs the QSO (or saves the changes when editing), from any box |
| <kbd>Esc</kbd> | Clears the form for the next QSO (the same as **Clear**). Not while editing a logged QSO |
| Pause typing the callsign | Looks it up on QRZ.com after 0.7 seconds |
| Leave the callsign box | Looks it up straight away |
| Type in the date or time | Stops them following the clock. **Use current time** restarts it |
| Type a frequency | Sets the band to match |

## DX Cluster

| Key or action | Does |
|---|---|
| Double-click a spot | Starts a QSO with that station, in the operating panel (or New QSO with the panel hidden) |
| **Tune** on a spot | Tunes the radio to it |
| Click a station card | Tunes the radio to it, or with no radio connected starts a QSO with it |
| Double-click a station card | Starts a QSO with that station, in the operating panel (or New QSO with the panel hidden) |
| Right-click a spot or card, or the menu key | Opens the [station menu](05-map.md#the-station-menu-and-the-propagation-card): its propagation card, or copy the callsign |
| Point at the station cards | Holds them in place until the pointer leaves |
| <kbd>Tab</kbd> to a card, then <kbd>Enter</kbd> | The same as clicking it |
| Click a mode or band chip | Shows only that mode or band; click again to remove it |
| <kbd>Enter</kbd> in the console's command box | Sends the command to the node |

## Map

Click the map first so it has the keyboard focus.

| Key or action | Does |
|---|---|
| Drag | Moves the map |
| <kbd>←</kbd> <kbd>→</kbd> <kbd>↑</kbd> <kbd>↓</kbd> | Moves the map a little |
| <kbd>Shift</kbd>+arrow | Moves the map further |
| Scroll, or pinch | Zooms about the pointer |
| Double-click | Zooms in on that place |
| <kbd>Shift</kbd>+double-click | Zooms out |
| <kbd>+</kbd> or <kbd>=</kbd> | Zooms in on the centre |
| <kbd>-</kbd> | Zooms out from the centre |
| <kbd>Home</kbd> | Back to the default centre and the whole world |
| Point at a station | Shows its details, path, distance and headings below the map |
| Point anywhere else | Shows the locator, position, distance and headings |
| Click a ◆ (WSJT-X station) | Asks WSJT-X to call it |
| Right-click a station | Opens the [station menu](05-map.md#the-station-menu-and-the-propagation-card) |
| Right-click anywhere else | Opens the menu for [that place](05-map.md#a-place-with-no-station): its propagation forecast, or copy its locator |
| Point anywhere, with shading on | Also says what is shaded there: *Japan: confirmed*, *JN78: not worked* |
| Drag the key's handle (⠿) | Moves the key; <kbd>Tab</kbd> to the handle and use the arrow keys, <kbd>Home</kbd> puts it back |
| Double-click the key's title | Puts the key back in its corner |
| **Hide** / **Show** on the key | Folds the key to its title, or opens it |

## WSJT-X

| Key or action | Does |
|---|---|
| Double-click a decode | Asks WSJT-X to call that station (the same as **Call**) |
| **Stop TX** (status strip, top bar, map or operating panel) | Stops WSJT-X transmitting at once (its Halt Tx) |
| Click a station card | Asks WSJT-X to call that station |
| Right-click a card or decode, or the menu key | Opens the [station menu](05-map.md#the-station-menu-and-the-propagation-card), without calling the station |
| Point at the station cards | Holds them in place until the pointer leaves |
| <kbd>Tab</kbd> to a card, then <kbd>Enter</kbd> | The same as clicking it |
| **Log…** beside the station you're working | Starts a QSO with it, in the operating panel (or New QSO with the panel hidden) |

## Radio

| Key or action | Does |
|---|---|
| <kbd>Enter</kbd> in the Frequency box | Tunes the radio |
| Hold **Hold to transmit** | Transmits while held |
| **Change key**, then a key | Chooses the PTT key; <kbd>Esc</kbd> cancels |
| Click the radio in the top bar | Goes to the Radio tab |

## Import / Export

| Key or action | Does |
|---|---|
| Drop a file on the import box | Chooses it for import |

## Help

| Key | Does |
|---|---|
| <kbd>/</kbd> | Jumps to the search box |
| <kbd>Esc</kbd> in the search box | Clears the search |
| <kbd>Alt</kbd>+<kbd>←</kbd> | Back to the page you were reading before following a link |
| <kbd>F1</kbd> | Back to the screen you came from |
