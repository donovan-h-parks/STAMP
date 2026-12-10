# Reference values for the tests of features (two samples, two groups,
# multiple groups, post-hoc tests, correlation, corrections, confidence
# intervals, effect sizes, distribution functions), from R.
#
#   cd tests/reference && pixi run Rscript cases_features.R
#
# writes values/features.json, which crates/stamp-core/tests/reference_features.rs
# compares STAMP with. Every method has data of four kinds: ordinary data,
# too few samples, data that break the method's assumptions, and data with
# extreme outliers.
source("common.R")
suppressMessages({library(DescTools); library(PMCMRplus); library(dunn.test); library(rstatix)
  library(exactRankTests); library(binom); library(ppcor)})
num <- function(x) as.numeric(unname(x))

# ---------------------------------------------------------------- two groups
# Proportions (%) of one feature in the samples of two groups.
set.seed(20261130)
G <- list()
G$ordinary_normal <- list("ordinary", round(rnorm(12, 5, 1.2), 4), round(rnorm(10, 6.5, 1.4), 4))
G$ordinary_unequal_spread <- list("ordinary", round(rnorm(9, 2, 0.3), 4), round(rnorm(15, 3, 1.8), 4))
G$ordinary_small_exact <- list("ordinary", c(1.83, 0.5, 1.62, 2.48, 1.68, 1.88, 1.55, 3.06), c(0.878, 0.647, 0.598, 2.05, 1.06, 1.29, 1.06))
G$too_few_one_and_five <- list("too_few", c(4.2), c(3.1, 5.6, 4.4, 6.0, 5.2))
G$too_few_two_and_two <- list("too_few", c(4.2, 5.1), c(6.3, 7.9))
G$too_few_three_and_two <- list("too_few", c(4.2, 5.1, 3.3), c(6.3, 7.9))
G$too_few_one_and_one <- list("too_few", c(4.2), c(6.3))
G$too_few_empty_group <- list("too_few", numeric(0), c(3.1, 5.6, 4.4))
G$violated_zero_inflated <- list("violated", c(0, 0, 0, 0, 0.02, 0, 0.51, 0, 0, 1.9, 0, 0), c(0, 0.3, 0, 0.8, 2.2, 0, 0.04, 6.1, 0, 0.9))
G$violated_many_ties <- list("violated", c(1, 1, 2, 2, 2, 3, 3, 4), c(2, 2, 3, 3, 3, 4, 4, 4, 5))
G$violated_lognormal <- list("violated", round(exp(rnorm(11, 0, 1.5)), 4), round(exp(rnorm(13, 1, 1.5)), 4))
G$violated_constant_group <- list("violated", c(2.5, 2.5, 2.5, 2.5, 2.5), c(1.1, 3.2, 2.7, 4.0, 2.2, 3.6))
G$violated_both_constant_differ <- list("violated", c(2.5, 2.5, 2.5, 2.5), c(4, 4, 4, 4, 4))
G$violated_both_constant_same <- list("violated", c(2.5, 2.5, 2.5, 2.5), c(2.5, 2.5, 2.5, 2.5, 2.5))
G$violated_all_zero <- list("violated", c(0, 0, 0, 0), c(0, 0, 0, 0, 0))
G$outlier_one <- list("outlier", c(G$ordinary_normal[[2]][-1], 480), G$ordinary_normal[[3]])
G$outlier_both_groups <- list("outlier", c(G$ordinary_normal[[2]][-1], 480), c(G$ordinary_normal[[3]][-1], 0.0001, 950))
G$outlier_tiny_scale <- list("outlier", c(1e-7, 2e-7, 1.5e-7, 3e-7, 2.2e-7, 9e-3), c(4e-7, 5e-7, 3.5e-7, 6e-7, 4.1e-7, 5.2e-7))

tt <- function(a, b, ve, paired = FALSE) {
  one <- function(level) num(t.test(a, b, var.equal = ve, paired = paired, conf.level = level)$conf.int)
  r <- t.test(a, b, var.equal = ve, paired = paired)
  list(statistic = num(r$statistic), df = num(r$parameter), p_two_sided = r$p.value,
       p_greater = t.test(a, b, var.equal = ve, paired = paired, alternative = "greater")$p.value,
       p_less = t.test(a, b, var.equal = ve, paired = paired, alternative = "less")$p.value,
       difference = mean(a) - mean(b), ci90 = v(one(0.90)), ci95 = v(one(0.95)), ci99 = v(one(0.99)))
}
# wilcox.test in each of its forms; a form R cannot compute is "NA".
wil <- function(a, b, paired = FALSE) {
  f <- function(...) tryCatch(suppressWarnings(wilcox.test(a, b, paired = paired, ...)$p.value), error = function(e) NA_real_)
  ex <- function(alt) tryCatch(wilcox.exact(a, b, paired = paired, exact = TRUE, alternative = alt)$p.value, error = function(e) NA_real_)
  ties <- if (paired) { d <- a - b; any(d == 0) || anyDuplicated(abs(d[d != 0])) > 0 } else anyDuplicated(c(a, b)) > 0
  list(has_ties_or_zeros = ties,
       # R's own choice: exact below 50 values without ties, otherwise the
       # normal approximation with a continuity correction.
       p_default = f(), p_default_greater = f(alternative = "greater"),
       # The normal approximation with correction for continuity and ties.
       p_normal = f(exact = FALSE, correct = TRUE), p_normal_greater = f(exact = FALSE, correct = TRUE, alternative = "greater"),
       p_normal_less = f(exact = FALSE, correct = TRUE, alternative = "less"),
       # The normal approximation without the continuity correction.
       p_normal_uncorrected = f(exact = FALSE, correct = FALSE), p_normal_uncorrected_greater = f(exact = FALSE, correct = FALSE, alternative = "greater"),
       # The exact permutation distribution, which with ties is that of the
       # tied ranks (exactRankTests::wilcox.exact; Streitberg and Roehmel).
       p_exact = ex("two.sided"), p_exact_greater = ex("greater"), p_exact_less = ex("less"))
}
for (name in names(G)) { g <- G[[name]]; a <- g[[2]]; b <- g[[3]]; input <- list(group1 = v(a), group2 = v(b))
  case("t_test_equal_variance", g[[1]], name, "t.test(group1, group2, var.equal = TRUE, conf.level = c(0.90, 0.95, 0.99))", input, tt(a, b, TRUE))
  case("welch_t_test", g[[1]], name, "t.test(group1, group2, conf.level = c(0.90, 0.95, 0.99))", input, tt(a, b, FALSE))
  case("mann_whitney", g[[1]], name, "wilcox.test(group1, group2), wilcox.test(..., exact = FALSE, correct = TRUE), exactRankTests::wilcox.exact(..., exact = TRUE)", input,
       { if (length(a) == 0 || length(b) == 0) stop("not enough observations"); wil(a, b) })
  case("group_effect_sizes", g[[1]], name, "mean(group1) - mean(group2); mean(group1) / mean(group2)", input,
       { if (length(a) == 0 || length(b) == 0) stop("not enough observations"); list(difference = mean(a) - mean(b), ratio = mean(a) / mean(b)) })
}

