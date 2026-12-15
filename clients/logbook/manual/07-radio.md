<!-- help-for: radio -->
# The radio (CAT control)

The **Radio** tab connects the Logbook to your transceiver. Once it is set up:

- the radio's **frequency, mode and meters** are shown on the Radio tab, and its frequency and
  mode in the top bar on every screen;
- **New QSO** takes its band, frequency and mode from the radio (see
  [Following the radio](03-new-qso.md#following-the-radio));
- **Tune** on a DX cluster spot puts the radio on the spot's frequency and mode;
- the **band buttons** switch band, back to where you last were on each;
- the radio's **other controls** that Hamlib can reach (VFOs and split, RIT and XIT, preamp,
  attenuator, noise blanker, power, antenna, FM repeater settings and so on) are on the Radio
  tab, and only those your radio has;
- holding the **PTT key** (<kbd>`</kbd> unless you choose another) transmits.

## How it works

The Shack Server talks to the radio through **Hamlib**, the free radio-control library used by
WSJT-X, WS, fldigi and many others, which knows several hundred radio models. More exactly, it
talks to Hamlib's **rigctld**, a small program that holds the radio's serial port and lets
several programs share the radio over the network.

Usually the server starts rigctld itself, with your radio's model and serial port, and stops it
when the server stops. If you already run rigctld, the server can use that one instead.

Because the server holds the connection, the radio stays under control while the Logbook is
closed, and every program in the suite sees the same radio.

## Setting up

You need Hamlib. On Windows the Logbook can install it for you: see
[Choosing Hamlib](#choosing-hamlib). Otherwise the server finds rigctld in Hamlib's usual
folder or on the PATH, and you can choose any other copy, such as the one WS carries.

Then, on the **Radio** tab, open **Radio settings** (they open by themselves the first time):

1. Tick **Control the radio**.
2. Leave **Start Hamlib's rigctld for me** chosen.
3. Find your radio under **Radio model**: type part of its name (`FT-857`, `K2`, `IC-7300`) in the
   search box and choose it from the list. The number in brackets is Hamlib's model number; the
   FT-857 is 1022 and the Elecraft K2 is 2021.
4. Fill in the **Serial port**: `COM3`, for example. Windows' Device Manager lists the ports
   under *Ports (COM & LPT)*.
5. Set the **Speed** to the radio's CAT speed. On the FT-857 this is menu 14, *CAT RATE*: 4800
   is the usual choice. *The model's default* uses Hamlib's default for the model.
6. Choose **Save**.

The line beside the title reads *Connecting…*, then *Connected to Yaesu FT-857*, and the
frequency appears. If not, see [Troubleshooting](14-troubleshooting.md#the-radio).

### All the settings

| Setting | Notes |
|---|---|
| **Control the radio** | Switches rig control on and off |
| **Start Hamlib's rigctld for me** / **Use a rigctld that is already running** | Whether the server starts rigctld itself (usual) or connects to one you run |
| **Radio model** | Hamlib's model. Models Hamlib marks *Beta* or *Untested* say so |
| **Serial port** | The radio's CAT port, such as `COM3` or `/dev/ttyUSB0` |
| **Speed (baud)** | The radio's CAT speed |
| **rigctld** | rigctld's path. Leave empty to have it found, or choose one under **Hamlib** (see [Choosing Hamlib](#choosing-hamlib)) |
| **Extra rigctld options** | Further options for rigctld, for unusual set-ups. For example `--set-conf=rts_state=OFF` for an interface that keys the radio on RTS |
| **rigctld address**, **rigctld port** | Where rigctld listens (`127.0.0.1` and `4532` normally). Other programs sharing the radio connect here too |
| **Read the radio every (ms)** | How often the radio is read: 250 to 5000 milliseconds, 1000 normally. Older radios at slow serial speeds may need longer |
| **Longest transmission (s)** | No transmission keyed from the Logbook lasts longer than this: 10 to 600 seconds, 180 normally |
| **Mode for FT8 and other data when tuning to a spot** | *USB* works with every radio. *Data USB (PKTUSB)* selects the radio's data mode, where it has one (it routes the rear audio input, and on some radios narrows the filters) |

Changes take effect as soon as you save: rigctld is restarted with the new settings.

### Choosing Hamlib

Under **Hamlib**, in the radio settings, the Logbook shows the Hamlib it is using and its
version, and every rigctld it found on this computer:

| Found | Meaning |
|---|---|
| *Installed by the Shack Suite* | A release installed from here (below) |
| *Hamlib's own install* | Installed with Hamlib's own installer, in `Program Files` |
| *WSJT-X's or WS's copy* | The rigctld that WSJT-X and WS carry (`rigctld-wsjtx.exe`), which is often newer than Hamlib's last release |
| *On the PATH* | Found on the system PATH |
| *Chosen in the settings* | The path typed in **rigctld** |

**Use this one** puts that rigctld in the settings; choose **Save** to switch to it.

**Installing a release (Windows).** Choose **Install a Hamlib release…**. The Logbook asks
GitHub for Hamlib's releases; pick one (the newest full release is chosen for you; *test
release* marks the others) and choose **Install and use**. The server downloads Hamlib's
Windows build, checks it against the checksum Hamlib publishes with it, unpacks it into the
Shack Suite's own data folder, and switches the radio to it straight away. It doesn't touch
any other Hamlib on the computer, so WS and other programs carry on as they were. You can keep
several versions and switch between them with **Use this one**.

Hamlib publishes no ready-built programs for Linux or macOS. There, install the system's
package (`sudo apt install libhamlib-utils` on Debian, Ubuntu and Raspberry Pi OS;
`brew install hamlib` on macOS), or build a newer one from the source.

Which Hamlib you use matters: each release adds and fixes radios. For example, Hamlib's
current development code can set the FT-857's preamp and attenuator, which 4.7.2 can't. The
controls on the Radio tab always follow what the Hamlib in use can do.

## Sharing the radio with WS

Only one program can open the radio's serial port. If WS controls the radio directly, as it
probably does now, rigctld can't open the port (and the Radio tab says the port is in use).
The answer is to let both use rigctld:

1. Set up the Radio tab as above, and check that it connects.
2. In WS, open **File → Settings**, the **Radio** tab.
3. Set **Rig** to **Hamlib NET rigctl**.
4. Set **Network Server** to `127.0.0.1:4532` (the rigctld address and port from the Radio
   settings).
5. Set **PTT Method** to **CAT**.
6. Choose **Test CAT**: it should turn green. Then **OK**.

Now WS and the Logbook both control the radio through rigctld. When WS changes band, the
Logbook sees it within a second; when you tune to a spot, WS sees that. Start the Shack Server
before WS, so that rigctld is running when WS looks for it.

JTDX, fldigi, N1MM Logger+ and most other programs can do the same: choose Hamlib's *NET
rigctl* model (or *rigctld*) at the same address.

## The display

| Part | Shows |
|---|---|
| **Frequency** | As the radio shows it: `14.074.00` is 14 074.00 kHz |
| **Band**, **mode**, **width**, **VFO** | The band, Hamlib's name for the mode (`USB`, `CW`, `PKTUSB` for data USB…), the receive bandwidth, and the VFO in use, where the radio reports them |
| **RX / TX** | Whether the radio is transmitting, whoever keyed it (the Logbook, WS, or your microphone's PTT where the radio reports it) |
| **Meter** | Receiving: signal strength in S units, `S7`, `S9+20`. Transmitting: the time this transmission has lasted, with power, SWR and ALC where the radio reports them. See [The meter](#the-meter) |

![The Radio tab showing the radio's frequency, mode and signal strength, with Tune and the push-to-talk settings](images/radio.png)

The top bar shows the frequency and mode on every screen, with **TX** while transmitting.
Click it to come to the Radio tab.

Not every radio reports everything: the FT-857's CAT, for example, gives frequency, mode and
transmit state, its S-meter, and its power meter in watts, but no SWR or ALC. Whatever the radio
can't report is simply left out.

### The meter

The meter is always there while the radio is connected, so the display and the operating panel
keep their size:

- **Receiving:** signal strength in S units (*S7*, *S9+20*). A radio that doesn't report it shows
  an empty bar and *S —*.
- **Transmitting** (in red): how long this transmission has lasted (*TX 0:12*), then whatever
  the radio reports: output power (*PO 66%* as a share of full power, or *PO 40 W* for radios
  that give watts, with the bar out of 100 W), *SWR 1.3* and *ALC 10%*. With no power reading,
  the bar fills as the transmission runs towards the transmit time limit (see
  [All the settings](#all-the-settings)).

## Bands

The band buttons under the frequency switch band. Each band returns to where the radio was
last on it, frequency and mode, as a radio's own band stack does; the first time, it goes to a
usual frequency (14.200 USB on 20 m, 7.100 LSB on 40 m, 10.120 CW on 30 m, and so on). The
server remembers each band as the radio moves about, whoever tunes it (you, the Logbook or
WS), and keeps the memory between sessions.

Only the bands the radio transmits on are offered, narrowed to the bands you work if you have
chosen them (**Settings**, *Station*). Band switching tunes by frequency, so it works the same
on every radio.

## The radio's controls

Below the band buttons are the radio's other controls, in groups. When the radio connects, the
server asks Hamlib what this radio can do, and only those controls appear: a radio without XIT
has no XIT, one without an antenna switch has no antenna buttons.

| Group | Controls, where the radio has them |
|---|---|
| **VFO and split** | VFO A and B; *A / B*, *Swap A and B*, *A to B*. **Split** on and off, and *Up 1*, *Up 2*, *Up 5*, *Up 10*: transmit that many kHz above the receive frequency (split is switched on too). *TX* shows the transmit frequency while split is on |
| **RIT and XIT** | The offset, on and off where the radio switches it separately, steps of 10 and 100 Hz, and **Clear** |
| **Receive** | Preamp, attenuator, AGC, volume, RF gain and squelch; noise blanker, noise reduction, notch and filters |
| **Transmit** | Power (with watts where Hamlib knows the radio's full power), mic gain; speech processor, VOX, antenna tuner in line, monitor; **Tune ATU (transmits)** starts the radio's antenna tuner |
| **Antenna and lock** | Antenna 1, 2…; the dial lock |
| **FM repeater** | Shift (−, simplex, +), offset, CTCSS tone and DCS code, and the tone and squelch switches |

The display also shows *Split* and the RIT offset beside the mode when they are on.

### Dashed controls

Some radios can be told a setting but can't report it: the FT-857 can switch its dial lock or
RIT on, but can't say whether they are on. Such controls are drawn **dashed**. They show what
the Logbook last set, so a change made on the radio's own front panel won't show there.
Controls that aren't dashed are read back from the radio a few at a time, so a change made on
the radio appears within a few seconds.

### The FT-857 and the K2

With Hamlib 4.7.2, the two radios used to test the Logbook offer these:

| | FT-857 | K2 |
|---|---|---|
| VFO A and B, split, *Up 1* and so on | Yes (*A / B* too) | Yes |
| RIT | Set only (dashed) | Read and set |
| XIT | No | Read and set |
| Preamp, attenuator | No (Hamlib's development code adds them) | Yes, read and set |
| Noise blanker | No | Yes |
| Power | No (it can only be read while transmitting, on the meter) | Yes |
| Antenna tuner | No | **Tune ATU** (KAT2) |
| Antenna 1 and 2 | No | Yes (KAT100 or KAT2) |
| Dial lock | Set only (dashed) | Read and set |
| FM repeater | Shift, offset, CTCSS, DCS: set only (dashed) | No FM |
| AGC | No | Not offered: Hamlib doesn't list the K2's AGC settings |

The K2 also takes about ten seconds to connect: Hamlib checks which filters are fitted.

## Tuning

- **Frequency** and **Tune**: type a frequency and press <kbd>Enter</kbd> or choose **Tune**.
  It can be written `14.074` (MHz), `14074` or `14074.5` (kHz, as on cluster spots), or
  `14.074.00` as the radio shows it. What you typed is shown underneath as the radio would show
  it, before you tune.
- **Mode**: choose a mode to set it on the radio at once.
- **Tune on a DX cluster spot** (see [DX cluster](04-dx-cluster.md#the-spot-list)) sets the
  spot's frequency and a mode to suit it:

  | Spot's mode | Radio's mode |
  |---|---|
  | SSB | LSB below 10 MHz, USB above (and USB on 60 m) |
  | CW | CW |
  | AM, FM | AM, FM |
  | FT8, FT4, RTTY, PSK31, JS8 and other data | The data mode from the settings: USB, or PKTUSB |
  | None given | Left as it is |

  The mode is only changed when it differs, so the radio's own filter choice stays put.

## Push to talk

Hold the **PTT key**, <kbd>`</kbd> (the backquote, left of <kbd>1</kbd> on most keyboards), on
any screen to transmit; let go to stop. The **Hold to transmit** button on the Radio tab does the
same with the mouse or a finger.

Under **Push to talk** on the Radio tab:

- **Hold a key to transmit, on any screen** switches the key on or off.
- **Change key** then a key press chooses another key (<kbd>Esc</kbd> cancels). Keys that
  don't type, such as <kbd>F12</kbd>, <kbd>Pause</kbd> or <kbd>Scroll Lock</kbd>, are good
  choices. These settings belong to this computer.

While it is the PTT key, that key no longer types its character anywhere in the Logbook.

### Safety

The radio is never left transmitting by accident:

- Letting go of the key, or **leaving the Logbook's window** (switching to another program),
  stops transmitting at once.
- The Logbook renews the transmit request every second while the key is held. If the renewals
  stop, because the Logbook closed or lost the server, the server stops transmitting within
  three seconds.
- No transmission keyed from the Logbook lasts longer than **Longest transmission** (three
  minutes unless changed). When it is cut off, the Radio tab says *Transmit time-out*.

- After a time-out, holding the key down doesn't transmit again: let go of it first, then
  press it again.
- **Tune ATU** transmits for as long as the radio's tuner takes. The radio controls that, not
  the Logbook.

These apply only to transmissions keyed from the Logbook. WS's own transmissions are WS's to
control, as before.

## The radio's link

The line beside the Radio title says how the link stands:

| Status | Meaning |
|---|---|
| *Rig control is off* | Switched off in the settings |
| *Connecting…* | Starting rigctld and connecting |
| *Connected to …* | Working |
| *rigctld is running, but the radio isn't answering* | rigctld started, but the radio doesn't reply: off, wrong port or speed, or cable |
| *Not connected: trying again shortly* | rigctld couldn't be started or reached. The message underneath says why, including what rigctld itself reported. The server tries again by itself, waiting a little longer each time |

## Still to come

The radio work is built to grow. Planned next: CW (sending text and messages, keyer speed),
clicking a spot on the map to tune to it, memories, and Doppler correction for satellite work,
which retunes the radio continuously as a satellite passes.
