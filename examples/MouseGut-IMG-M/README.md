# Lean and obese mouse gut

Functional profiles (COGs) of gut communities of lean and obese mice,
exported from [IMG/M](https://img.jgi.doe.gov/m/).

## Files

| File | Contents |
|---|---|
| `MouseGut.COG.profile.tsv` | A COG function table as IMG/M exports it: *Func_id*, *Func_name*, then one column per metagenome (5 samples, 1,597 COGs) |
| `MouseGut.metadata.tsv` | *Phenotype* of each sample: Lean (3) or Obese (2). Made by hand. |

STAMP v3 recognises the table and loads it directly (*File > Load profile*,
or `--profile` on the command line), adding the COG classes and categories
above the COGs.

STAMP v2 could not load this table: many COGs share an annotation, so its
rows do not form a strict hierarchy. To give a COG with several categories
to each of its categories, instead of treating the combination as a
category of its own, convert it with:

```bash
stamp-cli convert cog MouseGut.COG.profile.tsv --assign-to-each-code -o MouseGut.spf
```
