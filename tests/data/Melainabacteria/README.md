# Melainabacteria and Cyanobacteria

COG category profiles of genomes of Cyanobacteria and of Melainabacteria, a
non-photosynthetic sister lineage, made by Donovan Parks from the genomes
of:

> Di Rienzi SC, Sharon I, Wrighton KC, et al. (2013). The human gut and
> groundwater harbor non-photosynthetic bacteria belonging to a new
> candidate phylum sibling to Cyanobacteria. *eLife* 2:e01102.
> doi:[10.7554/eLife.01102](https://doi.org/10.7554/eLife.01102)

> Soo RM, Skennerton CT, Sekiguchi Y, et al. (2014). An expanded genomic
> representation of the phylum Cyanobacteria. *Genome Biology and
> Evolution* 6:1031–1045.
> doi:[10.1093/gbe/evu073](https://doi.org/10.1093/gbe/evu073)

| File | Contents |
|---|---|
| `cog_category_table.spf.gz` | STAMP profile: one level (*COG Category*, 24 rows), one column per genome (IMG genome ids) |
| `cyano.metadata.tsv.gz` | *Class*, *Order* and an abbreviation of the order of each genome |

Read by the comparisons with STAMP v2 (`tests/golden`, cases `*_cyano_*`)
and `crates/stamp-core/tests/golden_profiles.rs`.
