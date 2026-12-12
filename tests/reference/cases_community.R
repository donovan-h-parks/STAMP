# Reference values for the tests of whole communities (alpha diversity,
# distances, PCoA, NMDS, PCA, PERMANOVA, ANOSIM, PERMDISP, the Mantel test,
# permutations within blocks, pairwise tests, multi-factor PERMANOVA, db-RDA,
# CCA, rarefaction), from R, vegan, permute and MASS.
#
#   cd tests/reference && OMP_NUM_THREADS=1 pixi run Rscript cases_community.R
#
# (about ten minutes; one thread, because the script makes many thousands of
# small decompositions, which a threaded BLAS slows down many times over)
#
# writes values/community.json, which crates/stamp-core/tests/reference_community.rs
# compares STAMP with. Every method has data of four kinds: ordinary data,
# too few samples, data that break the method's requirements, and data with
# extreme outliers.
#
# p-values. STAMP's come from seeded random permutations, so they cannot be
# repeated by R's. They are compared with
#   * the exact p-value, from every permutation there is (the designs are
#     small: 8 samples have 40,320 orders), where "p_exact" is given; or
#   * the reference's own estimate from 99,999 random permutations
#     ("p_random", with "p_random_n").
# vegan counts a permuted statistic as extreme if it is at least the observed
# one less sqrt(.Machine$double.eps); the exact p-values here do the same,
# except those from the definition ("p_exact_definition"), which decide ties
# by what the statistic depends on (see "Models that fit the data exactly,
# or nearly").
source("common.R")
suppressMessages({library(vegan); library(permute); library(MASS)})
num <- function(x) as.numeric(unname(x))
EPS <- sqrt(.Machine$double.eps)
# A matrix as a list of its rows.
rows <- function(m) { m <- as.matrix(m); lapply(seq_len(nrow(m)), function(i) v(m[i, ])) }
# Distances are rounded to 12 significant digits before any reference is
# computed, so that R and STAMP (which reads them from the JSON file) work on
# exactly the same numbers; the rank-based methods depend on which distances
# are equal.
r12 <- function(d) as.dist(signif(as.matrix(d), 12))
props <- function(x) { x <- as.matrix(x); t <- rowSums(x); x / ifelse(t > 0, t, 1) }
bray <- function(x) r12(vegdist(props(x), "bray"))
eucl <- function(x) r12(dist(props(x)))
jacc <- function(x) r12(vegdist(x, "jaccard", binary = TRUE))
sub_dist <- function(d, keep) as.dist(as.matrix(d)[keep, keep, drop = FALSE])
zero_based <- function(g) v(as.integer(factor(g)) - 1)

# ------------------------------------------------------------------ the data
# Counts of sequences: samples in rows, features in columns. Groups differ in
# the mean count of each feature.
set.seed(20261130)
mA <- c(30, 20, 10, 5, 5, 2, 1, 0.5); mB <- c(10, 25, 5, 15, 2, 6, 1, 2); mC <- c(5, 5, 30, 10, 8, 1, 4, 1)
gen <- function(sizes, means) do.call(rbind, lapply(seq_along(sizes), function(g) t(replicate(sizes[g], rpois(length(means[[g]]), means[[g]])))))
T12 <- gen(c(4, 4, 4), list(mA, mB, mC)); G12 <- rep(c("a", "b", "c"), each = 4)
T8 <- gen(c(4, 4), list(mA, mB)); G8 <- rep(c("a", "b"), each = 4)
T8u <- gen(c(3, 5), list(mA, mB)); G8u <- rep(c("a", "b"), c(3, 5))
T8null <- gen(c(4, 4), list(mA, mA))
T12x4 <- gen(c(3, 3, 3, 3), list(mA, mB, mC, (mA + mC) / 2)); G12x4 <- rep(c("a", "b", "c", "d"), each = 3)
T20 <- gen(rep(1, 20), lapply(1:20, function(i) mA * (1 - i / 21) + mC * i / 21))
extreme <- c(0, 0, 0, 0, 0, 0, 500, 300)
T8out <- T8; T8out[1, ] <- extreme
T8out2 <- T8out; T8out2[8, ] <- c(900, 0, 0, 0, 0, 0, 0, 1)
T12out <- T12; T12out[1, ] <- extreme
# Presence and absence of five features: few different distances, many ties.
B8 <- rbind(c(1,1,0,0,0), c(1,1,1,0,0), c(1,0,1,0,0), c(1,1,0,1,0), c(0,0,1,1,1), c(0,1,1,1,0), c(0,0,0,1,1), c(1,0,1,1,1))
B9 <- rbind(B8, c(0, 1, 0, 1, 1)); GB9 <- rep(c("a", "b", "c"), each = 3)
# Paired and matched samples: every subject has its own community, and each
# group changes it in the same way.
matched <- function(subjects, effects, sd = 0.15) {
  base <- lapply(seq_len(subjects), function(s) mA * exp(rnorm(length(mA), 0, 0.6)))
  x <- do.call(rbind, lapply(seq_len(subjects), function(s) t(sapply(effects, function(e) rpois(length(mA), base[[s]] * e * exp(rnorm(length(mA), 0, sd)))))))
  list(x = x, group = rep(seq_along(effects), subjects), subject = rep(seq_len(subjects), each = length(effects)))
}
eA <- rep(1, 8); eB <- c(0.5, 1.6, 1, 2.2, 1, 1, 1.5, 1); eC <- c(1.5, 0.4, 2.5, 1, 1, 2, 1, 1)
P6 <- matched(6, list(eA, eB)); M4 <- matched(4, list(eA, eB, eC)); M5 <- matched(5, list(eA, eB, eC))
P3 <- matched(3, list(eA, eB)); P2 <- matched(2, list(eA, eB)); P1 <- matched(1, list(eA, eB))
# Explanatory variables: the ten samples of reference_values.R, and seven
# samples along a gradient.
cY <- matrix(c(10,0,3,5,8,1, 4,2,9,0,3,7, 0,5,6,2,1,9, 7,7,1,3,0,2, 3,1,0,8,6,4,
               12,3,2,1,9,0, 1,9,4,4,2,6, 5,0,8,6,1,3, 2,6,3,9,4,1, 8,4,5,0,7,5), nrow = 10, byrow = TRUE)
cenv <- data.frame(pH = c(5.1,6.2,7.0,5.5,6.8,4.9,7.3,6.0,6.5,5.2), Temp = c(12,15,9,20,11,14,8,17,10,19),
                   Site = c("A","B","C","A","B","C","A","B","C","A"), Batch = c("p","q","r","p","r","q","p","q","r","p"),
                   stringsAsFactors = FALSE)
Y7 <- gen(rep(1, 7), lapply(c(1, 3, 5, 8, 11, 14, 17), function(i) mA * (1 - i / 21) + mC * i / 21))
env7 <- data.frame(pH = c(4.9, 5.6, 5.4, 6.3, 6.1, 7.2, 7.0), Temp = c(14, 9, 17, 12, 20, 11, 16),
                   Site = c("A", "B", "A", "B", "A", "B", "B"), stringsAsFactors = FALSE)

# ----------------------------------------------------------- alpha diversity
# Sample by sample (vegan takes a matrix of one column for one sample).
alpha <- function(x) { x <- as.matrix(x); each <- function(f) v(sapply(seq_len(nrow(x)), function(i) num(f(x[i, ]))))
  list(observed = each(specnumber), shannon = each(function(s) diversity(s, "shannon")), simpson = each(function(s) diversity(s, "simpson")),
       # estimateR refuses anything but counts.
       chao1 = each(function(s) tryCatch(estimateR(s)["S.chao1"], error = function(e) NA_real_))) }
A <- list(
  ordinary = list("ordinary", T12), ordinary_gradient = list("ordinary", T20),
  ordinary_deep = list("ordinary", rbind(c(15230, 8421, 3310, 977, 412, 55, 13, 2, 1, 1), c(9, 1, 1, 1, 2, 2, 40, 0, 0, 3))),
  too_few_one_feature = list("too_few", rbind(c(0, 7, 0, 0), c(1, 0, 0, 0))),
  too_few_one_sequence_each = list("too_few", rbind(c(1, 1, 1, 1, 1, 1))),
  too_few_one_column = list("too_few", rbind(c(12), c(1))),
  violated_empty_sample = list("violated", rbind(c(0, 0, 0, 0), c(3, 1, 0, 2))),
  violated_even = list("violated", rbind(rep(25, 8), rep(2, 5 + 3))),
  violated_proportions = list("violated", props(T8)),
  violated_no_doubletons = list("violated", rbind(c(1, 1, 1, 1, 9, 30, 0), c(1, 1, 1, 3, 0, 0, 0))),
  outlier_dominant = list("outlier", rbind(c(1e7, 1, 1, 1, 2, 1), c(1, 1, 1, 1, 2, 12345678))),
  outlier_sample = list("outlier", T8out2))
for (name in names(A)) { x <- A[[name]][[2]]
  case("alpha_diversity", A[[name]][[1]], name, "for each sample s: specnumber(s); diversity(s, 'shannon'); diversity(s, 'simpson'); estimateR(s)['S.chao1']",
       list(counts = rows(x)), alpha(x)) }

# ------------------------------------------------------------------ distances
# STAMP takes Bray-Curtis and Euclidean distances between proportions; a
# sample without sequences has proportions of zero.
D <- list(
  ordinary = list("ordinary", T12), ordinary_gradient = list("ordinary", T20),
  ordinary_uneven_depth = list("ordinary", T8 * c(1, 40, 3, 900, 2, 7, 15, 1)),
  too_few_two_samples = list("too_few", T8[1:2, ]), too_few_three_samples = list("too_few", T8[c(1, 5, 6), ]), too_few_one_sample = list("too_few", T8[1, , drop = FALSE]),
  violated_identical_samples = list("violated", T8[c(1, 1, 2, 2, 2), ]), violated_nothing_shared = list("violated", diag(c(5, 9, 2, 40))),
  violated_one_empty_sample = list("violated", rbind(T8[1:3, ], 0)), violated_two_empty_samples = list("violated", rbind(T8[1:2, ], 0, 0)),
  violated_one_feature = list("violated", cbind(c(3, 9, 1, 250))), violated_presence_only = list("violated", B8),
  outlier_sample = list("outlier", T8out), outlier_feature = list("outlier", cbind(T8, c(0, 0, 0, 1e8, 0, 0, 0, 0))), outlier_two = list("outlier", T8out2))
for (name in names(D)) { x <- D[[name]][[2]]; input <- list(counts = rows(x))
  case("distance_bray_curtis", D[[name]][[1]], name, "p <- x / rowSums(x) (zero for an empty sample); vegdist(p, 'bray')", input, list(distances = rows(vegdist(props(x), "bray"))))
  case("distance_jaccard", D[[name]][[1]], name, "vegdist(x, 'jaccard', binary = TRUE)", input, list(distances = rows(vegdist(x, "jaccard", binary = TRUE))))
  # Sørensen (Dice): Bray-Curtis of presence and absence, as vegan's help for vegdist gives it.
  case("distance_sorensen", D[[name]][[1]], name, "vegdist(x, 'bray', binary = TRUE)", input, list(distances = rows(vegdist(x, "bray", binary = TRUE))))
  case("distance_euclidean", D[[name]][[1]], name, "p <- x / rowSums(x) (zero for an empty sample); dist(p)", input, list(distances = rows(dist(props(x))))) }