# ------------------------------------------------------------ paired samples
# The same subjects in both groups: element i of each group is one subject.
P <- list()
base <- round(rnorm(14, 5, 1.5), 4)
P$ordinary <- list("ordinary", base, round(base + rnorm(14, 0.6, 0.8), 4))
P$ordinary_large_shift <- list("ordinary", base, round(base * 1.4 + rnorm(14, 0, 0.3), 4))
many <- round(rnorm(60, 5, 1.5), 4)
P$ordinary_sixty_pairs <- list("ordinary", many, round(many + rnorm(60, 0.3, 1.0), 4))
P$too_few_one_pair <- list("too_few", c(4.2), c(5.0))
P$too_few_two_pairs <- list("too_few", c(4.2, 5.1), c(5.0, 6.4))
P$too_few_three_pairs <- list("too_few", c(4.2, 5.1, 3.9), c(5.0, 6.4, 3.7))
P$too_few_five_pairs <- list("too_few", c(4.2, 5.1, 3.9, 6.0, 2.8), c(5.0, 6.4, 3.7, 6.9, 3.5))
P$violated_zero_differences <- list("violated", c(1, 2, 3, 4, 5, 6, 7, 8, 9, 10), c(1, 2, 3, 5, 5.5, 8, 6, 9.5, 12, 10))
P$violated_tied_differences <- list("violated", c(1, 2, 3, 4, 5, 6, 7, 8, 9), c(2, 3, 4, 3, 7, 8, 5, 11, 12))
P$violated_constant_difference <- list("violated", c(1, 2, 3, 4, 5, 6), c(2, 3, 4, 5, 6, 7))
P$violated_no_difference <- list("violated", c(1, 2, 3, 4, 5, 6), c(1, 2, 3, 4, 5, 6))
P$violated_zero_inflated <- list("violated", c(0, 0, 0, 0.4, 0, 1.2, 0, 0, 0.05, 0, 2.2, 0), c(0, 0.3, 0, 0.9, 0, 0.6, 0, 1.4, 0.5, 0, 6.3, 0))
P$outlier_one_pair <- list("outlier", c(base[-1], 3.1), c(P$ordinary[[3]][-1], 740))
P$outlier_one_subject <- list("outlier", c(base[-1], 900), c(P$ordinary[[3]][-1], 905))
for (name in names(P)) { g <- P[[name]]; a <- g[[2]]; b <- g[[3]]; input <- list(group1 = v(a), group2 = v(b))
  case("paired_t_test", g[[1]], name, "t.test(group1, group2, paired = TRUE, conf.level = c(0.90, 0.95, 0.99))", input, tt(a, b, FALSE, paired = TRUE))
  case("wilcoxon_signed_rank", g[[1]], name, "wilcox.test(group1, group2, paired = TRUE), wilcox.test(..., exact = FALSE, correct = TRUE), exactRankTests::wilcox.exact(..., paired = TRUE, exact = TRUE)", input,
       c(wil(a, b, paired = TRUE), list(pairs_that_differ = sum(a != b))))
}

# ----------------------------------------------- presence and absence, groups
# How many samples of each group hold the feature.
PR <- list(ordinary = list("ordinary", c(8, 10, 3, 12)), ordinary_balanced = list("ordinary", c(14, 30, 9, 28)),
  too_few_one_each = list("too_few", c(1, 1, 0, 1)), too_few_two_each = list("too_few", c(2, 2, 0, 2)), too_few_empty_group = list("too_few", c(0, 0, 3, 5)),
  violated_present_everywhere = list("violated", c(6, 6, 9, 9)), violated_present_nowhere = list("violated", c(0, 6, 0, 9)), violated_one_sample = list("violated", c(1, 20, 0, 25)),
  outlier_lopsided = list("outlier", c(3, 4, 2, 4000)), outlier_large = list("outlier", c(900, 1000, 100, 1200)))
