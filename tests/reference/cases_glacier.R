# The tests of features on a real data set: the 158 glacier-fed stream
# samples of examples/GlacierFedStreams (families; unclassified sequences
# count in the totals but are not features, STAMP's default).
#
#   cd tests/reference && pixi run Rscript cases_glacier.R
#
# writes values/glacier.json, which crates/stamp-core/tests/reference_glacier.rs
# compares STAMP with, for every one of the 537 named families.
source("common.R")
suppressMessages({library(DescTools); library(exactRankTests); library(rstatix); library(dunn.test); library(PMCMRplus)})
num <- function(x) as.numeric(unname(x))
dir <- "../../examples/GlacierFedStreams/"
spf <- read.delim(paste0(dir, "glacier_streams.spf.gz"), check.names = FALSE, quote = "", stringsAsFactors = FALSE)
meta <- read.delim(paste0(dir, "glacier_streams.metadata.tsv"), check.names = FALSE, quote = "", stringsAsFactors = FALSE)
levels <- c("Domain", "Phylum", "Class", "Order", "Family")
counts_all <- as.matrix(spf[, 8:ncol(spf)])
key <- apply(spf[, levels], 1, paste, collapse = "|")
counts <- rowsum(counts_all, key, reorder = FALSE)
totals <- colSums(counts_all)
# A family that is "unclassified" stays in the totals and is not a feature.
named <- !grepl("unclassified", sub(".*\\|", "", rownames(counts)), ignore.case = TRUE)
counts <- counts[named, ]
percent <- sweep(counts, 2, totals, "/") * 100
features <- rownames(percent); samples <- colnames(percent)
meta <- meta[match(samples, meta[[1]]), ]; stopifnot(all(meta[[1]] == samples))
cat(nrow(percent), "families,", ncol(percent), "samples\n")
by_feature <- function(f) lapply(seq_len(nrow(percent)), f)
vec <- function(rs, name) v(sapply(rs, function(r) r[[name]]))
pair <- function(rs, name) lapply(rs, function(r) v(r[[name]]))
table_input <- list(features = I(features), samples = I(samples), totals = v(totals))

# ----------------------------------------------------- two groups: the reaches
up <- samples[meta$Reach == "Upstream"]; down <- samples[meta$Reach == "Downstream"]
case("glacier_two_groups", "dataset", "reach", "per family: t.test(var.equal = TRUE), t.test, wilcox.test(exact = FALSE, correct = TRUE), fisher.test of presence; Upstream against Downstream",
     c(table_input, list(group1 = I(up), group2 = I(down))),
     { rs <- by_feature(function(i) { a <- percent[i, up]; b <- percent[i, down]
         constant <- var(a) == 0 && var(b) == 0
         t <- if (constant) NULL else t.test(a, b, var.equal = TRUE); w <- if (constant) NULL else t.test(a, b)
         pa <- sum(a > 0); pb <- sum(b > 0); m <- matrix(c(pa, length(a) - pa, pb, length(b) - pb), 2)
         na2 <- c(NA_real_, NA_real_)
         list(difference = mean(a) - mean(b),
              t_p = if (constant) NA else t$p.value, t_ci = if (constant) na2 else num(t$conf.int),
              welch_p = if (constant) NA else w$p.value, welch_greater = if (constant) NA else t.test(a, b, alternative = "greater")$p.value, welch_ci = if (constant) na2 else num(w$conf.int),
              mw_p = suppressWarnings(wilcox.test(a, b, exact = FALSE, correct = TRUE)$p.value),
              ties = anyDuplicated(c(a, b)) > 0,
              fisher_p = fisher.test(m)$p.value, fisher_greater = fisher.test(m, alternative = "greater")$p.value) })
       list(difference = vec(rs, "difference"), t_p = vec(rs, "t_p"), t_ci95 = pair(rs, "t_ci"), welch_p = vec(rs, "welch_p"), welch_p_greater = vec(rs, "welch_greater"),
            welch_ci95 = pair(rs, "welch_ci"), mann_whitney_p_normal = vec(rs, "mw_p"), has_ties = I(sapply(rs, function(r) r$ties)),
            fisher_presence_p = vec(rs, "fisher_p"), fisher_presence_p_greater = vec(rs, "fisher_greater")) })
