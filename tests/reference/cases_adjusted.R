# Reference values for the tests adjusted for covariates (linear model,
# partial correlation, Firth's logistic regression, stratified Wilcoxon and
# Kruskal-Wallis tests, ordinal regression), Storey's q-values, White's
# non-parametric t-test and the bootstrap confidence interval, from R.
#
#   cd tests/reference && pixi run Rscript cases_adjusted.R
#
# writes values/adjusted.json, which crates/stamp-core/tests/reference_adjusted.rs
# compares STAMP with. Every method has data of four kinds: ordinary data,
# too few samples, data that break the method's requirements, and data with
# extreme outliers.
source("common.R")
suppressMessages({library(logistf); library(coin); library(ordinal); library(MASS); library(ppcor)
  library(qvalue); library(boot); library(DescTools)})
num <- function(x) as.numeric(unname(x))
txt <- function(x) I(as.character(x))

# ------------------------------------------------- designs with covariates
# The samples are in the order of their groups (`sizes`), or the variable of
# interest is a numeric field (`x`). A covariate is numeric or (text)
# categorical. The 20 samples of tests/reference/reference_values.R:
Y20 <- c(0.12,0.08,0.15,0.00,0.22,0.10,0.18,0.09,0.14, 0.05,0.07,0.00,0.03,0.11,0.06,0.00,0.04,0.09,0.02,0.08)
AGE <- c(34,45,29,51,38,60,42,55,47, 31,58,44,36,62,49,40,53,28,57,46)
SEX <- c("F","M","F","M","M","F","F","M","F", "M","F","M","F","M","F","M","F","M","F","M")
SITE <- c("A","B","C","A","B","C","A","B","C", "A","B","C","A","B","C","A","B","C","A","B")
set.seed(20261130)
PH <- round(rnorm(30, 6.5, 0.8), 2); DEPTH <- round(exp(rnorm(30, 2, 0.7)), 1)
SEASON <- sample(rep(c("dry", "wet", "snow"), 10))
Y30 <- round(pmax(0, 0.4 + 0.25 * (PH - 6.5) + rep(c(0.35, 0), c(14, 16)) + rnorm(30, 0, 0.3)), 3)
Y30F <- round(pmax(0, 0.1 + rep(c(0, 0.2, 0.5, 0.1), c(7, 8, 7, 8)) + 0.01 * DEPTH + rnorm(30, 0, 0.3)), 3)

# The responses of the 20 samples: name = list(kind of data, values).
R20 <- list(
  ordinary = list("ordinary", Y20),
  violated_zero_inflated = list("violated", c(0,0,0.31,0,0,0.02,0,0.44,0, 0,0,0,0.07,0,0,0,0.9,0,0,0)),
  violated_heavy_ties = list("violated", c(2,3,3,2,3,1,3,2,3, 1,2,1,1,2,2,1,3,2,1,2)),
  violated_two_values = list("violated", c(1,1,0,1,1,1,0,1,1, 0,1,0,0,1,0,0,0,1,0,0)),
  violated_constant = list("violated", rep(0.25, 20)),
  violated_all_zero = list("violated", rep(0, 20)),
  violated_present_everywhere = list("violated", Y20 + 0.01),
  # Absent from every sample of the second of two groups (complete separation
  # of presence by the groups, and of the ranks).
  violated_absent_from_last_eleven = list("violated", c(Y20[1:3], 0.05, Y20[5:9], rep(0, 11))),
  # Present in every sample of the first of two groups (quasi-complete).
  violated_present_in_first_nine = list("violated", c(Y20[1:3], 0.05, Y20[5:20])),
  # Absent from the first of three groups.
  violated_absent_from_first_six = list("violated", c(rep(0, 6), 0.18, 0.09, 0.14, 0.05, 0.07, 0.01, 0.03, Y20[14:20])),
  # Exactly the groups: nothing is left over for the residuals.
  violated_no_residual = list("violated", rep(c(0.15, 0.05), c(9, 11))),
  outlier_one = list("outlier", replace(Y20, 3, 480)),
  outlier_two = list("outlier", replace(Y20, c(3, 15), c(480, 950))),
  outlier_tiny_scale = list("outlier", replace(Y20 * 1e-7, 12, 9e-3)))
D20 <- list(
  two_groups_age_sex = list(sizes = c(9, 11), covs = list(Age = AGE, Sex = SEX)),
  two_groups_site = list(sizes = c(9, 11), covs = list(Site = SITE)),
  three_groups_age_sex = list(sizes = c(6, 7, 7), covs = list(Age = AGE, Sex = SEX)),
  three_groups_site = list(sizes = c(6, 7, 7), covs = list(Site = SITE)))
DESIGNS <- list()
add <- function(name, category, y, sizes = NULL, covs = list(), x = NULL)
  DESIGNS[[name]] <<- list(category = category, y = y, sizes = sizes, covs = covs, x = x)
for (r in names(R20)) for (d in names(D20))
  add(paste(r, d, sep = "_"), R20[[r]][[1]], R20[[r]][[2]], D20[[d]]$sizes, D20[[d]]$covs)
add("ordinary_no_covariates", "ordinary", Y20, c(9, 11))
add("ordinary_three_groups_no_covariates", "ordinary", Y20, c(6, 7, 7))
add("ordinary_two_groups_sex", "ordinary", Y20, c(9, 11), list(Sex = SEX))
add("ordinary_three_groups_sex", "ordinary", Y20, c(6, 7, 7), list(Sex = SEX))
add("ordinary_thirty_samples", "ordinary", Y30, c(14, 16), list(pH = PH, Depth = DEPTH, Season = SEASON))
add("ordinary_thirty_samples_season", "ordinary", Y30, c(14, 16), list(Season = SEASON))
add("ordinary_four_groups", "ordinary", Y30F, c(7, 8, 7, 8), list(pH = PH, Season = SEASON))
add("ordinary_four_groups_season", "ordinary", Y30F, c(7, 8, 7, 8), list(Season = SEASON))
# Too few samples.
add("too_few_as_many_columns_as_samples", "too_few", c(0.2, 0, 0.5, 0.1), c(2, 2), list(Depth = c(3, 1, 4, 1.5), Site = c("A", "B", "B", "A")))
add("too_few_one_residual", "too_few", c(0.2, 0, 0.5, 0.1), c(2, 2), list(Depth = c(3, 1, 4, 1.5)))
add("too_few_two_residuals", "too_few", c(0.2, 0, 0.5, 0.1, 0.3), c(2, 3), list(Depth = c(3, 1, 4, 1.5, 2.2)))
add("too_few_group_of_one", "too_few", c(0.4, 0.2, 0, 0.5, 0.1, 0.3), c(1, 5), list(Depth = c(2.5, 3, 1, 4, 1.5, 2.2)))
add("too_few_two_and_two", "too_few", c(0.2, 0, 0.5, 0.1), c(2, 2))
add("too_few_two_and_two_strata", "too_few", c(0.2, 0, 0.5, 0.1), c(2, 2), list(Site = c("A", "B", "A", "B")))
add("too_few_group_of_one_strata", "too_few", c(0.4, 0.2, 0, 0.5, 0.1, 0.3), c(1, 5), list(Site = c("A", "A", "B", "A", "B", "B")))
add("too_few_strata_of_one", "too_few", c(0.4, 0.2, 0, 0.5, 0.1, 0.3), c(3, 3), list(Site = c("A", "B", "C", "A", "B", "D")))
add("too_few_every_stratum_of_one", "too_few", c(0.4, 0.2, 0, 0.5), c(2, 2), list(Site = c("A", "B", "C", "D")))
add("too_few_three_groups", "too_few", c(0.4, 0.2, 0, 0.5, 0.1), c(1, 2, 2), list(Depth = c(2.5, 3, 1, 4, 1.5)))
add("too_few_three_groups_no_residual", "too_few", c(0.4, 0.2, 0, 0.5), c(1, 1, 2), list(Depth = c(2.5, 3, 1, 4)))
add("too_few_three_groups_strata", "too_few", c(0.4, 0.2, 0, 0.5, 0.1, 0.3), c(2, 2, 2), list(Site = c("A", "B", "A", "B", "A", "B")))
add("too_few_three_groups_of_one_strata", "too_few", c(0.4, 0.2, 0, 0.5), c(1, 1, 2), list(Site = c("A", "A", "B", "B")))
# Covariates that break the requirements.
add("violated_collinear_covariates", "violated", Y20, c(9, 11), list(Age = AGE, Months = 12 * AGE + 3, Sex = SEX))
add("violated_constant_covariate", "violated", Y20, c(9, 11), list(Age = AGE, Batch = rep(7, 20)))
add("violated_one_level_covariate", "violated", Y20, c(9, 11), list(Batch = rep("only", 20)))
add("violated_groups_are_the_covariate", "violated", Y20, c(9, 11), list(Same = rep(c("u", "v"), c(9, 11))))
add("violated_groups_are_the_covariate_and_age", "violated", Y20, c(9, 11), list(Age = AGE, Same = rep(c("u", "v"), c(9, 11))))
add("violated_one_group_in_each_stratum", "violated", Y20, c(9, 11), list(Batch = c("p","q")[1 + (seq_len(20) %% 2)] |> paste0(rep(c("1", "2"), c(9, 11)))))
add("violated_stratum_of_one_sample", "violated", Y20, c(9, 11), list(Site = replace(SITE, 5, "D")))
add("violated_strata_partly_one_group", "violated", Y20, c(9, 11), list(Site = c(rep("A", 5), rep(c("B", "C"), 2), rep(c("B", "C"), 4), rep("D", 3))))
# Site A holds group 1 only and group 1 is nowhere else: one of the two
# degrees of freedom of the three groups is left.
add("violated_three_groups_partly_nested", "violated", Y20, c(6, 7, 7), list(Batch = c(rep("p", 6), rep(c("q", "r"), 7))))
add("violated_three_groups_one_group_in_each_stratum", "violated", Y20, c(6, 7, 7), list(Batch = rep(c("p", "q", "r"), c(6, 7, 7))))
add("violated_three_groups_stratum_of_one_sample", "violated", Y20, c(6, 7, 7), list(Site = replace(SITE, 5, "D")))
add("violated_three_groups_collinear_covariates", "violated", Y20, c(6, 7, 7), list(Age = AGE, Months = 12 * AGE + 3))
# Outliers in a covariate.
add("outlier_covariate", "outlier", Y20, c(9, 11), list(Age = replace(AGE, 7, 4200), Sex = SEX))
add("outlier_covariate_large_offset", "outlier", Y20, c(9, 11), list(Age = AGE + 1e6, Sex = SEX))
add("outlier_covariate_and_response", "outlier", replace(Y20, 3, 480), c(9, 11), list(Age = replace(AGE, 7, 4200)))
add("outlier_covariate_three_groups", "outlier", Y20, c(6, 7, 7), list(Age = replace(AGE, 7, 4200), Sex = SEX))
add("outlier_thirty_samples", "outlier", replace(Y30, c(2, 20), c(60, 35)), c(14, 16), list(pH = PH, Depth = replace(DEPTH, 11, 9000), Season = SEASON))
add("outlier_stratum_holds_the_outlier", "outlier", replace(Y20, 5, 480), c(9, 11), list(Site = replace(SITE, 5, "D")))

