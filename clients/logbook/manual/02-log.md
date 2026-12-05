<!-- help-for: log -->
# The log

The **Log** tab lists every QSO in your log, newest first, 50 to a page.

## The columns

| Column | Meaning |
|---|---|
| **Date (UTC)** | The date the QSO started, `YYYY-MM-DD`, in UTC |
| **Time** | Start time, `HH:MM` UTC. Seconds are kept but not shown |
| **Callsign** | The station worked, exactly as logged (`G4ABC/P` and `G4ABC` are different stations) |
| **Band** | For example `20m`. May be empty if only a frequency was logged |
| **MHz** | The frequency, if logged |
| **Mode** | The submode if there is one (FT4, USB), otherwise the mode |
| **Sent**, **Rcvd** | Signal reports sent and received |
| **Name**, **QTH**, **Grid**, **Country** | Details of the other station, typed in or filled in from QRZ.com |

## Moving through the log

- **‹ Newer** and **Older ›** move a page at a time. The count beside them, such as
  *1–50 of 2,315*, shows where you are.
- **Refresh** reloads the page. You rarely need it: the log reloads by itself when a QSO is
  logged, edited, deleted or imported, including QSOs logged by WSJT-X.

## Finding QSOs

The filters above the list narrow it down. They combine: a QSO is shown only if it passes all
of them.

| Filter | Finds |
|---|---|
| **Callsign** | A callsign or pattern. Without wildcards it matches the start, so `VK` finds every VK; `*` matches any run of characters and `?` any one, so `*/P` finds portables |
| **Band** | One band |
| **Mode** | One mode. FT4 finds QSOs logged as FT4, including those logged as MFSK with submode FT4 |
| **From**, **To** | QSOs on or between these dates (UTC). Either can be left empty |
| **Country** | QSOs whose country contains this text, such as `japan` or `russia` |
| **Confirmed** | *Confirmed* or *Not confirmed*, counting the sources chosen under [Settings, Awards](09-settings.md#awards) (LoTW and QSL cards to start with) |
| **Search** | Text in the callsign, name, QTH, grid, state, comment, notes, country, or IOTA, SOTA or POTA reference |

The count then reads, for instance, *1–50 of 312 matching (6,699 in the log)*, and the pages
step through the matching QSOs. **Clear filters** shows the whole log again. The filters are
remembered on this computer: they stay set while you visit other tabs, and when the Logbook is
closed and opened again or updated.

## A QSO's details

Click a row, or move to it with <kbd>Tab</kbd> and press <kbd>Enter</kbd> or
<kbd>Space</kbd>, to open its details underneath. Every field the QSO holds is listed, including
ones the table doesn't show: confirmations, upload status, contest fields, and any ADIF fields
kept from an import (see [Fields kept as written](08-import-export.md#fields-kept-as-written)).
Click the row again to close it.

The field names are the database's own, which mostly follow ADIF. A few worth knowing:

| Field | Meaning |
|---|---|
| `qsl_rcvd`, `lotw_qsl_rcvd`, `eqsl_qsl_rcvd` | Paper, LoTW and eQSL confirmation: `Y` received, `N` not, `R` requested, `I` ignore, `V` verified |
| `qrz_upload_status` | `Y` uploaded to QRZ.com, `M` changed since it was uploaded, `N` never to be uploaded. Not shown at all until a QSO has been uploaded |
| `source` | Where the QSO came from: `wsjtx` for contacts logged by WSJT-X or WS, otherwise `manual` (typed in, or imported) |
| `created_by_client` | Which program created it, such as `logbook` |
| `created_at`, `updated_at` | When the record was created and last changed (UTC) |

## Editing a QSO

Open the QSO's details and choose **Edit**. The New QSO screen opens with the QSO filled in and
the title *Edit QSO with …*. Change what you need and choose **Save changes**, or **Cancel** to
leave it as it was.

Only the fields you actually change are sent to the server, so anything the form doesn't show
(confirmations, extra ADIF fields) is never disturbed. While editing, the clock doesn't follow
the current time and QRZ lookups are not run, so nothing changes unless you change it.

If QRZ.com upload is on, an edited QSO that had already been uploaded is marked to be sent again,
and replaces the copy on QRZ. See [Upload to your QRZ logbook](10-qrz.md#upload-to-your-qrz-logbook).

Leaving the New QSO screen for another tab abandons the edit.

## Looking a QSO up on QRZ.com

Open a QSO's details and choose **Look up on QRZ** to bring in details it lacks, for example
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

Open the QSO's details and choose **Delete**. You are asked *Delete the QSO with …?*; choose
**Yes, delete** to remove it or **Keep it** to change your mind. A deleted QSO cannot be got back,
except from an ADIF export made earlier (see [Backups](13-data-and-privacy.md#backups)).

Deleting a QSO here doesn't remove it from QRZ.com or any other online logbook.

## An empty log

A new log says *The log is empty*. Add a contact under **New QSO**, or bring in a log from
another program under **Import / Export**.
