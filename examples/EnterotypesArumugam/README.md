# Gut enterotypes

Genus-level profiles of human gut metagenomes from:

> Arumugam M, Raes J, Pelletier E, et al. (2011). Enterotypes of the human
> gut microbiome. *Nature* 473:174–180.
> doi:[10.1038/nature09944](https://doi.org/10.1038/nature09944)

The genus-level classification was downloaded from
<http://www.bork.embl.de/Docu/Arumugam_et_al_2011/downloads.html>, and
Donovan Parks formatted it for STAMP.

## Files

| File | Contents |
|---|---|
| `Enterotypes.profile.spf` | STAMP profile: 39 samples, 248 rows, two levels (Phyla, Genera) |
| `Enterotypes.metadata.tsv` | One row per sample. *Enterotype* (1, 2, 3, Infant, Unclassified), *Nationality*, *Clinical Status*, *Gender* and *Project*, and copies of three of them with some samples marked `na` (*[filtered]*). |
| `Enterotypes.metadata.locations.tsv` | The same metadata with *Latitude* and *Longitude* added, for the map plot. |

The locations are **not** from the paper. Each project and nationality is
placed at a city of its country (St. Louis and Stanford for the American
studies, then Copenhagen, Barcelona, Paris, Bologna and Tokyo), for
illustration only.

The data set is built into STAMP: *File > Open example data > Enterotypes*.
It is also in every release package.
