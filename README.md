# STAMP

[![CI](https://github.com/donovan-h-parks/STAMP/actions/workflows/ci.yml/badge.svg)](https://github.com/donovan-h-parks/STAMP/actions/workflows/ci.yml)
[![Coverage](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/donovan-h-parks/STAMP/badges/coverage.json)](https://github.com/donovan-h-parks/STAMP/actions/workflows/coverage.yml)
[![Latest release](https://img.shields.io/github/v/release/donovan-h-parks/STAMP)](https://github.com/donovan-h-parks/STAMP/releases/latest)
[![License](https://img.shields.io/github/license/donovan-h-parks/STAMP)](LICENSE.txt)
[![Platforms](https://img.shields.io/badge/platform-Linux%20%7C%20Windows%20%7C%20macOS-blue)](https://donovan-h-parks.github.io/STAMP/docs/installing.html)
[![DOI](https://img.shields.io/badge/DOI-10.1093%2Fbioinformatics%2Fbtu494-blue)](https://doi.org/10.1093/bioinformatics/btu494)

> [!NOTE]
> **STAMP v3 is in active development.** Features, defaults, file formats
> and command-line options may still change before the v3.0.0 release.
> Please report problems on the
> [issue tracker](https://github.com/donovan-h-parks/STAMP/issues) and ask
> questions on the [STAMP forum](https://groups.google.com/g/stamp_help). STAMP
> v2 is kept on the branch [`v2-final`](https://github.com/donovan-h-parks/STAMP/tree/v2-final).

STAMP (statistical analysis of taxonomic and functional profiles) compares profiles of metagenomic and 
amplicon samples. It tests which features differ between two samples or between groups of samples, and 
which correlate with a numeric metadata field. STAMP reports effect sizes and confidence intervals 
alongside p-values, so that you can judge whether a difference is biologically as well as statistically 
significant. It also calculates alpha and beta diversity measures for exploring the relationships between 
samples. Plots produced by STAMP are publication quality and can be exported as PNG, SVG or PDF.

STAMP 3 runs as a desktop application on Linux, Windows and macOS, and as a command-line program. It reads 
[STAMP profiles](https://donovan-h-parks.github.io/STAMP/docs/input_files.html#profiles) profiles as well as 
the profiles written by popular profilers such as SingleM, mOTUs, MetaPhlAn, Kraken, HUMAnN and PICRUSt2.

![The STAMP window](docs/site/images/gui_main_window.png)

## Installing

Download the package for your system from the
[Releases page](https://github.com/donovan-h-parks/STAMP/releases), unpack
it and run `stamp` (`stamp.exe` on Windows, `STAMP.app` on macOS). Each
program is a single executable with nothing else to install. The
applications are not yet signed: see the
[installation guide](https://donovan-h-parks.github.io/STAMP/docs/installing.html)
for the first start on macOS and Windows, and for adding STAMP to the
applications menu on Linux.

## Documentation

The user guide, with a walk-through of the example data, a guide to
choosing a statistical test and a description of every plot and
command-line option, is at <https://donovan-h-parks.github.io/STAMP/docs/>
(Help > Documentation in the application).

## Getting help

Questions about STAMP, its statistical tests and how to report their
results are welcome on the STAMP forum, <https://groups.google.com/g/stamp_help>. 
Please report bugs on the [issue tracker](https://github.com/donovan-h-parks/STAMP/issues). 

## Citing STAMP

If STAMP helps your research, please cite:

> Parks DH, Tyson GW, Hugenholtz P, Beiko RG. 2014. STAMP: statistical
> analysis of taxonomic and functional profiles. *Bioinformatics*
> 30:3123–3124. [doi:10.1093/bioinformatics/btu494](https://doi.org/10.1093/bioinformatics/btu494)

## Licence

STAMP is free software, released under the GNU General Public License,
version 3 or later (`LICENSE.txt`). The licences of the libraries and fonts
built into the programs are in `THIRD-PARTY-LICENSES.txt` and, for the fonts
of the plots and menu icons, in the `fonts` folder of each package.