# A numeric field as the variable of interest (correlation).
NUMERIC <- list()
addx <- function(name, category, y, x, covs) NUMERIC[[name]] <<- list(category = category, y = y, x = x, covs = covs, sizes = NULL)
addx("ordinary_age_given_sex_site", "ordinary", Y20, AGE, list(Sex = SEX, Site = SITE))
addx("ordinary_ph_given_depth", "ordinary", Y30, PH, list(Depth = DEPTH))
addx("ordinary_depth_given_ph_season", "ordinary", Y30F, DEPTH, list(pH = PH, Season = SEASON))
addx("too_few_one_residual", "too_few", c(0.2, 0, 0.5, 0.1), c(1, 2, 4, 3), list(Depth = c(3, 1, 4, 1.5)))
addx("too_few_no_residual", "too_few", c(0.2, 0, 0.5), c(1, 2, 4), list(Depth = c(3, 1, 4)))
addx("too_few_five_samples", "too_few", c(0.2, 0, 0.5, 0.1, 0.3), c(1, 2, 4, 3, 2.5), list(Depth = c(3, 1, 4, 1.5, 2.2), Site = c("A", "B", "A", "B", "A")))
addx("violated_collinear_covariates", "violated", Y20, AGE, list(Depth = DEPTH[1:20], Feet = 3.28 * DEPTH[1:20], Sex = SEX))
addx("violated_field_is_a_covariate", "violated", Y20, AGE, list(Months = 12 * AGE + 3, Sex = SEX))
addx("violated_constant_field", "violated", Y20, rep(40, 20), list(Sex = SEX))
addx("violated_constant_response", "violated", rep(0.25, 20), AGE, list(Sex = SEX))
addx("violated_zero_inflated", "violated", R20$violated_zero_inflated[[2]], AGE, list(Sex = SEX, Site = SITE))
addx("violated_heavy_ties", "violated", R20$violated_heavy_ties[[2]], AGE, list(Sex = SEX))
addx("violated_no_residual", "violated", 0.01 * AGE + 0.2, AGE, list(Sex = SEX))
addx("outlier_response", "outlier", replace(Y20, 3, 480), AGE, list(Sex = SEX, Site = SITE))
addx("outlier_field", "outlier", Y20, replace(AGE, 7, 4200), list(Sex = SEX, Site = SITE))
addx("outlier_covariate", "outlier", Y30, PH, list(Depth = replace(DEPTH, 11, 9000)))
addx("outlier_everywhere", "outlier", replace(Y30, 2, 60), replace(PH, 20, 300), list(Depth = replace(DEPTH, 11, 9000), Season = SEASON))

design_input <- function(d) {
  input <- list(y = v(d$y), cov_names = txt(names(d$covs)),
                cov_kinds = txt(vapply(d$covs, function(c) if (is.character(c)) "categorical" else "numeric", "")))
  if (is.null(d$x)) input$sizes <- v(d$sizes) else input$x <- v(d$x)
  for (name in names(d$covs)) input[[paste0("cov_", name)]] <- if (is.character(d$covs[[name]])) txt(d$covs[[name]]) else v(d$covs[[name]])
  input
}
# The data frame of a design: the covariates, then `interest`. With two
# groups the coefficient of `interest` is group 1 less group 2.
# `standardise` centres and scales the numeric covariates, which changes no
# test of the variable of interest but lets the iterative fits (logistf,
# clm, polr) converge whatever the units; STAMP does the same.
design_frame <- function(d, standardise = FALSE) {
  df <- data.frame(row.names = seq_along(d$y))
  for (name in names(d$covs)) { c <- d$covs[[name]]
    # A categorical covariate with one level is a copy of the intercept (R's model.matrix refuses it).
    if (is.character(c) && length(unique(c)) < 2) next
    df[[name]] <- if (is.character(c)) factor(c) else if (standardise && sd(c) > 0) (c - mean(c)) / sd(c) else c }
  if (!is.null(d$x)) df$interest <- d$x
  else { k <- length(d$sizes); g <- rep(seq_len(k), d$sizes); df$interest <- if (k == 2) factor(g, levels = 2:1) else factor(g) }
  df
}
# The columns of the model matrix that lm keeps (it leaves out a column that
# is a combination of those before it), and which of them belong to the
# variable of interest.
kept_columns <- function(d, standardise = FALSE) {
  df <- design_frame(d); X <- model.matrix(~ ., df)
  q <- qr(X, tol = 1e-7); kept <- sort(q$pivot[seq_len(q$rank)])
  Xs <- model.matrix(~ ., design_frame(d, standardise))
  interest <- which(attr(X, "assign") == ncol(df))
  list(X = Xs[, kept, drop = FALSE], interest = which(kept %in% interest), wanted = length(interest), n = nrow(X))
}

