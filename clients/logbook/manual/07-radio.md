<!-- help-for: radio -->
# The radio (CAT control)

The **Radio** tab connects the Logbook to your transceiver. Once it is set up:

- the radio's **frequency, mode and meters** are shown on the Radio tab, and its frequency and
  mode in the top bar on every screen;
- **New QSO** takes its band, frequency and mode from the radio (see
  [Following the radio](03-new-qso.md#following-the-radio));
- **Tune** on a DX cluster spot puts the radio on the spot's frequency and mode;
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

You need Hamlib installed. On Windows, download the installer (`hamlib-w64-….exe`) from
[hamlib.github.io](https://hamlib.github.io) and run it; the server finds rigctld in Hamlib's
usual folder, or on the PATH. If you installed it somewhere else, give rigctld's full path in the
settings.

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
| **rigctld** | rigctld's path. Leave empty to have it found |
| **Extra rigctld options** | Further options for rigctld, for unusual set-ups. For example `--set-conf=rts_state=OFF` for an interface that keys the radio on RTS |
| **rigctld address**, **rigctld port** | Where rigctld listens (`127.0.0.1` and `4532` normally). Other programs sharing the radio connect here too |
| **Read the radio every (ms)** | How often the radio is read: 250 to 5000 milliseconds, 1000 normally. Older radios at slow serial speeds may need longer |
| **Longest transmission (s)** | No transmission keyed from the Logbook lasts longer than this: 10 to 600 seconds, 180 normally |
| **Mode for FT8 and other data when tuning to a spot** | *USB* works with every radio. *Data USB (PKTUSB)* selects the radio's data mode, where it has one (it routes the rear audio input, and on some radios narrows the filters) |

Changes take effect as soon as you save: rigctld is restarted with the new settings.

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

The radio work is built to grow. Planned next: clicking a spot on the map to tune to it,
following split operation, memories and band stacks, and Doppler correction for satellite work,
which retunes the radio continuously as a satellite passes.
