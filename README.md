# STAMP

> [!NOTE]
> **STAMP v3 is in active development.** Features, defaults, file formats
> and command-line options may still change before the v3.0.0 release.
> Please report problems on the
> [issue tracker](https://github.com/donovan-h-parks/STAMP/issues) and ask
> questions on the [STAMP forum](https://groups.google.com/g/stamp_help). STAMP
> v2 is kept on the branch [`v2-final`](https://github.com/donovan-h-parks/STAMP/tree/v2-final).

STAMP (statistical analysis of taxonomic and functional profiles) compares
profiles from metagenomic and amplicon studies: how much of each taxon, gene
family or pathway each sample contains. It tests which features differ
between two samples, two groups or several groups of samples, or correlate
with a numeric metadata field, and reports effect sizes and confidence
intervals alongside p-values, so that you can judge whether a difference is
large enough to matter as well as whether it is real. It also describes
whole communities (diversity, distances between samples, ordination,
PERMANOVA and related tests) and draws publication-quality plots, exported
as PNG, SVG or PDF.

STAMP 3 is a rewrite of STAMP in Rust. It runs as a desktop application on
Linux, Windows and macOS and as a command-line program, `stamp-cli`, which
runs the same analyses. It reads STAMP profiles, BIOM tables, mothur files
and the outputs of SingleM, Sandpiper, mOTUs, MetaPhlAn, Kraken, Bracken,
HUMAnN and PICRUSt2, among others.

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

To build from source, install [Rust](https://rustup.rs) and run:

```bash
git clone https://github.com/donovan-h-parks/STAMP.git
cd STAMP
cargo build --release -p stamp-gui -p stamp-cli
```

The programs are `target/release/stamp` and `target/release/stamp-cli`. The
compiler version is pinned in `rust-toolchain.toml`, and rustup installs it
on first use. On Linux the window toolkit needs the development files of
xkbcommon, Wayland and OpenGL (`libxkbcommon-dev libwayland-dev
libgl1-mesa-dev` on Debian and Ubuntu).

## Documentation

The user guide, with a walk-through of the example data, a guide to
choosing a statistical test and a description of every plot and
command-line option, is at <https://donovan-h-parks.github.io/STAMP/docs/>
(Help > Documentation in the application).

## Getting help

Questions about STAMP, its statistical tests and how to report their
results are welcome on the STAMP forum,
<https://groups.google.com/g/stamp_help>, where earlier questions and their
answers can be searched too. Please report bugs on the
[issue tracker](https://github.com/donovan-h-parks/STAMP/issues). Either
way, say which version of STAMP you are using (Help > About STAMP, or
`stamp-cli --version`).

## Command line

```bash
# Genera that differ between two enterotypes: Welch's t-test with
# Benjamini-Hochberg correction, a table and an extended error bar plot
stamp-cli two-groups --profile examples/EnterotypesArumugam/Enterotypes.profile.spf \
    --metadata examples/EnterotypesArumugam/Enterotypes.metadata.tsv --field Enterotype \
    --group1 "Enterotype 1" --group2 "Enterotype 3" \
    --correction benjamini-hochberg --significance 0.05 \
    --output enterotypes.tsv --plot enterotypes.png

# Whole communities of three enterotypes: PERMANOVA, ANOSIM and PERMDISP
stamp-cli community --profile examples/EnterotypesArumugam/Enterotypes.profile.spf \
    --metadata examples/EnterotypesArumugam/Enterotypes.metadata.tsv --field Enterotype \
    --group "Enterotype 1" --group "Enterotype 2" --group "Enterotype 3" \
    --output community.tsv
```

The commands are `info`, `two-samples`, `two-groups`, `multi-groups`,
`post-hoc`, `correlation`, `ancom`, `co-occurrence`, `community` and
`convert`; `stamp-cli <command> --help` lists the options of each, and the
user guide describes them with examples.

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