# --------------------------------------------------------- the linear model
lm_expected <- function(d) {
  df <- cbind(y = d$y, design_frame(d)); covs <- setdiff(names(df), c("y", "interest"))
  full <- lm(reformulate(c(covs, "interest"), "y"), df)
  reduced <- lm(if (length(covs)) reformulate(covs, "y") else y ~ 1, df)
  names_interest <- grep("^interest", names(coef(full)), value = TRUE)
  kept <- names_interest[!is.na(coef(full)[names_interest])]
  if (length(kept) == 0) stop("aliased: the variable of interest is a combination of the covariates")
  if (full$df.residual == 0) stop("no residual degrees of freedom")
  a <- anova(reduced, full)
  out <- list(interest_columns = length(kept), df_residual = full$df.residual, f = a$F[2], f_df = a$Df[2], p_f = a$`Pr(>F)`[2],
              partial_eta2 = (a$RSS[1] - a$RSS[2]) / a$RSS[1],
              # A second source for the effect size (sequential sums of squares; the variable of interest is the last term).
              partial_eta2_desctools = tryCatch(num(EtaSq(aov(reformulate(c(covs, "interest"), "y"), df), type = 1)["interest", "eta.sq.part"]), error = function(e) NA_real_))
  if (length(names_interest) == 1) {
    s <- summary(full)$coefficients; t <- s[kept, 3]
    out <- c(out, list(estimate = s[kept, 1], std_error = s[kept, 2], t = t, p_two_sided = s[kept, 4],
                       p_greater = pt(t, full$df.residual, lower.tail = FALSE),
                       ci90 = v(confint(full, kept, level = 0.90)), ci95 = v(confint(full, kept, level = 0.95)), ci99 = v(confint(full, kept, level = 0.99))))
  }
  out
}
ALL <- c(DESIGNS, setNames(NUMERIC, paste0("numeric_field_", names(NUMERIC))))
for (id in names(ALL)) { d <- ALL[[id]]
  case("linear_model", d$category, id, "lm(y ~ covariates + interest): summary, confint(level = c(0.90, 0.95, 0.99)), anova(lm(y ~ covariates), full); DescTools::EtaSq(aov(...), type = 1)",
       design_input(d), lm_expected(d))
}

# ------------------------------------------------------ partial correlation
# ppcor::pcor.test, an implementation of its own (from the inverse of the
# covariance matrix), with a categorical covariate as its indicator columns.
for (name in names(NUMERIC)) { d <- NUMERIC[[name]]
  case("partial_correlation", d$category, name, "ppcor::pcor.test(y, x, model.matrix(~ covariates)[, -1]); lm(y ~ covariates + x)", design_input(d), {
    frame <- design_frame(d); covs <- setdiff(names(frame), "interest")
    Z <- model.matrix(~ ., frame[covs])[, -1, drop = FALSE]
    r <- tryCatch(pcor.test(d$y, d$x, Z), error = function(e) list(estimate = NA_real_, p.value = NA_real_, statistic = NA_real_, gp = ncol(Z), refusal = conditionMessage(e)))
    # What lm gives, for the cases in which pcor.test fails or falls back on a generalised inverse.
    full <- lm(reformulate(c(covs, "interest"), "y"), cbind(y = d$y, frame))
    s <- summary(full)$coefficients; t <- if ("interest" %in% rownames(s)) s["interest", 3] else NA_real_
    list(estimate = r$estimate, p_value = r$p.value, statistic = r$statistic, ppcor_refused = !is.null(r$refusal), ppcor_refusal = if (is.null(r$refusal)) "" else r$refusal,
         columns_given = r$gp, columns_independent = qr(cbind(1, Z), tol = 1e-7)$rank - 1,
         lm_partial_r = t / sqrt(t^2 + full$df.residual), lm_p_value = if (is.na(t)) NA_real_ else s["interest", 4], lm_df_residual = full$df.residual)
  })
}

# ----------------------------------------------- Firth's logistic regression
lc <- logistf.control(maxit = 1000, xconv = 1e-12, gconv = 1e-12, lconv = 1e-14)
pc <- logistpl.control(maxit = 1000, xconv = 1e-12, lconv = 1e-14)
# Firth's penalised log likelihood as he defines it (Firth 1993; Heinze and Schemper 2002): the log likelihood plus
# half the log determinant of the information X'WX. `profile_limit` is a limit of the profile-likelihood interval of
# coefficient j from that definition: where twice the fall from the maximum, with the coefficient held and the others
# refitted (optim), is the chi-square quantile. Used only where logistf's own limit is not confirmed by its own test;
# that test cannot be inverted instead, because its fit with a coefficient held far from the estimate can run out of iterations.
penalised_loglik <- function(b, X, y) { eta <- as.vector(X %*% b); p <- plogis(eta)
  sum(y * eta - ifelse(eta > 30, eta, log1p(exp(eta)))) + 0.5 * as.numeric(determinant(crossprod(X * sqrt(p * (1 - p))))$modulus) }
# With a coefficient held, the penalised likelihood of the others can have several maxima (the profile likelihood is
# the highest): the searches start from the estimates, from zero and from fixed points further out.
other_starts <- function(estimates) { p <- length(estimates); set.seed(11)
  c(list(estimates, 0 * estimates), lapply(c(3, 10, 3, 10), function(spread) rnorm(p, 0, spread))) }
profile_limit <- function(X, y, j, estimates, near, side, target) {
  held <- function(c, start) { f <- function(b) { full <- numeric(ncol(X)); full[-j] <- b; full[j] <- c; -penalised_loglik(full, X, y) }
    best <- Inf; for (s in other_starts(start[-j])) { o <- tryCatch({ o <- optim(s, f, method = "BFGS", control = list(reltol = 1e-15, maxit = 5000))
      optim(o$par, f, method = "Nelder-Mead", control = list(reltol = 1e-16, maxit = 20000))$value }, error = function(e) Inf); if (is.finite(o)) best <- min(best, o) }
    -best }
  top <- held(estimates[j], estimates)
  g <- function(c) 2 * (top - held(c, estimates)) - target
  # Bracket the limit, on its side of the estimate, starting about logistf's value.
  step <- 0.25 * (1 + abs(near)); direction <- c(-1, 1)[side]
  inner <- near - direction * step; if (direction * (inner - estimates[j]) < 0) inner <- estimates[j]
  outer <- near + direction * step
  for (i in 1:60) { if (g(outer) > 0) break; outer <- outer + direction * step; step <- 2 * step }
  uniroot(g, sort(c(inner, outer)), tol = 1e-10, maxiter = 1000)$root
}
firth_fit <- function(present, k, alpha = 0.05) {
  dat <- as.data.frame(k$X[, -1, drop = FALSE]); names(dat) <- paste0("c", seq_len(ncol(dat))); dat$present <- present
  logistf(present ~ ., dat, alpha = alpha, control = lc, plcontrol = pc)
}
firth_expected <- function(d, standardise = TRUE, limits = TRUE) {
  present <- as.numeric(d$y > 0); k <- kept_columns(d, standardise)
  if (length(k$interest) == 0) stop("aliased: the variable of interest is a combination of the covariates")
  m <- firth_fit(present, k)
  r <- logistftest(m, test = k$interest, control = lc)
  out <- list(interest_columns = length(k$interest), columns = ncol(k$X), statistic = 2 * (r$loglik[1] - r$loglik[2]), df = r$df, p_value = r$prob,
              iterations = m$iter, convergence = v(m$conv), iteration_limit = lc$maxit)
  # The limits of the profile-likelihood interval: logistf's own (logistpl), where logistf's test of the coefficient
  # held at the limit (logistftest(values = limit)) confirms that twice the fall in the penalised log likelihood is
  # the chi-square quantile, and no better fit at the limit is found; otherwise the limit from the definition
  # (`profile_limit`). logistpl stops short of some limits, at its iteration limit and (rarely) before it.
  interval <- function(f, coverage) { j <- k$interest; target <- qchisq(coverage, 1); own <- num(c(f$ci.lower[j], f$ci.upper[j]))
    confirmed <- sapply(own, function(c) tryCatch({ r <- suppressWarnings(logistftest(m, test = j, values = c, control = lc)); abs(2 * (r$loglik[1] - r$loglik[2]) - target) <= 1e-6 * target }, error = function(e) FALSE))
    informative <- length(unique(present)) > 1
    # logistf's test can share logistpl's error (its fit with the coefficient held stops below the maximum, for a family
    # found in 1 of 158 samples, which has a second maximum that Newton's method from the estimates does not find). A
    # better fit with the coefficient held at logistf's limit, found by optim, proves that the likelihood has not fallen
    # that far there, and so that the limit lies further out.
    top <- penalised_loglik(m$coefficients, k$X, present)
    held <- function(c, start) tryCatch(optim(start, function(b) { full <- numeric(ncol(k$X)); full[-j] <- b; full[j] <- c; -penalised_loglik(full, k$X, present) },
                                              method = "BFGS", control = list(reltol = 1e-12, maxit = 500))$value, error = function(e) Inf)
    short <- sapply(own, function(c) informative && 2 * (top + min(sapply(other_starts(m$coefficients[-j]), function(s) held(c, s)))) < target * (1 - 1e-5))
    confirmed <- confirmed & !short
    list(own = v(own), confirmed = v(confirmed), by_definition = v(sapply(1:2, function(side)
      if (confirmed[side] || !informative) NA_real_ else tryCatch(profile_limit(k$X, present, j, m$coefficients, own[side], side, target), error = function(e) NA_real_))),
      at_iteration_limit = v(f$pl.iter[j, 1:2] >= pc$maxit)) }
  store <- function(out, label, i) { out[[paste0("ci", label)]] <- i$own; out[[paste0("ci", label, "_confirmed")]] <- i$confirmed
    out[[paste0("ci", label, "_by_definition")]] <- i$by_definition; out[[paste0("ci", label, "_at_iteration_limit")]] <- i$at_iteration_limit; out }
  if (k$wanted == 1 && !limits) { out$estimate <- num(m$coefficients[k$interest]); out <- store(out, "95", interval(m, 0.95)) }
  if (k$wanted == 1 && limits) { j <- k$interest
    z <- sign(m$coefficients[j]) * sqrt(max(out$statistic, 0))
    out <- c(out, list(estimate = num(m$coefficients[j]), p_coefficient = num(m$prob[j]), p_greater = pnorm(z, lower.tail = FALSE)))
    for (coverage in c(0.90, 0.95, 0.99)) out <- store(out, sprintf("%02.0f", 100 * coverage), interval(firth_fit(present, k, 1 - coverage), coverage))
  }
  out
}
for (name in names(DESIGNS)) { d <- DESIGNS[[name]]
  case("firth_logistic", d$category, name, "logistf::logistf(y > 0 ~ covariates + groups, alpha = c(0.10, 0.05, 0.01)), logistf::logistftest(test = groups); where logistf stops at its iteration limit, limits from the penalised likelihood written out (optim, uniroot); numeric covariates standardised; columns lm would leave out left out", c(design_input(d), list(present = v(d$y > 0))),
       { out <- firth_expected(d)
         # The same with the covariates in their own units, to see where logistf stops short of the maximum.
         raw <- tryCatch(firth_expected(d, standardise = FALSE, limits = FALSE), error = function(e) NULL)
         if (!is.null(raw)) out <- c(out, list(raw_units_statistic = raw$statistic, raw_units_estimate = if (is.null(raw$estimate)) NA_real_ else raw$estimate, raw_units_iterations = raw$iterations))
         out })
}