welch_p <- sapply(seq_len(nrow(percent)), function(i) { a <- percent[i, up]; b <- percent[i, down]; if (var(a) == 0 && var(b) == 0) 1 else t.test(a, b)$p.value })
case("glacier_corrections", "dataset", "reach_welch", "p.adjust(p, 'bonferroni' | 'holm' | 'BH') and -expm1(n * log1p(-p)) (Sidak) of the Welch p-values of the families",
     list(p = v(welch_p)),
     list(bonferroni = v(p.adjust(welch_p, "bonferroni")), holm = v(p.adjust(welch_p, "holm")), benjamini_hochberg = v(p.adjust(welch_p, "BH")),
          sidak = v(-expm1(length(welch_p) * log1p(-welch_p)))))

# ------------------------------------ paired: the two reaches of each glacier
both <- names(which(table(meta$Glacier[meta$Reach == "Upstream"]) == 1 & table(factor(meta$Glacier[meta$Reach == "Downstream"], levels = names(table(meta$Glacier[meta$Reach == "Upstream"])))) == 1))
both <- both[order(both)]
up_p <- sapply(both, function(g) samples[meta$Glacier == g & meta$Reach == "Upstream"]); down_p <- sapply(both, function(g) samples[meta$Glacier == g & meta$Reach == "Downstream"])
cat(length(both), "pairs\n")
case("glacier_paired", "dataset", "reach_by_glacier", "per family: t.test(paired = TRUE); exactRankTests::wilcox.exact(paired = TRUE, exact = TRUE) and wilcox.test(paired = TRUE, exact = FALSE, correct = FALSE); binom.test of the discordant pairs (McNemar)",
     c(table_input, list(group1 = I(unname(up_p)), group2 = I(unname(down_p)))),
     { rs <- by_feature(function(i) { a <- percent[i, up_p]; b <- percent[i, down_p]; d <- a - b
         constant <- var(d) == 0; t <- if (constant) NULL else t.test(a, b, paired = TRUE)
         differ <- sum(d != 0)
         first <- sum(a > 0 & b == 0); second <- sum(a == 0 & b > 0)
         list(difference = mean(d), t_p = if (constant) NA else t$p.value, t_ci = if (constant) c(NA_real_, NA_real_) else num(t$conf.int), differ = differ,
              w_exact = if (differ > 0) wilcox.exact(a, b, paired = TRUE, exact = TRUE)$p.value else NA,
              w_normal = if (differ > 0) suppressWarnings(wilcox.test(a, b, paired = TRUE, exact = FALSE, correct = FALSE)$p.value) else NA,
              mcnemar = if (first + second > 0) binom.test(first, first + second, 0.5)$p.value else NA) })
       list(difference = vec(rs, "difference"), paired_t_p = vec(rs, "t_p"), paired_t_ci95 = pair(rs, "t_ci"), pairs_that_differ = vec(rs, "differ"),
            wilcoxon_p_exact = vec(rs, "w_exact"), wilcoxon_p_normal_uncorrected = vec(rs, "w_normal"), mcnemar_p = vec(rs, "mcnemar")) })

