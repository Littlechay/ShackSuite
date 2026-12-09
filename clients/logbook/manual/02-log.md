<!-- help-for: log -->
# The log

The **Log** tab is where you look after your log: find QSOs, see at a glance which are
confirmed and how, keep track of cards and LoTW, and change many QSOs at once. It has the whole
window to itself: the operating panel (log form, radio and clock) is hidden here. To have the
panel on the Log too, choose **Panel** at the top right (or press <kbd>F2</kbd>); it is hidden again
the same way.

The screen has four parts: the **views** down the left, the **filter bar** and **totals** above the
list, the **list** itself, and, once you pick a QSO, the **QSO** beside the list.

![The Log tab: views on the left, the filter bar and totals, and the list](images/log.png)

## Views

The list on the left is a set of ready-made views, each with how many QSOs it holds:

| View | Shows |
|---|---|
| **All QSOs** | The whole log, newest first |
| **Today** | Today's QSOs (UTC): the day's run |
| **Last 7 days** | The last week |
| **Unconfirmed** | QSOs not confirmed by any of the sources that count (see [What counts as confirmed](#what-counts-as-confirmed)) |
| **LoTW: waiting** | Uploaded to LoTW and not yet confirmed there |
| **LoTW: not uploaded** | Not yet sent to LoTW |
| **Cards to send** | QSL cards the other station asked for, or that you queued |
| **Cards out** | Cards you sent with none back yet |
| **Cards to ask for** | QSOs Club Log has found in the other station's log, with no card and none asked for, in a country you haven't confirmed yet: the cards worth requesting, through the station's OQRS (see [Club Log](16-awards-and-lotw.md#club-log)) |
| **Confirmed** | QSOs confirmed by a source that counts |

Choose a view to show it. A view is just a set of filters, so you can narrow it further with the
filter bar. When the filters don't match any view, **+ Save these filters as a view** appears
under the list: give the view a name and it joins the list, with its count, on this computer.
**×** beside one of your own views removes it.

## Finding QSOs

The filter bar narrows the list. Everything in it combines: a QSO is shown only if it passes all
of it.

- **The search box** takes a callsign, words, or filters typed as `name:value`. Press
  <kbd>/</kbd> anywhere on the Log to jump to it.
  - A callsign or pattern finds callsigns. Without wildcards it matches the start, so `VK` finds
    every VK; `*` matches any run of characters and `?` any one, so `*/P` finds portables.
  - Other words are found in names, QTHs, grids, states, comments, notes, countries and IOTA,
    SOTA or POTA references.
  - Typed filters: `band:20m,40m`, `mode:cw`, `country:japan` (use `_` for spaces:
    `country:new_zealand`), `from:2026-01-01`, `to:2026-06-30`, and confirmations such as
    `lotw:rcvd`, `lotw:not_sent`, `card:to_send`, `card:sent`, `eqsl:rcvd`, `qrz:rcvd`, `clublog:rcvd` (or `cl:rcvd`). `!lotw`
    means *not confirmed on LoTW*. Anything the box doesn't understand is pointed out under it.
- **Band** and **Mode** choose one or several. FT4 finds QSOs logged as FT4, including those logged
  as MFSK with submode FT4.
- **Dates** (UTC): today, yesterday, the last 7 or 30 days, this year, or between two dates.
- **QSL** narrows by confirmations: confirmed or not by any source, or service by service (LoTW,
  QSL card, eQSL, QRZ, Club Log): confirmed, not confirmed, sent, not sent, and for cards *to
  send*, *asked for* and *not asked*. **Would be new** keeps only QSOs that would give a
  confirmation you don't have yet: of their **Country**, or of their **Country on the band**.
- **Counts** chooses what counts as confirmed (see below).
- **Clear** shows the whole log again. **Columns** chooses which columns the list shows.

The filters are remembered on this computer: they stay set while you visit other tabs, and when
the Logbook is closed and opened again or updated.

## Totals

Above the list, a line adds up what is shown: QSOs, different callsigns, countries, how many are
confirmed, and over how many days. The busiest bands follow; click one to show only that band.
On the right, small bars show QSOs per day for the most recent days in the list. Point at one for
the date and count, click it to show that day. With **Today** chosen, this is your day's run.

## The list

The whole log (or all that matches) is one list: scroll as far as you like, no pages. Click a
column heading with an arrow to sort by it (date, callsign, band, frequency, mode, name, grid or
country); click again to reverse it.

### Confirmation colours and the QSL column

Each row is tinted by its confirmations:

| Row | Means |
|---|---|
| Pastel green | Confirmed by a source that counts |
| Pastel blue | Confirmed, and award credit granted (a `V`, or LoTW's credit) |
| Orange mark on the left edge | Waiting: a card sent with none back, or a confirmation asked for |
| No tint | Not confirmed by any source that counts |

The **QSL** column has a letter for each service: **L** LoTW, **C** QSL card, **E** eQSL, **Q** QRZ, **CL** Club Log.

| Letter | Means |
|---|---|
| Faint, dashed | Nothing sent |
| Outlined | Sent or uploaded |
| Orange outline | A card to send (asked for, or queued), or a confirmation asked for |
| Solid green | Confirmed |
| Green outline | Confirmed, by a source you don't count |
| Solid blue | Award credit granted |

Point at a letter for the date and, for cards, how it went (bureau, direct, electronic or
manager). The colours also say *confirmed* in words in the QSO's panel, so you never need to rely
on colour alone. See [Statuses and colours](12-statuses-and-colours.md#the-log).

### What counts as confirmed

**Counts** on the filter bar has a switch for each source: **LoTW**, **QSL card**, **eQSL** and
**QRZ**. A QSO is *confirmed* when any switched-on source has confirmed it. This is one choice for
the whole program: it decides the colours here, the **Confirmed** and **Unconfirmed** views, the
progress on the **Awards** tab, and the colours of spots and decodes. It is the same choice as
*A QSO counts as confirmed by* under [Settings, Awards](09-settings.md#awards).

If any confirmation is good enough for you, switch all four on. Award sponsors have their own
rules (DXCC, for example, takes only LoTW and cards), but this is your log and your progress.

## A QSO's details

Click a row, or move to it with the arrow keys and press <kbd>Enter</kbd>, to open the QSO beside
the list. Click the row again, choose **×**, or press <kbd>Esc</kbd> to close it. With it open,
the arrow keys move from QSO to QSO and the panel follows.

![A QSO picked in the log, with its confirmations and details beside the list](images/log-details.png)

The panel shows:

- **The QSO**: callsign, date and time, band, frequency, mode and reports, and whether it is
  confirmed, and by what.
- **Confirmations**, service by service, *Sent* and *Received*. Click to change them; each click
  saves at once, with today's date where a date is needed, and can be undone (see
  [Undo](#undo)).
  - **LoTW**: uploaded or not; confirmed, or confirmed with award credit.
  - **Card**: sent: queued, *wanted* (the other station asked for your card) or sent; received:
    asked for, arrived, or arrived with award credit. Once a card is sent or received, choose how
    it went or came: bureau, direct, electronic or via the manager.
  - **eQSL**: sent, received.
  - **QRZ**: shown, not changed here: uploads and confirmations come from QRZ itself (see
    [QRZ.com](10-qrz.md)).
  - **QSL via**: the manager or route, such as `M0OXO` or `direct only`. Saved when you leave the box.
- **Details** awards count: country, DXCC number, continent, zones, grid, state, county, IOTA, POTA,
  SOTA, and the name, QTH, power, comment, notes, your callsign and grid, and where the QSO came
  from.
- **Edit**, **Look up on QRZ** and **Delete**.
- **All fields**: every field the QSO holds, under the database's own names (mostly ADIF), including
  ADIF fields kept from an import (see [Fields kept as written](08-import-export.md#fields-kept-as-written)).

A few field names worth knowing:

| Field | Meaning |
|---|---|
| `qsl_rcvd`, `lotw_qsl_rcvd`, `eqsl_qsl_rcvd` | Paper, LoTW and eQSL confirmation: `Y` received, `N` not, `R` requested, `I` ignore, `V` verified (credit granted) |
| `qsl_sent` | `Y` sent, `Q` queued, `R` requested by the other station |
| `qsl_sent_via`, `qsl_rcvd_via` | How a card went or came: `B` bureau, `D` direct, `E` electronic, `M` manager |
| `qrz_upload_status` | `Y` uploaded to QRZ.com, `M` changed since it was uploaded, `N` never to be uploaded. Not shown at all until a QSO has been uploaded |
| `source` | Where the QSO came from: `wsjtx` for contacts logged by WSJT-X or WS, otherwise `manual` (typed in, or imported) |
| `created_by_client` | Which program created it, such as `logbook` |
| `created_at`, `updated_at` | When the record was created and last changed (UTC) |

## Changing many QSOs at once

Tick the box at the start of each row you want, or:

- <kbd>Ctrl</kbd>+click (<kbd>Cmd</kbd>+click on a Mac) a row to add it or take it away,
- <kbd>Shift</kbd>+click to take in every row from the last one you clicked,
- <kbd>Space</kbd> on the row with the focus,
- the box in the heading, or **Select all** in the bar below, for every QSO the filters show.

The bar under the list then says how many are selected and offers:

- **Card**: sent via the bureau, sent direct, queue to send, asked for a card, card received, or
  clear what was sent or received.
- **LoTW**: mark uploaded, mark not uploaded (so it is sent again), mark confirmed, clear confirmed.
- **eQSL**: mark sent, mark received, clear received.
- **Clear selection**.

Dates are set to today. With nothing selected, the same actions apply to the row with the focus,
so marking a pile of cards is quick from the keyboard:

| Key | Does |
|---|---|
| <kbd>S</kbd> | Card sent via the bureau |
| <kbd>D</kbd> | Card sent direct |
| <kbd>Q</kbd> | Card queued to send |
| <kbd>R</kbd> | Card received |
| <kbd>L</kbd> | Confirmed on LoTW |

### Undo

Every change made here, to one QSO or many, can be undone: the bar under the list says what was
done, with **Undo**, for 20 seconds or until the next change.

## Editing a QSO

Open the QSO beside the list and choose **Edit**. The New QSO screen opens with the QSO filled in and
the title *Edit QSO with …*. Change what you need and choose **Save changes**, or **Cancel** to
leave it as it was.

Only the fields you actually change are sent to the server, so anything the form doesn't show
(confirmations, extra ADIF fields) is never disturbed. While editing, the clock doesn't follow
the current time and QRZ lookups are not run, so nothing changes unless you change it.

If QRZ.com upload is on, an edited QSO that had already been uploaded is marked to be sent again,
and replaces the copy on QRZ. See [Upload to your QRZ logbook](10-qrz.md#upload-to-your-qrz-logbook).

Leaving the New QSO screen for another tab abandons the edit.

## Looking a QSO up on QRZ.com

Open a QSO beside the list and choose **Look up on QRZ** to bring in details it lacks, for example
after importing a bare log from another program. It needs QRZ.com lookups set up (see
[QRZ.com](10-qrz.md)).

The QSO is compared with what QRZ.com has for its callsign, field by field: **name**, **QTH**,
**grid**, **state**, **country**, **DXCC entity** and **IOTA**.

- **Fields the QSO leaves empty** are filled in from QRZ.com without asking.
- **Fields where the two agree** are left alone. Differences of capital letters and spacing don't
  count, so `fred lloyd` agrees with `Fred Lloyd`.
- **Fields where the two disagree** are listed side by side, *In the log* and *On QRZ.com*, and
  you choose which to keep for each. The log's value is chosen to start with. Choose **Save** to
  apply your choices (and the empty fields), or **Cancel** to change nothing at all.

If there is nothing to disagree about, the details are filled in straight away. Either way a line
under the buttons says what happened, for example *Updated QTH, state and grid from QRZ.com*, or
*This QSO already agrees with QRZ.com*.

Bear in mind that QRZ.com shows where a station is **now**. If it has moved since you worked it,
the log's QTH and grid are the right ones for that QSO: keep them.

Nothing else on the QSO changes: not the callsign, time, band, mode, reports or confirmations.
As with an edit, if the name, QTH or grid of a QSO already uploaded to your QRZ logbook changes,
it is sent again with its new details.

## Deleting a QSO

Open the QSO beside the list and choose **Delete**. You are asked *Delete this QSO?*; choose
**Yes, delete** to remove it or **Keep it** to change your mind. A deleted QSO cannot be got back,
except from an ADIF export made earlier (see [Backups](13-data-and-privacy.md#backups)).

Deleting a QSO here doesn't remove it from QRZ.com or any other online logbook.

## An empty log

A new log says *The log is empty*. Add a contact under **New QSO**, or bring in a log from
another program under **Import / Export**.