for (name in names(PR)) { g <- PR[[name]]; x <- g[[2]]
  m <- matrix(c(x[1], x[2] - x[1], x[3], x[4] - x[3]), 2)
  case("fisher_presence", g[[1]], name, "fisher.test(matrix(c(present1, total1 - present1, present2, total2 - present2), 2))",
       list(present1 = x[1], total1 = x[2], present2 = x[3], total2 = x[4]),
       { if (x[2] == 0 || x[4] == 0) stop("a group has no samples")
         list(p_two_sided = fisher.test(m)$p.value, p_greater = fisher.test(m, alternative = "greater")$p.value, p_less = fisher.test(m, alternative = "less")$p.value) })
}
# McNemar's exact test: of the pairs in which only one sample holds the
# feature, how many are of the first group (binom.test).
MC <- list(ordinary = list("ordinary", c(2, 7)), ordinary_balanced = list("ordinary", c(11, 9)), too_few_one_pair = list("too_few", c(1, 0)), too_few_two_pairs = list("too_few", c(1, 1)),
  violated_no_discordant = list("violated", c(0, 0)), violated_all_one_way = list("violated", c(0, 5)), outlier_lopsided = list("outlier", c(1, 300)), outlier_large = list("outlier", c(4800, 5200)))
for (name in names(MC)) { g <- MC[[name]]; x <- g[[2]]
  case("mcnemar_exact", g[[1]], name, "binom.test(first_only, first_only + second_only, 0.5)", list(first_only = x[1], second_only = x[2]),
       list(p_two_sided = binom.test(x[1], sum(x), 0.5)$p.value, p_greater = binom.test(x[1], sum(x), 0.5, alternative = "greater")$p.value, p_less = binom.test(x[1], sum(x), 0.5, alternative = "less")$p.value))
}