# ----------------------------------------------------------------------- PCoA
# cmdscale gives every eigenvalue. The axes kept are those with eigenvalues
# above 1e-12 of the sum of the positive ones (STAMP's rule). A distance that
# is not Euclidean (Bray-Curtis, Jaccard) gives negative eigenvalues too:
#   fractions      eigenvalue / sum of the positive eigenvalues, which is the
#                  second "GOF" of cmdscale and what STAMP reports;
#   fractions_all  eigenvalue / sum of all eigenvalues, negative ones
#                  included, which is what vegan's summary(eigenvals(wcmdscale(d,
#                  eig = TRUE))) reports (and is larger).
pcoa_ref <- function(d) { n <- attr(d, "Size"); cm <- suppressWarnings(cmdscale(d, k = n - 1, eig = TRUE))
  eig <- cm$eig; positive <- sum(pmax(eig, 0)); keep <- which(eig > 1e-12 * positive)
  # vegan's wcmdscale finds the same eigenvalues; it drops those below
  # sqrt(.Machine$double.eps) of the largest, which cmdscale and STAMP keep.
  w <- suppressWarnings(wcmdscale(d, eig = TRUE)); big <- which(eig > 1e-7 * eig[1]); stopifnot(max(abs(num(w$eig)[big] - eig[big])) <= 1e-9 * eig[1])
  gaps <- if (length(keep) > 1) min(-diff(eig[keep])) / eig[1] else 1
  list(eigenvalues = v(eig), axes = length(keep), fractions = v(eig[keep] / positive), fractions_all = v(eig[keep] / sum(eig)),
       gof2 = if (length(keep) >= 2) suppressWarnings(cmdscale(d, k = 2, eig = TRUE))$GOF[2] else NA_real_,
       points = rows(cm$points[, seq_along(keep), drop = FALSE]),
       # Axes with (nearly) equal eigenvalues can be turned into each other.
       distinct = gaps > 1e-6) }
PC <- list(
  ordinary_bray_curtis = list("ordinary", bray(T12)), ordinary_euclidean = list("ordinary", eucl(T12)), ordinary_jaccard = list("ordinary", jacc(T12 > 2)),
  ordinary_gradient = list("ordinary", bray(T20)),
  too_few_two_samples = list("too_few", bray(T8[1:2, ])), too_few_three_samples = list("too_few", bray(T8[c(1, 5, 6), ])), too_few_one_sample = list("too_few", dist(1)),
  violated_all_identical = list("violated", bray(T8[rep(1, 5), ])), violated_two_identical = list("violated", bray(T8[c(1, 1, 2:6), ])),
  violated_all_distances_equal = list("violated", r12(as.dist(1 - diag(6)))), violated_tied_distances = list("violated", jacc(B8)),
  violated_on_a_line = list("violated", r12(dist(c(1, 2, 4, 7, 11, 16)))), violated_not_a_metric = list("violated", r12(as.dist(matrix(c(0,1,5,1, 1,0,1,5, 5,1,0,1, 1,5,1,0), 4)))),
  outlier_sample = list("outlier", bray(T12out)), outlier_euclidean = list("outlier", eucl(T12out)), outlier_far = list("outlier", r12(dist(rbind(props(T8), 1e4)))))
for (name in names(PC)) { d <- PC[[name]][[2]]
  case("pcoa", PC[[name]][[1]], name, "cmdscale(d, k = n - 1, eig = TRUE): $points, $eig / sum(positive $eig), $GOF[2] for k = 2", list(distances = rows(d)), pcoa_ref(d)) }

# ------------------------------------------------------------------------ PCA
pca_ref <- function(x) { p <- prcomp(x); var <- p$sdev^2; if (anyNA(var)) stop("prcomp gives no variances")
  keep <- which(var > 1e-12 * sum(var)); gaps <- if (length(keep) > 1) min(-diff(var[keep])) / var[1] else 1
  list(fractions = v(var[keep] / sum(var)), scores = rows(p$x[, keep, drop = FALSE]), varies = sum(var) > 0, distinct = gaps > 1e-6) }
PA <- list(
  ordinary_proportions = list("ordinary", props(T12)), ordinary_more_features_than_samples = list("ordinary", props(T8)[1:5, ]), ordinary_counts = list("ordinary", T20),
  too_few_two_samples = list("too_few", props(T8)[1:2, ]), too_few_three_samples = list("too_few", props(T8)[c(1, 5, 6), ]), too_few_one_sample = list("too_few", props(T8)[1, , drop = FALSE]),
  too_few_one_feature = list("too_few", cbind(c(3, 9, 1, 250))),
  violated_constant_feature = list("violated", cbind(props(T8), 0.25)), violated_collinear_features = list("violated", cbind(T8[, 1:3], 2 * T8[, 1] + 1, T8[, 2] - T8[, 3])),
  violated_identical_samples = list("violated", props(T8)[rep(1, 5), ]), violated_empty_feature = list("violated", cbind(0, props(T8))),
  violated_two_values = list("violated", B8),
  outlier_sample = list("outlier", props(T12out)), outlier_value = list("outlier", { x <- T12; x[3, 2] <- 1e7; x }))
for (name in names(PA)) { x <- PA[[name]][[2]]
  case("pca", PA[[name]][[1]], name, "prcomp(x): $x, $sdev^2 / sum($sdev^2)", list(data = rows(x)), pca_ref(x)) }

# ----------------------------------------------------------------------- NMDS
# Non-metric scaling in two dimensions, minimising Kruskal's stress-1. STAMP
# keeps equal distances equal (the secondary approach to ties), which is
# monoMDS(weakties = FALSE); weakties = TRUE (monoMDS's default, the primary
# approach) lets them differ and so can only give a lower stress. The best of
# the classical-scaling start and 60 random starts is kept, with its layout,
# so that the Rust test can recompute its stress from the definition, and
# compare the stress STAMP reaches. MASS::isoMDS is a second implementation
# (stress in percent; ties left in the order of the data).
nmds_ref <- function(d, starts = 60) { n <- attr(d, "Size")
  run <- function(weak) { fit <- function(y) monoMDS(d, y = y, k = 2, model = "global", weakties = weak, maxit = 5000, smin = 1e-12, sfgrmin = 1e-12, sratmax = 1 - 1e-12)
    best <- NULL
    for (s in 0:starts) { y <- if (s == 0) suppressWarnings(cmdscale(d, 2)) else matrix(rnorm(2 * n), n)
      if (ncol(y) < 2) next
      m <- tryCatch(fit(y), error = function(e) NULL)
      if (!is.null(m) && (is.null(best) || m$stress < best$stress)) best <- m }
    if (is.null(best)) stop("monoMDS found no layout")
    best }
  set.seed(7); strong <- run(FALSE); weak <- run(TRUE)
  iso <- tryCatch(isoMDS(d, k = 2, maxit = 5000, tol = 1e-12, trace = FALSE), error = function(e) NULL)
  list(stress = strong$stress, points = rows(strong$points), stress_weak_ties = weak$stress, points_weak_ties = rows(weak$points),
       isomds_stress = if (is.null(iso)) NA_real_ else iso$stress / 100, isomds_points = if (is.null(iso)) list() else rows(iso$points),
       has_ties = anyDuplicated(num(d)) > 0) }
NM <- list(
  ordinary_bray_curtis = list("ordinary", bray(T12)), ordinary_gradient = list("ordinary", bray(T20)), ordinary_euclidean = list("ordinary", eucl(T12)),
  too_few_two_samples = list("too_few", bray(T8[1:2, ])), too_few_three_samples = list("too_few", bray(T8[c(1, 5, 6), ])), too_few_four_samples = list("too_few", bray(T8[c(1, 2, 5, 6), ])),
  violated_tied_distances = list("violated", jacc(B8)), violated_all_distances_equal = list("violated", r12(as.dist(1 - diag(6)))),
  violated_identical_samples = list("violated", bray(T8[c(1, 1, 2:6), ])), violated_all_identical = list("violated", bray(T8[rep(1, 5), ])),
  outlier_sample = list("outlier", bray(T12out)), outlier_far = list("outlier", r12(dist(rbind(props(T8), 1e4)))))
for (name in names(NM)) { d <- NM[[name]][[2]]
  case("nmds", NM[[name]][[1]], name, "best of 61 starts of monoMDS(d, y, k = 2, weakties = FALSE): $stress, $points; the same with weakties = TRUE; MASS::isoMDS(d, k = 2)$stress / 100",
       list(distances = rows(d)), nmds_ref(d)) }

# ------------------------------------- permutations: every order there is
all_orders <- function(n) if (n < 2) matrix(1L, 0, n) else allPerms(n, control = how(maxperm = 1e7), check = FALSE)
orders_of <- function(x) if (length(x) <= 1) matrix(x, 1) else do.call(rbind, lapply(seq_along(x), function(i) cbind(x[i], orders_of(x[-i]))))
# Every order that moves samples only within their block, the given order
# left out (as allPerms leaves it out).
block_orders <- function(blocks) { out <- matrix(seq_along(blocks), 1)
  for (b in unique(blocks)) { idx <- which(blocks == b); pp <- orders_of(idx)
    out <- do.call(rbind, lapply(seq_len(nrow(pp)), function(r) { o <- out; o[, idx] <- rep(pp[r, ], each = nrow(out)); o })) }
  out[-1, , drop = FALSE] }
# The different ways of grouping the samples that the orders give, the given
# one first. Every one comes from the same number of orders, so the exact
# p-value is the share of them with a statistic at least the observed.
groupings <- function(g, orders) { g <- as.integer(factor(g)); unique(rbind(g, matrix(g[orders], nrow(orders)))) }
exact_over <- function(g, orders, statistic) { labels <- groupings(g, orders); stats <- apply(labels, 1, statistic)
  list(statistic = stats[1], p = mean(stats >= stats[1] - EPS), groupings = nrow(labels)) }
MANY <- 99999
random_groupings <- function(g, blocks, n) { g <- as.integer(factor(g)); t(replicate(n, { o <- seq_along(g); for (b in unique(blocks)) { i <- which(blocks == b); if (length(i) > 1) o[i] <- sample(i) }; g[o] })) }

# One-way PERMANOVA, ANOSIM and PERMDISP. `blocks` (or NULL) keeps the
# permutations within subjects.
# The pseudo-F ratio from its definition (Anderson 2001): sums of squared
# distances within the groups and in all, each over its number of samples.
pseudo_f <- function(d, g) { m <- as.matrix(d)^2; n <- length(g); k <- length(unique(g))
  within <- sum(sapply(unique(g), function(l) { i <- which(g == l); sum(m[i, i]) / (2 * length(i)) })); total <- sum(m) / (2 * n)
  ((total - within) / (k - 1)) / (within / (n - k)) }
