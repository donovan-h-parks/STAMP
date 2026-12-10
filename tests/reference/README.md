# Reference values for the statistics

Every statistical method in STAMP is checked against a trusted implementation.
The scripts here run those implementations and write what they return to
`values/*.json.gz`; the tests in `crates/stamp-core/tests/reference_*.rs` (and
`crates/stamp-plot/tests/reference_plot_statistics.rs`) run STAMP on the same
data and compare.

## Trusted sources, in order of preference

1. R itself;
2. widely used R packages (vegan, DescTools, coin, logistf, ordinal, qvalue,
   PMCMRplus, rstatix, exactRankTests, dunn.test, binom, ppcor);
3. SciPy and Matplotlib;
4. scikit-bio;
5. the reference implementation of a method's authors (Metastats for White's
   test);
6. anything else, as a last resort.

Each JSON file records the versions that produced it (`source`), and a
failing comparison prints them with the call that gave the expected value.
The environment is pinned in `pixi.lock`: R 4.5.3 (the newest R for which
conda-forge and bioconda build every package; r-binom and
bioconductor-qvalue have no R 4.6 builds yet), SciPy 1.18.1, scikit-bio
0.7.4.

## Four kinds of data for every method

| Category   | What it is |
|------------|------------|
| `ordinary` | data that meet the method's expectations |
| `too_few`  | too few samples: one or two per group, a group of one, an empty group, fewer samples than parameters |
| `violated` | data that break the method's requirements: ties, zeros, no variation, heavy skew, separation, collinear variables, identical samples |
| `outlier`  | one or two extreme values |

`Suite::finish` (in `reference_support/mod.rs`) fails if a method that a
test compares lacks any of the four. Grids of a mathematical function
(`function`) and whole data sets (`dataset`) are exempt.

Where the trusted source refuses (an error, `NaN`), the case records its
message, and STAMP must not invent a result: it gives p = 1 with a note, or
an undefined value.

## Files

| Script | Writes | Compared in | Covers |
|--------|--------|-------------|--------|
| `cases_features.R` | `values/features.json.gz` | `reference_features.rs` | tests of two samples, two groups, paired samples, presence, multiple groups, post-hoc tests, correlation, confidence intervals, effect sizes, corrections, distribution functions, the confidence band of a fitted line (`predict(lm, interval = "confidence")`) |
| `cases_glacier.R` | `values/glacier.json.gz` | `reference_glacier.rs` | the same tests on all 537 named families of the 158 glacier-fed stream samples (`examples/GlacierFedStreams`) |
| `cases_community.R` | `values/community.json.gz` | `reference_community.rs` | diversity, distances, ordination, PERMANOVA, ANOSIM, PERMDISP, Mantel, blocked permutations, multi-factor PERMANOVA, db-RDA, CCA, rarefaction and the standard error of the rarefied richness (`rarefy(se = TRUE)`), against vegan |
| `cases_adjusted.R` | `values/adjusted.json.gz` | `reference_adjusted.rs` | tests adjusted for covariates (lm, logistf, coin, ordinal, ppcor), Storey's FDR (qvalue), White's test (Metastats), the bootstrap interval |
| `cases_python.py` | `values/python.json.gz`, `values/python_plot.json.gz` | `reference_python.rs`, `stamp-plot/tests/reference_plot_statistics.rs` | the studentized range, Tukey-Kramer and Games-Howell, rank tests, ANCOM, CLR and Aitchison distance, clustering (of vectors, and of distance matrices for the sample dendrogram), PCoA (SciPy, statsmodels, scikit-bio); box-plot statistics and the notches of boxes (Matplotlib), violin density, quantiles |
| `reference_values.R` | printed | the `#[cfg(test)]` tests beside the code | the first reference values, pasted into the unit tests; they reproduce under R 4.5.3 |

```bash
cd tests/reference
pixi run Rscript cases_features.R      # a few seconds
pixi run Rscript cases_glacier.R       # under a minute
pixi run Rscript cases_community.R
pixi run Rscript cases_adjusted.R
pixi run python cases_python.py        # about five minutes
cargo test -p stamp-core --release --test reference_features   # and the others
```

A case is added with `case(method, category, id, call, input, expr)` in R
(`common.R`) or its Python counterpart; the Rust test dispatches on
`method`.

## Where the trusted source is not to be trusted

Found while building this suite. In each case STAMP is compared with a
better source, named in the test.

* **R's `ptukey` and `qtukey`** (studentized range; behind Tukey-Kramer and
  Games-Howell) are off by up to 3e-4 in probability and 17% in a quantile
  at two degrees of freedom (`uniroot` on `ptukey` for k = 20, p = 0.99
  gives 44.5; the value is 37.94), and give `NaN` below two degrees of
  freedom, which Games-Howell reaches with groups of two. The reference is
  `scipy.stats.studentized_range`, checked against the exact identity with
  the t distribution for two groups. SciPy's own function switches to the
  infinite-df form above 100,000 degrees of freedom (3e-6 off there).
