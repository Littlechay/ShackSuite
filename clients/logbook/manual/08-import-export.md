<!-- help-for: adif -->
# Import and export

The **Import / Export** tab moves QSOs in and out of the log as **ADIF** files, the standard
format every logging program and online logbook reads and writes.

Typical uses:

- bringing your old log over from another program;
- pulling **confirmations** in from LoTW, QRZ.com, eQSL or Club Log, by downloading your log
  from the service as ADIF and importing it over the log you already have;
- making a **backup** of the log;
- giving your log to another program or a contest robot.

![The Import / Export tab](images/import-export.png)

## Importing a file

1. Choose **Choose an ADIF file, or drop it here**, and pick the file, or drag it onto that
   box. Files ending `.adi`, `.adif` or `.txt` are offered.
2. Choose what should happen to QSOs that are **already in the log** (see below). For a
   first import into an empty log, it makes no difference.
3. Choose **Preview changes** to see what would happen without changing anything, or **Import**
   to go ahead.
4. Read the report. After a preview, **Import now** imports with the same choices.

An import is all or nothing: if the file is damaged or something goes wrong, nothing at all is
imported. Individual records that can't be used are skipped and listed, and the rest go in.

### If a QSO is already in the log

A record in the file **matches** a QSO in the log when they have the same callsign and mode, the
same band (or either has none), and start times within 5 minutes of each other (see
[Matching](#matching)). What happens to a match depends on your choice:

| Choice | New QSOs | QSOs already in the log |
|---|---|---|
| **Update existing QSOs** (the usual choice) | Added | Details the log lacks are filled in: names, grids, QSL and LoTW confirmations and so on. Nothing you have entered is ever replaced, and a confirmation is never undone |
| **Overwrite with the imported data** | Added | The file's values replace the log's. Use it when the file is the better record |
| **Add new QSOs only** | Added | Left exactly as they are |

Whichever you choose, a QSO's **callsign, date, time and mode never change**, nor does where it
came from.

Confirmations follow their own rule in **Update**: QSL, LoTW, eQSL, Club Log and QRZ statuses
are taken from the file, except that a confirmed `Y` or `V` is never turned back into anything
else. Their dates come along with them.

Importing the same file twice changes nothing the second time.

### Matching

Open **Matching** to change how far apart start times may be and still count as the same QSO:
0 to 60 minutes, 5 by default. Logs kept by hand are often a few minutes out; WSJT-X's are
exact. Matching works across midnight.

Matching is one to one. Each QSO in the log can be matched by only one record, and only QSOs that
were in the log before the import started can match. So two genuine QSOs with the same station a
minute apart, both in the file, stay two QSOs.

## The import report

| Line | Meaning |
|---|---|
| **added** | New QSOs |
| **updated** | QSOs in the log that gained or changed details |
| **already up to date** | Matched QSOs the file had nothing to add to |
| **already in the log** | With *Add new QSOs only*: matched QSOs left alone |
| **unusable** | Records skipped because they lack a callsign, mode, date, time, or band or frequency, or because one of those is invalid |
| **records in the file** | The total |

After a preview the report starts *Preview only. Nothing has been changed yet*, and its lines
read *would be added*, *would be updated*.

Below the counts:

- **Details filled in or changed** lists each field the import changed, with how many QSOs. For
  example `lotw_qsl_rcvd × 214` after importing from LoTW.
- **Other fields kept as written** lists fields the Logbook doesn't use yet. See below.
- **Messages** explains each skipped record and each value that was dropped. The first 200 are
  listed.
- A warning appears if the file ends part-way through a record; that last record isn't imported.

### Fields kept as written

ADIF has hundreds of fields, and other programs add their own. Nothing is thrown away: any field
the Logbook doesn't use yet is stored with the QSO exactly as it was in the file, shown in the
QSO's details in the Log, and written back out when you export. The same happens to a value that
couldn't be understood, such as a malformed grid square: the QSO is imported without it, and the
original text is kept.

Only the file's header (program name, version, creation time) is not kept.

### Lenient but careful

The importer accepts what real files contain:

- Field lengths counted in characters as well as bytes (QRZ.com counts characters, which differs
  for accented and non-Latin names).
- Files in UTF-8 or the older Windows (Western European) encoding, and a mixture of both.
- Upper or lower case field names and values. Callsigns are put into capitals and grids into the
  usual form.
- Missing band: allowed if there is a frequency.

An invalid optional field is dropped with a message, and the rest of the QSO is imported. A
record missing any of the five essentials (callsign, mode, date, time, band or frequency) is
skipped.

## Exporting the log

**Export the log** downloads the whole log as an ADIF file, `shack-suite.adi`, to your downloads
folder. Rename it with the date if you keep several. Every QSO is
included, with every field it holds, including fields kept from imports.

The file also carries four fields of the Logbook's own (`APP_SHACKSUITE_CREATED_AT`,
`APP_SHACKSUITE_UPDATED_AT`, `APP_SHACKSUITE_SOURCE` and `APP_SHACKSUITE_CLIENT`). Other programs
ignore them; they let an export be imported into an empty log and reproduce it exactly, which
makes an export a complete backup. See [Backups](13-data-and-privacy.md#backups).

The file is UTF-8, so accented names come through correctly in modern programs.

## Not yet done

- Cabrillo export for contests.
- Exporting part of the log (a date range, a band).
- `CONTEST_ID` is kept but not yet linked to a contest.
- A QSO logged with only a frequency is exported without a band.