# adonis2, and beside it the definition: "statistic_definition" and
# "p_exact_definition" (the share of the groupings with a pseudo-F at least
# the observed). They are the same unless no group has any spread, where
# the definition gives an infinite pseudo-F and adonis2 divides by a
# rounding error.
permanova_ref <- function(d, g, blocks = NULL, exact = TRUE) { out <- permanova_vegan(d, g, blocks, exact)
  if (exact && length(g) > length(unique(g))) { orders <- if (is.null(blocks)) all_orders(length(g)) else block_orders(blocks)
    e <- suppressWarnings(exact_over(g, orders, function(lab) pseudo_f(d, lab))); e$statistic <- num(e$statistic); out$statistic_definition <- e$statistic; out$p_exact_definition <- e$p
    if (is.finite(e$statistic)) stopifnot(isTRUE(all.equal(e$statistic, out$statistic)), isTRUE(all.equal(e$p, out$p_exact))) }
  out }
permanova_vegan <- function(d, g, blocks = NULL, exact = TRUE) { g <- factor(g); n <- length(g); data <- data.frame(g = g)
  if (!exact) { set.seed(11); ctrl <- if (is.null(blocks)) how(nperm = MANY) else how(nperm = MANY, blocks = factor(blocks))
    a <- adonis2(d ~ g, data, permutations = ctrl)
    return(list(statistic = a$F[1], r2 = a$R2[1], p_random = a$`Pr(>F)`[1], p_random_n = MANY)) }
  orders <- if (is.null(blocks)) all_orders(n) else block_orders(blocks)
  if (nrow(orders) == 0) { a <- adonis2(d ~ g, data, permutations = 1); return(list(statistic = a$F[1], r2 = a$R2[1], p_exact = 1, orders = 1)) }
  a <- adonis2(d ~ g, data, permutations = orders)
  out <- list(statistic = a$F[1], r2 = a$R2[1], p_exact = a$`Pr(>F)`[1], orders = nrow(orders) + 1)
  if (!is.null(blocks) && nrow(orders) < 5000) {
    # vegan's own enumeration within blocks must give the same.
    b <- adonis2(d ~ g, data, permutations = how(blocks = factor(blocks), nperm = MANY)); stopifnot(isTRUE(all.equal(b$`Pr(>F)`[1], out$p_exact))) }
  out }
anosim_r <- function(d, g) anosim(d, g, permutations = 0)$statistic
anosim_ref <- function(d, g, blocks = NULL, exact = TRUE) { g <- factor(g); n <- length(g)
  if (!exact) { set.seed(12)
    a <- if (is.null(blocks)) anosim(d, g, permutations = MANY) else anosim(d, g, permutations = how(nperm = MANY, blocks = factor(blocks)))
    return(list(statistic = a$statistic, p_random = a$signif, p_random_n = MANY)) }
  orders <- if (is.null(blocks)) all_orders(n) else block_orders(blocks)
  e <- exact_over(g, orders, function(lab) anosim_r(d, factor(lab)))
  list(statistic = e$statistic, p_exact = e$p, orders = nrow(orders) + 1, groupings = e$groupings) }
# PERMDISP: the F ratio of anova(betadisper(type = "centroid")) on the
# distances as they are. With a distance that is not Euclidean, betadisper
# takes the axes with negative eigenvalues into account (Anderson 2006):
# squared distances to a centroid are those on the real axes less those on
# the imaginary, and STAMP does the same. ("statistic_positive_axes" is the
# F ratio on the axes with positive eigenvalues only, which is what
# scikit-bio's permdisp computes; it is kept for the record, not compared.)
# p-values: STAMP moves samples between groups and computes everything again;
# p_exact is that test by complete enumeration, the statistic of each
# grouping from betadisper. vegan's permutest permutes the residuals of the
# analysis of variance instead (Anderson 2006): p_vegan_residuals, by
# complete enumeration or 99,999 permutations, also for the record.
positive_axes <- function(d) { n <- attr(d, "Size"); cm <- suppressWarnings(cmdscale(d, k = n - 1, eig = TRUE)); keep <- which(cm$eig > 1e-12 * sum(pmax(cm$eig, 0)))
  dist(cm$points[, seq_along(keep), drop = FALSE]) }
disp_f <- function(d, g) suppressWarnings(anova(betadisper(d, factor(g), type = "centroid"))$`F value`[1])
permdisp_ref <- function(d, g, blocks = NULL, exact = TRUE, relabels = 4999) { g <- factor(g); n <- length(g)
  bd <- betadisper(d, g, type = "centroid"); dp <- positive_axes(d)
  # With no variation among the distances to the centroid within any group
  # (groups of one or two samples, groups of identical samples, samples all
  # equally far apart) the F ratio has nothing below the line, and
  # betadisper's is a ratio of rounding errors.
  z <- bd$distances; within <- sum((z - ave(z, g))^2)
  out <- list(statistic = anova(bd)$`F value`[1], statistic_positive_axes = disp_f(dp, g), no_variation_within_groups = within <= 1e-20 * sum(as.matrix(d)^2),
              p_f_distribution = anova(bd)$`Pr(>F)`[1], negative_eigenvalues = any(bd$eig < -1e-12 * sum(pmax(bd$eig, 0))))
  if (exact) { orders <- if (is.null(blocks)) all_orders(n) else block_orders(blocks)
    e <- exact_over(g, orders, function(lab) disp_f(d, lab)); out$p_exact <- e$p; out$orders <- nrow(orders) + 1; out$groupings <- e$groupings
    if (nrow(orders) > 0 && is.null(blocks)) out$p_vegan_residuals <- permutest(bd, permutations = orders)$tab$`Pr(>F)`[1]
  } else { set.seed(13); labels <- random_groupings(g, if (is.null(blocks)) rep(1, n) else blocks, relabels)
    stats <- apply(labels, 1, function(lab) disp_f(d, lab)); out$p_random <- (sum(stats >= out$statistic - EPS) + 1) / (relabels + 1); out$p_random_n <- relabels
    if (is.null(blocks)) out$p_vegan_residuals <- permutest(bd, permutations = MANY)$tab$`Pr(>F)`[1] }
  out }

# name = list(category, distances, groups, exact?)
OW <- list(
  ordinary_4_and_4_bray_curtis = list("ordinary", bray(T8), G8, TRUE), ordinary_4_and_4_euclidean = list("ordinary", eucl(T8), G8, TRUE),
  ordinary_3_and_5_euclidean = list("ordinary", eucl(T8u), G8u, TRUE), ordinary_no_difference = list("ordinary", eucl(T8null), G8, TRUE),
  ordinary_three_groups_bray_curtis = list("ordinary", bray(T12), G12, FALSE), ordinary_three_groups_euclidean = list("ordinary", eucl(T12), G12, FALSE),
  too_few_1_and_1 = list("too_few", eucl(T8[c(1, 5), ]), c("a", "b"), TRUE), too_few_2_and_1 = list("too_few", eucl(T8[c(1, 2, 5), ]), c("a", "a", "b"), TRUE),
  too_few_2_and_2 = list("too_few", eucl(T8[c(1, 2, 5, 6), ]), c("a", "a", "b", "b"), TRUE), too_few_1_and_5 = list("too_few", eucl(T8[c(1, 4:8), ]), c("a", rep("b", 5)), TRUE),
  too_few_three_groups_of_one = list("too_few", eucl(T12[c(1, 5, 9), ]), c("a", "b", "c"), TRUE), too_few_2_1_1 = list("too_few", eucl(T12[c(1, 2, 5, 9), ]), c("a", "a", "b", "c"), TRUE),
  violated_identical_samples_in_a_group = list("violated", eucl(T8[c(1, 1, 1, 1, 5:8), ]), G8, TRUE),
  violated_no_spread_in_either_group = list("violated", eucl(T8[c(1, 1, 1, 1, 5, 5, 5, 5), ]), G8, TRUE),
  violated_all_identical = list("violated", eucl(T8[rep(1, 8), ]), G8, TRUE),
  violated_tied_distances = list("violated", jacc(B8), G8, TRUE), violated_all_distances_equal = list("violated", r12(as.dist(1 - diag(8))), G8, TRUE),
  outlier_sample_bray_curtis = list("outlier", bray(T8out), G8, TRUE), outlier_sample_euclidean = list("outlier", eucl(T8out), G8, TRUE),
  outlier_in_each_group = list("outlier", eucl(T8out2), G8, TRUE), outlier_three_groups = list("outlier", eucl(T12out), G12, FALSE))
for (name in names(OW)) { w <- OW[[name]]; d <- w[[2]]; g <- w[[3]]; input <- list(distances = rows(d), groups = zero_based(g))
  case("permanova", w[[1]], name, "adonis2(d ~ g, permutations = every order | 99999): F, R2, Pr(>F)", input, permanova_ref(d, g, exact = w[[4]]))
  case("anosim", w[[1]], name, "anosim(d, g)$statistic; p from the statistic of every grouping | anosim(d, g, permutations = 99999)$signif", input, anosim_ref(d, g, exact = w[[4]]))
  case("permdisp", w[[1]], name, "anova(betadisper(d, g, type = 'centroid'))$F; p from the F of every grouping | of 4999 random groupings",
       input, permdisp_ref(d, g, exact = w[[4]])) }
# vegan's own permutations give the ANOSIM p-value of the enumeration of groupings.
local({ d <- eucl(T8u); a <- anosim(d, factor(G8u), permutations = all_orders(8)); stopifnot(isTRUE(all.equal(a$signif, anosim_ref(d, G8u)$p_exact))) })
# A group number that no sample has: R drops the level.
local({ d <- eucl(T8[c(1:3, 5:7), ]); g <- c("a", "a", "a", "c", "c", "c"); input <- list(distances = rows(d), groups = v(c(0, 0, 0, 2, 2, 2)))
  case("permanova", "too_few", "too_few_empty_group", "adonis2(d ~ g): the level without samples is dropped", input, permanova_ref(d, g))
  case("anosim", "too_few", "too_few_empty_group", "anosim(d, g): the level without samples is dropped", input, anosim_ref(d, g))
  case("permdisp", "too_few", "too_few_empty_group", "anova(betadisper(d, g, type = 'centroid')): the level without samples is dropped", input, permdisp_ref(d, g)) })

