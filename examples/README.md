# Example data

Real data sets for trying STAMP and for learning what each analysis does.
Each folder has a `README.md` with the source of the data, what the files
hold, and how to cite them. Profiles larger than 100 kB are gzip-compressed
(`.gz`); STAMP opens them as they are.

| Data set | Samples | Profile | Metadata | Suits | Where |
|---|---:|---|---|---|---|
| [Coal seam gas](CoalSeamGas/README.md) | 44 | Taxa, Domain to Species; sequence counts | Environment (core, cuttings, produced water), operator | Two and many groups | Built in |
| [Cryosphere](Cryosphere/README.md) | 531 | Taxa, Domain to Species; SingleM coverage | Habitat (seven), study (23), location, glacier-fed stream measurements | Many groups, ordinations, maps | Full packages |
| [Enterotypes](EnterotypesArumugam/README.md) | 39 | Phyla and genera; abundances | Enterotype, nationality, clinical status, gender, project; illustrative locations | Many groups, maps | Built in; every package |
| [Glacier-fed streams](GlacierFedStreams/README.md) | 158 | Taxa, Domain to Species; SingleM coverage | Reach (paired: upstream and downstream), mountain range, stream chemistry | Paired groups, many groups, correlations, maps | Built in |
| [Iron mine](IronMineEdwards/README.md) | 2 | SEED subsystems, three levels; sequence counts | None | Two samples | Every package |
| [Mouse gut](MouseGut-IMG-M/README.md) | 5 | COGs from IMG/M; sequence counts | Lean or obese | Two groups; reading an IMG/M COG table | Full packages |

*Built in*: in the window, *File > Open example data* opens the data set
with an analysis set up. *Every package*: the data set is in the
`examples` folder of every release package. *Full packages*: in packages
made with `STAMP_EXAMPLES=all` (see `docs/RELEASING.md`), and in the
source repository.

The Cryosphere data set holds the 158 glacier-fed stream samples, with the
same values, among its 531.

Data used only by the tests, including the profiles STAMP refuses, are in
[`tests/data`](../tests/data/README.md).
