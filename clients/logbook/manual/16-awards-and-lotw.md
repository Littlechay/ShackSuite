<!-- help-for: awards -->
# Awards and LoTW

The **Awards** tab shows how far your log has got towards the big awards. It counts your own
progress, from your own log, with whatever confirmations you count. It doesn't apply for awards
or keep track of what a sponsor has credited.

## The awards

| Award | Counts | Out of |
|---|---|---|
| **DXCC** | DXCC entities (countries on the DXCC list) | The entities in the country data |
| **DXCC Challenge** | Each entity once per band, 160 m to 6 m (not 60 m) | Ten bands for each entity |
| **Worked All Zones** | The 40 CQ zones | 40 |
| **ITU zones** | ITU zones 1 to 90 | 90 |
| **Worked All States** | The 50 US states (USA, Alaska and Hawaii, from the QSO's state) | 50 |
| **Worked All Continents** | Africa, Asia, Europe, North America, Oceania, South America | 6 |
| **WPX prefixes** | Callsign prefixes, by the CQ WPX rules | No limit |
| **IOTA islands** | IOTA references logged with the QSO | No limit |
| **POTA parks** | Parks logged with the QSO (each park of a two-park activation counts) | No limit |
| **SOTA summits** | Summits logged with the QSO | No limit |
| **Grid squares** | Four-character Maidenhead squares | No limit |

Countries, zones and continents come from the country data (see
[Country data](15-glossary.md#country-data-ctydat-ctycsv)), so the Awards tab needs it loaded;
zones logged with a QSO (from LoTW or an import) take precedence. States, references and grid
squares come from the QSO's own fields: QRZ.com lookups and LoTW downloads fill them in.

## The award cards

Each award has a card:

![The Awards tab, one card per award](images/awards.png)

- **The rings**: the outer ring (amber) is how many you have worked, the inner ring (green) how many
  are confirmed, each against the whole (or the next milestone, for awards without a limit). The
  number in the middle is the share confirmed, or the count.
- **Confirmed** and **worked** counts.
- **To go**: how many more confirmations reach the next milestone (DXCC 100, 150, 200…; WAZ 10, 20,
  30, 40 and so on), and how many you have worked that are still waiting for a confirmation.
- **Latest**: the newest targets worked for the first time.
- **★ Complete** once every one is confirmed.

**Band** and **Mode** at the top narrow every card to one band or mode group: *DXCC on 40 m*, or
*WAZ on CW*. **Counts** chooses which confirmations count; it is the same switch as on the Log (see
[What counts as confirmed](02-log.md#what-counts-as-confirmed)).

When you open the Awards tab after reaching a milestone, a banner at the top says so.

## One award in full

Click a card to see every target, worked or not:

![DXCC in full: every entity, its status and which bands it is confirmed on](images/award-dxcc.png)

- **All**, **Not worked**, **Worked, not confirmed** and **Confirmed** choose which to list, each with
  its count. **Find** narrows the list by name or reference.
- One column per band worked, and one each for CW, phone and digital: **C** confirmed (green),
  **W** worked, empty not worked. This is where to look for *new band* and *new mode* slots.
- How many QSOs count, and when it was first worked.
- For DXCC, prefixes, islands, parks, summits and grid squares, click a worked row to show its QSOs
  on the Log (DXCC finds them by the country logged with each QSO).

DXCC Challenge shows worked and confirmed band by band instead.

**‹ All awards** goes back to the cards.

## Logbook of the World

The Logbook talks to ARRL's Logbook of the World (LoTW) by itself: it downloads your confirmations,
and uploads new QSOs through TQSL. Set it up under **Settings**, **Logbook of the World (LoTW)**.

![Settings, Logbook of the World: the login for downloads, TQSL for uploads, and what has been done](images/settings-lotw.png)

### Downloading confirmations

Downloading needs only your **LoTW username and password** (the website login, not your certificate).
Enter them (each is saved as you leave its box), then choose **Check login and TQSL** to try them.

**Download confirmations now** asks LoTW for every confirmation received since the last download (the
first time, all of them). Each one is matched to the QSO in your log as LoTW matches them: the same
callsign, band and mode group, within 30 minutes. A matched QSO is:

- marked confirmed on LoTW, with LoTW's date, and marked uploaded if it wasn't;
- given the grid, state, county, IOTA, DXCC number, continent and zones LoTW knows, where your log
  has none. Nothing already in the log is replaced.

Nothing is added to the log. Confirmations that match nothing are listed under *Confirmations that
match nothing in the log*: usually a time, band or callsign logged differently from the other
station. Correct the QSO if it's yours that's wrong, then choose **Download everything again**.

If LoTW is busy or down for maintenance (it answers *HTTP 503*), the Logbook asks twice more over
about 40 seconds, then says so and changes nothing. Try again later; LoTW is often slow at weekends
and after big contests.

Tick **Download new confirmations every few hours** to have it done by itself. New confirmations
appear on the Log's colours at once, and the latest are listed at the top of the Awards tab.

### Uploading with TQSL

Uploading signs your QSOs with your callsign certificate, which only ARRL's **TQSL** program can do.
Install TQSL, get your certificate and set up a **Station Location** in it as ARRL describes. Then,
in the Logbook's settings:

- **TQSL program**: leave it empty to use TQSL where it is normally installed (it is found
  by itself), or enter the full path of `tqsl.exe`.
- **TQSL Station Location**: the name of the Station Location to sign with, exactly as in TQSL.
- **Upload QSOs made as**: only QSOs made with this callsign (or with no callsign recorded) are sent.
  Empty means the callsign in your station settings.
- **Upload QSOs made on or after**: QSOs before this date are never sent. Switching upload on for
  the first time sets it to today, so years of history aren't sent by surprise; choose an earlier
  date to send older QSOs.
- **Certificate password**: only if your callsign certificate has one. It is stored encrypted, but
  it is handed to TQSL on its command line while it runs.

**Upload now** gives every QSO waiting (not yet marked uploaded) to TQSL, which signs them and sends them
to LoTW. When TQSL reports success, or that they were already there, they are marked uploaded with
today's date. If it fails, nothing is marked, the reason is shown, and *What TQSL said* has its last
lines.

Tick **Upload new QSOs to LoTW by themselves** to have new QSOs sent a minute after they are logged
(by hand or from WSJT-X) and every 15 minutes while any are waiting.

To send a QSO again (after correcting it, say), choose **Mark not uploaded** for it on the Log.

### Where things stand

The status under the settings says how many QSOs are confirmed on LoTW, uploaded and waiting, and
waiting to be uploaded, with what the last download and upload did. The **LoTW: waiting** and
**LoTW: not uploaded** views on the Log list the QSOs themselves.

## eQSL

The Logbook uploads your QSOs to eQSL.cc and downloads the eQSLs other stations send you. Set it up
under **Settings**, **eQSL**.

![Settings, eQSL: the account, uploads, and what has been done](images/settings-eqsl.png)

### Setting it up

- **eQSL username**: the callsign your eQSL account is for.
- **eQSL password**: the eQSL website password. eQSL's programs are fussier than its website: if
  the login is refused although the website accepts it, try a password of plain letters and
  digits, under about 20 characters.
- **QTH nickname**: only if your eQSL account has more than one location for the same callsign.
  Give the one these QSOs belong to, exactly as on eQSL. Leave it empty otherwise.

Each is saved as you leave its box; choose **Check login** to try them.

### Downloading eQSLs

**Download eQSLs now** asks eQSL for the eQSLs that have reached your inbox since the last download
(the first time, all of them). Each is matched to the QSO in your log as LoTW confirmations are:
the same callsign, band and mode group, within 30 minutes. A matched QSO is marked **eQSL received**,
with the date, and given the sender's grid if your log has none. Receiving an eQSL doesn't mark
yours as sent.

Nothing is added to the log. eQSLs that match nothing are listed under *eQSLs that match nothing in
the log*. Tick **Download new eQSLs every few hours** to have it done by itself.

### Uploading

**Upload QSOs made as** and **Upload QSOs made on or after** work as they do for LoTW: only QSOs
made with that callsign (or with none recorded), from that date, are sent, and switching upload on
for the first time starts from today. Each QSO goes with its callsign, date, time, band, mode and
the report you sent.

**Upload now** sends every QSO waiting. Those eQSL adds, and those it already had, are marked
uploaded with today's date. QSOs eQSL refuses (a callsign it won't take, say, or a date your
account doesn't cover) are listed under *QSOs eQSL refused* with eQSL's reason, and aren't sent
again until you change them, or choose **Try them all again**.

Tick **Upload new QSOs to eQSL by themselves** to have new QSOs sent a minute after they are logged
and every 15 minutes while any are waiting.

eQSL confirmations count in the Awards tab and the Log's colours only if **eQSL** is ticked under
**Counts** (see [Settings, Awards](09-settings.md#awards)).

## Club Log

The Logbook uploads your QSOs to Club Log and downloads Club Log's **matches**: QSOs Club Log has
found in the other station's log too. Set it up under **Settings**, **Club Log**.

![Settings, Club Log: the callsign and API token, uploads and matches](images/settings-clublog.png)

### Setting it up

Club Log's programs work with a **token** you make on Club Log: under **Settings**, **API**, give it a
label such as *Shack Suite*, choose **Create token**, and copy it at once (Club Log shows it only
once). Then in the Logbook:

- **Callsign of the log**: the callsign whose Club Log log this is. It must be on the token's account.
- **API token**: paste the token (it starts `cl_`).

It is saved as you leave the box; choose **Check token** to try it. A token made with **Test mode** ticked lets
you try everything safely: Club Log checks the QSOs you send and stores nothing, so nothing is marked
uploaded either.

### Uploading

**Upload QSOs made on or after** works as it does for LoTW and eQSL. **Upload now** sends the QSOs
waiting, a hundred at a time. Those Club Log adds, updates or already has are marked uploaded, and
Club Log's own number for each is kept with the QSO. Those it refuses are listed under *QSOs Club
Log refused* with Club Log's reason, and aren't sent again until you change them or choose **Try them
all again**. Tick **Upload new QSOs to Club Log by themselves** to have new QSOs sent a minute after
they're logged.

### Matches

**Download matches now** asks Club Log for the matches it has found since the last download. Each is
matched to the QSO in your log (same callsign, band and mode, within 30 minutes) and marked
**Club Log: matched**; nothing is added to the log. The QSL column shows Club Log as **CL**.

A match counts as a confirmation, in the log's colours and on the Awards tab, only if you tick
**Club Log** under **Counts**. DXCC doesn't accept Club Log matches, but they show the other station
logged the QSO too.

### Cards to ask for

A match means the station's log has your QSO, so it's safe to ask for their card. The Log's
**Cards to ask for** view lists the QSOs worth asking for: matched on Club Log, with no card and none
asked for, in a country you haven't confirmed yet by any source you count. To widen it, open the
**QSL** filter and set **Would be new** to **Country on the band** (or **Any**).

Ask for the cards on Club Log (through each station's OQRS), then tick those QSOs on the Log and choose
**Asked for a card**, so they leave the list.

### When a card arrives

Mark the QSO's card received as usual. A QSO already on Club Log is then sent again by itself (with
the next upload), with the card's status, so Club Log can close your OQRS request. Any other change
to the QSO after it was uploaded (the time, band or callsign corrected, say) is sent again the same
way.

Club Log asks programs not to check too often, so with **Download new matches every few hours**
ticked the Logbook asks every six hours. If Club Log stops answering this computer (*HTTP 444*), the
Logbook stops talking to it until you change its settings; ask Club Log's helpdesk why.

## The IOTA finder

Open **IOTA** on the Awards tab and, under the list of groups, the **IOTA finder** looks for QSOs
that may count for an IOTA group although your log gives them no IOTA reference.

![The IOTA finder under the IOTA award, listing QSOs that may count for a group](images/iota-finder.png)

### The IOTA directory

The finder needs the IOTA programme's directory of groups. It is published for personal,
non-commercial use, so it isn't shipped with Shack Suite: choose **Download from the IOTA website**
and the server fetches it to this computer. If that doesn't work, download `groups.json` and
`dxcc_matches_one_iota.json` from the IOTA website's downloads page yourself, choose **Load
files…** and pick both. Update it now and again; the IOTA programme adds and changes groups.

### What it looks at

For each QSO with no IOTA reference, the finder weighs three kinds of evidence:

| Evidence | How sure |
|---|---|
| The QSO's country is a single IOTA group (Bermuda is NA-005, the Canaries AF-004) | **Sure** |
| QRZ.com gives an IOTA reference for the callsign, in the QSO's country | **Likely**: QRZ.com says where the station is now, not necessarily where it was for your QSO |
| The QSO's grid is inside a group's area, in the QSO's country | **Likely** for a six-character grid on a main island (Great Britain, Honshu, the North Island, Australia...); otherwise **Possible** |

Two kinds agreeing make a suggestion **sure**. Main islands count for IOTA themselves, so a QSO with
a station anywhere on Great Britain or Honshu is likely to count. Groups of coastal islands are
never more than possible from the grid alone, because their areas take in the mainland coast they
lie off. QRZ.com's IOTA comes from callsigns already looked up; the finder doesn't look them up
again.

### Applying

Choose **Find QSOs that may count**. The list shows each QSO, the group suggested (pick another
from the list where there's more than one) and why. Show only the **Sure** ones, **Sure and likely**,
or **All**, and search by callsign, country or group.

Tick the QSOs that are right (**Tick the sure ones** and **Tick all shown** help) and choose
**Apply**. Each ticked QSO gets the group's reference; QSOs that already have one are never changed.
**Not IOTA** leaves ticked QSOs out of the finder from now on; **Consider them again** brings them
back.

Some groups need extra documentation before IOTA accepts an activation, and the directory has notes
on some (dates, islands that don't count); the finder shows both. The IOTA programme decides what
counts: the finder only helps you fill in your own log.