# ------------------------------------------------------------ multiple groups
M <- list()
M$ordinary_four_groups <- list("ordinary", list(round(rnorm(8, 5, 1), 4), round(rnorm(10, 6, 1.2), 4), round(rnorm(7, 5.5, 0.9), 4), round(rnorm(9, 7.5, 1.1), 4)))
M$ordinary_three_unequal_spread <- list("ordinary", list(round(rnorm(6, 2, 0.2), 4), round(rnorm(12, 2.6, 1.5), 4), round(rnorm(9, 3.5, 0.7), 4)))
M$ordinary_no_difference <- list("ordinary", list(round(rnorm(8, 5, 1), 4), round(rnorm(8, 5, 1), 4), round(rnorm(8, 5, 1), 4)))
M$too_few_single_sample_group <- list("too_few", list(c(4.2), c(3.1, 5.6, 4.4, 6.0), c(7.1, 6.6, 8.0)))
M$too_few_pairs <- list("too_few", list(c(4.2, 5.1), c(6.3, 7.9), c(1.2, 2.0)))
M$too_few_all_single <- list("too_few", list(c(4.2), c(6.3), c(1.2)))
M$too_few_two_groups <- list("too_few", list(c(4.2, 5.1, 3.3, 4.8), c(6.3, 7.9, 6.1)))
M$too_few_empty_group <- list("too_few", list(numeric(0), c(3.1, 5.6, 4.4, 6.0), c(7.1, 6.6, 8.0)))
M$violated_zero_inflated <- list("violated", list(c(0, 0, 0, 0.5, 1.2, 0), c(0.1, 0.3, 0.2, 0.4, 0), c(2.5, 0, 4.1, 0.7, 0, 3.3, 1.9)))
M$violated_many_ties <- list("violated", list(c(1, 1, 2, 2, 3), c(2, 2, 3, 3, 4, 4), c(3, 3, 4, 4, 5, 5, 5)))
M$violated_lognormal <- list("violated", list(round(exp(rnorm(8, 0, 1.5)), 4), round(exp(rnorm(9, 1, 1.5)), 4), round(exp(rnorm(7, 2, 1.5)), 4)))
M$violated_constant_group <- list("violated", list(c(2.5, 2.5, 2.5, 2.5), c(1.1, 3.2, 2.7, 4.0, 2.2), c(5.5, 4.1, 6.3, 5.0)))
M$violated_every_group_constant <- list("violated", list(c(2.5, 2.5, 2.5), c(4, 4, 4, 4), c(1, 1, 1)))
M$violated_all_equal <- list("violated", list(c(2.5, 2.5, 2.5), c(2.5, 2.5, 2.5, 2.5), c(2.5, 2.5, 2.5)))
o <- M$ordinary_four_groups[[2]]
M$outlier_one <- list("outlier", list(c(o[[1]][-1], 610), o[[2]], o[[3]], o[[4]]))
M$outlier_two_groups <- list("outlier", list(c(o[[1]][-1], 610), o[[2]], c(o[[3]][-1], 0.0002, 1300), o[[4]]))
flat <- function(gs) list(y = unlist(gs), g = factor(rep(seq_along(gs), lengths(gs)), levels = seq_along(gs)))
for (name in names(M)) { g <- M[[name]]; gs <- g[[2]]; d <- flat(gs); y <- d$y; f <- d$g
  input <- list(groups = lapply(gs, v))
  case("anova", g[[1]], name, "oneway.test(y ~ g, var.equal = TRUE); DescTools::EtaSq(aov(y ~ g))", input,
       { r <- oneway.test(y ~ f, var.equal = TRUE); list(statistic = num(r$statistic), p = r$p.value, eta_squared = num(EtaSq(aov(y ~ f))[1])) })
  case("welch_anova", g[[1]], name, "oneway.test(y ~ g, var.equal = FALSE)", input,
       { r <- oneway.test(y ~ f, var.equal = FALSE); list(statistic = num(r$statistic), p = r$p.value) })
  case("kruskal_wallis", g[[1]], name, "kruskal.test(y, g); rstatix::kruskal_effsize(data, y ~ g) for eta-squared from H", input,
       { r <- kruskal.test(y, droplevels(f))
         list(statistic = num(r$statistic), p = r$p.value,
              eta_squared_h = tryCatch(num(kruskal_effsize(data.frame(y = y, g = droplevels(f)), y ~ g)$effsize), error = function(e) NA_real_)) })
  case("brown_forsythe", g[[1]], name, "DescTools::LeveneTest(y, g, center = median)", input,
       { r <- LeveneTest(y, f, center = median); list(statistic = r[1, 2], p = r[1, 3]) })
  # Post-hoc tests: one row per pair of groups, pairs in the order 1-2, 1-3, 2-3, ...
  pairs <- t(combn(length(gs), 2)); input_ph <- c(input, list(pairs = lapply(seq_len(nrow(pairs)), function(k) v(pairs[k, ]))))
  case("tukey_kramer", g[[1]], name, "TukeyHSD(aov(y ~ g), conf.level = c(0.90, 0.95, 0.99)); differences are group j minus group i", input_ph,
       { a <- aov(y ~ f); tk <- function(l) TukeyHSD(a, conf.level = l)$f; t95 <- tk(0.95)
         list(difference_j_minus_i = v(t95[, 1]), p = v(t95[, 4]), ci90 = lapply(seq_len(nrow(t95)), function(k) v(tk(0.90)[k, 2:3])),
              ci95 = lapply(seq_len(nrow(t95)), function(k) v(t95[k, 2:3])), ci99 = lapply(seq_len(nrow(t95)), function(k) v(tk(0.99)[k, 2:3]))) })
  case("scheffe", g[[1]], name, "DescTools::ScheffeTest(aov(y ~ g), conf.level = c(0.90, 0.95, 0.99)); differences are group j minus group i", input_ph,
       { a <- aov(y ~ f); sc <- function(l) ScheffeTest(a, conf.level = l)$f; s95 <- sc(0.95)
         list(difference_j_minus_i = v(s95[, 1]), p = v(s95[, 4]), ci90 = lapply(seq_len(nrow(s95)), function(k) v(sc(0.90)[k, 2:3])),
              ci95 = lapply(seq_len(nrow(s95)), function(k) v(s95[k, 2:3])), ci99 = lapply(seq_len(nrow(s95)), function(k) v(sc(0.99)[k, 2:3]))) })
  case("games_howell", g[[1]], name, "rstatix::games_howell_test(data, y ~ g, conf.level = c(0.90, 0.95, 0.99)); PMCMRplus::gamesHowellTest(y, g) for the p-values too", input_ph,
       { dd <- data.frame(y = y, g = f); gh <- function(l) as.data.frame(games_howell_test(dd, y ~ g, conf.level = l)); g95 <- gh(0.95)
         pm <- gamesHowellTest(y, f)$p.value; pm_p <- vapply(seq_len(nrow(pairs)), function(k) pm[pairs[k, 2] - 1, pairs[k, 1]], 0)
         list(difference_j_minus_i = v(g95$estimate), p = v(g95$p.adj), p_pmcmrplus = v(pm_p),
              ci90 = lapply(seq_len(nrow(g95)), function(k) v(c(gh(0.90)$conf.low[k], gh(0.90)$conf.high[k]))),
              ci95 = lapply(seq_len(nrow(g95)), function(k) v(c(g95$conf.low[k], g95$conf.high[k]))),
              ci99 = lapply(seq_len(nrow(g95)), function(k) v(c(gh(0.99)$conf.low[k], gh(0.99)$conf.high[k])))) })
  case("welch_uncorrected", g[[1]], name, "t.test(group i, group j, conf.level = c(0.90, 0.95, 0.99)) for each pair", input_ph,
       { none <- list(difference = NA_real_, p_two_sided = NA_real_, ci90 = v(c(NA, NA)), ci95 = v(c(NA, NA)), ci99 = v(c(NA, NA)))
         rs <- lapply(seq_len(nrow(pairs)), function(k) tryCatch(tt(gs[[pairs[k, 1]]], gs[[pairs[k, 2]]], FALSE), error = function(e) none))
         list(difference_i_minus_j = v(sapply(rs, function(r) r$difference)), p = v(sapply(rs, function(r) r$p_two_sided)),
              ci90 = lapply(rs, function(r) r$ci90), ci95 = lapply(rs, function(r) r$ci95), ci99 = lapply(rs, function(r) r$ci99)) })
  case("dunn", g[[1]], name, "dunn.test::dunn.test(y, g, method = 'bonferroni', altp = TRUE)", input_ph,
       { sink(tempfile()); dn <- tryCatch(dunn.test(y, f, method = "bonferroni", altp = TRUE), finally = sink())
         # dunn.test lists the pairs as 1-2, 1-3, 2-3, 1-4, ...: put them in the order of `pairs`.
         key <- paste(pairs[, 1], pairs[, 2], sep = " - "); at <- match(key, dn$comparisons)
         list(z = v(dn$Z[at]), p_unadjusted = v(dn$altP[at]), p = v(dn$altP.adjusted[at])) })
}

