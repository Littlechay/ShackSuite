# Data for the ionosphere model

These files are compiled into `shackcore` (see `src/ionosphere/`). They are published data,
unchanged, and free to redistribute.

## `ccir/ccir11.asc` … `ccir22.asc`

The CCIR (now ITU-R) numerical maps of the monthly median critical frequency foF2 and the
propagation factor M(3000)F2, one file per month (`ccir11` is January, `ccir22` December). They
are the coefficients of CCIR Report 340 (1966, updated 1983), the maps that ITU-R
Recommendation P.1239 is based on, as distributed with the International Reference
Ionosphere (IRI). Each file holds 2,858 numbers, four to a line (Fortran format `4E15.8`):
first the foF2 coefficients, `F2(13, 76, 2)`, then the M(3000)F2 coefficients, `FM3(9, 49, 2)`,
each in Fortran (column-major) order, the last index being the two sunspot levels the maps
were made for, R12 = 0 and R12 = 100.

Copied from the IRI-2016 package at <https://github.com/space-physics/iri2016>
(`src/iri2016/data/ccir`, commit `ca523ad`).

## `igrf/igrf2020.dat` and `igrf2020s.dat`

The International Geomagnetic Reference Field (IGRF-13) main-field coefficients for 2020.0
and their secular variation, in nT and nT/year, as distributed with IRI (same source). Each
holds 195 numbers after two header lines: g(1,0), g(1,1), h(1,1), g(2,0), g(2,1), h(2,1), … to
degree 13. They are used only for the magnetic dip and field strength, which change slowly;
extrapolating a few years from 2020 is well within what the propagation model needs.

## `p372/noise_djf.txt`, `noise_mam.txt`, `noise_jja.txt`, `noise_son.txt`

The coefficients of ITU-R Recommendation P.372's atmospheric radio noise: the numerical
representation of the CCIR Report 322 noise maps (Lucas and Harper, NBS Technical Note 318),
one file for each season, named by the months of the northern year (December to February, March
to May, June to August, September to November). Each holds four sections, each headed by its
name and its Fortran dimensions, then the numbers five to a line in Fortran order:

- `fakp(29,16,6)`: for each of the six four-hour blocks of local time, the Fourier coefficients
  of the median noise at 1 MHz, Fam, over latitude (29 terms) and longitude (15 terms and a
  constant);
- `fakabp(2,6)`: an offset and a latitude slope for each time block;
- `dud(5,12,5)`: polynomials in log₁₀ f for the upper and lower deciles and their spreads, for
  each time block, north then south of the equator;
- `fam(14,12)`: the two polynomials that carry Fam from 1 MHz to other frequencies.

They are lines 1565 to 2222, unchanged, of `COEFF01W.txt`, `COEFF03W.txt`, `COEFF06W.txt` and
`COEFF09W.txt` in the ITU-R Study Group 3 reference software,
<https://github.com/ITU-R-Study-Group-3/ITU-R-HF> (`ITURHFProp/Data`, commit `8201759`). The
monthly files there repeat these four sets, three months to a set. The repository releases them
"free from any copyright assertions" for implementing the Recommendations.
