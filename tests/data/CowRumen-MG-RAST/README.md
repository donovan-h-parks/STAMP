# Cow rumen (MG-RAST)

Functional annotation of four cow rumen metagenomes, obtained from
[MG-RAST](https://www.mg-rast.org/).

| File | Contents |
|---|---|
| `CowRumen.spf.gz` | STAMP profile: 4 samples (MG-RAST ids), 7,196 rows, four levels (*level 1* to *level 3*, *function*) |

`CowRumen.spf.gz` was made from the MG-RAST export with STAMP v2 (*File >
Create STAMP profile from... > MG-RAST profile*). STAMP v3 has no MG-RAST
converter; the export, `CowRumen-MG-RAST.tsv`, is kept on the branch
`v2-final`.

Read by the comparisons with STAMP v2 (`tests/golden`, cases
`s_cowrumen_*`) and `crates/stamp-core/tests/golden_profiles.rs`.
