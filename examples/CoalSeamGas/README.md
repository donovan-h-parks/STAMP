# Coal seam gas communities

Taxonomic profiles of microbial communities from coal beds: cores, shallow
and deep cuttings, and water produced from the wells. They come from:

> An D, Caffrey SM, Soh J, et al. (2013). Metagenomics of hydrocarbon
> resource environments indicates aerobic taxa and genes to be unexpectedly
> common. *Environmental Science & Technology* 47:10708–10717.
> doi:[10.1021/es4020184](https://doi.org/10.1021/es4020184)

Donovan Parks processed the data into taxonomic profiles for STAMP.

## Files

| File | Contents |
|---|---|
| `coal.spf.gz` | STAMP profile, gzip-compressed (STAMP reads it as it is): 44 samples, 20,336 rows, seven levels from Domain to Species, as sequence counts |
| `coal.metadata.tsv` | One row per sample. *Environment*: Core (8), Shallow cutting (11), Deep cutting (10), Produced water (15). *Simplified Environment* groups the shallow samples. *Core vs. Water* and *Shallow vs. Other* split the samples in two. *Company* and *Nexen* name the operator of each well. |

The data set is built into STAMP: *File > Open example data > Coal seam
gas*.