* **`DescTools::GTest`** finds its p-value as `1 - pchisq(G, 1)`, which is 0
  below about 1e-16: the reference is `pchisq(G, 1, lower.tail = FALSE)` of
  its statistic. With `correct = "yates"` it moves every count half a
  sequence whatever its distance from the expected count: nearly
  independent tables get a statistic made by the correction, and a count
  below a half becomes negative (`NaN`; profiles of coverage hold such
  counts). STAMP stops at the expected count, as `chisq.test` does.
* **The Sidak adjustment written as `1 - (1 - p)^n`** loses every digit for
  small p. The reference is `-expm1(n * log1p(-p))` (statsmodels computes it
  that way too).
* **R's post-hoc tests on groups that are all the same value** give
  p-values of rounding error (0.42 from differences of 1e-16).
* **`scipy.stats.wilcoxon`** silently uses the normal approximation when
  there are ties or zeros among 14 to 50 pairs; R's `wilcox.test` does so
  for any ties. STAMP uses the exact distribution of the tied ranks up to
  50 pairs, checked against `exactRankTests::wilcox.exact` and SciPy's
  permutation method.
* **ANCOM's detection threshold**: STAMP's default is that of the
  reference implementation, ANCOM 2.1 and ANCOMBC's `ancom()`: a feature is
  different when `W > share × (n − 1)`, with share 0.6, 0.7 (default), 0.8
  or 0.9. ANCOMBC is not in the pixi environment, and its rule is a single
  comparison, so `reference_python.rs` applies it to scikit-bio's W for
  each case and share and checks that STAMP calls the same features
  different. scikit-bio's own empirical cut-off is the choice *Empirical*
  and is checked against scikit-bio directly.
* **ANCOM's prevalence filter**: STAMP tests only the features present in
  at least a share of the samples, as ANCOMBC's `prv_cut` (a feature is
  kept when `sum(x != 0) / length(x) >= prv_cut`). ANCOMBC is not in the
  pixi environment, so `cases_python.py` (suite `ancom_prevalence`)
  applies that rule, keeps the features that pass and runs scikit-bio's
  `ancom` on them; `reference_python.rs` checks STAMP's prevalence, the
  features kept and W, and that a table with fewer than two features left
  is refused.
* **scikit-bio's `ancom` cut-off**: when the largest W is between a tenth
  and a quarter of the features, its empirical rule can choose a cut at or
  below zero, and then every feature, even one with W = 0, is called
  different. STAMP takes the smallest positive cut the rule considers
  instead; where scikit-bio's cut-off is not positive, the reference test
  checks that STAMP's is, and that the features called different are those
  with W at or above it.
