# Enhanced biological phosphorus removal (EBPR) sludge

Functional profiles (SEED subsystems) of two EBPR sludge communities, from
the USA and Australia:

> García Martín H, Ivanova N, Kunin V, et al. (2006). Metagenomic analysis
> of two enhanced biological phosphorus removal (EBPR) sludge communities.
> *Nature Biotechnology* 24:1263–1269.
> doi:[10.1038/nbt1247](https://doi.org/10.1038/nbt1247)

The data were analysed in the paper that introduced STAMP, using the
profile of the genes assigned to *Candidatus* Accumulibacter phosphatis:

> Parks DH, Beiko RG (2010). Identifying biologically relevant differences
> between metagenomic communities. *Bioinformatics* 26:715–721.
> doi:[10.1093/bioinformatics/btq041](https://doi.org/10.1093/bioinformatics/btq041)

| File | Contents | Read by |
|---|---|---|
| `MartinEBPR.spf.gz` | The whole community: 716 rows, three levels | Tests that STAMP refuses it: a child has an unclassified parent (`load_errors` in `tests/golden/manifest.json.gz`) |
| `MartinEBPR_A_phosphatis.spf.gz` | The genes of *A. phosphatis*: 491 rows, three levels | The same |
| `MartinEBPR_A_phosphatis_Phosphate_Metabolism.spf.gz` | The phosphate metabolism subsystem of *A. phosphatis*: 26 functional roles | Comparisons with STAMP v2 (cases `s_ebprsmall_*`) and `golden_profiles.rs` |