# ----------------------------------------------- permutations within blocks
# Paired and matched samples: `blocks` is the subject of each sample, and
# samples change groups only within their subject (vegan: how(blocks = ),
# which is what the older `strata` argument does).
blocked <- function(m, metric = eucl, keep = NULL) { if (is.null(keep)) keep <- seq_along(m$group); list(d = metric(m$x[keep, , drop = FALSE]), g = m$group[keep], b = m$subject[keep]) }
P6out <- P6; P6out$x[1:2, ] <- rbind(extreme, extreme + c(0, 0, 0, 0, 0, 0, 40, 9))
P6out1 <- P6; P6out1$x[1, ] <- extreme
P6same <- P6; P6same$x[2, ] <- P6same$x[1, ]
P6moved <- P6; P6moved$group[1:2] <- c(1, 1); P6moved$group[3:4] <- c(2, 2)
WB <- list(
  ordinary_six_pairs_euclidean = c("ordinary", blocked(P6)), ordinary_six_pairs_bray_curtis = c("ordinary", blocked(P6, bray)),
  ordinary_four_subjects_three_groups = c("ordinary", blocked(M4)), ordinary_five_subjects_three_groups = c("ordinary", blocked(M5, bray)),
  too_few_one_pair = c("too_few", blocked(P1)), too_few_two_pairs = c("too_few", blocked(P2)), too_few_three_pairs = c("too_few", blocked(P3)),
  violated_a_subject_with_one_sample = c("violated", blocked(P6, keep = 1:11)), violated_identical_pair = c("violated", blocked(P6same)),
  violated_subjects_within_one_group = c("violated", blocked(P6moved)), violated_tied_distances = c("violated", list(d = jacc(B8), g = rep(1:2, 4), b = rep(1:4, each = 2))),
  outlier_subject = c("outlier", blocked(P6out)), outlier_sample = c("outlier", blocked(P6out1, bray)))
for (name in names(WB)) { w <- WB[[name]]; d <- w$d; g <- w$g; b <- w$b; exact <- name != "ordinary_five_subjects_three_groups"
  input <- list(distances = rows(d), groups = zero_based(g), blocks = zero_based(b))
  case("permanova_within_blocks", w[[1]], name, "adonis2(d ~ g, permutations = how(blocks = subject)): every order within the subjects | 99999", input, permanova_ref(d, g, b, exact))
  case("anosim_within_blocks", w[[1]], name, "anosim(d, g, permutations = how(blocks = subject)): the statistic of every grouping within the subjects | 99999", input, anosim_ref(d, g, b, exact))
  case("permdisp_within_blocks", w[[1]], name, "anova(betadisper(d, g, type = 'centroid'))$F of every grouping within the subjects | of 4999", input, permdisp_ref(d, g, b, exact)) }
local({ w <- WB$ordinary_six_pairs_euclidean; a <- anosim(w$d, factor(w$g), permutations = how(blocks = factor(w$b), nperm = MANY))
  stopifnot(isTRUE(all.equal(a$signif, anosim_ref(w$d, w$g, w$b)$p_exact))) })

# ------------------------------------------------------------- pairwise tests
# Each test on the samples of two groups alone, every pair of groups in
# order, the p-values corrected by Holm's method (p.adjust). A pair with too
# few samples has no p-value and is not counted among the tests.
pairwise_ref <- function(d, g, ref, blocks = NULL) { g <- factor(g); lv <- levels(g); pairs <- t(combn(seq_along(lv), 2))
  res <- lapply(seq_len(nrow(pairs)), function(k) { keep <- which(g %in% lv[pairs[k, ]])
    tryCatch(ref(sub_dist(d, keep), droplevels(g[keep]), if (is.null(blocks)) NULL else blocks[keep]), error = function(e) list(statistic = NA_real_, p_exact = NA_real_)) })
  field <- function(f) sapply(res, function(r) if (is.null(r[[f]])) NA_real_ else r[[f]])
  stat <- field("statistic"); p <- field("p_exact"); flat <- field("no_variation_within_groups"); stat[!is.na(flat) & flat > 0] <- NA; p[is.na(stat)] <- NA
  out <- list(first = v(pairs[, 1] - 1), second = v(pairs[, 2] - 1), statistic = v(stat), p_exact = v(p), p_holm = v(p.adjust(p, "holm")))
  if (!is.null(res[[1]]$statistic_positive_axes)) { out$statistic_positive_axes <- v(field("statistic_positive_axes")); out$negative_eigenvalues <- any(field("negative_eigenvalues") > 0, na.rm = TRUE) }
  out }
PW <- list(
  ordinary_three_groups_euclidean = list("ordinary", eucl(T12), G12, NULL), ordinary_three_groups_bray_curtis = list("ordinary", bray(T12), G12, NULL),
  ordinary_four_groups = list("ordinary", eucl(T12x4), G12x4, NULL),
  ordinary_within_subjects = list("ordinary", eucl(M5$x), M5$group, M5$subject),
  too_few_1_1_3 = list("too_few", eucl(T12[c(1, 5, 9:11), ]), c("a", "b", "c", "c", "c"), NULL), too_few_2_2_2 = list("too_few", eucl(T12[c(1, 2, 5, 6, 9, 10), ]), rep(c("a", "b", "c"), each = 2), NULL),
  too_few_two_groups = list("too_few", eucl(T8), G8, NULL),
  violated_identical_samples_in_a_group = list("violated", eucl(T12[c(1, 1, 1, 1, 5:12), ]), G12, NULL), violated_tied_distances = list("violated", jacc(B9), GB9, NULL),
  outlier_sample = list("outlier", eucl(T12out), G12, NULL), outlier_sample_bray_curtis = list("outlier", bray(T12out), G12, NULL))
for (name in names(PW)) { w <- PW[[name]]; d <- w[[2]]; g <- w[[3]]; b <- w[[4]]
  # `blocks` is empty unless the permutations stay within subjects.
  input <- list(distances = rows(d), groups = zero_based(g), blocks = if (is.null(b)) v(numeric()) else zero_based(b))
  case("pairwise_permanova", w[[1]], name, "adonis2 on the samples of each two groups, every order; p.adjust(p, 'holm')", input, pairwise_ref(d, g, permanova_ref, b))
  case("pairwise_anosim", w[[1]], name, "anosim on the samples of each two groups, every grouping; p.adjust(p, 'holm')", input, pairwise_ref(d, g, anosim_ref, b))
  case("pairwise_permdisp", w[[1]], name, "anova(betadisper(type = 'centroid')) on the samples of each two groups, every grouping; p.adjust(p, 'holm')", input, pairwise_ref(d, g, permdisp_ref, b)) }

# ---------------------------------------------------------------- Mantel test
# vegan's p-value is one-sided (permuted r at least the observed r). STAMP's
# is two-sided, as scikit-bio's default (|permuted r| at least |observed r|),
# so it is computed here from the statistics of vegan's permutations ($perm).
mantel_ref <- function(dx, dy, exact = TRUE) { n <- attr(dx, "Size"); out <- list()
  for (method in c("pearson", "spearman")) { set.seed(14)
    m <- suppressWarnings(mantel(dx, dy, method = method, permutations = if (exact) all_orders(n) else MANY))
    if (is.na(m$statistic)) { out[[method]] <- NA_real_; next }
    two <- (sum(abs(m$perm) >= abs(m$statistic) - EPS) + 1) / (length(m$perm) + 1)
    out[[method]] <- m$statistic; out[[paste0(method, "_p_one_sided")]] <- m$signif
    out[[paste0(method, if (exact) "_p_exact" else "_p_random")]] <- two }
  if (!exact) out$p_random_n <- MANY
  out }
grad7 <- c(1, 3, 5, 8, 11, 14, 17)
MT <- list(
  ordinary_related = list("ordinary", bray(Y7), dist(grad7), TRUE), ordinary_unrelated = list("ordinary", bray(Y7), dist(c(3.1, 9.4, 1.2, 7.7, 5.0, 2.6, 8.8)), TRUE),
  ordinary_negative = list("ordinary", bray(Y7), r12(20 - dist(grad7)), TRUE), ordinary_twenty_samples = list("ordinary", bray(T20), dist((1:20)^1.3), FALSE),
  too_few_two_samples = list("too_few", bray(Y7[1:2, ]), dist(grad7[1:2]), TRUE), too_few_three_samples = list("too_few", bray(Y7[c(1, 4, 7), ]), dist(grad7[c(1, 4, 7)]), TRUE),
  too_few_four_samples = list("too_few", bray(Y7[c(1, 3, 5, 7), ]), dist(grad7[c(1, 3, 5, 7)]), TRUE),
  violated_constant_distances = list("violated", bray(Y7), r12(as.dist(1 - diag(7))), TRUE), violated_same_matrix = list("violated", bray(Y7), bray(Y7), TRUE),
  violated_tied_distances = list("violated", jacc(B8[1:7, ]), dist(c(1, 1, 2, 2, 3, 3, 3)), TRUE), violated_all_zero = list("violated", bray(Y7), dist(rep(4, 7)), TRUE),
  outlier_value = list("outlier", bray(Y7), dist(c(grad7[1:6], 5000)), TRUE), outlier_sample = list("outlier", bray(rbind(Y7[1:6, ], extreme)), dist(grad7), TRUE))
for (name in names(MT)) { w <- MT[[name]]; w[[2]] <- r12(w[[2]]); w[[3]] <- r12(w[[3]])
  case("mantel", w[[1]], name, "mantel(dx, dy, method = 'pearson' | 'spearman', permutations = every order | 99999): $statistic, $signif (one-sided), $perm for the two-sided p",
       list(x = rows(w[[2]]), y = rows(w[[3]])), mantel_ref(w[[2]], w[[3]], w[[4]])) }

# -------------------------------- explanatory variables: PERMANOVA, db-RDA, CCA
# Each variable given the others (by = "margin"). The input lists the
# variables in order; "number" or "category" for each; and its values.
variables_input <- function(env) { out <- list(variables = I(names(env)), kinds = I(ifelse(sapply(env, is.numeric), "number", "category")))
  for (name in names(env)) out[[paste0("values_", name)]] <- if (is.numeric(env[[name]])) v(env[[name]]) else I(as.character(env[[name]]))
  out }
as_formula <- function(lhs, env) as.formula(paste(lhs, "~", paste(names(env), collapse = " + ")))
perms_for <- function(n, exact) if (exact) all_orders(n) else how(nperm = MANY)
p_name <- function(exact) if (exact) "p_exact" else "p_random"
# The rows of an anova table of terms, in the order of the variables; a
# variable vegan left out of the table has no values.
term_rows <- function(tab, env, columns) { out <- list()
  for (col in names(columns)) out[[col]] <- v(sapply(names(env), function(t) if (t %in% rownames(tab)) tab[t, columns[[col]]] else NA_real_))
  out }
model_ref <- function(d, env, exact) { set.seed(15); env <- as.data.frame(lapply(env, function(c) if (is.numeric(c)) c else factor(c)))
  f <- as_formula("d", env); environment(f) <- environment()
  a <- suppressWarnings(adonis2(f, env, by = "margin", permutations = perms_for(nrow(env), exact)))
  if (!("Residual" %in% rownames(a)) || !any(rownames(a) %in% names(env))) {
    # No residual degrees of freedom, or nothing to test: vegan gives the
    # whole model only.
    return(list(no_test = TRUE, total_ss = a["Total", "SumOfSqs"], residual_df = if ("Residual" %in% rownames(a)) a["Residual", "Df"] else 0)) }
  out <- c(list(no_test = FALSE), term_rows(a, env, list(df = "Df", ss = "SumOfSqs", r2 = "R2", statistic = "F")))
  out[[p_name(exact)]] <- term_rows(a, env, list(p = "Pr(>F)"))$p; if (!exact) out$p_random_n <- MANY
  c(out, list(residual_df = a["Residual", "Df"], residual_ss = a["Residual", "SumOfSqs"], total_ss = a["Total", "SumOfSqs"])) }