# --------------------------------------- multiple groups: the mountain ranges
ranges <- sort(unique(meta$Mountain_range)); members <- lapply(ranges, function(r) samples[meta$Mountain_range == r])
g <- factor(meta$Mountain_range, levels = ranges)
case("glacier_multiple_groups", "dataset", "mountain_range", "per family: oneway.test(var.equal = TRUE), DescTools::EtaSq, oneway.test, kruskal.test, rstatix::kruskal_effsize, DescTools::LeveneTest(center = median), chisq.test and DescTools::CramerV of presence",
     c(table_input, list(groups = lapply(members, I), group_names = I(ranges))),
     { rs <- by_feature(function(i) { y <- percent[i, ]
         pres <- sapply(members, function(m) sum(y[m] > 0)); tot <- lengths(members)
         undefined <- all(pres == 0) || all(pres == tot)
         chi <- if (undefined) NA else suppressWarnings(chisq.test(cbind(pres, tot - pres), correct = FALSE)$p.value)
         cramer <- if (undefined) NA else suppressWarnings(num(CramerV(cbind(pres, tot - pres))))
         kw_eta <- tryCatch(num(kruskal_effsize(data.frame(y = y, g = g), y ~ g)$effsize), error = function(e) NA)
         list(anova = oneway.test(y ~ g, var.equal = TRUE)$p.value, eta = num(EtaSq(aov(y ~ g))[1]),
              welch = tryCatch(oneway.test(y ~ g)$p.value, error = function(e) NA), kw = kruskal.test(y, g)$p.value, kw_eta = kw_eta,
              bf = LeveneTest(y, g, center = median)[1, 3], chi = chi, cramer = cramer, constant_group = any(tapply(y, g, var) == 0)) })
       list(anova_p = vec(rs, "anova"), eta_squared = vec(rs, "eta"), welch_anova_p = vec(rs, "welch"), kruskal_wallis_p = vec(rs, "kw"),
            kruskal_wallis_eta_squared_h = vec(rs, "kw_eta"),
            brown_forsythe_p = vec(rs, "bf"), chi_square_presence_p = vec(rs, "chi"), cramer_v = vec(rs, "cramer"),
            has_constant_group = I(sapply(rs, function(r) r$constant_group))) })
# Post-hoc tests of the three families with the smallest ANOVA p-values that are found in every range.
anova_p <- sapply(seq_len(nrow(percent)), function(i) oneway.test(percent[i, ] ~ g, var.equal = TRUE)$p.value)
everywhere <- sapply(seq_len(nrow(percent)), function(i) all(tapply(percent[i, ], g, var) > 0))
chosen <- head(order(ifelse(everywhere, anova_p, 2)), 3)
pairs <- t(combn(length(ranges), 2))
for (i in chosen) { y <- percent[i, ]; a <- aov(y ~ g); dd <- data.frame(y = y, g = g)
  case("glacier_post_hoc", "dataset", features[i], "TukeyHSD, DescTools::ScheffeTest, rstatix::games_howell_test, t.test of each pair, dunn.test(method = 'bonferroni', altp = TRUE)",
       list(feature = features[i], samples = I(samples), groups = lapply(members, I), pairs = lapply(seq_len(nrow(pairs)), function(k) v(pairs[k, ]))),
       { tk <- TukeyHSD(a)$g; sc <- ScheffeTest(a)$g; gh <- as.data.frame(games_howell_test(dd, y ~ g))
         sink(tempfile()); dn <- tryCatch(dunn.test(y, g, method = "bonferroni", altp = TRUE), finally = sink())
         at <- match(paste(ranges[pairs[, 1]], ranges[pairs[, 2]], sep = " - "), dn$comparisons)
         w <- lapply(seq_len(nrow(pairs)), function(k) t.test(y[g == ranges[pairs[k, 1]]], y[g == ranges[pairs[k, 2]]]))
         list(difference_j_minus_i = v(tk[, 1]), tukey_p = v(tk[, 4]), tukey_ci95 = lapply(seq_len(nrow(tk)), function(k) v(tk[k, 2:3])),
              scheffe_p = v(sc[, 4]), scheffe_ci95 = lapply(seq_len(nrow(sc)), function(k) v(sc[k, 2:3])),
              games_howell_p = v(gh$p.adj), games_howell_ci95 = lapply(seq_len(nrow(gh)), function(k) v(c(gh$conf.low[k], gh$conf.high[k]))),
              welch_p = v(sapply(w, function(r) r$p.value)), welch_ci95 = lapply(w, function(r) v(num(r$conf.int))),
              dunn_p = v(dn$altP.adjusted[at]), dunn_found = all(!is.na(at))) })
}

