# Autism fecal microbiota

Taxonomic profiles of the fecal microbiota of autistic and control
children, from:

> Finegold SM, Dowd SE, Gontcharova V, et al. (2010). Pyrosequencing study
> of fecal microflora of autistic and control children. *Anaerobe*
> 16:444–453.
> doi:[10.1016/j.anaerobe.2010.06.008](https://doi.org/10.1016/j.anaerobe.2010.06.008)
> (an expression of concern about the article was published in 2026)

| File | Contents |
|---|---|
| `Autism.spf.gz` | STAMP profile: 253 rows, seven levels from Domain to Species |
| `Autism.metadata.tsv.gz` | *Severity*, *Autistic* and *Group* (Autistic or Control) of each sample |

STAMP cannot load the profile: it does not form a strict hierarchy (the
order Pasteurellales has two parents, one of them misspelt). The tests
check that it is refused with that message
(`crates/stamp-cli/tests/cli.rs`, `crates/stamp-gui/tests/ui.rs`, and
`load_errors` in `tests/golden/manifest.json.gz`).