# -------------------------------------------- matched groups (the same subjects)
# groups[[k]][i] is subject i in group k.
subj <- round(rnorm(10, 5, 1.5), 4)
F <- list()
F$ordinary <- list("ordinary", list(subj, round(subj + rnorm(10, 0.5, 0.7), 4), round(subj + rnorm(10, 1.2, 0.7), 4)))
F$ordinary_four_groups <- list("ordinary", list(subj, round(subj + rnorm(10, 0.2, 0.9), 4), round(subj + rnorm(10, 0.9, 0.9), 4), round(subj - rnorm(10, 0.4, 0.9), 4)))
F$too_few_one_subject <- list("too_few", list(c(4.2), c(5.0), c(6.1)))
F$too_few_two_subjects <- list("too_few", list(c(4.2, 5.1), c(5.0, 6.4), c(6.1, 6.0)))
F$too_few_three_subjects <- list("too_few", list(c(4.2, 5.1, 3.9), c(5.0, 6.4, 3.7), c(6.1, 6.0, 4.4)))
F$violated_ties_within_subjects <- list("violated", list(c(1, 2, 3, 4, 5, 6, 7), c(1, 3, 3, 5, 5, 8, 7), c(2, 3, 5, 5, 6, 8, 9)))
F$violated_zero_inflated <- list("violated", list(c(0, 0, 0, 0.4, 0, 1.2, 0, 0), c(0, 0.3, 0, 0.9, 0, 0.6, 0, 1.4), c(0.1, 0, 0, 2.9, 0.2, 3.6, 0, 1.1)))
F$violated_no_difference <- list("violated", list(c(1, 2, 3, 4, 5), c(1, 2, 3, 4, 5), c(1, 2, 3, 4, 5)))
of <- F$ordinary[[2]]
F$outlier_one_value <- list("outlier", list(of[[1]], c(of[[2]][-1], 880), of[[3]]))
F$outlier_one_subject <- list("outlier", list(c(of[[1]][-1], 900), c(of[[2]][-1], 915), c(of[[3]][-1], 870)))
for (name in names(F)) { g <- F[[name]]; gs <- g[[2]]; m <- do.call(cbind, gs); input <- list(groups = lapply(gs, v))
  case("friedman", g[[1]], name, "friedman.test(cbind(group1, group2, ...)); rstatix::friedman_effsize(data, y ~ g | subject) for Kendall's W", input,
       { r <- friedman.test(m)
         long <- data.frame(y = c(m), g = factor(c(col(m))), id = factor(c(row(m))))
         list(statistic = num(r$statistic), p = r$p.value,
              kendall_w = tryCatch(num(friedman_effsize(long, y ~ g | id)$effsize), error = function(e) NA_real_)) })
  pairs <- t(combn(length(gs), 2))
  case("wilcoxon_holm", g[[1]], name, "p.adjust(exactRankTests::wilcox.exact(group i, group j, paired = TRUE, exact = TRUE)$p.value for each pair, 'holm'); wilcox.test(..., exact = FALSE, correct = TRUE) for the normal approximation",
       c(input, list(pairs = lapply(seq_len(nrow(pairs)), function(k) v(pairs[k, ])))),
       { ex <- sapply(seq_len(nrow(pairs)), function(k) wilcox.exact(gs[[pairs[k, 1]]], gs[[pairs[k, 2]]], paired = TRUE, exact = TRUE)$p.value)
         nm <- sapply(seq_len(nrow(pairs)), function(k) suppressWarnings(wilcox.test(gs[[pairs[k, 1]]], gs[[pairs[k, 2]]], paired = TRUE, exact = FALSE, correct = TRUE)$p.value))
         list(p_exact_unadjusted = v(ex), p_exact_holm = v(p.adjust(ex, "holm")), p_normal_unadjusted = v(nm), p_normal_holm = v(p.adjust(nm, "holm"))) })
}
# Chi-square test of presence across groups: present and total samples of each group.
CP <- list(ordinary = list("ordinary", rbind(c(8, 10), c(3, 12), c(5, 10))), ordinary_four = list("ordinary", rbind(c(18, 30), c(9, 28), c(20, 25), c(11, 31))),
  too_few_single_samples = list("too_few", rbind(c(1, 1), c(0, 1), c(1, 1))), too_few_pairs = list("too_few", rbind(c(2, 2), c(0, 2), c(1, 2))), too_few_empty_group = list("too_few", rbind(c(0, 0), c(3, 5), c(1, 6))),
  violated_small_expected = list("violated", rbind(c(1, 6), c(0, 5), c(2, 7))), violated_present_everywhere = list("violated", rbind(c(6, 6), c(5, 5), c(7, 7))), violated_present_nowhere = list("violated", rbind(c(0, 6), c(0, 5), c(0, 7))),
  outlier_lopsided = list("outlier", rbind(c(3, 4), c(2, 4000), c(5, 9))), outlier_large = list("outlier", rbind(c(900, 1000), c(100, 1200), c(650, 1100))))
for (name in names(CP)) { g <- CP[[name]]; x <- g[[2]]
  case("chi_square_presence", g[[1]], name, "chisq.test(cbind(present, total - present), correct = FALSE); DescTools::CramerV of the same table", list(present = v(x[, 1]), total = v(x[, 2])),
       { keep <- x[, 2] > 0; tab <- cbind(x[keep, 1], x[keep, 2] - x[keep, 1]); r <- chisq.test(tab, correct = FALSE)
         list(statistic = num(r$statistic), p = r$p.value, smallest_expected = min(r$expected),
              cramer_v = tryCatch(num(CramerV(tab)), error = function(e) NA_real_)) })
}