# Constrained ordination. Site scores are the weighted averages ("wa") on
# the constrained axes and the residual axes after them, in vegan's scaling 1
# ("sites"): each axis in proportion to the square root of its eigenvalue, so
# that distances between samples are kept. For capscale the general scaling
# constant is set to sqrt(tot.chi), which gives the scores in the units of
# the distances (wa * sqrt(eigenvalue)); cca has no such constant. Centroids
# of categories ("cn") are in the same scaling. Arrows: $CCA$biplot, the
# correlations of the variables with the constrained axes.
AXES <- 3
ordination_ref <- function(m, env, exact, real, const) { n <- nrow(env); rank <- length(m$CCA$eig)
  eig <- c(m$CCA$eig, m$CA$eig); axes <- seq_len(min(AXES, length(eig)))
  scaled <- function(display) if (is.null(const)) scores(m, display = display, scaling = "sites", choices = axes) else scores(m, display = display, scaling = "sites", choices = axes, const = const)
  out <- list(rank = rank, explained = sum(m$CCA$eig) / real, fractions = v(eig[axes] / real), eigenvalues = v(eig[axes]), sites = rows(matrix(scaled("sites"), nrow = n)))
  # Ezekiel's formula, for the explanatory columns (qrank), which can be
  # more than the constrained axes (rank) when the response has fewer
  # dimensions.
  out$adjusted <- 1 - (1 - out$explained) * (n - 1) / (n - m$CCA$qrank - 1)
  out$vegan_r2 <- RsquareAdj(m)$r.squared; out$vegan_adjusted <- { a <- RsquareAdj(m)$adj.r.squared; if (is.null(a) || is.na(a)) NA_real_ else a }
  # Arrows and centroids are named by the place of their variable among the
  # variables (from zero), and centroids by the place of their category among
  # its sorted categories.
  numbers <- names(env)[sapply(env, is.numeric)]; numbers <- numbers[numbers %in% rownames(m$CCA$biplot)]
  out$arrow_variable <- v(match(numbers, names(env)) - 1); out$arrow_correlations <- lapply(numbers, function(t) v(m$CCA$biplot[t, seq_len(min(AXES, rank))]))
  cn <- tryCatch(scaled("cn"), error = function(e) NULL)
  keys <- do.call(rbind, lapply(seq_along(env), function(i) if (is.factor(env[[i]])) data.frame(name = paste0(names(env)[i], levels(env[[i]])), variable = i - 1, level = seq_along(levels(env[[i]])) - 1)))
  if (!is.null(cn) && is.matrix(cn) && !anyNA(cn)) { at <- match(rownames(cn), keys$name); stopifnot(!anyNA(at))
    out$centroid_variable <- v(keys$variable[at]); out$centroid_level <- v(keys$level[at]); out$centroid_positions <- rows(cn)
  } else { out$centroid_variable <- v(numeric()); out$centroid_level <- v(numeric()); out$centroid_positions <- list() }
  set.seed(16); perms <- perms_for(n, exact)
  a <- anova(m, permutations = perms); out$statistic <- a$F[1]; out$df <- a$Df[1]; out$residual_df <- a$Df[2]; out[[p_name(exact)]] <- a$`Pr(>F)`[1]
  if (ncol(env) > 1) { b <- suppressWarnings(anova(m, by = "margin", permutations = perms))
    out$term_df <- term_rows(b, env, list(x = "Df"))$x; out$term_statistic <- term_rows(b, env, list(x = "F"))$x; out[[paste0("term_", p_name(exact))]] <- term_rows(b, env, list(x = "Pr(>F)"))$x }
  if (!exact) out$p_random_n <- MANY
  out }
dbrda_ref <- function(d, env, exact) { env <- as.data.frame(lapply(env, function(c) if (is.numeric(c)) c else factor(c)))
  f <- as_formula("d", env); environment(f) <- environment()
  m <- suppressWarnings(capscale(f, env)); if (is.null(m$CCA) || length(m$CCA$eig) == 0) stop("No constrained component")
  if (is.null(m$CA) || length(m$CA$eig) == 0) stop("No residual component")
  ordination_ref(m, env, exact, real = sum(m$CCA$eig) + sum(m$CA$eig), const = sqrt(m$tot.chi)) }
cca_ref <- function(Y, env, exact) { env <- as.data.frame(lapply(env, function(c) if (is.numeric(c)) c else factor(c)))
  f <- as_formula("Y", env); environment(f) <- environment()
  m <- suppressWarnings(cca(f, env)); if (is.null(m$CCA) || length(m$CCA$eig) == 0) stop("No constrained component")
  if (is.null(m$CA) || length(m$CA$eig) == 0) stop("No residual component")
  ordination_ref(m, env, exact, real = m$tot.chi, const = NULL) }
env10 <- cenv[, c("pH", "Temp", "Site")]
Y7out <- Y7; Y7out[4, ] <- extreme
# name = list(category, counts, variables, exact?)
EV <- list(
  ordinary_three_variables = list("ordinary", cY, env10, FALSE), ordinary_one_number = list("ordinary", cY, cenv["pH"], FALSE), ordinary_one_category = list("ordinary", cY, cenv["Site"], FALSE),
  ordinary_two_numbers_seven_samples = list("ordinary", Y7, env7[c("pH", "Temp")], TRUE), ordinary_category_and_number = list("ordinary", Y7, env7[c("Site", "pH")], TRUE),
  too_few_no_residual = list("too_few", cY[1:4, ], env10[1:4, ], TRUE), too_few_three_samples_one_number = list("too_few", Y7[c(1, 4, 7), ], env7[c(1, 4, 7), "pH", drop = FALSE], TRUE),
  too_few_three_samples_two_numbers = list("too_few", Y7[c(1, 4, 7), ], env7[c(1, 4, 7), c("pH", "Temp")], TRUE),
  too_few_one_residual = list("too_few", cY[1:6, ], env10[1:6, ], TRUE), too_few_two_samples = list("too_few", Y7[c(1, 7), ], env7[c(1, 7), "pH", drop = FALSE], TRUE),
  violated_constant_variable = list("violated", cY, cbind(cenv["pH"], Depth = 1), FALSE), violated_only_a_constant = list("violated", cY, data.frame(Depth = rep(1, 10)), FALSE),
  violated_collinear_numbers = list("violated", cY, cbind(cenv["pH"], pH2 = 2 * cenv$pH + 1), FALSE), violated_nested_categories = list("violated", cY, cenv[c("Site", "Batch")], FALSE),
  violated_number_within_category = list("violated", Y7, cbind(env7["Site"], Level = ifelse(env7$Site == "A", 2.5, 4)), TRUE),
  violated_identical_samples = list("violated", Y7[c(1, 1, 1, 4, 4, 7, 7), ], env7[c("pH", "Temp")], TRUE),
  violated_all_identical = list("violated", Y7[rep(1, 7), ], env7[c("pH", "Temp")], TRUE),
  outlier_sample = list("outlier", Y7out, env7[c("pH", "Temp")], TRUE), outlier_value = list("outlier", Y7, transform(env7[c("pH", "Temp")], pH = replace(pH, 2, 60)), TRUE),
  outlier_deep_sample = list("outlier", Y7 * c(1, 1, 1, 1, 1, 5000, 1), env7[c("Site", "pH")], TRUE))
for (name in names(EV)) { w <- EV[[name]]; Y <- w[[2]]; env <- w[[3]]; d <- bray(Y); exact <- w[[4]]
  how_many <- if (exact) "every order" else "99999"
  case("permanova_model", w[[1]], name, paste0("adonis2(d ~ ", paste(names(env), collapse = " + "), ", by = 'margin', permutations = ", how_many, ")"),
       c(list(distances = rows(d)), variables_input(env)), model_ref(d, env, exact))
  case("db_rda", w[[1]], name, paste0("m <- capscale(d ~ ", paste(names(env), collapse = " + "), "); scores(m, scaling = 'sites', const = sqrt(m$tot.chi)); anova(m); anova(m, by = 'margin'), permutations = ", how_many),
       c(list(distances = rows(d)), variables_input(env)), dbrda_ref(d, env, exact))
  case("cca", w[[1]], name, paste0("m <- cca(Y ~ ", paste(names(env), collapse = " + "), "); scores(m, scaling = 'sites'); anova(m); anova(m, by = 'margin'), permutations = ", how_many),
       c(list(counts = rows(Y)), variables_input(env)), cca_ref(Y, env, exact)) }
# CCA alone: what its table must not hold.
local({ env <- env7[c("pH", "Temp")]
  for (w in list(list("violated_empty_feature", cbind(Y7, 0)), list("violated_empty_sample", { y <- Y7; y[3, ] <- 0; y }))) {
    case("cca", "violated", w[[1]], "m <- cca(Y ~ pH + Temp); scores(m, scaling = 'sites'); anova(m); anova(m, by = 'margin'), permutations = every order",
         c(list(counts = rows(w[[2]])), variables_input(env)), cca_ref(w[[2]], env, TRUE)) } })

# Models that fit the data exactly, or nearly, and a variable whose partner
# explains nothing. The reference for these is the definition, computed from
# every order of the samples ("..._definition"); vegan's values are kept
# beside it for the record (README.md).
#
# Exactly. Two profiles, each in four identical samples; the group of a
# sample is its profile. With the group among the variables the model leaves
# no residual variation, so the pseudo-F has nothing below the line and there
# is nothing to test the variables against:
#   * adonis2 divides by what rounding leaves (F of 1e31, or -5 for the other
#     variable) and its p-value follows the noise (1/40320 here);
#   * capscale and cca find no residual component, and anova declines to test
#     ("no_residual_component").
# STAMP refuses: the multi-factor PERMANOVA is a refused case here, its
# message saying what adonis2 gives; db-RDA and CCA keep vegan's ordination
# and no test. A third set of variables (soil and pH) does not fit the
# samples, but the orders that give the profiles by soil do: their statistic
# is infinite, more extreme than the observed (vegan decides them by the
# sign of a rounding error).
#
# Nearly. The same samples, each perturbed by about 2% (a fixed pattern), so
# that the residual variation is small and the pseudo-F large (5e4 or so).
# Orders that only rearrange the samples within the cells of the variables
# give the observed statistic exactly, but computed it differs by more than
# vegan's tolerance (an absolute sqrt(.Machine$double.eps)), so vegan counts
# some of them and not others.
#
# A partner that explains nothing. Four profiles, each in two identical
# samples, one of each pair in either soil: soil accounts for none of the
# variation. anova.cca(by = "margin") and adonis2(by = "margin") then give pH,
# tested given soil, the degrees of freedom and, for every order, the
# statistic of the whole model (vegan fits the model without pH, finds no
# constrained component in it and compares pH with nothing); the definition
# gives pH the one column it adds.
#
# The definition, from every order: the samples of the response, with their
# weights in CCA, are taken in that order against the variables as they are;
# what the model and each model without one variable account for are found
# by least squares (the quadratic forms of Gower's centred matrix, of its
# positive part for db-RDA, or of the chi-square residuals for CCA, on an
# orthonormal basis of the weighted, centred columns). A model fits exactly
# when the samples of each profile, so ordered, are a combination of its
# columns (decided by the rank of the columns, without rounding); its
# statistic is then infinite.
# Ties are decided by the structure, not by comparing statistics, whose
# rounding grows with them. The statistic of an order depends only on which
# sample stands against which row of the variables, so an order o gives
# exactly the statistic of the samples as they are when, for some order p of
# the rows of the variables that leaves the spaces the statistic depends on
# as they are (of the columns of the model, and for a variable of the
# columns of the others: moving rows within the cells of categories,
# exchanging whole categories), o[p] leaves
# the response as it is (the distances, or the counts, of the samples taken
# in that order are those of the samples as they are: identical samples
# exchanged). Every other order is compared by its value, and must differ
# from the observed by more than rounding could explain (1e-7 of it).
design_matrix <- function(env) do.call(cbind, lapply(names(env), function(t) { x <- env[[t]]
  if (is.numeric(x)) matrix(x) else sapply(sort(unique(x))[-1], function(l) as.numeric(x == l)) }))
