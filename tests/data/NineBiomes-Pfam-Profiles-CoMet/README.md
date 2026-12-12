# Nine biomes (CoMet Pfam profiles)

Pfam profiles of metagenomes of eight biomes (coral, fish, freshwater,
hypersaline, marine, microbialites, subterranean, terrestrial animals),
obtained from the CoMet web server:

> Lingner T, Asshauer KP, Schreiber F, Meinicke P (2011). CoMet—a web
> server for comparative functional profiling of metagenomes. *Nucleic
> Acids Research* 39:W518–W523.
> doi:[10.1093/nar/gkr388](https://doi.org/10.1093/nar/gkr388)

| File | Contents |
|---|---|
| `NineBiomes-Pfam.spf.gz` | STAMP profile: 8 samples, 10,554 rows, one level (*Category*) |

`NineBiomes-Pfam.spf.gz` was made from the CoMet files with STAMP v2
(*File > Create STAMP profile from... > CoMet profiles*). STAMP v3 has no
CoMet converter; the CoMet files, `profilePfam_*.fa.txt`, are kept on the
branch `v2-final`.

Read by `crates/stamp-core/tests/golden_profiles.rs`, which checks that it
loads.