# -------------------------------------- stratified Wilcoxon, Kruskal-Wallis
# coin ranks the values over all samples and permutes the ranks within each
# stratum. It refuses a stratum of one sample, which such a permutation
# leaves as it is: the reference is then coin's general test of the same
# ranks (independence_test, the ranks of all samples as scores) on the
# samples of the other strata. (`*_ranked_without` is what wilcox_test and
# kruskal_test give when those samples are taken out before ranking.)
stratified <- function(d) length(d$covs) == 1 && is.character(d$covs[[1]])
for (name in names(DESIGNS)) { d <- DESIGNS[[name]]; if (!stratified(d)) next
  k <- length(d$sizes); g <- factor(rep(seq_len(k), d$sizes)); block <- factor(d$covs[[1]]); y <- d$y
  keep <- block %in% names(which(table(block) >= 2)); single <- !all(keep)
  part <- data.frame(score = rank(y), y = y, g = g, block = block)[keep, ]; part$block <- droplevels(part$block)
  call <- if (single) "coin::independence_test(rank(y) ~ groups | covariate, teststat = %s, distribution = \"asymptotic\") on the samples of strata with two or more samples"
          else "coin::%s(y ~ groups | covariate, distribution = \"asymptotic\")"
  if (k == 2) case("stratified_wilcoxon", d$category, name, sprintf(call, if (single) "\"scalar\"" else "wilcox_test"), design_input(d),
    { if (!any(keep)) stop("no stratum has two samples")
      test <- function(alternative) if (single) independence_test(score ~ g | block, part, teststat = "scalar", distribution = "asymptotic", alternative = alternative)
                                    else wilcox_test(y ~ g | block, distribution = "asymptotic", alternative = alternative)
      w <- test("two.sided")
      out <- list(z = num(statistic(w)), p_two_sided = num(pvalue(w)), p_greater = num(pvalue(test("greater"))), variance = num(variance(w)), strata_of_one_sample = single)
      if (single) { r <- wilcox_test(y ~ g | block, part, distribution = "asymptotic"); out$z_ranked_without <- num(statistic(r)); out$p_ranked_without <- num(pvalue(r)) }
      out })
  else case("stratified_kruskal_wallis", d$category, name, sprintf(call, if (single) "\"quadratic\"" else "kruskal_test"), design_input(d),
    { if (!any(keep)) stop("no stratum has two samples")
      w <- if (single) independence_test(score ~ g | block, part, teststat = "quadratic", distribution = "asymptotic") else kruskal_test(y ~ g | block, distribution = "asymptotic")
      out <- list(statistic = num(statistic(w)), df = num(w@statistic@df), p_value = num(pvalue(w)), strata_of_one_sample = single)
      if (single) { r <- kruskal_test(y ~ g | block, part, distribution = "asymptotic"); out$statistic_ranked_without <- num(statistic(r)); out$p_ranked_without <- num(pvalue(r)) }
      out })
}

# ------------------------------------------------------- ordinal regression
# Proportional-odds regression of the values as ordered categories; the
# likelihood-ratio test of the groups. Three sources: ordinal::clm, MASS::polr
# (three or more distinct values) and, for two distinct values, R's glm.
cc <- clm.control(gradTol = 1e-12, maxIter = 1000, convergence = "silent")
ordinal_expected <- function(d, standardise = TRUE, second_source = TRUE) {
  k <- kept_columns(d, standardise)
  if (length(k$interest) == 0) stop("aliased: the variable of interest is a combination of the covariates")
  o <- factor(d$y); if (nlevels(o) < 2) stop("the response has one value only")
  dat <- as.data.frame(k$X[, -1, drop = FALSE]); names(dat) <- paste0("c", seq_len(ncol(dat)))
  interest <- names(dat)[k$interest - 1]; others <- setdiff(names(dat), interest)
  full <- reformulate(names(dat), "o"); reduced <- if (length(others)) reformulate(others, "o") else o ~ 1
  dat$o <- o; df <- length(interest)
  test <- function(l1, l0) { lr <- 2 * (l1 - l0); list(lr = lr, p = pchisq(lr, df, lower.tail = FALSE)) }
  m1 <- clm(full, data = dat, control = cc); m0 <- clm(reduced, data = dat, control = cc)
  by_clm <- test(as.numeric(logLik(m1)), as.numeric(logLik(m0)))
  out <- list(interest_columns = df, columns = ncol(k$X), levels = nlevels(o), statistic = by_clm$lr, df = df, p_value = by_clm$p,
              beta = if (k$wanted == 1) num(m1$beta[interest]) else NA_real_, loglik = as.numeric(logLik(m1)), loglik_reduced = as.numeric(logLik(m0)),
              clm_code = m1$convergence$code, clm_max_gradient = m1$maxGradient, clm_condition = if (is.null(m1$cond.H)) NA_real_ else m1$cond.H, clm_iterations = m1$niter[1],
              clm_messages = txt(m1$convergence$messages))
  second <- if (!second_source) list(lr = NA_real_, p = NA_real_, source = "none") else tryCatch({
    if (nlevels(o) == 2) {
      g1 <- suppressWarnings(glm(full, binomial, dat, control = glm.control(epsilon = 1e-14, maxit = 1000)))
      g0 <- suppressWarnings(glm(reduced, binomial, dat, control = glm.control(epsilon = 1e-14, maxit = 1000)))
      c(test(as.numeric(logLik(g1)), as.numeric(logLik(g0))), list(source = "glm"))
    } else {
      p1 <- suppressWarnings(polr(full, dat, method = "logistic", control = list(reltol = 1e-14, maxit = 10000)))
      p0 <- suppressWarnings(polr(reduced, dat, method = "logistic", control = list(reltol = 1e-14, maxit = 10000)))
      c(test(as.numeric(logLik(p1)), as.numeric(logLik(p0))), list(source = "polr"))
    } }, error = function(e) list(lr = NA_real_, p = NA_real_, source = paste("failed:", conditionMessage(e))))
  c(out, list(second_statistic = second$lr, second_p_value = second$p, second_source = second$source, second_is_polr = second$source == "polr"))
}
for (name in names(DESIGNS)) { d <- DESIGNS[[name]]; if (stratified(d)) next
  case("ordinal_regression", d$category, name, "ordinal::clm(factor(y) ~ covariates + groups) against clm(factor(y) ~ covariates): 2 * (logLik - logLik), pchisq; MASS::polr or glm(binomial) likewise; numeric covariates standardised", design_input(d),
       { out <- ordinal_expected(d)
         raw <- tryCatch(ordinal_expected(d, standardise = FALSE), error = function(e) NULL)
         if (!is.null(raw)) out$raw_units_statistic <- raw$statistic
         out })
}