design_terms <- function(env) rep(seq_along(env), sapply(env, function(x) if (is.numeric(x)) 1 else length(unique(x)) - 1))
# Orthonormal basis of the weighted, centred columns.
wbasis <- function(X, w) { if (ncol(X) == 0) return(matrix(0, length(w), 0))
  q <- qr(sweep(X, 2, colSums(X * w)) * sqrt(w), tol = 1e-10); qr.Q(q)[, seq_len(q$rank), drop = FALSE] }
# The response as a matrix G whose quadratic forms are the variation fitted,
# and the weights of the samples.
model_response <- function(Y, method) {
  if (method == "cca") { P <- Y[, colSums(Y) > 0, drop = FALSE] / sum(Y); r <- rowSums(P); k <- colSums(P); Z <- (P - outer(r, k)) / sqrt(outer(r, k)); return(list(G = tcrossprod(Z), w = r)) }
  a <- -0.5 * as.matrix(bray(Y))^2; n <- nrow(a); J <- diag(n) - 1 / n; G <- J %*% a %*% J
  if (method == "db_rda") { e <- eigen(G, symmetric = TRUE); keep <- e$values > 1e-12 * sum(e$values[e$values > 0])
    G <- e$vectors[, keep, drop = FALSE] %*% (e$values[keep] * t(e$vectors[, keep, drop = FALSE])) }
  list(G = G, w = rep(1 / n, n)) }
same_span <- function(A, B) { r <- qr(A, tol = 1e-9)$rank; r == qr(B, tol = 1e-9)$rank && r == qr(cbind(A, B), tol = 1e-9)$rank }
# Which orders p (rows of `orders`) of the rows of the variables leave the
# space of the columns `cols` (and the constant) as it is; only those where
# `among` holds are looked at.
span_kept <- function(X, cols, orders, among = rep(TRUE, nrow(orders))) { base <- cbind(1, X[, cols, drop = FALSE])
  kept <- rep(FALSE, nrow(orders)); kept[among] <- apply(orders[among, , drop = FALSE], 1, function(p) same_span(base, base[p, , drop = FALSE])); kept }
# The orders that leave the response as it is: the distances (PERMANOVA,
# db-RDA) or the counts (CCA) of the samples taken in that order are those
# of the samples as they are.
response_automorphisms <- function(Y, method, orders) {
  keep <- if (method == "cca") { key <- apply(Y, 1, paste, collapse = " "); apply(orders, 1, function(o) all(key[o] == key)) } else {
    D <- as.matrix(bray(Y)); apply(orders, 1, function(o) all(D[o, o] == D)) }
  orders[keep, , drop = FALSE] }
# Which orders give exactly the statistic of the samples as they are.
tied_orders <- function(orders, design, response) { n <- ncol(orders); pw <- n^(0:(n - 1)); keys <- ((response - 1) %*% pw)[, 1]
  Reduce(`|`, lapply(seq_len(nrow(design)), function(i) ((orders[, design[i, ], drop = FALSE] - 1) %*% pw)[, 1] %in% keys)) }
# The share of the orders whose statistic reaches the observed one: the ties,
# and the others that exceed it (an infinite one exceeds any finite one; an
# order in which the variable adds nothing has no statistic).
p_by_definition <- function(f, tie) { if (!is.finite(f[1])) return(NaN)
  other <- !tie & !is.na(f)
  near <- other & is.finite(f) & abs(f - f[1]) <= 1e-7 * abs(f[1])
  if (any(near)) stop("an order that is not a tie gives nearly the observed statistic")
  (sum(tie) + sum(other & f > f[1])) / length(f) }
# The definition from every order (the samples as they are first). vegan's
# statistic of every order that does not fit exactly must be the
# definition's, for the model and for each variable to which vegan gives the
# definition's degrees of freedom (`vegan_model`, `vegan_terms`: anova tables
# with "F.perm" from the same orders).
definition_by_orders <- function(Y, env, method, vegan_model = NULL, vegan_terms = NULL, vegan_term_df = NULL) {
  X <- design_matrix(env); tt <- design_terms(env); R <- model_response(Y, method); n <- nrow(Y)
  profile <- as.integer(factor(apply(Y, 1, paste, collapse = " ")))
  in_span <- function(o, cols) { base <- cbind(1, X[, cols, drop = FALSE]); r <- qr(base, tol = 1e-9)$rank
    all(sapply(unique(profile)[-1], function(p) qr(cbind(base, as.numeric(profile[o] == p)), tol = 1e-9)$rank == r)) }
  of_order <- function(o) { G <- R$G[o, o]; w <- R$w[o]; total <- sum(diag(G)); ss <- function(Q) if (ncol(Q) == 0) 0 else sum(diag(crossprod(Q, G %*% Q)))
    Qf <- wbasis(X, w); fitted <- ss(Qf); rdf <- n - ncol(Qf) - 1; exact <- in_span(o, seq_along(tt))
    reduced <- lapply(seq_along(env), function(t) wbasis(X[, tt != t, drop = FALSE], w))
    df <- sapply(reduced, function(Qm) ncol(Qf) - ncol(Qm)); added <- sapply(reduced, function(Qm) fitted - ss(Qm))
    terms <- sapply(seq_along(env), function(t) if (df[t] == 0) NaN else if (exact) { if (in_span(o, which(tt != t))) NaN else Inf } else (added[t] / df[t]) / ((total - fitted) / rdf))
    c(if (exact) Inf else (fitted / ncol(Qf)) / ((total - fitted) / rdf), terms, exact, ncol(Qf), df, added) }
  orders <- rbind(seq_len(n), all_orders(n)); s <- t(apply(orders, 1, of_order)); k <- length(env)
  fits <- s[, k + 2] == 1; first <- s[1, ]; s <- s[, seq_len(k + 1), drop = FALSE]
  term_df <- first[k + 3 + seq_len(k)]
  out <- list(model = s[1, 1], terms = s[1, -1], df = first[k + 3], term_df = term_df, term_ss = first[k + 3 + k + seq_len(k)],
              fits = fits[1], fitting_exactly = sum(fits), orders = nrow(s))
  ties <- rep(list(rep(FALSE, nrow(s))), k + 1)
  if (!fits[1]) {
    # The statistic of the model depends on the space of all the columns;
    # that of a variable also on the space of the others.
    response <- response_automorphisms(Y, method, orders); full <- span_kept(X, seq_along(tt), orders)
    ties <- c(list(tied_orders(orders, orders[full, , drop = FALSE], response)),
              lapply(seq_len(k), function(t) tied_orders(orders, orders[span_kept(X, which(tt != t), orders, full), , drop = FALSE], response)))
    p <- sapply(seq_len(k + 1), function(j) p_by_definition(s[, j], ties[[j]]))
    out <- c(out, list(p_model = p[1], p_terms = p[-1], ties = sapply(ties, sum))) }
  # Every order that neither fits exactly nor ties gives vegan's statistic.
  # (vegan's own rounding reaches 1e-7 of a pseudo-F of 1e5; that of the ties,
  # whose statistic is the observed one, is what the cases of a nearly exact
  # fit are about.)
  same <- function(ours, vegan, tie) { other <- !fits[-1] & !tie[-1]
    stopifnot(isTRUE(all.equal(ours[-1][other], vegan[other], tolerance = 1e-6))) }
  if (!is.null(vegan_model)) same(s[, 1], attr(vegan_model, "F.perm")[, 1], ties[[1]])
  if (!is.null(vegan_terms)) for (t in seq_len(k)) if (!is.nan(s[1, t + 1]) && isTRUE(vegan_term_df[t] == term_df[t])) same(s[, t + 1], attr(vegan_terms, "F.perm")[, t], ties[[t + 1]])
  out }
factors_of <- function(env) as.data.frame(lapply(env, function(c) if (is.numeric(c)) c else factor(c)))
# A multi-factor PERMANOVA case against the definition; refused if the
# variables fit the samples exactly, the message saying what adonis2 gives.
definition_model_case <- function(name, Y, env) { d <- bray(Y); orders <- all_orders(nrow(Y)); formula_text <- paste(names(env), collapse = " + ")
  e <- factors_of(env); f <- as_formula("d", e); environment(f) <- environment(); a <- suppressWarnings(adonis2(f, e, by = "margin", permutations = orders))
  vegan_df <- term_rows(a, env, list(df = "Df"))$df
  def <- definition_by_orders(Y, env, "permanova", vegan_terms = a, vegan_term_df = vegan_df)
  call <- paste0("adonis2(d ~ ", formula_text, ", by = 'margin', permutations = every order); the definition from every order")
  input <- c(list(distances = rows(d)), variables_input(env))
  if (def$fits) {
    rows_of <- names(env)[names(env) %in% rownames(a)]
    noise <- paste(sprintf("%s F = %.3g, p = %.3g", rows_of, a[rows_of, "F"], a[rows_of, "Pr(>F)"]), collapse = "; ")
    refusal <- paste0("no residual variation: ", formula_text, " fit the distances exactly, so the pseudo-F has nothing below the line (adonis2 divides by rounding error: ", noise, ")")
    case("permanova_model", "violated", name, call, input, stop(refusal))
    return(invisible(NULL)) }
  case("permanova_model", "violated", name, call, input,
       c(model_ref(d, env, TRUE), list(statistic_definition = v(def$terms), df_definition = v(def$term_df), ss_definition = v(def$term_ss),
                                       p_exact_definition = v(def$p_terms), orders_fitting_exactly = def$fitting_exactly, orders_tied = v(def$ties[-1])))) }