# ---------------------------------------------------------------- correlation
C <- list()
cx <- round(runif(18, 4, 9), 3)
C$ordinary <- list("ordinary", cx, round(0.8 * cx + rnorm(18, 0, 1.0), 4))
C$ordinary_none <- list("ordinary", cx, round(rnorm(18, 3, 1.0), 4))
C$ordinary_negative <- list("ordinary", cx, round(20 - 1.5 * cx + rnorm(18, 0, 1.3), 4))
C$too_few_two <- list("too_few", c(4.1, 6.3), c(1.2, 2.9))
C$too_few_three <- list("too_few", c(4.1, 6.3, 5.2), c(1.2, 2.9, 2.6))
C$too_few_four <- list("too_few", c(4.1, 6.3, 5.2, 7.7), c(1.2, 2.9, 2.6, 2.4))
C$violated_ties <- list("violated", c(1, 1, 2, 2, 3, 3, 4, 4, 5, 5), c(2, 1, 2, 3, 3, 3, 5, 4, 5, 5))
C$violated_zero_inflated <- list("violated", cx, c(0, 0, 0, 0.2, 0, 0, 1.1, 0, 0, 0, 0.6, 0, 3.9, 0, 0, 0.1, 0, 2.2))
C$violated_curved <- list("violated", cx, round(exp(cx - 4) + rnorm(18, 0, 2), 4))
C$violated_constant_y <- list("violated", cx[1:8], rep(2.5, 8))
C$violated_perfect_line <- list("violated", c(1, 2, 3, 4, 5, 6), c(3, 5, 7, 9, 11, 13))
C$outlier_one <- list("outlier", cx, c(C$ordinary[[3]][-18], 5200))
C$outlier_in_x <- list("outlier", c(cx[-18], 91000), C$ordinary_none[[3]])
for (name in names(C)) { g <- C[[name]]; x <- g[[2]]; y <- g[[3]]; input <- list(x = v(x), y = v(y))
  case("pearson", g[[1]], name, "cor.test(x, y)", input, { r <- cor.test(x, y); list(r = num(r$estimate), p = r$p.value) })
  case("spearman", g[[1]], name, "cor.test(x, y, method = 'spearman', exact = FALSE) (the t approximation); cor.test(x, y, method = 'spearman') for R's own choice", input,
       { r <- cor.test(x, y, method = "spearman", exact = FALSE); list(rho = num(r$estimate), p = r$p.value, p_default = suppressWarnings(cor.test(x, y, method = "spearman")$p.value)) })
  case("least_squares", g[[1]], name, "coef(lm(y ~ x))", input, { r <- coef(lm(y ~ x)); list(intercept = num(r[1]), slope = num(r[2])) })
  # The confidence band of the fitted line (the correlation scatter plots
  # shade it): at the smallest x, the mean of x, and beyond the largest.
  at <- c(min(x), mean(x), max(x) + (max(x) - min(x)) / 4)
  case("least_squares_band", g[[1]], name, "predict(lm(y ~ x), data.frame(x = at), interval = 'confidence', level = 0.95) (and level = 0.8)",
       c(input, list(at = v(at))), { m <- lm(y ~ x)
         p95 <- suppressWarnings(predict(m, data.frame(x = at), interval = "confidence", level = 0.95))
         p80 <- suppressWarnings(predict(m, data.frame(x = at), interval = "confidence", level = 0.8))
         list(lower_95 = v(p95[, "lwr"]), upper_95 = v(p95[, "upr"]), lower_80 = v(p80[, "lwr"]), upper_80 = v(p80[, "upr"])) })
}

# ---------------------------------------------------------------- two samples
# seq1 of total1 sequences in the first sample, seq2 of total2 in the second.
T <- list(ordinary = list("ordinary", c(10, 8, 30, 40)), ordinary_moderate = list("ordinary", c(120, 95, 1000, 1100)), ordinary_alike = list("ordinary", c(10, 13, 30, 40)),
  too_few_tiny = list("too_few", c(3, 1, 4, 4)), too_few_one_sequence = list("too_few", c(1, 0, 2, 3)), too_few_single_sequences = list("too_few", c(1, 0, 1, 1)),
  too_few_empty_sample = list("too_few", c(0, 3, 0, 10)),
  violated_small_expected = list("violated", c(2, 7, 20, 400)), violated_absent_from_one = list("violated", c(0, 12, 50, 60)), violated_absent_from_both = list("violated", c(0, 0, 50, 60)),
  violated_whole_of_both = list("violated", c(50, 60, 50, 60)), violated_whole_of_one = list("violated", c(50, 12, 50, 60)),
  outlier_deep = list("outlier", c(4000, 5000, 500000, 1000000)), outlier_lopsided_depth = list("outlier", c(3, 250000, 40, 5000000)), outlier_rare_in_deep = list("outlier", c(1, 2, 80000000, 90000000)))