# ---------------------------------------------------------- Storey's q-values
# STAMP estimates pi_0 as qvalue's pi0est(p, lambda = seq(0.05, 0.95, 0.05),
# pi0.method = "bootstrap") does (the bootstrap of Storey, Taylor and
# Siegmund 2004 with its mean squared error in closed form, so nothing is
# drawn), and uses the estimate only if it can be trusted (pi_0 = 1
# otherwise). The lambdas are written as STAMP writes them, i / 20;
# `qvalue_pi0_seq` is the estimate with R's seq(), whose 0.15, 0.35 and
# others differ from i / 20 in the last digit.
LAMBDA <- (1:19) / 20
set.seed(20261130)
mixture <- function(m, share_null) { k <- round(m * share_null); sample(c(runif(k), rbeta(m - k, 0.3, 6))) }
PV <- list(
  ordinary_mixture_200 = list("ordinary", mixture(200, 0.7)),
  ordinary_mixture_1000 = list("ordinary", mixture(1000, 0.5)),
  violated_none_above_0.95_of_60 = list("violated", mixture(60, 0.8)),
  ordinary_mostly_null_500 = list("ordinary", mixture(500, 0.95)),
  too_few_one = list("too_few", 0.03),
  too_few_two = list("too_few", c(0.03, 0.6)),
  too_few_three = list("too_few", c(0.03, 0.6, 0.97)),
  too_few_ten = list("too_few", c(0.001, 0.008, 0.02, 0.04, 0.11, 0.3, 0.45, 0.62, 0.8, 0.99)),
  too_few_forty = list("too_few", mixture(40, 0.3)),
  violated_all_tied = list("violated", rep(0.37, 50)),
  violated_all_tied_at_a_lambda = list("violated", rep(0.25, 50)),
  violated_all_null = list("violated", runif(300)),
  violated_all_tiny = list("violated", 10^-runif(80, 4, 12)),
  violated_zero_and_one = list("violated", c(0, 0, 1e-8, 0.004, 0.02, 0.2, 0.41, 0.77, 1, 1, 1, mixture(60, 0.8))),
  violated_none_reach_0.95 = list("violated", (1:200) / 200 * 0.9),
  violated_discrete = list("violated", sample(c(rep(1, 120), rep(0.5, 40), rep(0.125, 25), rep(0.004, 15)))),
  violated_skewed_to_one = list("violated", rbeta(200, 5, 1)),
  outlier_one_extreme_among_null = list("outlier", c(runif(199), 1e-300)),
  outlier_one_extreme_in_mixture = list("outlier", c(mixture(199, 0.7), 1e-300)),
  outlier_one_large_among_tiny = list("outlier", c(10^-runif(99, 3, 9), 1)),
  outlier_two_extremes = list("outlier", c(mixture(118, 0.6), 1e-200, 1 - 1e-12)))
storey_case <- function(category, name, p) { m <- length(p)
  case("storey", category, name, "qvalue::pi0est(p, lambda = (1:19)/20, pi0.method = \"bootstrap\"); qvalue::pi0est(p, lambda = l) for each l; qvalue::qvalue(p, pi0 = that, lfdr.out = FALSE)$qvalues", list(p = v(p), lambda = v(LAMBDA)),
    { at <- lapply(LAMBDA, function(l) tryCatch({ pi0 <- pi0est(p, lambda = l)$pi0; list(pi0 = pi0, q = num(qvalue(p, pi0 = pi0, lfdr.out = FALSE)$qvalues)) }, error = function(e) list(pi0 = NA_real_, q = rep(NA_real_, m))))
      boot <- tryCatch(pi0est(p, lambda = LAMBDA, pi0.method = "bootstrap"), error = function(e) conditionMessage(e))
      by_seq <- tryCatch(pi0est(p, lambda = seq(0.05, 0.95, 0.05), pi0.method = "bootstrap")$pi0, error = function(e) NA_real_)
      whole <- tryCatch(num(qvalue(p, lambda = LAMBDA, pi0.method = "bootstrap", lfdr.out = FALSE)$qvalues), error = function(e) conditionMessage(e))
      default <- tryCatch(qvalue(p, lfdr.out = FALSE)$pi0, error = function(e) NA_real_)
      refused <- is.character(boot)
      list(pi0_at_lambda = v(sapply(at, function(a) a$pi0)), q_at_lambda = lapply(at, function(a) v(a$q)), q_pi0_1 = v(qvalue(p, pi0 = 1, lfdr.out = FALSE)$qvalues),
           pi0est_refused = refused, pi0est_refusal = if (refused) boot else "", qvalue_pi0 = if (refused) NA_real_ else boot$pi0, qvalue_pi0_seq = by_seq,
           # The estimate at each lambda as pi0est returns it (not capped), and which of them is the one it chose.
           qvalue_pi0_lambda = if (refused) v(rep(NA_real_, length(LAMBDA))) else v(boot$pi0.lambda),
           qvalue_chose = if (refused) v(rep(FALSE, length(LAMBDA))) else v(pmin(boot$pi0.lambda, 1) == boot$pi0),
           qvalue_q = if (is.character(whole)) NA_real_ else v(whole), qvalue_refused = is.character(whole), qvalue_refusal = if (is.character(whole)) whole else "",
           qvalue_default_pi0 = default, largest_p = max(p)) })
}
for (name in names(PV)) storey_case(PV[[name]][[1]], name, PV[[name]][[2]])

# ------------------------------------------------- the bootstrap interval
# STAMP's "DP: bootstrap": the percentile interval of the difference between
# the mean proportions, the samples of each group drawn with replacement
# from that group (for paired samples, the pairs are drawn). Reference:
# boot::boot (strata = the groups) and boot.ci(type = "perc"), or, for tiny
# groups, every bootstrap sample enumerated.
#
# Two percentile limits from different random draws differ by chance. The
# limit from N draws is the value at a share q of the bootstrap distribution
# (q = 0.05, 0.025, 0.005 and their complements), the share being off by a
# binomial error: `band` gives the values at q - d and q + d of the reference
# distribution, d five standard errors of the share (for STAMP's draws and
# for boot's, unless the distribution is exact) plus 2 / N for the
# convention of which ordered value is taken. STAMP's limit must lie in the
# band.
REPLICATES <- 200000
quantile_exact <- function(values, probabilities, u) { o <- order(values); values[o][which(cumsum(probabilities[o]) >= u - 1e-12)[1]] }
band <- function(q, n_stamp, quantile_at, n_reference = Inf) {
  d <- 5 * sqrt(q * (1 - q) * (1 / n_stamp + 1 / n_reference)) + 2 / n_stamp
  c(quantile_at(max(q - d, 0)), quantile_at(min(q + d, 1)))
}
# Exact distribution of the mean of a bootstrap sample of `x`.
resample_means <- function(x) { n <- length(x)
  sums <- rowSums(matrix(x[as.matrix(expand.grid(rep(list(seq_len(n)), n)))], ncol = n))
  t <- table(signif(sums / n, 12)); list(values = as.numeric(names(t)), probabilities = as.numeric(t) / n^n) }