# db-RDA or CCA against the definition: vegan's ordination, and the tests of
# the definition unless the model leaves no residual component (vegan's
# anova then declines, and so does STAMP).
definition_ordination_case <- function(method, name, Y, env) { d <- bray(Y); orders <- all_orders(nrow(Y)); formula_text <- paste(names(env), collapse = " + ")
  case(method, "violated", name, paste0("m <- ", if (method == "cca") "cca(Y ~ " else "capscale(d ~ ", formula_text, "); anova(m); anova(m, by = 'margin'), permutations = every order; the definition from every order"),
       c(if (method == "cca") list(counts = rows(Y)) else list(distances = rows(d)), variables_input(env)),
       { e <- factors_of(env); f <- as_formula(if (method == "cca") "Y" else "d", e); environment(f) <- environment()
         m <- suppressWarnings(if (method == "cca") cca(f, e) else capscale(f, e))
         out <- ordination_ref(m, e, TRUE, real = if (method == "cca") m$tot.chi else sum(m$CCA$eig) + sum(m$CA$eig), const = if (method == "cca") NULL else sqrt(m$tot.chi))
         out$no_residual_component <- m$CA$rank == 0
         if (!out$no_residual_component) {
           a <- anova(m, permutations = orders); b <- if (ncol(env) > 1) suppressWarnings(anova(m, by = "margin", permutations = orders))
           def <- definition_by_orders(Y, env, method, vegan_model = a, vegan_terms = b, vegan_term_df = out$term_df)
           out <- c(out, list(statistic_definition = def$model, df_definition = def$df, p_exact_definition = def$p_model, term_statistic_definition = v(def$terms),
                              term_df_definition = v(def$term_df), term_p_exact_definition = v(def$p_terms), orders_fitting_exactly = def$fitting_exactly, orders_tied = def$ties[1], term_orders_tied = v(def$ties[-1]))) }
         out }) }
Y2 <- T8[c(1, 1, 1, 1, 5, 5, 5, 5), ]
# (Soil is not orthogonal to the profiles here; see "a partner that explains
# nothing" below.)
env2 <- data.frame(Group = G8, pH = c(4.9, 5.6, 5.4, 6.3, 6.1, 7.2, 7.0, 6.6), Soil = c("p", "p", "p", "q", "p", "q", "q", "q"), stringsAsFactors = FALSE)
# About 2% (or 5%) of each count, by a fixed pattern (which leaves the
# random numbers of the script alone). (Given Group and Soil, 2% leaves a
# residual axis whose eigenvalue, below sqrt(.Machine$double.eps), vegan's
# capscale drops as zero, putting its pseudo-F 1.5e-4 off for 2303 orders;
# with 5% the smallest is 1.7e-8, which it keeps.)
nearly <- function(Y, by) signif(Y * exp(by * sin(outer(seq_len(nrow(Y)), seq_len(ncol(Y)), function(i, j) 7 * i + 3 * j))), 12)
Y4 <- T8[c(1, 1, 2, 2, 5, 5, 6, 6), ]
env4 <- data.frame(Soil = rep(c("p", "q"), 4), pH = c(4.9, 5.6, 5.4, 6.3, 6.1, 7.2, 7.0, 6.6), stringsAsFactors = FALSE)
DEF <- list(violated_exact_fit_given_a_number = list(Y2, env2[c("Group", "pH")]), violated_exact_fit_given_a_category = list(Y2, env2[c("Group", "Soil")]),
            violated_orders_that_fit_exactly = list(Y2, env2[c("Soil", "pH")]),
            violated_nearly_exact_fit_one_grouping = list(nearly(Y2, 0.02), env2["Group"]), violated_nearly_exact_fit_given_a_category = list(nearly(Y2, 0.05), env2[c("Group", "Soil")]),
            violated_partner_explains_nothing = list(Y4, env4))
for (name in names(DEF)) { Y <- DEF[[name]][[1]]; env <- DEF[[name]][[2]]
  definition_model_case(name, Y, env)
  for (method in c("db_rda", "cca")) definition_ordination_case(method, name, Y, env) }

# ---------------------------------------------------------------- rarefaction
# The number of features expected in a random subsample of a sample.
# rarefy works through differences of log-factorials (lchoose), which lose
# digits in large samples, so the expectation is also given from its
# definition (Hurlbert 1971) as a product: a feature of `count` sequences is
# missed by `depth` of N with probability C(N - count, depth) / C(N, depth) =
# prod((N - depth - j) / (N - j)) over j = 0 .. count - 1, which is the same
# with count and depth exchanged.
hurlbert <- function(x, depth) { N <- sum(x); depth <- min(depth, N); x <- x[x > 0]
  sum(sapply(x, function(count) { few <- min(count, depth); many <- max(count, depth)
    1 - if (few == 0) 1 else if (N - many < few) 0 else prod((N - many - seq_len(few) + 1) / (N - seq_len(few) + 1)) })) }
RF <- list(
  ordinary = list("ordinary", c(120, 64, 33, 20, 9, 5, 3, 2, 1, 1, 1), c(1, 2, 5, 10, 50, 100, 200, 258, 259)),
  ordinary_deep = list("ordinary", c(15230, 8421, 3310, 977, 412, 55, 13, 2, 1, 1), c(1, 10, 100, 1000, 10000, 20000, 28000, 28421)),
  too_few_one_feature = list("too_few", c(40), c(1, 2, 39, 40)), too_few_one_sequence = list("too_few", c(1), c(1)),
  too_few_two_sequences = list("too_few", c(1, 1), c(1, 2)), too_few_no_depth = list("too_few", c(5, 3, 1, 1), c(0, 1)),
  violated_only_singletons = list("violated", rep(1, 30), c(1, 7, 15, 29, 30)), violated_empty_features = list("violated", c(0, 12, 0, 0, 5, 1, 0), c(1, 4, 9, 17, 18)),
  violated_beyond_the_sample = list("violated", c(5, 3, 1, 1), c(5, 10, 11, 20, 1000)), violated_even = list("violated", rep(200, 50), c(1, 50, 500, 5000, 9999)),
  outlier_dominant = list("outlier", c(5000000, 3, 2, 1, 1, 1, 1), c(1, 100, 10000, 1000000, 5000008)), outlier_two_dominant = list("outlier", c(900000, 850000, 12, 5, 1, 1), c(2, 65, 66, 5000, 800000)))
for (name in names(RF)) { w <- RF[[name]]
  case("expected_richness", w[[1]], name, "rarefy(x, sample = depths); sum(1 - prod((N - depth - j) / (N - j), j = 0 .. count - 1)); rarefy(x, depth, se = TRUE)", list(counts = v(w[[2]]), depths = v(w[[3]])),
       list(richness = v(suppressWarnings(rarefy(w[[2]], w[[3]]))), richness_definition = v(sapply(w[[3]], function(depth) hurlbert(w[[2]], depth))),
            # The standard error of that number (Heck et al. 1975); nothing is
            # uncertain when no sequence or every sequence is drawn.
            richness_se = v(sapply(w[[3]], function(depth) if (depth <= 0 || depth >= sum(w[[2]])) 0 else suppressWarnings(rarefy(w[[2]], depth, se = TRUE))[2, 1]))))
}
# Features expected in k of the samples (every choice of k), and the Chao2
# estimate of how many there are. vegan's specpool uses the classic form of
# Chao2 when a feature is found in exactly two samples and the bias-corrected
# form otherwise; both are given from their definitions (Chao 1987; the
# bias-corrected form of the EstimateS guide, Colwell 2013), with Q1 and Q2
# the features found in exactly one and two samples.
I5 <- rbind(c(1,1,1,0,0,0,1,0), c(1,0,1,1,0,0,0,0), c(1,0,0,1,1,0,0,1), c(1,1,0,0,0,0,0,0), c(1,0,0,0,0,1,0,0))
AC <- list(
  ordinary = list("ordinary", I5), ordinary_twelve_samples = list("ordinary", (T12 > 0) + 0), ordinary_gradient = list("ordinary", (T20 > 1) + 0),
  too_few_one_sample = list("too_few", I5[1, , drop = FALSE]), too_few_two_samples = list("too_few", I5[1:2, ]), too_few_three_samples = list("too_few", I5[1:3, ]),
  violated_identical_samples = list("violated", I5[rep(1, 4), ]), violated_nothing_shared = list("violated", diag(5)), violated_feature_never_found = list("violated", cbind(I5[, 1:5], 0)),
  violated_no_doubletons = list("violated", rbind(c(1,1,0,0), c(1,0,1,0), c(1,0,0,1))), violated_every_feature_everywhere = list("violated", matrix(1, 4, 6)),
  outlier_rich_sample = list("outlier", rbind(I5, 1, cbind(I5[1:2, ] * 0))[1:6, ]), outlier_rich_sample_many_unique = list("outlier", cbind(rbind(I5, 0), rbind(matrix(0, 5, 30), 1))))
for (name in names(AC)) { w <- AC[[name]]; m <- w[[2]]
  case("accumulation", w[[1]], name, "specaccum(presence, method = 'exact')$richness", list(presence = rows(m)),
       { if (nrow(m) < 2) stop("no actual accumulation since only one site provided"); list(richness = v(suppressWarnings(specaccum(m, method = "exact"))$richness)) })
  case("chao2", w[[1]], name, "specpool(presence)$chao; S + (N - 1) / N * Q1 * (Q1 - 1) / (2 * (Q2 + 1)); S + (N - 1) / N * Q1^2 / (2 * Q2)", list(presence = rows(m)),
       { f <- colSums(m); S <- sum(f > 0); Q1 <- sum(f == 1); Q2 <- sum(f == 2); N <- nrow(m)
         list(vegan = suppressWarnings(specpool(m))$chao, bias_corrected = S + (N - 1) / N * Q1 * (Q1 - 1) / (2 * (Q2 + 1)),
              classic = if (Q2 > 0) S + (N - 1) / N * Q1^2 / (2 * Q2) else NA_real_, observed = S, q1 = Q1, q2 = Q2) }) }
# Rarefying draws sequences at random without replacement, so each draw is
# compared in distribution: the count of each feature is hypergeometric
# (mean and variance below, from R), and the number of features found has
# the mean and standard error of rarefy(se = TRUE).
SS <- list(
  ordinary = list("ordinary", c(120, 64, 33, 20, 9, 5, 3, 2, 1, 1, 1), 60), ordinary_most_of_the_sample = list("ordinary", c(120, 64, 33, 20, 9, 5, 3, 2, 1, 1, 1), 200),
  too_few_one_sequence = list("too_few", c(40, 25, 3, 1), 1), too_few_all_but_one = list("too_few", c(40, 25, 3, 1), 68), too_few_one_feature = list("too_few", c(40), 7),
  violated_empty_features = list("violated", c(0, 12, 0, 0, 5, 1, 0), 6), violated_only_singletons = list("violated", rep(1, 30), 11), violated_whole_sample = list("violated", c(5, 3, 1, 1), 10),
  violated_beyond_the_sample = list("violated", c(5, 3, 1, 1), 50),
  outlier_dominant = list("outlier", c(50000, 3, 2, 1, 1, 1, 1), 500), outlier_two_dominant = list("outlier", c(9000, 8500, 12, 5, 1, 1), 100))