tab <- function(t) matrix(c(t[1], t[3] - t[1], t[2], t[4] - t[2]), 2)
for (name in names(T)) { g <- T[[name]]; t <- g[[2]]; m <- tab(t); input <- list(seq1 = t[1], seq2 = t[2], total1 = t[3], total2 = t[4])
  case("chi_square", g[[1]], name, "chisq.test(m, correct = FALSE)", input, { r <- chisq.test(m, correct = FALSE); list(statistic = num(r$statistic), p = r$p.value) })
  case("chi_square_yates", g[[1]], name, "chisq.test(m, correct = TRUE)", input, { r <- chisq.test(m, correct = TRUE); list(statistic = num(r$statistic), p = r$p.value) })
  case("fisher", g[[1]], name, "fisher.test(m)", input,
       list(p_two_sided = fisher.test(m)$p.value, p_less = fisher.test(m, alternative = "less")$p.value, p_greater = fisher.test(m, alternative = "greater")$p.value))
  # GTest finds its p-value as 1 - pchisq(G, 1), which is 0 below about 1e-16:
  # p_upper_tail is pchisq(G, 1, lower.tail = FALSE) of its statistic.
  gt <- function(correct) { r <- GTest(m, correct = correct); list(statistic = num(r$statistic), p = r$p.value, p_upper_tail = pchisq(num(r$statistic), 1, lower.tail = FALSE)) }
  case("g_test", g[[1]], name, "DescTools::GTest(m, correct = 'none'); pchisq(G, 1, lower.tail = FALSE)", input, gt("none"))
  case("g_test_yates", g[[1]], name, "DescTools::GTest(m, correct = 'yates'); pchisq(G, 1, lower.tail = FALSE)", input, gt("yates"))
  case("difference_between_proportions", g[[1]], name, "prop.test(c(seq1, seq2), c(total1, total2), correct = FALSE)", input,
       { f <- function(a) prop.test(t[1:2], t[3:4], correct = FALSE, alternative = a)$p.value; list(p_two_sided = f("two.sided"), p_greater = f("greater"), p_less = f("less")) })
  case("hypergeometric", g[[1]], name, "phyper(seq1, total1, total2, seq1 + seq2); phyper(seq1 - 1, ..., lower.tail = FALSE)", input,
       list(lower_tail = phyper(t[1], t[3], t[4], t[1] + t[2]), upper_tail = phyper(t[1] - 1, t[3], t[4], t[1] + t[2], lower.tail = FALSE)))
  # The exact distributions that the permutation and bootstrap tests sample:
  # every split of the sequences (hypergeometric), every pair of binomial samples.
  case("permutation_exact", g[[1]], name, "sum of dhyper over splits at least as extreme in the difference between proportions", input,
       { if (t[3] == 0 || t[4] == 0) stop("a sample has no sequences"); obs <- t[1]/t[3] - t[2]/t[4]; k <- t[1] + t[2]; x <- 0:k; d <- x/t[3] - (k - x)/t[4]; pr <- dhyper(x, t[3], t[4], k)
         list(p_two_sided = sum(pr[abs(d) >= abs(obs) - 1e-12]), p_upper = sum(pr[d >= obs - 1e-12]), p_lower = sum(pr[d <= obs + 1e-12])) })
  case("bootstrap_exact", g[[1]], name, "sum of dbinom(a, total1, p0) * P(b at least as extreme | a) over a, both samples drawn with the pooled proportion p0", input,
       { if (t[3] == 0 || t[4] == 0) stop("a sample has no sequences"); obs <- t[1]/t[3] - t[2]/t[4]; p0 <- (t[1] + t[2])/(t[3] + t[4])
         # Only counts of the first sample with a probability above 1e-20 matter.
         a <- max(0, qbinom(1e-20, t[3], p0) - 1):min(t[3], qbinom(1e-20, t[3], p0, lower.tail = FALSE) + 1); wa <- dbinom(a, t[3], p0); n2 <- t[4]
         # P(b / n2 <= x) and P(b / n2 >= x) for the second sample.
         at_most <- function(x) pbinom(floor(n2 * x + 1e-9), n2, p0); at_least <- function(x) pbinom(ceiling(n2 * x - 1e-9) - 1, n2, p0, lower.tail = FALSE)
         upper <- at_most(a/t[3] - obs); lower <- at_least(a/t[3] - obs)
         two <- at_most(a/t[3] - abs(obs)) + at_least(a/t[3] + abs(obs)); if (obs == 0) two <- rep(1, length(a))
         list(p_two_sided = min(1, sum(wa * two)), p_upper = sum(wa * upper), p_lower = sum(wa * lower)) })
  levels <- c(0.90, 0.95, 0.99)
  for (meth in c("wald", "waldcc", "score")) case(paste0("ci_difference_", meth), g[[1]], name, sprintf("DescTools::BinomDiffCI(seq1, total1, seq2, total2, method = '%s', conf.level = c(0.90, 0.95, 0.99)), as proportions", meth), input,
       { r <- lapply(levels, function(l) num(BinomDiffCI(t[1], t[3], t[2], t[4], method = meth, conf.level = l))); list(difference = r[[2]][1], ci90 = v(r[[1]][2:3]), ci95 = v(r[[2]][2:3]), ci99 = v(r[[3]][2:3])) })
  case("ci_odds_ratio", g[[1]], name, "DescTools::OddsRatio(m, method = 'wald', conf.level = c(0.90, 0.95, 0.99))", input,
       { r <- lapply(levels, function(l) num(OddsRatio(m, method = "wald", conf.level = l))); list(odds_ratio = r[[2]][1], ci90 = v(r[[1]][2:3]), ci95 = v(r[[2]][2:3]), ci99 = v(r[[3]][2:3])) })
  case("ci_ratio_of_proportions", g[[1]], name, "DescTools::BinomRatioCI(seq1, total1, seq2, total2, method = 'katz.log', conf.level = c(0.90, 0.95, 0.99))", input,
       { r <- lapply(levels, function(l) num(BinomRatioCI(t[1], t[3], t[2], t[4], method = "katz.log", conf.level = l))); list(ratio = r[[2]][1], ci90 = v(r[[1]][2:3]), ci95 = v(r[[2]][2:3]), ci99 = v(r[[3]][2:3])) })
}
# Wilson score interval of one proportion.
W <- list(ordinary = list("ordinary", c(10, 30)), ordinary_half = list("ordinary", c(57, 110)), too_few_one = list("too_few", c(1, 1)), too_few_two = list("too_few", c(1, 2)), too_few_none = list("too_few", c(0, 0)),
  violated_no_positive = list("violated", c(0, 25)), violated_all_positive = list("violated", c(25, 25)), outlier_rare = list("outlier", c(1, 90000000)), outlier_deep = list("outlier", c(4000, 500000)))
for (name in names(W)) { g <- W[[name]]; x <- g[[2]]
  case("wilson_interval", g[[1]], name, "binom::binom.confint(positive, total, conf.level = c(0.90, 0.95, 0.99), methods = 'wilson')", list(positive = x[1], total = x[2]),
       { if (x[2] == 0) stop("no trials"); r <- lapply(c(0.90, 0.95, 0.99), function(l) { b <- binom.confint(x[1], x[2], conf.level = l, methods = "wilson"); c(b$lower, b$upper) })
         list(ci90 = v(r[[1]]), ci95 = v(r[[2]]), ci99 = v(r[[3]])) })
}