interval_expected <- function(a, b, paired, n_stamp = REPLICATES, replicates = 199999) {
  n1 <- length(a); n2 <- length(b)
  out <- list(difference = mean(a) - mean(b))
  exact <- if (paired) n1 <= 6 else n1 <= 5 && n2 <= 5
  set.seed(1)
  bt <- if (paired) boot(a - b, function(d, i) sum(d[i]) / n1, R = replicates)
        else boot(c(a, b), function(x, i) { g <- i <= n1; sum(x[i][g]) / n1 - sum(x[i][!g]) / n2 }, R = replicates, strata = rep(1:2, c(n1, n2)))
  constant <- all(bt$t == bt$t[1])
  if (exact) {
    if (paired) dist <- resample_means(a - b)
    else { m1 <- resample_means(a); m2 <- resample_means(b)
      values <- signif(as.vector(outer(m1$values, m2$values, "-")), 12); probabilities <- as.vector(outer(m1$probabilities, m2$probabilities))
      s <- tapply(probabilities, values, sum); dist <- list(values = as.numeric(names(s)), probabilities = as.numeric(s)) }
    quantile_at <- function(u) quantile_exact(dist$values, dist$probabilities, u); n_reference <- Inf
  } else { quantile_at <- function(u) num(quantile(bt$t, u, type = 1)); n_reference <- replicates }
  for (coverage in c(0.90, 0.95, 0.99)) { tail <- (1 - coverage) / 2; label <- sprintf("%02.0f", 100 * coverage)
    ci <- if (constant) rep(bt$t[1], 2) else boot.ci(bt, conf = coverage, type = "perc")$percent[4:5]
    out[[paste0("boot_ci", label)]] <- v(ci)
    out[[paste0("lower_band", label)]] <- v(band(tail, n_stamp, quantile_at, n_reference))
    out[[paste0("upper_band", label)]] <- v(band(1 - tail, n_stamp, quantile_at, n_reference))
  }
  c(out, list(exact = exact, boot_replicates = replicates))
}
set.seed(20261130)
B <- list()
B$ordinary_normal <- list("ordinary", round(rnorm(12, 0.05, 0.012), 5), round(rnorm(10, 0.065, 0.014), 5))
B$ordinary_unequal_spread <- list("ordinary", round(rnorm(9, 0.02, 0.003), 5), round(rnorm(15, 0.03, 0.018), 5))
B$ordinary_forty <- list("ordinary", round(rbeta(40, 2, 30), 5), round(rbeta(40, 3, 30), 5))
B$too_few_one_and_five <- list("too_few", c(0.042), c(0.031, 0.056, 0.044, 0.060, 0.052))
B$too_few_two_and_two <- list("too_few", c(0.042, 0.051), c(0.063, 0.079))
B$too_few_three_and_two <- list("too_few", c(0.042, 0.051, 0.033), c(0.063, 0.079))
B$too_few_one_and_one <- list("too_few", c(0.042), c(0.063))
B$too_few_four_and_five <- list("too_few", c(0.042, 0.051, 0.033, 0.047), c(0.063, 0.079, 0.055, 0.049, 0.071))
B$violated_zero_inflated <- list("violated", c(0, 0, 0, 0, 0.0002, 0, 0.0051, 0, 0, 0.019, 0, 0), c(0, 0.003, 0, 0.008, 0.022, 0, 0.0004, 0.061, 0, 0.009))
B$violated_many_ties <- list("violated", c(1, 1, 2, 2, 2, 3, 3, 4) / 100, c(2, 2, 3, 3, 3, 4, 4, 4, 5) / 100)
B$violated_constant_group <- list("violated", rep(0.025, 5), c(0.011, 0.032, 0.027, 0.040, 0.022, 0.036))
B$violated_both_constant <- list("violated", rep(0.025, 4), rep(0.04, 5))
B$violated_all_zero <- list("violated", rep(0, 4), rep(0, 5))
B$outlier_one <- list("outlier", c(B$ordinary_normal[[2]][-1], 0.96), B$ordinary_normal[[3]])
B$outlier_both_groups <- list("outlier", c(B$ordinary_normal[[2]][-1], 0.96), c(B$ordinary_normal[[3]][-1], 1e-7, 0.88))
B$outlier_tiny_scale <- list("outlier", c(1e-7, 2e-7, 1.5e-7, 3e-7, 2.2e-7, 9e-3), c(4e-7, 5e-7, 3.5e-7, 6e-7, 4.1e-7, 5.2e-7))
for (name in names(B)) { g <- B[[name]]
  case("bootstrap_ci", g[[1]], name, "boot::boot(c(group1, group2), difference of the means, R = 199999, strata = groups); boot::boot.ci(type = \"perc\", conf = c(0.90, 0.95, 0.99)); every bootstrap sample enumerated if both groups have at most 5 samples",
       list(group1 = v(g[[2]]), group2 = v(g[[3]]), replicates = REPLICATES), interval_expected(g[[2]], g[[3]], FALSE))
}
base <- round(rnorm(14, 0.05, 0.015), 5)
BP <- list()
BP$ordinary <- list("ordinary", base, round(base + rnorm(14, 0.006, 0.008), 5))
many <- round(rnorm(60, 0.05, 0.015), 5)
BP$ordinary_sixty_pairs <- list("ordinary", many, round(many + rnorm(60, 0.003, 0.01), 5))
BP$too_few_two_pairs <- list("too_few", c(0.042, 0.051), c(0.050, 0.064))
BP$too_few_three_pairs <- list("too_few", c(0.042, 0.051, 0.039), c(0.050, 0.064, 0.037))
BP$too_few_five_pairs <- list("too_few", c(0.042, 0.051, 0.039, 0.060, 0.028), c(0.050, 0.064, 0.037, 0.069, 0.035))
BP$violated_zero_differences <- list("violated", c(1, 2, 3, 4, 5, 6, 7, 8, 9, 10) / 100, c(1, 2, 3, 5, 5.5, 8, 6, 9.5, 12, 10) / 100)
BP$violated_constant_difference <- list("violated", c(1, 2, 3, 4, 5, 6, 7) / 100, c(2, 3, 4, 5, 6, 7, 8) / 100)
BP$violated_no_difference <- list("violated", c(1, 2, 3, 4, 5, 6, 7) / 100, c(1, 2, 3, 4, 5, 6, 7) / 100)
BP$violated_zero_inflated <- list("violated", c(0, 0, 0, 0.004, 0, 0.012, 0, 0, 0.0005, 0, 0.022, 0), c(0, 0.003, 0, 0.009, 0, 0.006, 0, 0.014, 0.005, 0, 0.063, 0))
BP$outlier_one_pair <- list("outlier", c(base[-1], 0.031), c(BP$ordinary[[3]][-1], 0.74))
BP$outlier_one_subject <- list("outlier", c(base[-1], 0.90), c(BP$ordinary[[3]][-1], 0.905))
for (name in names(BP)) { g <- BP[[name]]
  case("bootstrap_ci_paired", g[[1]], name, "boot::boot(group1 - group2, mean, R = 199999); boot::boot.ci(type = \"perc\", conf = c(0.90, 0.95, 0.99)); every bootstrap sample enumerated for at most 6 pairs",
       list(group1 = v(g[[2]]), group2 = v(g[[3]]), replicates = REPLICATES), interval_expected(g[[2]], g[[3]], TRUE))
}

