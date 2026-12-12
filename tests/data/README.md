# Test data

Small profiles and tables that exist only for the tests, not to show what
STAMP does (the example datasets are in `examples/`). They came with STAMP v2
and were moved here from `examples/` in December 2026.

| File | What it is | Read by |
|---|---|---|
| `Assign_COGs_Example.tsv` | A COG function table in IMG/M's layout, three COGs and two samples | `import_examples.rs`, `cli.rs` (COG categories assigned to COGs) |
| `CI_example.spf` | A two-sample profile whose rows set up cases for the confidence-interval methods | golden cases `s_ciexample_*`, `golden_profiles.rs` |
| `heatmap.spf`, `heatmap.metadata.tsv` | Two features in four samples, in two groups | golden cases, `cli.rs` (a profile that is not a profiler's output) |
| `table_stamp.txt`, `mapping_file.txt` | A mouse diet study: 62 samples classified from kingdom to species, and the diet of each | golden cases, `golden_profiles.rs` |

The golden cases are listed in `tests/golden/manifest.json`.