# ---------------------------------------------------- multiple test correction
K <- list()
K$ordinary <- list("ordinary", c(round(rbeta(30, 0.3, 4), 6), round(runif(70), 6)))
K$ordinary_few_true <- list("ordinary", c(0.01, 0.04, 0.03, 0.04, 0.9, 0.02))
K$ordinary_many <- list("ordinary", c(round(rbeta(300, 0.2, 6), 8), round(runif(900), 8)))
K$too_few_one <- list("too_few", c(0.03))
K$too_few_two <- list("too_few", c(0.6, 0.5))
K$too_few_three <- list("too_few", c(0.2, 0.9, 0.99))
K$violated_all_tied <- list("violated", rep(0.04, 12))
K$violated_zero_and_one <- list("violated", c(0, 0, 0.5, 1, 1, 0.01, 0.2))
K$violated_all_null <- list("violated", round(runif(200), 6))
K$violated_all_small <- list("violated", round(rbeta(60, 0.2, 40), 10))
K$outlier_tiny <- list("outlier", c(1e-300, 1e-12, 0.2, 0.5, 0.7, 0.95))
K$outlier_one_signal <- list("outlier", c(1e-40, round(runif(99), 6)))
for (name in names(K)) { g <- K[[name]]; p <- g[[2]]; input <- list(p = v(p))
  case("bonferroni", g[[1]], name, "p.adjust(p, 'bonferroni')", input, list(adjusted = v(p.adjust(p, "bonferroni"))))
  case("holm_bonferroni", g[[1]], name, "p.adjust(p, 'holm')", input, list(adjusted = v(p.adjust(p, "holm"))))
  case("benjamini_hochberg", g[[1]], name, "p.adjust(p, 'BH')", input, list(adjusted = v(p.adjust(p, "BH"))))
  # R has no Sidak adjustment in p.adjust. Written as 1 - (1 - p)^n it loses
  # every digit for small p (1 - 1e-20 is 1), so it is computed in logarithms;
  # values/python.json has statsmodels' multipletests(method = "sidak").
  case("sidak", g[[1]], name, "-expm1(length(p) * log1p(-p))  [= 1 - (1 - p)^n]", input,
       list(adjusted = v(-expm1(length(p) * log1p(-p)))))
}

# ------------------------------------------------------ distribution functions
z <- c(-38, -10, -6, -3.5, -2, -1, -0.3, 0, 0.3, 1, 2, 3.5, 6, 8.3, 10)
case("normal_cdf", "function", "grid", "pnorm(z)", list(z = v(z)), list(value = v(pnorm(z))))
cov <- c(0.5, 0.8, 0.9, 0.95, 0.98, 0.99, 0.999, 0.99999)
case("z_score", "function", "grid", "qnorm(1 - (1 - coverage) / 2)", list(coverage = v(cov)), list(value = v(qnorm(1 - (1 - cov) / 2))))
grid <- expand.grid(x = c(0.001, 0.2, 1, 3.84, 10, 50, 300), df = c(1, 2, 3, 7, 30, 250))
case("chi_square_distribution", "function", "grid", "pchisq(x, df); pchisq(x, df, lower.tail = FALSE)", list(x = v(grid$x), df = v(grid$df)),
     list(cdf = v(pchisq(grid$x, grid$df)), sf = v(pchisq(grid$x, grid$df, lower.tail = FALSE))))
grid <- expand.grid(t = c(-40, -6, -2.1, -0.4, 0, 0.4, 2.1, 6, 40), df = c(1, 2, 3.7, 10, 45.2, 1000))
case("t_distribution_cdf", "function", "grid", "pt(t, df)", list(t = v(grid$t), df = v(grid$df)), list(cdf = v(pt(grid$t, grid$df))))
grid <- expand.grid(p = c(0.25, 0.1, 0.05, 0.025, 0.005, 1e-6), df = c(1, 2, 3.7, 10, 45.2, 1000))
case("t_distribution_isf", "function", "grid", "qt(p, df, lower.tail = FALSE)", list(p = v(grid$p), df = v(grid$df)), list(value = v(qt(grid$p, grid$df, lower.tail = FALSE))))
grid <- expand.grid(f = c(0.01, 0.5, 1, 2.5, 9, 60, 900), df1 = c(1, 2, 5, 12), df2 = c(1.5, 4, 17.3, 200))
case("f_distribution", "function", "grid", "pf(f, df1, df2); pf(f, df1, df2, lower.tail = FALSE)", list(f = v(grid$f), df1 = v(grid$df1), df2 = v(grid$df2)),
     list(cdf = v(pf(grid$f, grid$df1, grid$df2)), sf = v(pf(grid$f, grid$df1, grid$df2, lower.tail = FALSE))))
grid <- expand.grid(p = c(0.5, 0.9, 0.95, 0.99, 0.9999), df1 = c(1, 2, 5, 12), df2 = c(1.5, 4, 17.3, 200))
case("f_distribution_ppf", "function", "grid", "qf(p, df1, df2)", list(p = v(grid$p), df1 = v(grid$df1), df2 = v(grid$df2)), list(value = v(qf(grid$p, grid$df1, grid$df2))))
# The studentized range is in cases_python.py: R's ptukey and qtukey are
# not accurate enough to be a reference (see README.md).

dir.create("values", showWarnings = FALSE)
write_cases("values/features.json", "tests/reference/cases_features.R",
            c("DescTools", "PMCMRplus", "dunn.test", "rstatix", "exactRankTests", "binom"))