for (name in names(SS)) { w <- SS[[name]]; x <- w[[2]]; N <- sum(x); depth <- min(w[[3]], N)
  case("subsample", w[[1]], name, "depth * x / N; depth * (x / N) * (1 - x / N) * (N - depth) / (N - 1); rarefy(x, depth, se = TRUE)", list(counts = v(x), depth = w[[3]]),
       { r <- if (depth < N) suppressWarnings(rarefy(x, depth, se = TRUE)) else matrix(c(sum(x > 0), 0), 2)
         list(mean = v(depth * x / N), variance = v(if (N > 1) depth * (x / N) * (1 - x / N) * (N - depth) / (N - 1) else 0 * x), richness = r[1, 1], richness_se = r[2, 1]) }) }

# ------------------------------------------------- a real data set: glaciers
# The 158 glacier-fed stream samples of examples/GlacierFedStreams, as
# families (the table of cases_glacier.R: unclassified sequences count in
# the total of a sample but are not a feature). The Rust test builds the
# same table with STAMP's own reader and runs the whole chain on it. The
# values are coverage, not counts, so Chao1 does not apply. Distances are
# given as R's `dist` holds them: the pairs (1,2), (1,3), ..., (2,3), ...
# p-values are from random permutations on both sides ("..._n" of them).
local({
  dir <- "../../examples/GlacierFedStreams/"
  spf <- read.delim(paste0(dir, "glacier_streams.spf.gz"), check.names = FALSE, quote = "", stringsAsFactors = FALSE)
  meta <- read.delim(paste0(dir, "glacier_streams.metadata.tsv"), check.names = FALSE, quote = "", stringsAsFactors = FALSE)
  all_counts <- as.matrix(spf[, 8:ncol(spf)]); key <- apply(spf[, c("Domain", "Phylum", "Class", "Order", "Family")], 1, paste, collapse = "|")
  fam <- rowsum(all_counts, key, reorder = FALSE); totals <- colSums(all_counts)
  fam <- fam[!grepl("unclassified", sub(".*\\|", "", rownames(fam)), ignore.case = TRUE), ]
  x <- t(fam); p <- x / totals; samples <- rownames(x); n <- length(samples)
  meta <- meta[match(samples, meta[[1]]), ]; stopifnot(all(meta[[1]] == samples))
  cat(ncol(x), "families,", n, "samples\n")
  # Alpha diversity is of the whole sample: what is in no family is one
  # more category (STAMP: CommunityTable::alpha_abundances).
  rest <- totals - rowSums(x)
  whole <- function(i) c(x[i, ], if (rest[i] > 1e-9 * totals[i]) rest[i])
  case("glacier_alpha", "dataset", "families", "for each sample s (its families and, as one more category, what is in none): specnumber(s); diversity(s, 'shannon'); diversity(s, 'simpson')",
       list(samples = I(samples)),
       list(observed = v(sapply(1:n, function(i) specnumber(whole(i)))), shannon = v(sapply(1:n, function(i) diversity(whole(i), "shannon"))),
            simpson = v(sapply(1:n, function(i) diversity(whole(i), "simpson")))))
  d <- vegdist(p, "bray")
  case("glacier_distances", "dataset", "families", "p <- x / totals; vegdist(p, 'bray'); vegdist(x, 'jaccard', binary = TRUE); vegdist(x, 'bray', binary = TRUE); dist(p)", list(samples = I(samples)),
       list(bray_curtis = v(d), jaccard = v(vegdist(x, "jaccard", binary = TRUE)), sorensen = v(vegdist(x, "bray", binary = TRUE)), euclidean = v(dist(p))))
  case("glacier_pcoa", "dataset", "bray_curtis", "cmdscale(d, k = 3, eig = TRUE): $eig / sum(positive $eig), $points", list(samples = I(samples)),
       { cm <- cmdscale(d, k = 3, eig = TRUE); positive <- sum(pmax(cm$eig, 0)); keep <- cm$eig > 1e-12 * positive
         list(axes = sum(keep), fractions = v(cm$eig[keep] / positive), fractions_all = v(cm$eig[keep] / sum(cm$eig)), points = rows(cm$points)) })
  NP <- 9999; NR <- 999
  groups_ref <- function(d, g, blocks = NULL, np = NP, nr = NR) { g <- factor(g); data <- data.frame(g = g); set.seed(21)
    ctrl <- function(k) if (is.null(blocks)) how(nperm = k) else how(nperm = k, blocks = factor(blocks))
    a <- adonis2(d ~ g, data, permutations = ctrl(np)); an <- anosim(d, g, permutations = ctrl(np))
    bd <- betadisper(d, g, type = "centroid"); f <- anova(bd)$`F value`[1]
    labels <- random_groupings(g, if (is.null(blocks)) rep(1, length(g)) else blocks, nr); stats <- apply(labels, 1, function(lab) disp_f(d, lab))
    list(permanova = a$F[1], permanova_r2 = a$R2[1], permanova_p = a$`Pr(>F)`[1], anosim = an$statistic, anosim_p = an$signif,
         permdisp = f, permdisp_positive_axes = disp_f(positive_axes(d), g), permdisp_p = (sum(stats >= f - EPS) + 1) / (nr + 1),
         permdisp_p_vegan_residuals = if (is.null(blocks)) permutest(bd, permutations = np)$tab$`Pr(>F)`[1] else NA_real_) }
  range <- factor(meta$Mountain_range)
  case("glacier_groups", "dataset", "mountain_range", "adonis2(d ~ Mountain_range, permutations = 9999); anosim(d, Mountain_range, permutations = 9999); anova(betadisper(d, Mountain_range, type = 'centroid')), p from 999 random groupings",
       list(samples = I(samples), groups = zero_based(range)), c(groups_ref(d, range), list(permutations = NP, groupings = NR)))
  case("glacier_pairwise", "dataset", "mountain_range", "each two mountain ranges: adonis2, anosim (999 permutations), anova(betadisper) (199 random groupings); p.adjust(p, 'holm')",
       list(samples = I(samples), groups = zero_based(range)),
       { pairs <- t(combn(nlevels(range), 2))
         res <- lapply(seq_len(nrow(pairs)), function(k) { keep <- which(as.integer(range) %in% pairs[k, ]); groups_ref(sub_dist(d, keep), droplevels(range[keep]), np = 999, nr = 199) })
         f <- function(name) v(sapply(res, function(r) r[[name]])); h <- function(name) v(p.adjust(sapply(res, function(r) r[[name]]), "holm"))
         list(first = v(pairs[, 1] - 1), second = v(pairs[, 2] - 1), permanova = f("permanova"), permanova_p = f("permanova_p"), permanova_p_holm = h("permanova_p"),
              anosim = f("anosim"), anosim_p = f("anosim_p"), anosim_p_holm = h("anosim_p"),
              permdisp = f("permdisp"), permdisp_positive_axes = f("permdisp_positive_axes"), permdisp_p = f("permdisp_p"), permdisp_p_holm = h("permdisp_p"),
              permutations = 999, groupings = 199) })
  # The two reaches of the glaciers sampled at both: samples change reach
  # only within their glacier.
  ups <- table(meta$Glacier[meta$Reach == "Upstream"]); downs <- table(meta$Glacier[meta$Reach == "Downstream"])
  both <- sort(intersect(names(ups)[ups == 1], names(downs)[downs == 1])); keep <- which(meta$Glacier %in% both); cat(length(both), "pairs\n")
  case("glacier_paired", "dataset", "reach_by_glacier", "adonis2(d ~ Reach, permutations = how(blocks = Glacier, nperm = 9999)); anosim likewise; anova(betadisper(d, Reach, type = 'centroid')), p from 999 random groupings within glaciers",
       list(samples = I(samples[keep]), groups = zero_based(meta$Reach[keep]), blocks = zero_based(meta$Glacier[keep])),
       c(groups_ref(sub_dist(d, keep), meta$Reach[keep], meta$Glacier[keep]), list(permutations = NP, groupings = NR, pairs = length(both))))
  ph <- suppressWarnings(as.numeric(meta$pH)); has <- which(!is.na(ph) & !is.na(suppressWarnings(as.numeric(meta$Water_temp_C)))); cat(length(has), "samples with pH\n")
  case("glacier_mantel", "dataset", "ph", "mantel(d, dist(pH), method = 'pearson' | 'spearman', permutations = 9999); two-sided p from $perm",
       list(samples = I(samples[has]), values = v(ph[has])),
       { out <- list(permutations = NP)
         for (method in c("pearson", "spearman")) { set.seed(22); m <- mantel(sub_dist(d, has), dist(ph[has]), method = method, permutations = NP)
           out[[method]] <- m$statistic; out[[paste0(method, "_p_one_sided")]] <- m$signif
           out[[paste0(method, "_p")]] <- (sum(abs(m$perm) >= abs(m$statistic) - EPS) + 1) / (NP + 1) }
         out })
  env <- data.frame(Mountain_range = meta$Mountain_range[has], Water_temp_C = as.numeric(meta$Water_temp_C[has]), pH = ph[has], stringsAsFactors = FALSE)
  dh <- sub_dist(d, has)
  case("glacier_model", "dataset", "range_temperature_ph", "adonis2(d ~ Mountain_range + Water_temp_C + pH, by = 'margin', permutations = 999); m <- capscale(d ~ ...); anova(m); anova(m, by = 'margin'), 999 permutations",
       c(list(samples = I(samples[has])), variables_input(env)),
       { e <- as.data.frame(lapply(env, function(c) if (is.numeric(c)) c else factor(c))); set.seed(23)
         a <- adonis2(dh ~ Mountain_range + Water_temp_C + pH, e, by = "margin", permutations = NR)
         m <- capscale(dh ~ Mountain_range + Water_temp_C + pH, e); real <- sum(m$CCA$eig) + sum(m$CA$eig); eig <- c(m$CCA$eig, m$CA$eig)
         o <- anova(m, permutations = NR); b <- anova(m, by = "margin", permutations = NR); rank <- length(m$CCA$eig)
         explained <- sum(m$CCA$eig) / real
         c(term_rows(a, env, list(df = "Df", ss = "SumOfSqs", r2 = "R2", statistic = "F", p = "Pr(>F)")),
           list(residual_df = a["Residual", "Df"], residual_ss = a["Residual", "SumOfSqs"], total_ss = a["Total", "SumOfSqs"], permutations = NR,
                dbrda_rank = rank, dbrda_explained = explained, dbrda_adjusted = 1 - (1 - explained) * (nrow(e) - 1) / (nrow(e) - rank - 1),
                dbrda_fractions = v(eig[1:AXES] / real), dbrda_sites = rows(scores(m, display = "sites", scaling = "sites", choices = 1:AXES, const = sqrt(m$tot.chi))),
                dbrda_statistic = o$F[1], dbrda_df = o$Df[1], dbrda_p = o$`Pr(>F)`[1],
                dbrda_term_df = term_rows(b, env, list(x = "Df"))$x, dbrda_term_statistic = term_rows(b, env, list(x = "F"))$x, dbrda_term_p = term_rows(b, env, list(x = "Pr(>F)"))$x)) })
})

write_cases("values/community.json", "tests/reference/cases_community.R", c("vegan", "permute", "MASS"))
