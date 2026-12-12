# Test data

Profiles and tables that exist only for the tests, not to show what STAMP
does (the example datasets are in [`examples/`](../../examples/README.md)).
Most came with STAMP v2 and were moved here from `examples/` in December
2026.

The data files are gzip-compressed (`.gz`); STAMP and the tests read them as
they are, and `zcat` shows them.

## Files

| File | What it is | Read by |
|---|---|---|
| `Assign_COGs_Example.tsv.gz` | A COG function table in IMG/M's layout: three COGs and two samples | `import_examples.rs`, `cli.rs` (COG categories assigned to COGs) |
| `CI_example.spf.gz` | A two-sample profile whose rows set up cases for the confidence-interval methods | golden cases `s_ciexample_*`, `golden_profiles.rs` |
| `heatmap.spf.gz`, `heatmap.metadata.tsv.gz` | Two features in four samples, in two groups | golden cases, `cli.rs` (a profile that is not a profiler's output) |
| `table_stamp.txt.gz`, `mapping_file.txt.gz` | A mouse diet study: 62 samples classified from kingdom to species, and the diet of each | golden cases, `golden_profiles.rs` |

## Folders

| Folder | What it is | Read by |
|---|---|---|
| [`BIOM-test`](BIOM-test) | PICRUSt 1 predictions in BIOM 1.0 (JSON) format, with the STAMP profiles STAMP v2 made from two of them (`*ground_truth.spf.gz`, `*_gt.spf.gz`) | `import_examples.rs`, `cli.rs`, the `biom` unit tests (an HDF5 table checked against its JSON original) |
| [`CowRumen-MG-RAST`](CowRumen-MG-RAST/README.md) | Four cow rumen metagenomes annotated by MG-RAST | golden cases `s_cowrumen_*`, `golden_profiles.rs` |
| [`EBPR`](EBPR/README.md) | EBPR sludge from the USA and Australia (SEED subsystems); two of its profiles are ones STAMP refuses | golden cases `s_ebprsmall_*`, `load_errors` of the golden manifest |
| [`FinegoldAutism`](FinegoldAutism/README.md) | Fecal microbiota of autistic and control children; a profile STAMP refuses | `cli.rs`, `ui.rs`, `load_errors` of the golden manifest |
| [`LargeDataset`](LargeDataset) | A made-up profile of 5,000 features in 600 samples (`profiles.tsv.gz`), in six groups (`metadata.tsv.gz`) | `ui.rs` (a plot part way through its calculation) |
| [`Melainabacteria`](Melainabacteria/README.md) | COG categories of Cyanobacteria and Melainabacteria genomes | golden cases `*_cyano_*`, `golden_profiles.rs` |
| [`NineBiomes-Pfam-Profiles-CoMet`](NineBiomes-Pfam-Profiles-CoMet/README.md) | Pfam profiles of eight biomes from CoMet | `golden_profiles.rs` |
| [`input_file_formats`](input_file_formats/README.md) | The outputs of each profiler STAMP reads, made from the same samples, and the scripts that made them | `profiler_examples.rs`, `stool_sample.rs`, `picrust2_chemerin.rs`, `cli.rs` |

The golden cases (comparisons with STAMP v2) are listed in
`tests/golden/manifest.json.gz`; see [`tests/golden/README.md`](../golden/README.md).
