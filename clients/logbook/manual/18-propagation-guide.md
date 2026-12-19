<!-- help-for: none -->
# Propagation: a working reference

The rest of this manual says what each forecast, map layer and figure shows. This chapter is
about **using** them: how HF signals get from one station to another, what helps and hinders
them, and which part of the Logbook tells you about each. It ends with what the built-in model
doesn't cover, and how to catch those openings anyway.

Each section names where to look in the program. You don't need to read it in order.

## How a signal gets there

On HF the signal is bent back to earth by the **ionosphere**, layers of gas 60 to 400 km up that
the sun's ultraviolet light and X-rays strip of electrons:

| Layer | Height | What it does |
|---|---|---|
| **D** | 60–90 km | Daytime only. It **absorbs** rather than reflects, worst on the low bands: it is why 80 m and 160 m die soon after sunrise. It vanishes within an hour or so of sunset |
| **E** | about 110 km | Reflects the lower bands by day over up to about 2,000 km in one hop. Patches of **sporadic E** reflect 10 m, 6 m and even 2 m (see [What the model doesn't cover](#what-the-model-doesnt-cover)) |
| **F2** | 250–400 km | The DX layer, day and night. One hop reaches up to about 4,000 km; longer paths take several hops, or skip along the layer itself |

The higher the frequency, the harder it is to bend back. Above a certain frequency, the
**MUF** (maximum usable frequency), the signal goes straight through and out into space. Below
another, the **LUF** (lowest usable frequency), too much is absorbed on the way, or the noise
at the far end swamps it. A band works on a path when it sits **between the LUF and the MUF**.
Most of what follows is about where those two are, and what moves them.

**Where in the program:** the path forecast gives the MUF and LUF of a path (see
[The path forecast](03-new-qso.md#the-path-forecast)). The [MUF map](05-map.md#muf-map) shows the
MUF all round the world.

## Choosing a band

**Work just below the MUF.** The MUF given is a monthly median, so it is lower on half the days
of the month. A band about 15% below it (the *optimum working frequency*) gets through on
most days, and suffers least absorption: the higher you can go, the stronger the signal. A band
just above the median MUF still opens on the better days of the month, and the forecast's chance
counts those.

**The chance in the forecast** is the share of days in the month on which that band should get
through at that hour, with a usable signal: the chance it is below the MUF, times the chance the
signal is strong enough. *20m 85%* means most days; *30%*, worth a try on a good day.

**The mode matters as much as the band.** For the same signal, CW needs about **13 dB** less than
SSB, and FT8 about **26 dB** less: the same as running 400 times the power. So FT8 shows a band
open to places SSB can't reach, and its chance is always the highest of the three. Choose
**SSB**, **CW** or **FT8** beside the forecast for the mode you mean to use.

**The day's pattern.** By day, the MUF is high and the D layer absorbs the low bands: work 20 m
and up. After dark the MUF falls and the D layer goes: the high bands close, and 40 m, 80 m and
160 m open for DX. Paths between the two (one end in daylight, one in darkness) favour the bands
in the middle, and the [greyline](#the-greyline).

**The season.** At mid-latitudes, especially near solar maximum, the high bands are often
**better in winter daytime** than in summer: the F2 layer is denser in winter. The low bands are
best in winter too, with long nights and little thunderstorm noise. Summer brings sporadic E on
10 m and 6 m, and static on the low bands.

**The solar cycle.** The higher the solar flux, the higher the MUF. With **SFI** above about 150,
10 m and 12 m open over long paths most days; below about 90 they rarely do, and 20 m and 17 m
carry the daytime DX. The forecast takes this from NOAA's predicted sunspot number, corrected by
the ionosondes.

**Where in the program:**

- **For a station:** **Forecast now** in the operating panel or the propagation card, and the
  **day chart** for when in the next 24 hours each band is best (see
  [The path forecast](03-new-qso.md#the-path-forecast)).
- **For a place with no station yet**, such as a DXpedition's island before it is on the air:
  right-click it on the map (see [A place with no station](05-map.md#a-place-with-no-station)).
- **For everywhere at once:** the map's [Forecast](05-map.md#forecast) on one band.
- **What has worked before:** [From my log](05-map.md#from-my-log) shows where your own log
  worked at this hour and season in past years.

## Sun and geomagnetic conditions

The line under the clock in the operating panel gives NOAA's latest figures (see
[Sun and band conditions](03-new-qso.md#sun-and-band-conditions)). What each means on the air:

| Figure | Watch for | What to do |
|---|---|---|
| **SFI**, **SSN** | High and rising | Try the higher bands, and earlier and later in the day than usual |
| **K** | 5 or more (a storm) | Expect paths near the poles to fail first and the low bands to suffer. Paths across the equator often hold up best. The MUF may be lower for a day or two after a big storm |
| **A** | 30 or more | A disturbed day: conditions are likely to be poor for the rest of it |
| **X-ray** | An **M** or **X** flare | The sunlit side loses the lower bands within minutes (a *short-wave fade-out*), for minutes to an hour or two. Go **up** in frequency, or work paths in darkness |

Storms are more common around the equinoxes, and they follow the sun's 27-day turn: an active
region that caused one may face the Earth again four weeks later.

**Where in the program:** the [Absorption](05-map.md#absorption) layer shows where a flare or a
proton event is absorbing, and up to what frequency. After a **proton event**, the polar caps
absorb for days, so avoid paths across them.

## The greyline

At sunrise and sunset the D layer, which absorbs, is gone or not yet formed, while the F2 layer
is still dense. A path that is otherwise in darkness, with one end (or both) on the line between
day and night, can be several dB stronger for a few minutes on 160 m, 10 to 20 minutes on 80 m,
and up to an hour on 40 m.

- **At your sunrise**, point **west** (towards the night). **At your sunset**, point **east**.
- **Both ends on the greyline** at once is the best of all, and is the classic way to work the far
  side of the world on the low bands.
- It matters most on 160 m to 40 m, and hardly at all above 20 m.

**Where in the program:** the forecast lists **greyline windows** in the next 24 hours, with their
times and the lift each gives (see [The path forecast](03-new-qso.md#the-path-forecast)). The map's
**Greyline** layer shows night and twilight as it moves (see [Layers](05-map.md#layers)).

## Short path, long path and skew

Every two places are joined by one great circle: the **short path (SP)** one way round, and the
**long path (LP)** the other. The long path is the right choice surprisingly often:

- **On the low bands**, when it lies in darkness and the short path doesn't.
- **On the high bands**, when it runs through daylight and the short path is in night.
- **For distant stations**, the long path is barely longer. From New Zealand, Europe is about
  18,700 km by the short path and 21,300 km by the long.

A **skew path** is neither. The signal leaves on another heading, and the ionosphere bends it
round to the station along the way. Stations near the edge of a storm, or close to your
antipode (below), are often best heard off the great circle.

**Where in the program:** the forecast tries both paths and, for each band, tags it **LP** or
**Skew** when the short path isn't the one, with the beam heading (see
[The path forecast](03-new-qso.md#the-path-forecast)). The propagation card gives the short and long
path headings.

## Near your antipode

Your **antipode** is the point on the opposite side of the world: from Nelson, the border of Spain
and Portugal. Every great circle from your station passes through it, so near it:

- **Signals are focused.** Paths from every direction meet, and a station near your antipode can
  be stronger than one much closer. The model adds this, up to 15 dB right at the antipode (the
  figure ITU-R P.533 allows).
- **Any heading can be the one.** Within about 2,500 km of the antipode, the model tries headings
  all the way round. Signals tend to come from the side away from the sun: through the dark on the
  low bands. An experiment between Perth and Bermuda, almost exactly antipodal, found the best
  heading turned right round once a day.
- **The short-path heading means little.** A few hundred kilometres either side of the antipode,
  the short path points the opposite way. Use the heading the forecast gives for each band.

## Noise, and hearing versus being heard

What sets the LUF on the low bands is usually not absorption but **noise**: static from
thunderstorms, carried around the world at night. It is worst in summer and in the tropics, so a
station in a noisy place may not hear you on 80 m even though you hear it well.

The model uses the ITU's maps of storm noise for each place, season and hour, and the noise of a
quiet country site. If your own noise floor is higher (most towns are, by 10 dB or more on the
low bands), you will hear less than the forecast says. A quieter receiving antenna, or a quieter
site, gains as much as an amplifier.

A QSO needs **both** ways to work. With your power and antennas set up (see
[Equipment](09-settings.md#equipment)), the forecast counts the weaker of your signal at their end
and theirs at yours. Point at a cell in the day chart for both. If you run 10 W to their 100 W,
expect to hear them about 10 dB better than they hear you.

## Antennas and the angle of the signal

The longer the hop, the lower the angle the signal must leave at. For one hop off the F2 layer:

| Distance in one hop | Leaves at about |
|---|---|
| 500 km | 48° |
| 1,000 km | 28° |
| 2,000 km | 12° |
| 3,000 km | 4° |
| 4,000 km | barely above the horizon |

So DX wants **low angles**, and nearby stations high ones. A horizontal antenna's angle is set
by its **height in wavelengths**:

| Height | Strongest at | Good for |
|---|---|---|
| ¼ wavelength or less | Straight up | Near Vertical Incidence Skywave (NVIS): 0–500 km, filling in the skip zone |
| ½ wavelength | about 30° | 1,000 to 2,000 km, and DX by several hops |
| 1 wavelength | about 15° | DX |
| 2 wavelengths | about 7° | Long-haul DX |

Half a wavelength is 10.6 m on 20 m, 21 m on 40 m and 40 m on 80 m, which is why low-band
dipoles are usually NVIS antennas. A **vertical** gives low angles whatever its height, but it
needs a good ground: by the sea it gains several dB at low angles over one on dry ground.

**Where in the program:** set up your antennas, with their heights and the ground under them,
in [Equipment](09-settings.md#equipment). The forecast then uses each antenna's gain at the angle
and heading each path needs, so a fixed beam pointing the wrong way, or a low dipole on a long
path, shows up in the chance.

## Ionosondes: what is being measured now

The forecast starts from monthly averages. **Ionosondes** measure the real ionosphere every few
minutes, and the program pulls the forecast towards them. They are also useful directly:

- **foF2** is the highest frequency the F2 layer returns straight up. That makes it the
  **NVIS MUF**: if the nearest ionosonde's foF2 is above 7.2 MHz, 40 m works to stations within a
  few hundred kilometres; if not, drop to 60 m or 80 m.
- **MUF(3000)** is the highest frequency reaching 3,000 km in one hop, about three times foF2.
- A reading well **above** the forecast for its area means the bands are better than usual today;
  well below, worse. Storms often push foF2 down for a day or two.

**Where in the program:** the map's [Ionosondes](05-map.md#ionosondes) layer, with each one's
latest foF2. Point near one for its MUF(3000) and the age of the reading.

## The magnetic equator and TEP

The **magnetic (dip) equator** is where the Earth's magnetic field runs level. By day, the
sun-driven electric field lifts the F layer above it, and the plasma slides down the field lines
into two dense bands, roughly 15° north and south of it: the **equatorial anomaly**. The F2 layer
there is among the densest anywhere.

A signal crossing the dip equator can reflect from one band to the other in a single hop of
4,000 to 9,000 km, at frequencies well above the usual MUF. This is **trans-equatorial
propagation (TEP)**:

- **Afternoon TEP**, about 15:00 to 19:00 local time at the middle of the path, carried by the
  anomaly itself: 10 m and 6 m, with fairly steady signals, better as the solar flux rises.
- **Evening TEP**, about 19:00 to 23:00, carried by irregularities that form after sunset: it can
  reach 2 m, with signals that flutter and sound watery. FT8 often fails to decode it; slower
  modes made for spread signals, such as Q65's wider submodes, do better.

To make use of it:

- **The stations** should be at roughly equal distances either side of the dip equator, each near
  one of the dense bands, with the path crossing the dip equator close to at right angles.
- **The time** is around the **equinoxes** (March–April and September–November), with high solar
  flux. A geomagnetic storm suppresses it.
- **The classic paths** are Europe to southern Africa, Japan to northern Australia, and the
  Caribbean and southern USA to Argentina and Brazil.
- **From New Zealand**, well south of the southern band, it usually takes a sporadic E hop to reach
  it first.

On HF, the same dense bands raise the MUF on any path across the equator, and can carry
**chordal hops**: the signal skips between the layers across the equator without coming down to
earth. Long equator-crossing paths can be stronger than their number of hops suggests.

**Where in the program:** the map's [magnetic equator](05-map.md#the-magnetic-equator) line,
worked out for today, since it drifts. The model's maps of the F2 layer include the equatorial
anomaly, so afternoon MUFs across the equator are partly in the forecast. Evening TEP and chordal
hops are not; watch live reports for them.

## The aurora

A geomagnetic storm pushes the auroral ovals towards the equator. On HF, paths that cross an oval
(Europe to North America, or to Japan over the pole) are weakened or lost, and stay poor until
the storm passes. On VHF the aurora itself reflects signals: point your beam **towards the pole**,
not at the station, and expect a rough, buzzing tone, so CW works best.

**Where in the program:** the map's [Aurora](05-map.md#aurora) layer shows NOAA's forecast of the
oval, and the **K** figure in the operating panel shows when a storm is under way.

## Checking against what is heard

A forecast says what is likely; reports say what is happening. The program brings them together
so you can trust it when it agrees and see when it doesn't:

- **On the map**, set **Propagation** to **Forecast** and **Now**: reports of the last half hour
  are drawn over it, filled where the forecast had the band open and crossed where it didn't (see
  [Against live reports](05-map.md#against-live-reports)).
- **For one path**, the dots in the current hour of the day chart mark bands someone near you was
  heard on to (or from) the station (see
  [Checking the forecast against what is heard](05-map.md#checking-the-forecast-against-what-is-heard)).
- **For everything**, PSK Reporter's worldwide feed is the best live picture of the bands (see
  [Live reports](05-map.md#live-reports)). Calling CQ on FT8 for a few minutes and seeing who
  hears you is the quickest check of all.
- **For a DXpedition**, the [DXpeditions](17-dxpeditions.md) tab shows where it is being heard,
  and whether you have heard it.

A band can be open with nobody on it. No reports at a quiet hour doesn't mean it is closed.

## What the model doesn't cover

The built-in model works out what the E and F2 layers do on average, for this month, corrected
by the ionosondes. These modes are not in it, so watch live reports for them:

| Mode | When and where | How to catch it |
|---|---|---|
| **Sporadic E** | Mostly late spring and summer, mid-morning and early evening; 10 m, 6 m and sometimes 2 m; up to about 2,300 km in one hop, further in two | Sudden strong signals from 1,000 to 2,000 km away on 10 m or 6 m. Watch the cluster and PSK Reporter |
| **Evening TEP**, **chordal hops** | Across the magnetic equator, after sunset | See [The magnetic equator and TEP](#the-magnetic-equator-and-tep) |
| **Aurora** on VHF | During geomagnetic storms, towards the pole | See [The aurora](#the-aurora) |
| **Meteor scatter** | During meteor showers, best before dawn; 6 m and 2 m, up to about 2,000 km | Short bursts of a second or so. Use MSK144 around the published shower peaks |
| **Tropospheric ducting** | VHF and UHF, under settled high pressure, often over the sea | Signals well beyond line of sight for hours or days |

Day-to-day changes in the ionosphere, and the first hours of a storm, are also beyond any monthly
model: the ionosondes correct for the first, and the **K** figure warns of the second.

## A routine for a session

1. **Glance at the sun line** in the operating panel. A flare or a storm changes everything below.
2. **Look at the map's MUF lines** or the [Forecast](05-map.md#forecast) for the band you have in
   mind, and where it reaches now.
3. **For a station you want**, check **Forecast now**, the day chart, and any **greyline window**
   coming up. Note whether it says **LP** or **Skew**, and the heading.
4. **Turn the beam** to the heading the forecast gives for the band, not just the short path.
5. **Check against live reports** before calling it closed: switch on PSK Reporter, or call CQ
   for a few minutes.
6. **If the bands are dead after a flare**, go **up** in frequency, or wait: short-wave fade-outs
   last minutes to hours.