# ------------------------------------------- White's non-parametric t-test
# Metastats (White, Nagarajan and Pop 2009), as its authors' detect_DA_features.r
# (last modified 4/14/2009) carries it out: proportions of each sample's
# total, Welch's t statistic, B random relabellings of the samples, the null
# statistics of all frequently observed features pooled when either group
# has fewer than 8 samples, and fisher.test on the counts summed over each
# group for features seen fewer times than the group has samples. In place
# of B random relabellings every split of the samples into the two groups
# is enumerated (each is as likely as any other under a random
# relabelling), which gives the exact p-values that the Monte Carlo ones
# estimate. This is `white_case` of reference_values.R, returning its
# values. "More extreme" means strictly greater; a split that reproduces
# the observed values gives the observed statistic up to rounding and is
# not counted (relative tolerance 1e-9, as in STAMP), and the script stops
# if any other split comes within 1e-6 of it. Without variance in either
# group the statistic is the difference over 1e-6 (STAMP v2's rule).
white_t <- function(x, y) { d <- mean(x) - mean(y); s <- sqrt(var(x) / length(x) + var(y) / length(y)); if (s == 0) d / 1e-6 else d / s }
WHITE_REPLICATES <- 20000
white_expected <- function(counts, n1) {
  n <- ncol(counts); n2 <- n - n1; totals <- colSums(counts); P <- sweep(counts, 2, totals, "/"); rows <- nrow(P)
  # R's own refusal for a group of one sample (Metastats gives NA).
  if (n1 < 2 || n2 < 2) t.test(P[1, 1:n1], P[1, (n1 + 1):n])
  s1 <- rowSums(counts[, 1:n1, drop = FALSE]); s2 <- rowSums(counts[, (n1 + 1):n, drop = FALSE])
  frequent <- which(s1 >= n1 | s2 >= n2); sparse <- which(s1 < n1 & s2 < n2); pooled <- n1 < 8 || n2 < 8
  t_obs <- sapply(1:rows, function(i) white_t(P[i, 1:n1], P[i, (n1 + 1):n]))
  splits <- combn(n, n1)
  null <- matrix(sapply(1:ncol(splits), function(k) { g <- splits[, k]; sapply(1:rows, function(i) white_t(P[i, g], P[i, -g])) }), nrow = rows)
  near <- function(a, b) abs(a - b) > 1e-9 * abs(b) & abs(a - b) <= 1e-6 * abs(b)
  one <- two <- rep(NA_real_, rows); fisher_two <- fisher_one <- lower <- upper <- estimate <- rep(NA_real_, rows)
  lower_band <- upper_band <- matrix(NA_real_, rows, 2)
  for (i in frequent) { t <- t_obs[i]
    pool <- if (pooled) null[frequent, , drop = FALSE] else null[i, , drop = FALSE]
    stopifnot(!any(near(abs(pool), abs(t))), !any(near(pool, t)))
    two[i] <- mean(abs(pool) > abs(t) * (1 + 1e-9)); one[i] <- mean(pool > t + 1e-9 * abs(t))
    a <- P[i, 1:n1]; b <- P[i, (n1 + 1):n]; set.seed(1)
    bt <- boot(c(a, b), function(x, k) { g <- k <= n1; sum(x[k][g]) / n1 - sum(x[k][!g]) / n2 }, R = 49999, strata = rep(1:2, c(n1, n2)))
    quantile_at <- function(u) num(quantile(bt$t, u, type = 1))
    lower_band[i, ] <- band(0.025, WHITE_REPLICATES, quantile_at, 49999); upper_band[i, ] <- band(0.975, WHITE_REPLICATES, quantile_at, 49999)
  }
  for (i in sparse) { N1 <- sum(totals[1:n1]); N2 <- sum(totals[(n1 + 1):n]); m <- matrix(c(s1[i], N1 - s1[i], s2[i], N2 - s2[i]), 2)
    ci <- BinomDiffCI(s1[i], N1, s2[i], N2, method = "waldcc")
    fisher_two[i] <- fisher.test(m)$p.value
    fisher_one[i] <- min(fisher.test(m, alternative = "less")$p.value, fisher.test(m, alternative = "greater")$p.value)
    estimate[i] <- 100 * ci[1]; lower[i] <- 100 * ci[2]; upper[i] <- 100 * ci[3]
  }
  list(pooled = pooled, splits = ncol(splits), is_sparse = v(seq_len(rows) %in% sparse), t = v(t_obs), effect = v(100 * (rowMeans(P[, 1:n1, drop = FALSE]) - rowMeans(P[, (n1 + 1):n, drop = FALSE]))),
       exact_two_sided = v(two), exact_greater = v(one), fisher_two_sided = v(fisher_two), fisher_one_sided = v(fisher_one),
       waldcc_estimate = v(estimate), waldcc_lower = v(lower), waldcc_upper = v(upper),
       ci95_lower_band = lapply(1:rows, function(i) v(lower_band[i, ])), ci95_upper_band = lapply(1:rows, function(i) v(upper_band[i, ])))
}
# Rows are features; a last row makes each sample's count up to its total.
other <- function(m, totals) rbind(m, totals - colSums(m))
W <- list()
W$ordinary_four_and_five <- list("ordinary", 4, other(rbind(
  c(120, 135, 110, 128,  80, 95, 70, 88, 92), c(50, 62, 45, 58, 52, 60, 47, 49, 57), c(10, 14, 3, 9, 18, 25, 12, 20, 16),
  c(0, 1, 0, 0, 0, 0, 1, 0, 1), c(3, 0, 7, 1, 0, 2, 0, 0, 1)), c(1000, 1200, 900, 1100, 1000, 1300, 950, 1050, 1150)))
W$ordinary_eight_and_nine <- list("ordinary", 8, other(rbind(
  c(130, 142, 118, 125, 150, 137, 121, 133,  101,  95, 112,  88, 104,  99, 107,  92, 110),
  c( 40,  52,  35,  47,  60,  38,  44,  51,   36,  42,  30,  39,  45,  33,  41,  37,  48),
  c( 20,  25,  18,  30,  22,  27,  19,  24,   23,  21,  28,  19,  26,  24,  20,  29,  22),
  c(  0,   1,   0,   0,   2,   0,   0,   1,    1,   0,   0,   0,   0,   1,   0,   0,   0),
  c(  5,   0,   3,   9,   0,   2,   7,   1,    0,   4,   0,   0,   6,   1,   0,   0,   2)),
  c(1000, 1100, 950, 1050, 1200, 1020, 980, 1080,  1000, 990, 1010, 970, 1060, 1030, 1040, 960, 1100)))
W$too_few_two_and_two <- list("too_few", 2, other(rbind(c(120, 135, 80, 95), c(50, 62, 52, 61), c(0, 1, 0, 0)), c(1000, 1200, 1050, 1300)))
W$too_few_two_and_three <- list("too_few", 2, other(rbind(c(120, 135, 80, 95, 71), c(50, 62, 52, 61, 47), c(1, 0, 0, 1, 0)), c(1000, 1200, 1050, 1300, 950)))
W$too_few_three_and_three <- list("too_few", 3, other(rbind(c(120, 135, 111, 80, 95, 71), c(50, 62, 44, 52, 61, 47), c(9, 14, 3, 18, 25, 12)), c(1000, 1200, 900, 1050, 1300, 950)))
W$too_few_one_and_three <- list("too_few", 1, other(rbind(c(120, 80, 95, 71), c(50, 52, 61, 47)), c(1000, 1050, 1300, 950)))
W$too_few_three_and_one <- list("too_few", 3, other(rbind(c(120, 80, 95, 71), c(50, 52, 61, 47)), c(1000, 1050, 1300, 950)))
W$violated_zero_inflated <- list("violated", 5, other(rbind(
  c(0, 0, 31, 0, 2,   0, 0, 0, 7, 0, 0), c(0, 12, 0, 0, 0,   0, 44, 3, 0, 0, 90), c(5, 0, 0, 8, 0,   0, 0, 0, 0, 0, 1),
  c(0, 0, 0, 1, 0,   0, 1, 0, 0, 0, 0), c(0, 0, 0, 0, 0,   0, 0, 0, 0, 0, 0)), c(1000, 1200, 900, 1100, 1000, 1300, 950, 1050, 1150, 1010, 990)))
W$violated_tied_proportions <- list("violated", 4, other(rbind(
  c(10, 10, 20, 20, 20, 30, 30, 30, 40), c(50, 50, 50, 50, 50, 50, 50, 50, 50), c(10, 10, 10, 10, 30, 30, 30, 30, 30),
  c(1, 1, 0, 0, 0, 0, 0, 0, 0)), rep(1000, 9)))
W$violated_skewed_eight_and_eight <- list("violated", 8, other(rbind(
  c(1, 0, 3, 250, 0, 2, 9, 0,   0, 14, 1, 0, 0, 77, 2, 5), c(0, 0, 0, 0, 0, 0, 0, 0,   3, 9, 14, 2, 30, 8, 11, 6),
  c(20, 20, 20, 20, 20, 20, 20, 20,   20, 20, 20, 20, 20, 20, 20, 20), c(1, 0, 0, 0, 0, 2, 0, 0,   0, 0, 1, 0, 0, 0, 0, 0)), rep(1000, 16)))
W$outlier_four_and_five <- list("outlier", 4, other(rbind(
  c(120, 135, 110, 128,  80, 95, 70, 88, 9200), c(50, 6200, 45, 58, 52, 60, 47, 49, 57), c(10, 14, 3, 9, 18, 25, 12, 20, 16),
  c(0, 1, 0, 0, 0, 0, 1, 0, 1)), c(1000, 7400, 900, 1100, 1000, 1300, 950, 1050, 10300)))
W$outlier_eight_and_eight <- list("outlier", 8, other(rbind(
  c(130, 142, 118, 125, 150, 137, 121, 8133,  101,  95, 112,  88, 104,  99, 107,  92),
  c( 40,  52,  35,  47,  60,  38,  44,  51,   36,  42,  30,  39,  45,  33,  41, 9937),
  c( 20,  25,  18,  30,  22,  27,  19,  24,   23,  21,  28,  19,  26,  24,  20,  29),
  c(  0,   1,   0,   0,   2,   0,   0,   1,    1,   0,   0,   0,   0,   1,   0,   0)),
  c(1000, 1100, 950, 1050, 1200, 1020, 980, 9080,  1000, 990, 1010, 970, 1060, 1030, 1040, 10960)))
for (name in names(W)) { w <- W[[name]]; counts <- w[[3]]
  case("white", w[[1]], name, "Metastats detect_DA_features.r (White, Nagarajan and Pop 2009) with every split enumerated (white_case of reference_values.R); t.test, fisher.test, DescTools::BinomDiffCI(method = \"waldcc\"), boot::boot",
       list(counts = lapply(seq_len(nrow(counts)), function(i) v(counts[i, ])), size1 = w[[2]], replicates = WHITE_REPLICATES), white_expected(counts, w[[2]]))
}