* **Metastats with a feature constant in every sample** (White's test):
  every relabelling gives the statistic 0, none more extreme, so with
  groups of eight or more Metastats gives p = 0; with smaller groups,
  where the null statistics are pooled, it gives the share of the other
  features' statistics above 0 (0 when every feature is constant). STAMP
  gives two-sided 1 and one-sided 0.5 in both cases, and the reference
  test checks that.
* **scikit-bio's `ancom` with a rank test**: samples with the same counts of
  two features have the same log ratio, but its computed log ratios differ
  in the last digit, so the tie is lost. STAMP rounds log ratios to ten
  decimals before a rank test.
* **vegan's `permutest.betadisper`** permutes residuals, and with an outlier
  gives p-values no relabelling of the samples could (2.5e-5 for four
  samples against four, where the smallest possible is 0.029). PERMDISP's
  p-value is compared with relabelling: by complete enumeration for small
  designs, otherwise by `betadisper`'s F over random groupings.
* **vegan with no variation within groups**: `adonis2` gives F = ±1.5e32
  with p = 1, and `betadisper` an arbitrary F from rounding. By the
  definition the pseudo-F is infinite if the groups differ (nothing within
  them to compare them with) and PERMDISP has no statistic; STAMP refuses
  both tests with a message, which the cases check. ANOSIM is defined
  there (R = 1) and is compared as usual.
* **vegan with a model that fits the data exactly** (two profiles, each in
  four identical samples, and the group among the variables):
  `adonis2(by = "margin")` divides by what rounding leaves, giving the
  group F = 4e31 (or Inf) with p = 1/40320 (impossible: the 1 in 35 orders
  that keep the samples of a profile together leave the data as they are,
  and must count) and the other variable F = −5 (or NaN). `capscale` and
  `cca` find no residual component and `anova` declines to test. There is
  nothing to test the variables against, and STAMP refuses: these cases
  (`*/violated_exact_fit_*`) are refusals, which STAMP must match with a
  message instead of a result. The same holds for the one-way PERMANOVA of
  groups with no variation within them (above), and for PERMDISP when every
  sample is as far from its group's centroid as the others.
* **vegan with a saturated design** (no residual degrees of freedom: a
  group per sample, `*/too_few_three_groups_of_one`, `*/too_few_1_and_1`,
  the pairs of `pairwise_*/too_few_1_1_3`; as many explanatory columns as
  samples less one, `*/too_few_no_residual`,
  `*/too_few_three_samples_two_numbers`): `adonis2` gives the model alone
  ("No residual component"), `anosim` stops ("there should be replicates
  within groups"), `betadisper` gives F = NaN, `capscale` and `cca` fit an
  ordination "overfitted with no unconstrained (residual) component" and
  `anova` declines. STAMP refuses each test, saying why (and, for the
  multi-factor PERMANOVA, db-RDA and CCA, how many samples are needed);
  the cases check the message, not only that there is no statistic. STAMP
  does not draw a saturated db-RDA or CCA at all.
* **vegan with orders of the samples that fit exactly** when the samples as
  they are do not (`*/violated_orders_that_fit_exactly`): such an order has
  an infinite pseudo-F and is more extreme than the observed one, but vegan
  counts it by the sign of a rounding error (db-RDA model p = 0.075 where
  every order gives 0.0857; CCA, a variable, 0.214 for 0.243). The
  reference is the definition, from every order ("`p_exact_definition`").
* **vegan with a model that nearly fits** (`*/violated_nearly_exact_fit_*`:
  the counts of those samples moved by 2% or 5% in a fixed pattern): the
  pseudo-F is then 5e3 to 5e4, and vegan computes it, for an order that leaves the
  data as they are (one that keeps the samples of each profile together,
  and the design's columns), up to 1e-4 away from the observed one, so its
  absolute tolerance of `sqrt(.Machine$double.eps)` loses some of these
  ties. For one grouping, `adonis2` gives p = 0.0026 and `anova.cca` of a
  CCA 0.0237 where the definition gives 1/35 (1152 tied orders of 40,320);
  given a soil type, db-RDA's model 0.0064 for 0.0071 and group 0.0019 for
  0.0036, and CCA's group 0.0018 for 0.0036. The definition decides ties by
  structure (an order ties when, after relabelling by a symmetry of the
  design, it leaves the distances or counts as they are) and stops if any
  other order comes within 1e-7 of the observed statistic. STAMP counts a
  permuted statistic within 1e-9 of the observed one, or within vegan's
  1.5e-8 if that is more, as reaching it, and agrees with the definition.
  (With a 2% change given the soil type, one residual axis has eigenvalue
  1e-9, which `capscale` drops as zero, putting its pseudo-F 1.5e-4 off;
  that case uses 5%.)
* **vegan's marginal tests of a variable whose partner explains nothing**:
  when the model without a variable accounts for none of the variation
  (its constrained component is empty), `anova.cca(by = "margin")` and
  `adonis2(by = "margin")` give the variable the degrees of freedom of the
  whole model and, for every permutation, the statistic of the whole model
  (`*/violated_partner_explains_nothing`: two samples of each of four
  profiles against soil, which takes one sample of each, and pH): pH is
  given 2 degrees of freedom and F = 3.15, p = 0.101, where it adds one
  column, F = 6.31 and p = 0.0389 (CCA: F = 3.00, p = 0.093 for 5.99 and
  0.0298). The reference is the definition, from every order; STAMP gives
  the variable the columns it adds and agrees with it.
* **`vegan::rarefy`** loses digits on large samples (`lchoose`): 2.64799740133
  where exact arithmetic gives 2.64799740160. **`diversity(x, "simpson")`**
  is 1 for an empty sample; **`wcmdscale`** drops real axes when one sample
  is far from the rest.
* **`logistf`'s profile limits** can stop short (−17.87 where the
  likelihood by definition gives −23.21; −2.80 for −3.00 with no warning),
  and under separation follow one of two maxima. A limit is taken from
  `logistf` only where maximising the written-out penalised likelihood
  confirms it.
* **`ppcor::pcor.test`** returns nonsense for collinear covariates (r = −1
  for +1); `lm` is the reference there. **`ordinal::clm`** fails to converge
  for a few families of the glacier data (five of the 400 fits, with code
  −1); `MASS::polr` is the reference for those.
* **`qvalue::pi0est`** stops with an obscure error when no p-value reaches
  0.95; STAMP then uses pi_0 = 1.
* **R's `density()`** is a binned approximation (0.1% of the peak); the
  violin's density is compared with the exact Gaussian sum
  (`scipy.stats.gaussian_kde` at R's `bw.nrd0`).

## Where STAMP deliberately differs from the source's default

Marked `DELIBERATE` in the tests.

* Two or more groups without any variation that differ: p = 0 with a note
  (R: "data are essentially constant").
* A group of one sample: the equal-variance t-test, ANOVA and the
  Brown-Forsythe test decline (R's t-test and ANOVA take the spread of the
  other groups; its Levene test counts a spread of zero).
* Welch's ANOVA with a constant group: the limit as its spread goes to zero
  (R: `NaN`).
* Scheffé's test without variation within any group: the within-group
  variance is taken as 1e-6 for the intervals as well as the p-values, as
  for Tukey-Kramer (DescTools, like STAMP v2, gives intervals of no width).
* Ratios with a count of zero use the pseudocount (R: 0, infinite or
  undefined).
* Mann-Whitney: exact without ties when a group has eight samples or fewer,
  otherwise the normal approximation with corrections for ties and
  continuity (SciPy's rule; R is exact below 50 samples without ties).
* Wilcoxon signed-rank with more than 50 pairs that differ: the normal
  approximation without a continuity correction (SciPy; R corrects).
* Spearman's p-value: the t approximation (`cor.test(exact = FALSE)`; R's
  default is exact below 1,290 points without ties).
* Correlations need three points; Friedman's test two subjects.
* Every adjusted method declines when the samples are no more than the
  columns of the model (`logistf` and `clm` still return a number).
* Storey's pi_0 is used only when it can be trusted (some p-value at 0.95
  or more, and a standard error of at most a quarter of the estimate);
  otherwise pi_0 = 1. The estimate itself is `qvalue::pi0est`'s.
* PERMDISP's and the Mantel test's p-values come from shuffling the samples
  (two-sided for Mantel); vegan permutes residuals, and reports a one-sided
  Mantel p.
* The shares of the PCoA axes are of the positive eigenvalues; Chao2 is
  bias-corrected throughout; the Simpson index of an empty sample and the
  distance between two empty samples are 0.

## Notes on particular values

* **Effect sizes of several groups** go with the test: eta-squared
  (`DescTools::EtaSq(aov(y ~ g))`) for ANOVA; eta-squared from H
  (`rstatix::kruskal_effsize`) with every Kruskal-Wallis case; Kendall's W
  (`rstatix::friedman_effsize`) with every Friedman case; Cramér's V
  (`DescTools::CramerV` of the groups × present/absent table) with every
  case of the chi-square test of presence, and the last two per family of
  the glacier data. `rstatix` 1.1.0 gives 0 where H is below k − 1 (the
  formula is negative), as STAMP does; where R gives no number (a sample
  in each group, no difference at all, present in every sample or in
  none) STAMP gives none either.
* **Standard error of the rarefied richness.** Where a subsample is the
  whole sample the standard error is exactly zero, but both vegan and STAMP
  compute it as the square root of a difference that rounding leaves a
  little above zero (about 1e-7). The test therefore compares the variances
  (the squares), with an absolute tolerance of 1e-11.
* **Group ellipses of the ordination plot** are checked in a unit test of
  `ordination_plot.rs` against the covariance and the scale
  `sqrt(qchisq(0.95, 2))` that vegan's `ordiellipse(kind = "sd")` uses; they
  are drawing, not a statistic reported to the user, and have no case here.
* **NMDS** has no closed form, so the test compares stresses: the
  definition's stress of the layouts monoMDS and isoMDS return must be
  their own, STAMP's reported stress must be that of its layout, and it
  must not exceed the best of 61 `monoMDS` starts by more than 1e-5, a
  stress below 1e-4 (monoMDS's `smin`) counting as zero. STAMP keeps the
  best of the PCoA layout and 20 random starts (as `metaMDS`), each run
  until an iteration lowers its stress by less than a part in a million;
  it comes within 8e-7 of the best on every case, and on
  `ordinary_gradient`, where the PCoA start alone stops in a local minimum
  (0.0746), reaches the best (0.0729) from a random start. Where a layout
  without stress exists it stops below 1e-4.
* **Rarefying** draws the counts of the features one after another from
  hypergeometric distributions (a multivariate hypergeometric draw, one
  random number per feature); the draws cannot be compared value by value,
  so 20,000 of them are compared in distribution with R's hypergeometric
  means and variances and with `rarefy(se = TRUE)`.

## Known limitation

The profile-likelihood limits of Firth's logistic regression follow the
highest maximum reached from the estimates and from the previous fit. For
three 99% upper limits in the tests (complete or near separation, odds
ratios of e^9 to e^25) a higher maximum exists far from the estimates;
STAMP then gives `logistf`'s limit, which lies inside the definition's.