# ---------------------------------------------------------- correlation: pH
ph <- suppressWarnings(as.numeric(meta$pH)); has <- !is.na(ph)
case("glacier_correlation", "dataset", "ph", "per family: cor.test(pH, y); cor.test(pH, y, method = 'spearman', exact = FALSE); coef(lm(y ~ pH))",
     c(table_input, list(with_value = I(samples[has]), value = v(ph[has]))),
     { rs <- by_feature(function(i) { y <- percent[i, has]; x <- ph[has]
         if (var(y) == 0) return(list(r = NA, p = NA, rho = NA, rho_p = NA, slope = 0, intercept = y[1]))
         pe <- cor.test(x, y); sp <- suppressWarnings(cor.test(x, y, method = "spearman", exact = FALSE)); co <- coef(lm(y ~ x))
         list(r = num(pe$estimate), p = pe$p.value, rho = num(sp$estimate), rho_p = sp$p.value, slope = num(co[2]), intercept = num(co[1])) })
       list(pearson_r = vec(rs, "r"), pearson_p = vec(rs, "p"), spearman_rho = vec(rs, "rho"), spearman_p = vec(rs, "rho_p"), slope = vec(rs, "slope"), intercept = vec(rs, "intercept")) })

# ----------------------------------------- two samples: the reaches of one glacier
# The profile holds coverage, not whole counts, so only the tests that take
# any positive numbers apply (Fisher's exact and the hypergeometric test count sequences).
s1 <- "GL5_UP"; s2 <- "GL5_DN"
case("glacier_two_samples", "dataset", "gl5", "per family: chisq.test(correct = FALSE | TRUE), DescTools::GTest (p from pchisq(G, 1, lower.tail = FALSE)), prop.test(correct = FALSE), DescTools::BinomDiffCI(method = 'wald' | 'waldcc' | 'score'), BinomRatioCI(method = 'katz.log')",
     list(features = I(features), sample1 = s1, sample2 = s2, seq1 = v(counts[, s1]), seq2 = v(counts[, s2]), total1 = totals[[s1]], total2 = totals[[s2]]),
     { rs <- by_feature(function(i) { x <- c(counts[i, s1], counts[i, s2]); n <- c(totals[[s1]], totals[[s2]]); m <- matrix(c(x[1], n[1] - x[1], x[2], n[2] - x[2]), 2)
         absent <- all(x == 0); na2 <- c(NA_real_, NA_real_)
         gp <- function(correct) tryCatch(pchisq(num(GTest(m, correct = correct)$statistic), 1, lower.tail = FALSE), error = function(e) NA)
         ci <- function(meth) num(BinomDiffCI(x[1], n[1], x[2], n[2], method = meth))[2:3]
         list(chi = if (absent) NA else suppressWarnings(chisq.test(m, correct = FALSE)$p.value), yates = if (absent) NA else suppressWarnings(chisq.test(m, correct = TRUE)$p.value),
              g = if (absent) NA else gp("none"), gy = if (absent) NA else gp("yates"),
              z = if (absent) NA else suppressWarnings(prop.test(x, n, correct = FALSE)$p.value),
              difference = x[1]/n[1] - x[2]/n[2], wald = ci("wald"), waldcc = ci("waldcc"), score = ci("score"),
              ratio = if (any(x == 0)) na2 else num(BinomRatioCI(x[1], n[1], x[2], n[2], method = "katz.log"))[2:3]) })
       list(chi_square_p = vec(rs, "chi"), chi_square_yates_p = vec(rs, "yates"), g_test_p = vec(rs, "g"), g_test_yates_p = vec(rs, "gy"), difference_between_proportions_p = vec(rs, "z"),
            difference = vec(rs, "difference"), ci_wald = pair(rs, "wald"), ci_waldcc = pair(rs, "waldcc"), ci_score = pair(rs, "score"), ci_ratio = pair(rs, "ratio")) })

write_cases("values/glacier.json", "tests/reference/cases_glacier.R", c("DescTools", "PMCMRplus", "dunn.test", "rstatix", "exactRankTests"))