# ------------------------------------------------- a real data set: glacier
# The 158 glacier-fed stream samples of examples/GlacierFedStreams, every
# family (the table as cases_glacier.R builds it: unclassified sequences
# count in the totals and are not features), with the designs above.
# Samples without a value for a covariate are left out. Ordinal regression
# (clm, a threshold for every distinct value) is run on the 200 most
# abundant families only, to keep this script within minutes; the limits of
# Firth's intervals are logistf's own at 95%.
dir <- "../../examples/GlacierFedStreams/"
spf <- read.delim(paste0(dir, "glacier_streams.spf.gz"), check.names = FALSE, quote = "", stringsAsFactors = FALSE)
meta <- read.delim(paste0(dir, "glacier_streams.metadata.tsv"), check.names = FALSE, quote = "", stringsAsFactors = FALSE)
counts_all <- as.matrix(spf[, 8:ncol(spf)])
counts <- rowsum(counts_all, apply(spf[, c("Domain", "Phylum", "Class", "Order", "Family")], 1, paste, collapse = "|"), reorder = FALSE)
totals <- colSums(counts_all)
counts <- counts[!grepl("unclassified", sub(".*\\|", "", rownames(counts)), ignore.case = TRUE), ]
percent <- sweep(counts, 2, totals, "/") * 100
meta <- meta[match(colnames(percent), meta[[1]]), ]; stopifnot(all(meta[[1]] == colnames(percent)))
abundant <- order(-rowMeans(percent))[1:200]
cat(nrow(percent), "families,", ncol(percent), "samples\n")
# The design: the samples with every value, in the order of their groups.
glacier_design <- function(covariates, group = NULL, levels = NULL, field = NULL) {
  keep <- rep(TRUE, nrow(meta)); for (f in c(covariates, field)) keep <- keep & !is.na(meta[[f]]) & meta[[f]] != ""
  if (!is.null(group)) { g <- match(meta[[group]], levels); keep <- keep & !is.na(g); rows <- which(keep)[order(g[keep])]
  } else rows <- which(keep)
  list(rows = rows, samples = meta[[1]][rows], sizes = if (is.null(group)) NULL else as.numeric(table(factor(meta[[group]][rows], levels = levels))),
       covs = setNames(lapply(covariates, function(f) meta[[f]][rows]), covariates), x = if (is.null(field)) NULL else meta[[field]][rows])
}
glacier_case <- function(method, id, call, design, families, one) {
  d0 <- design; input <- design_input(c(design, list(y = numeric(0)))); input$y <- NULL
  input$samples <- txt(design$samples); input$features <- txt(rownames(percent)[families])
  started <- Sys.time()
  case(method, "dataset", id, call, input, {
    rs <- lapply(families, function(i) { d <- d0; d$y <- num(percent[i, d0$rows]); suppressWarnings(tryCatch(one(d), error = function(e) list(refused = TRUE))) })
    fields <- unique(unlist(lapply(rs, names))); fields <- setdiff(fields, "refused")
    out <- list(ran = v(sapply(rs, function(r) is.null(r$refused))))
    for (f in fields) { width <- max(sapply(rs, function(r) length(r[[f]])))
      out[[f]] <- if (width == 1) v(sapply(rs, function(r) if (is.null(r[[f]])) NA_real_ else as.numeric(r[[f]])))
                  else lapply(rs, function(r) v(if (is.null(r[[f]])) rep(NA_real_, width) else r[[f]])) }
    out })
  cat(method, id, round(as.numeric(difftime(Sys.time(), started, units = "secs"))), "s\n")
}
all_families <- seq_len(nrow(percent))
pick <- function(r, names) r[intersect(names, names(r))]
lm_one <- function(d) { r <- lm_expected(d); r$partial_eta2_desctools <- NULL; pick(r, c("p_f", "partial_eta2", "df_residual", "estimate", "std_error", "p_two_sided", "p_greater", "ci95")) }
firth_one <- function(d) { if (length(unique(d$y > 0)) < 2) stop("present in every sample or in none")
  pick(firth_expected(d, limits = FALSE), c("statistic", "df", "p_value", "estimate", "ci95", "ci95_confirmed", "ci95_by_definition", "iterations")) }
# clm does not converge for a few families ("Model failed to converge", code -1, or an error): MASS::polr then.
ordinal_one <- function(d) { r <- tryCatch(ordinal_expected(d, second_source = FALSE), error = function(e) NULL)
  if (!is.null(r) && r$clm_code >= 0) return(c(pick(r, c("statistic", "df", "p_value", "clm_code")), list(by_polr = FALSE)))
  k <- kept_columns(d, TRUE); dat <- as.data.frame(k$X[, -1, drop = FALSE]); names(dat) <- paste0("c", seq_len(ncol(dat)))
  others <- setdiff(names(dat), names(dat)[k$interest - 1]); dat$o <- factor(d$y)
  lr <- 2 * (as.numeric(logLik(polr(o ~ ., dat, method = "logistic", control = list(reltol = 1e-14, maxit = 10000)))) -
             as.numeric(logLik(polr(reformulate(others, "o"), dat, method = "logistic", control = list(reltol = 1e-14, maxit = 10000)))))
  list(statistic = lr, df = length(k$interest), p_value = pchisq(lr, length(k$interest), lower.tail = FALSE), clm_code = if (is.null(r)) NA_real_ else r$clm_code, by_polr = TRUE) }
reach <- c("Upstream", "Downstream"); ranges <- sort(unique(meta$Mountain_range))
two <- glacier_design(c("Water_temp_C", "Hemisphere"), "Reach", reach)
glacier_case("glacier_linear_model", "reach_given_temperature_hemisphere", "per family: lm(percent ~ Water_temp_C + Hemisphere + Reach): summary, confint, anova against the model without Reach", two, all_families, lm_one)
glacier_case("glacier_firth_logistic", "reach_given_temperature_hemisphere", "per family: logistf::logistf(percent > 0 ~ Water_temp_C + Hemisphere + Reach), logistftest(test = Reach); Water_temp_C standardised", two, all_families, firth_one)
strata <- glacier_design("Hemisphere", "Reach", reach)
glacier_case("glacier_stratified_wilcoxon", "reach_within_hemisphere", "per family: coin::wilcox_test(percent ~ Reach | Hemisphere, distribution = \"asymptotic\")", strata, all_families, function(d) {
  g <- factor(rep(1:2, d$sizes)); block <- factor(d$covs[[1]]); y <- d$y; w <- wilcox_test(y ~ g | block, distribution = "asymptotic")
  list(z = num(statistic(w)), p_two_sided = num(pvalue(w))) })
glacier_case("glacier_ordinal_regression", "reach_given_ph", "per family (the 200 most abundant): ordinal::clm(factor(percent) ~ pH + Reach) against clm(factor(percent) ~ pH); pH standardised",
             glacier_design("pH", "Reach", reach), abundant, ordinal_one)
many <- glacier_design("Water_temp_C", "Mountain_range", ranges)
glacier_case("glacier_linear_model", "ranges_given_temperature", "per family: anova(lm(percent ~ Water_temp_C), lm(percent ~ Water_temp_C + Mountain_range))", many, all_families, lm_one)
glacier_case("glacier_firth_logistic", "ranges_given_temperature", "per family: logistf::logistf(percent > 0 ~ Water_temp_C + Mountain_range), logistftest(test = Mountain_range); Water_temp_C standardised", many, all_families, firth_one)
glacier_case("glacier_ordinal_regression", "ranges_given_temperature", "per family (the 200 most abundant): ordinal::clm(factor(percent) ~ Water_temp_C + Mountain_range) against clm(factor(percent) ~ Water_temp_C); Water_temp_C standardised",
             many, abundant, ordinal_one)
glacier_case("glacier_partial_correlation", "ph_given_temperature", "per family: ppcor::pcor.test(percent, pH, Water_temp_C)", glacier_design("Water_temp_C", field = "pH"), all_families, function(d) {
  if (var(d$y) == 0) stop("no variation"); r <- pcor.test(d$y, d$x, d$covs[[1]]); list(estimate = r$estimate, p_value = r$p.value) })
# Storey's q-values of the Welch p-values of the reaches (families that do not vary at all have p = 1, as in cases_glacier.R).
up <- meta$Reach == "Upstream"; down <- meta$Reach == "Downstream"
welch_p <- sapply(all_families, function(i) { a <- percent[i, up]; b <- percent[i, down]; if (var(a) == 0 && var(b) == 0) 1 else t.test(a, b)$p.value })
storey_case("dataset", "glacier_reach_welch", welch_p)

write_cases("values/adjusted.json", "tests/reference/cases_adjusted.R", c("logistf", "coin", "ordinal", "MASS", "ppcor", "qvalue", "boot", "DescTools"))
