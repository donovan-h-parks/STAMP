# Reference values from Python packages, for the methods whose best trusted
# source is SciPy, statsmodels, scikit-bio or Matplotlib rather than R:
#
#   values/python.json       -> crates/stamp-core/tests/reference_python.rs
#   values/python_plot.json  -> crates/stamp-plot/tests/reference_plot_statistics.rs
#                               and the reference tests inside multi_box.rs and
#                               scatter.rs (functions that are not public)
#
# Run with:  cd tests/reference && pixi run python cases_python.py
# (about five minutes, most of it SciPy's studentized range; add "core" or
# "plot" to write only one of the files)
#
# The layout of the files is that of common.R: every case is one call of a
# trusted function on one data set (method, category, the call as text, the
# input, and what the function returned or the error it gave). Data sets are
# small and fixed: they are drawn with a seeded generator, rounded, and
# written to the file.
import json
import math
import subprocess
import tempfile
import warnings
from importlib.metadata import version

import numpy as np
import scipy
from scipy import stats
from scipy.cluster import hierarchy
from scipy.spatial.distance import pdist, squareform

CATEGORIES = ("ordinary", "too_few", "violated", "outlier", "function")
_cases = []


def plain(value):
    """A value as JSON can hold it: non-finite numbers are text, as in common.R."""
    if isinstance(value, dict):
        return {key: plain(v) for key, v in value.items()}
    if isinstance(value, (list, tuple)):
        return [plain(v) for v in value]
    if isinstance(value, np.ndarray):
        return plain(value.tolist())
    if isinstance(value, (bool, np.bool_)):
        return bool(value)
    if isinstance(value, (int, np.integer)):
        return int(value)
    if isinstance(value, (float, np.floating)):
        value = float(value)
        if math.isnan(value):
            return "NaN"
        if math.isinf(value):
            return "Inf" if value > 0 else "-Inf"
        return value
    if value is None or isinstance(value, str):
        return value
    raise TypeError(f"cannot write {type(value)}")


def case(method, category, name, call, inputs, compute):
    """Registers one reference case; `compute` returns the expected values."""
    assert category in CATEGORIES, category
    entry = {"id": f"{method}/{name}", "method": method, "category": category, "call": call, "input": plain(inputs)}
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        try:
            entry["expected"] = plain(compute())
        except Exception as error:  # the source's refusal is the reference
            entry["refused"] = f"{type(error).__name__}: {error}"
    messages = sorted({str(w.message).strip() for w in caught})
    if messages:
        entry["warnings"] = messages
    _cases.append(entry)


def write_cases(path, packages, extra=None):
    global _cases
    ids = [c["id"] for c in _cases]
    duplicates = {i for i in ids if ids.count(i) > 1}
    assert not duplicates, f"duplicate case ids: {duplicates}"
    source = {"Python": ".".join(map(str, __import__("sys").version_info[:3]))}
    source.update({p: version(p) for p in packages})
    source.update(extra or {})
    doc = {"generated_by": "tests/reference/cases_python.py", "source": source, "cases": _cases}
    # Compressed, as the R scripts write theirs; the tests read the .json.gz.
    # No time stamp, so that unchanged values give an unchanged file.
    import gzip
    import io

    with gzip.GzipFile(path + ".gz", "wb", mtime=0) as packed:
        with io.TextIOWrapper(packed, encoding="utf-8", newline="\n") as out:
            json.dump(doc, out, indent=1, allow_nan=False)
            out.write("\n")
    print(len(_cases), "cases written to", path + ".gz")
    _cases = []


def rounded(values, digits=4):
    return np.round(np.asarray(values, dtype=float), digits)


def sixty_fourths(values):
    """Values that are exact in binary, so that differences are exact and
    ties are the same ties in every language."""
    return np.round(np.asarray(values, dtype=float) * 64) / 64


# ---------------------------------------------------------------------------
# 1. The studentized range distribution
# ---------------------------------------------------------------------------
# R's ptukey/qtukey are accurate to four or five digits and worse at small
# degrees of freedom, so SciPy is the reference. For two groups the
# distribution is known in closed form, |t| * sqrt(2), which checks both.
def studentized_range_cases():
    q = [0.1, 0.5, 1.0, 2.0, 3.0, 4.0, 5.0, 7.0, 10.0, 20.0, 50.0]
    p = [0.1, 0.5, 0.9, 0.95, 0.99, 0.999]
    for k in [2, 3, 4, 5, 10, 20, 50, 100]:
        # SciPy takes the limit of infinite degrees of freedom from 100000
        # on (an error of 3e-6 there, by the closed form for two groups), so
        # the grid stops short of it.
        for df in [1.5, 2, 3, 5, 10, 30, 120, 1000, 20000]:
            case("studentized_range_cdf", "function", f"k{k}_df{df}",
                 "scipy.stats.studentized_range.cdf(q, k, df); .sf(q, k, df)",
                 {"k": k, "df": df, "q": q},
                 lambda: {"cdf": stats.studentized_range.cdf(q, k, df), "sf": stats.studentized_range.sf(q, k, df)})
            case("studentized_range_ppf", "function", f"k{k}_df{df}",
                 "scipy.stats.studentized_range.ppf(p, k, df)",
                 {"k": k, "df": df, "p": p},
                 lambda: {"q": stats.studentized_range.ppf(p, k, df)})
    root2 = math.sqrt(2.0)
    for df in [1, 1.5, 2, 3, 5, 10, 30, 120, 1000, 20000, 30000, 100000, 1e6]:
        case("studentized_range_two_groups", "function", f"df{df}",
             "2 * scipy.stats.t.cdf(q / sqrt(2), df) - 1; 2 * t.sf(q / sqrt(2), df); sqrt(2) * t.ppf((1 + p) / 2, df)",
             {"df": df, "q": q, "p": p},
             lambda: {"cdf": 2 * stats.t.cdf(np.array(q) / root2, df) - 1,
                      "sf": 2 * stats.t.sf(np.array(q) / root2, df),
                      "q": root2 * stats.t.ppf((1 + np.array(p)) / 2, df),
                      # What SciPy's studentized range gives for the same.
                      "scipy_cdf": stats.studentized_range.cdf(q, 2, df)})


# ---------------------------------------------------------------------------
# 2. Tukey-Kramer and Games-Howell
# ---------------------------------------------------------------------------
def post_hoc_groups():
    rng = np.random.default_rng(20261130)
    normal = lambda mean, sd, n: rounded(rng.normal(mean, sd, n))
    sets = [
        ("ordinary", "three_groups", [normal(5, 1, 8), normal(6, 1, 10), normal(8, 1.5, 12)]),
        ("ordinary", "four_equal_groups", [normal(m, 1, 6) for m in (2, 2.5, 4, 4.2)]),
        ("ordinary", "six_groups_unequal_spread", [normal(m, s, n) for m, s, n in
                                                  [(1, .2, 5), (1.2, 1, 9), (3, .5, 7), (3, 2, 12), (5, .1, 4), (0, 1, 6)]]),
        ("too_few", "three_groups_of_two", [normal(5, 1, 2), normal(7, 1, 2), normal(10, 1, 2)]),
        ("too_few", "two_groups_of_two", [normal(5, 1, 2), normal(8, 1, 2)]),
        ("too_few", "sizes_2_2_3", [normal(5, 1, 2), normal(7, 1, 2), normal(6, 2, 3)]),
        ("too_few", "sizes_3_2", [normal(1, 1, 3), normal(4, 1, 2)]),
        ("too_few", "a_group_of_one", [normal(5, 1, 1), normal(7, 1, 4), normal(6, 2, 3)]),
        ("too_few", "every_group_of_one", [np.array([1.0]), np.array([2.5]), np.array([4.0])]),
        ("violated", "ties_and_zeros", [np.array([0, 0, 0, 1, 1, 2.0]), np.array([0, 0, 3, 3, 3.0]), np.array([2, 2, 2, 5, 5, 5, 5.0])]),
        ("violated", "one_constant_group", [np.array([2.0, 2, 2, 2]), normal(3, 1, 5), normal(5, 1, 6)]),
        ("violated", "constant_groups_that_differ", [np.array([1.0, 1, 1]), np.array([2.0, 2, 2]), np.array([4.0, 4, 4, 4])]),
        ("violated", "every_value_equal", [np.array([3.0, 3, 3]), np.array([3.0, 3, 3, 3]), np.array([3.0, 3])]),
        ("violated", "identical_groups", [np.array([1.5, 2.25, 4.0, 3.5])] * 3),
        ("violated", "skewed_unequal_variances", [rounded(rng.lognormal(0, 1.5, 7)), rounded(rng.lognormal(1, .2, 9)), rounded(rng.exponential(.1, 5))]),
        ("outlier", "one_extreme_value", [np.append(normal(5, 1, 7), 500.0), normal(6, 1, 8), normal(8, 1, 8)]),
        ("outlier", "outliers_both_ways", [np.append(normal(5, 1, 5), -1e4), np.append(normal(6, 1, 6), 1e4), normal(8, 1, 6)]),
        ("outlier", "outlier_in_small_groups", [np.array([1.0, 1e6]), normal(3, 1, 2), normal(5, 1, 2)]),
    ]
    return sets


def post_hoc_cases():
    import pandas as pd
    import scikit_posthocs
    from statsmodels.stats.multicomp import pairwise_tukeyhsd

    for method, equal_var in [("tukey_kramer", True), ("games_howell", False)]:
        for category, name, groups in post_hoc_groups():
            k = len(groups)
            pairs = [(i, j) for i in range(k) for j in range(i + 1, k)]

            def compute():
                result = stats.tukey_hsd(*groups, equal_var=equal_var)
                out = {"p": [result.pvalue[i, j] for i, j in pairs],
                       "difference_i_minus_j": [result.statistic[i, j] for i, j in pairs]}
                for coverage, key in [(0.90, "ci90"), (0.95, "ci95"), (0.99, "ci99")]:
                    ci = result.confidence_interval(coverage)
                    out[key] = [[ci.low[i, j], ci.high[i, j]] for i, j in pairs]
                # Second and third opinions on the p-values.
                labels = np.repeat([f"g{i + 1:02d}" for i in range(k)], [len(g) for g in groups])
                values = np.concatenate(groups)
                try:
                    other = pairwise_tukeyhsd(values, labels, use_var="equal" if equal_var else "unequal")
                    out["p_statsmodels"] = list(other.pvalues)
                except Exception as error:
                    out["p_statsmodels_refused"] = str(error)
                if not equal_var:
                    try:
                        frame = pd.DataFrame({"value": values, "group": labels})
                        table = scikit_posthocs.posthoc_games_howell(frame, val_col="value", group_col="group")
                        out["p_scikit_posthocs"] = [table.iloc[i, j] for i, j in pairs]
                    except Exception as error:
                        out["p_scikit_posthocs_refused"] = str(error)
                return out

            case(method, category, name,
                 f"scipy.stats.tukey_hsd(*groups, equal_var={equal_var}): .pvalue, .statistic, .confidence_interval(0.90 / 0.95 / 0.99)",
                 {"groups": groups, "pairs": [[i + 1, j + 1] for i, j in pairs]}, compute)


# ---------------------------------------------------------------------------
# 3. The Sidak correction
# ---------------------------------------------------------------------------
def sidak_cases():
    from statsmodels.stats.multitest import multipletests

    rng = np.random.default_rng(3)
    sets = [
        ("ordinary", "ten_p_values", rounded(rng.uniform(0, 1, 10) ** 2, 6)),
        ("ordinary", "forty_p_values", rounded(rng.uniform(0, 1, 40) ** 3, 8)),
        ("too_few", "one_p_value", np.array([0.03])),
        ("too_few", "two_p_values", np.array([0.03, 0.6])),
        ("violated", "zeros_ones_and_ties", np.array([0.0, 0.0, 1.0, 1.0, 0.2, 0.2, 0.2, 0.5])),
        ("violated", "every_p_value_one", np.ones(5)),
        ("outlier", "tiny_p_values", np.array([1e-300, 1e-100, 1e-20, 1e-17, 1e-16, 1e-12, 1e-8, 0.4, 0.99])),
        ("outlier", "one_tiny_among_a_thousand", np.append(rounded(rng.uniform(0.05, 1, 999), 6), 1e-30)),
    ]
    for category, name, p in sets:
        case("sidak", category, name, 'statsmodels.stats.multitest.multipletests(p, method="sidak")[1]', {"p": p},
             lambda: {"adjusted": multipletests(p, method="sidak")[1],
                      # The textbook form, which loses a small p.
                      "textbook": 1 - (1 - p) ** len(p)})


# ---------------------------------------------------------------------------
# 4. Mann-Whitney U and Wilcoxon signed-rank: SciPy's default choice between
#    the exact distribution and the normal approximation
# ---------------------------------------------------------------------------
def mann_whitney_cases():
    rng = np.random.default_rng(4)

    def distinct(n1, n2, shift):
        """Two groups without ties."""
        values = rng.permutation(np.arange(1, 4 * (n1 + n2)))[: n1 + n2] / 64.0
        # Half a step more than the shift, so that no value of one group
        # can equal a value of the other.
        return values[:n1] + shift + 1 / 128, values[n1:]

    small, large = distinct(5, 6, 0), distinct(10, 12, 0)

    sets = [
        ("ordinary", "no_ties_6_and_7", *distinct(6, 7, 0.5)),
        ("ordinary", "no_ties_5_and_20", *distinct(5, 20, 0.25)),
        ("ordinary", "no_ties_8_and_30", *distinct(8, 30, 0.0)),
        ("ordinary", "no_ties_9_and_12", *distinct(9, 12, 0.5)),
        ("ordinary", "no_ties_9_and_9", *distinct(9, 9, 0.25)),
        ("ordinary", "no_ties_25_and_40", *distinct(25, 40, 0.5)),
        ("too_few", "one_and_one", np.array([1.0]), np.array([2.0])),
        ("too_few", "one_and_five", np.array([9.0]), np.array([1.0, 2, 3, 4, 5])),
        ("too_few", "two_and_two", np.array([1.0, 2]), np.array([3.0, 4])),
        ("too_few", "an_empty_group", np.array([]), np.array([3.0, 4])),
        ("violated", "ties_in_small_groups", np.array([1.0, 2, 2, 3, 5]), np.array([2.0, 3, 3, 6, 7, 7])),
        ("violated", "one_tie_between_small_groups", np.array([1.0, 2, 3, 4]), np.array([4.0, 5, 6, 7, 8])),
        ("violated", "mostly_zeros", np.array([0, 0, 0, 0, 0.5, 1.25, 0, 0, 0]), np.array([0, 0, 2.5, 3.0, 0, 1.25, 0.75, 4, 0, 0, 0.5])),
        ("violated", "ties_in_large_groups", sixty_fourths(rng.integers(0, 6, 15)), sixty_fourths(rng.integers(2, 9, 20))),
        ("violated", "every_value_equal", np.full(5, 2.0), np.full(7, 2.0)),
        ("violated", "identical_groups", np.array([1.0, 2.5, 3.25, 7]), np.array([1.0, 2.5, 3.25, 7])),
        ("violated", "complete_separation", np.array([1.0, 2, 3, 4, 5]), np.array([10.0, 11, 12, 13, 14, 15])),
        ("outlier", "extreme_value_small", np.append(small[0], 1e9), small[1]),
        ("outlier", "extreme_values_large", np.append(large[0], [1e9, -1e9]), large[1]),
    ]
    for category, name, a, b in sets:
        def compute():
            two = stats.mannwhitneyu(a, b)
            greater = stats.mannwhitneyu(a, b, alternative="greater")
            ties = len(np.unique(np.concatenate([a, b]))) < len(a) + len(b)
            # The rule of scipy.stats._mannwhitneyu._mwu_choose_method ...
            method = "asymptotic" if (len(a) > 8 and len(b) > 8) or ties else "exact"
            # ... checked against what the default call returned.
            forced = stats.mannwhitneyu(a, b, method=method)
            assert forced.pvalue == two.pvalue or (np.isnan(forced.pvalue) and np.isnan(two.pvalue))
            return {"statistic_u1": two.statistic, "p_two_sided": two.pvalue, "p_greater": greater.pvalue,
                    "method_used": method, "exact": method == "exact",
                    "p_two_sided_exact": stats.mannwhitneyu(a, b, method="exact").pvalue,
                    "p_two_sided_asymptotic": stats.mannwhitneyu(a, b, method="asymptotic").pvalue}

        case("mann_whitney", category, name,
             'scipy.stats.mannwhitneyu(group1, group2); (..., alternative="greater") (default method="auto", use_continuity=True)',
             {"group1": a, "group2": b}, compute)


def wilcoxon_cases():
    rng = np.random.default_rng(5)

    def distinct(n, shift=0.0, zeros=0):
        """Pairs whose differences are all different in size (and `zeros`
        pairs with no difference)."""
        sizes = rng.permutation(np.arange(1, 3 * n))[:n] / 64.0
        d = sizes * rng.choice([-1.0, 1.0], n, p=[0.35, 0.65]) + 0.0 * shift
        d[:zeros] = 0.0
        base = sixty_fourths(rng.uniform(1, 10, n))
        return base + d, base

    def tied(n, zeros=0):
        d = rng.integers(1, 6, n) * rng.choice([-1.0, 1.0], n, p=[0.3, 0.7]) / 4.0
        d[:zeros] = 0.0
        base = sixty_fourths(rng.uniform(1, 10, n))
        return base + d, base

    sets = [
        ("ordinary", "no_ties_10_pairs", *distinct(10)),
        ("ordinary", "no_ties_30_pairs", *distinct(30)),
        ("ordinary", "no_ties_50_pairs", *distinct(50)),
        ("ordinary", "no_ties_51_pairs", *distinct(51)),
        ("ordinary", "no_ties_80_pairs", *distinct(80)),
        ("too_few", "one_pair", np.array([2.0]), np.array([1.0])),
        ("too_few", "two_pairs", np.array([2.0, 5.0]), np.array([1.0, 3.5])),
        ("too_few", "three_pairs", np.array([2.0, 5.0, 4.0]), np.array([1.0, 3.5, 4.25])),
        ("violated", "ties_10_pairs", *tied(10)),
        ("violated", "ties_13_pairs", *tied(13)),
        ("violated", "ties_14_pairs", *tied(14)),
        ("violated", "ties_20_pairs", *tied(20)),
        ("violated", "ties_60_pairs", *tied(60)),
        ("violated", "zeros_12_pairs", *distinct(12, zeros=3)),
        ("violated", "zeros_20_pairs", *distinct(20, zeros=4)),
        ("violated", "zeros_and_ties_18_pairs", *tied(18, zeros=4)),
        ("violated", "zeros_55_pairs_47_differ", *distinct(55, zeros=8)),
        ("violated", "zeros_70_pairs_58_differ", *distinct(70, zeros=12)),
        ("violated", "every_pair_equal", np.array([1.0, 2, 3, 4, 5, 6]), np.array([1.0, 2, 3, 4, 5, 6])),
        ("violated", "every_difference_the_same", np.array([2.0, 3, 4, 5, 6, 7]), np.array([1.0, 2, 3, 4, 5, 6])),
        ("outlier", "one_extreme_difference", distinct(12)[0] + np.eye(12)[3] * 1e9, distinct(12)[1]),
        ("outlier", "extreme_differences_both_ways_60_pairs", distinct(60)[0] + np.eye(60)[3] * 1e9 - np.eye(60)[7] * 1e9, distinct(60)[1]),
    ]
    # The last two draw the pairs twice; draw them once instead.
    for index in (-2, -1):
        category, name, _, _ = sets[index]
        n = 12 if index == -2 else 60
        a, b = distinct(n)
        a = a + np.eye(n)[3] * 1e9 - (np.eye(n)[7] * 1e9 if n == 60 else 0)
        sets[index] = (category, name, a, b)

    for category, name, a, b in sets:
        def compute():
            d = a - b
            n = len(d)
            zeros = int(np.sum(d == 0))
            nonzero = np.abs(d[d != 0])
            ties = len(np.unique(nonzero)) < len(nonzero)
            two = stats.wilcoxon(a, b)
            greater = stats.wilcoxon(a, b, alternative="greater")
            # The rule of scipy.stats._wilcoxon._wilcoxon_iv and _wilcoxon_nd ...
            if n > 50:
                method = "asymptotic"
            elif not ties and zeros == 0:
                method = "exact"
            elif n <= 13:
                method = "permutation"
            else:
                method = "asymptotic"
            # ... checked against what the default call returned.
            explicit = stats.PermutationMethod() if method == "permutation" else method
            forced = stats.wilcoxon(a, b, method=explicit)
            assert forced.pvalue == two.pvalue or (np.isnan(forced.pvalue) and np.isnan(two.pvalue)), (name, forced, two)
            out = {"pairs": n, "pairs_that_differ": n - zeros, "tied_differences": ties,
                   "p_two_sided": two.pvalue, "p_greater": greater.pvalue,
                   "method_used": method, "used_exact": method == "exact",
                   "used_permutation": method == "permutation", "used_asymptotic": method == "asymptotic",
                   "p_two_sided_asymptotic": stats.wilcoxon(a, b, method="asymptotic").pvalue,
                   "p_greater_asymptotic": stats.wilcoxon(a, b, method="asymptotic", alternative="greater").pvalue}
            # The exact distribution of the signed ranks where SciPy's
            # default does not use it: every assignment of signs (2^n, up to
            # 20 pairs), or SciPy's exact method on the pairs that differ
            # when they have no ties.
            if 0 < n - zeros <= 20 and n > 1:
                every = stats.PermutationMethod(n_resamples=2 ** n, batch=1 << 14)
                out["p_two_sided_all_signs"] = stats.wilcoxon(a, b, method=every).pvalue
                out["p_greater_all_signs"] = stats.wilcoxon(a, b, method=every, alternative="greater").pvalue
            if not ties and 0 < n - zeros:
                keep = d != 0
                out["p_two_sided_exact_of_differing"] = stats.wilcoxon(a[keep], b[keep], method="exact").pvalue
                out["p_greater_exact_of_differing"] = stats.wilcoxon(a[keep], b[keep], method="exact", alternative="greater").pvalue
            return out

        case("wilcoxon_signed_rank", category, name,
             'scipy.stats.wilcoxon(group1, group2); (..., alternative="greater") (default method="auto", zero_method="wilcox", correction=False)',
             {"group1": a, "group2": b}, compute)


# ---------------------------------------------------------------------------
# 5. Friedman, Pearson, Spearman, co-occurrence
# ---------------------------------------------------------------------------
def friedman_cases():
    rng = np.random.default_rng(6)
    block = lambda subjects, means: [rounded(rng.normal(m, 1, subjects)) for m in means]
    shared = rounded(rng.normal(5, 2, 9))
    sets = [
        ("ordinary", "three_groups_ten_subjects", block(10, (5, 6, 7))),
        ("ordinary", "five_groups_with_subject_effect", [rounded(shared + rng.normal(m, 0.5, 9)) for m in (0, 0.2, 0.4, 1, 1.5)]),
        ("too_few", "two_subjects", block(2, (5, 6, 7))),
        ("too_few", "one_subject", block(1, (5, 6, 7))),
        ("too_few", "two_groups", block(8, (5, 6))),
        ("violated", "ties_within_subjects", [np.array([1.0, 2, 2, 3, 1, 4, 2]), np.array([1.0, 3, 2, 3, 2, 4, 5]), np.array([2.0, 3, 2, 5, 2, 1, 5]), np.array([2.0, 3, 4, 5, 2, 6, 5])]),
        ("violated", "mostly_zeros", [np.array([0.0, 0, 0, 1, 0, 0, 2, 0]), np.array([0.0, 0, 3, 1, 0, 0, 0, 0]), np.array([0.0, 1, 3, 2, 0, 0, 4, 0])]),
        ("violated", "every_value_equal", [np.full(6, 2.0)] * 3),
        ("violated", "identical_groups", [np.array([1.0, 4, 2, 8, 5])] * 4),
        ("violated", "unequal_lengths", [np.array([1.0, 2, 3]), np.array([2.0, 3, 4]), np.array([2.0, 3])]),
        ("outlier", "one_extreme_value", [g + (np.eye(10)[2] * 1e6 if i == 1 else 0) for i, g in enumerate(block(10, (5, 6, 7)))]),
        ("outlier", "an_extreme_subject", [g + np.eye(8)[5] * 1e6 * (i + 1) for i, g in enumerate(block(8, (5, 5.5, 6, 7)))]),
    ]
    for category, name, groups in sets:
        case("friedman", category, name, "scipy.stats.friedmanchisquare(*groups)", {"groups": groups},
             lambda: dict(zip(("statistic", "p"), stats.friedmanchisquare(*groups))))


def correlation_cases():
    rng = np.random.default_rng(7)
    x = rounded(rng.normal(10, 3, 15))
    sets = [
        ("ordinary", "linear", x, rounded(2 * x + rng.normal(0, 4, 15))),
        ("ordinary", "none", x, rounded(rng.normal(0, 1, 15))),
        ("ordinary", "negative_curved", x, rounded(np.exp(-x / 3) + rng.normal(0, 0.01, 15))),
        ("ordinary", "forty_pairs", rounded(rng.normal(0, 1, 40)), rounded(rng.normal(0, 1, 40))),
        ("too_few", "two_pairs", np.array([1.0, 2.0]), np.array([3.0, 5.0])),
        ("too_few", "three_pairs", np.array([1.0, 2.0, 4.0]), np.array([3.0, 5.0, 4.5])),
        ("too_few", "one_pair", np.array([1.0]), np.array([3.0])),
        ("violated", "ties_and_zeros", np.array([0, 0, 0, 1, 1, 2, 2, 2, 5, 0.0]), np.array([0, 1, 0, 1, 3, 3, 0, 2, 4, 0.0])),
        ("violated", "constant_x", np.full(8, 2.0), rounded(rng.normal(0, 1, 8))),
        ("violated", "constant_both", np.full(8, 2.0), np.full(8, 3.0)),
        ("violated", "identical", x, x),
        ("violated", "exactly_opposite", np.arange(1.0, 9), -3 * np.arange(1.0, 9) + 2),
        ("violated", "rising_but_not_linear", np.arange(1.0, 11), np.arange(1.0, 11) ** 5),
        ("outlier", "one_extreme_point", np.append(x, 1e6), np.append(rounded(rng.normal(0, 1, 15)), 1e7)),
        ("outlier", "outlier_against_the_trend", np.append(x, 1e4), np.append(rounded(2 * x + rng.normal(0, 1, 15)), -1e4)),
    ]
    for method, function in [("pearson", stats.pearsonr), ("spearman", stats.spearmanr)]:
        for category, name, a, b in sets:
            case(method, category, name, f"scipy.stats.{function.__name__}(x, y)", {"x": a, "y": b},
                 lambda: dict(zip(("coefficient", "p"), function(a, b)[:2])))


def co_occurrence_cases():
    rng = np.random.default_rng(8)
    base = rng.normal(0, 1, (6, 14))
    base[1] = base[0] + rng.normal(0, 0.3, 14)
    base[2] = -base[0] + rng.normal(0, 0.6, 14)
    ordinary = rounded(base + 5)
    zeros = np.array([[0, 1.2, 3.4, 0, 5.1, 2.2, 0, 7.5, 4.4, 3.3, 0, 6.0],
                      [0.5, 1.0, 2.9, 0.1, 4.0, 2.5, 0.3, 6.1, 3.0, 3.9, 0, 4.4],
                      [9.0, 7.7, 5.5, 8.8, 2.0, 6.0, 9.9, 1.0, 4.0, 6.0, 8.0, 3.0],
                      [2.0, 0, 2.0, 1.0, 0, 3.0, 2.0, 1.0, 0, 2.0, 1.0, 0],
                      [4.0] * 12,
                      [0.0] * 12])
    outlier = ordinary.copy()
    outlier[0, 3] = 1e6
    outlier[4, 9] = -1e6
    sets = [
        ("ordinary", "six_features", ordinary),
        ("ordinary", "two_features", ordinary[:2]),
        ("too_few", "two_samples", ordinary[:4, :2]),
        ("too_few", "three_samples", ordinary[:4, :3]),
        ("too_few", "one_feature", ordinary[:1]),
        ("violated", "zeros_ties_and_constant_features", zeros),
        ("violated", "identical_features", np.vstack([ordinary[0], ordinary[0], ordinary[3], ordinary[0]])),
        ("outlier", "extreme_values", outlier),
    ]
    for method, function in [("pearson", stats.pearsonr), ("spearman", stats.spearmanr)]:
        for category, name, values in sets:
            def compute():
                n = len(values)
                r = np.full((n, n), np.nan)
                p = np.full((n, n), np.nan)
                q = np.full((n, n), np.nan)
                pairs = [(i, j) for i in range(n) for j in range(i + 1, n)]
                for i, j in pairs:
                    with warnings.catch_warnings():
                        warnings.simplefilter("ignore")  # a constant feature: NaN
                        result = function(values[i], values[j])
                    r[i, j] = r[j, i] = result[0]
                    p[i, j] = p[j, i] = result[1]
                defined = [(i, j) for i, j in pairs if not np.isnan(p[i, j])]
                if defined:
                    adjusted = stats.false_discovery_control([p[i, j] for i, j in defined], method="bh")
                    for (i, j), value in zip(defined, adjusted):
                        q[i, j] = q[j, i] = value
                return {"coefficients": r, "p": p, "q": q}

            case("co_occurrence", category, f"{method}_{name}",
                 f"scipy.stats.{function.__name__}(values[i], values[j]) for every pair of features; "
                 'scipy.stats.false_discovery_control(p of the pairs with a p-value, method="bh")',
                 {"method": method, "values": values}, compute)


# ---------------------------------------------------------------------------
# 6. ANCOM
# ---------------------------------------------------------------------------
def welch_anova(*samples):
    """Welch's ANOVA for scikit-bio's `sig_test` (SciPy's `f_oneway` with
    equal_var=False; the same statistic and p-value as R's `oneway.test`
    and statsmodels' `anova_oneway(use_var="unequal")`, see the check in
    `ancom_cases`)."""
    return stats.f_oneway(*samples, equal_var=False)


def ancom_tables():
    rng = np.random.default_rng(9)

    def counts(samples, features, zero_share=0.0):
        table = np.round(rng.lognormal(4, 1, (samples, features)))+ 1
        table[rng.uniform(size=table.shape) < zero_share] = 0
        return table

    two = counts(14, 9)
    two[:7, 0] *= 30
    two[:7, 1] *= 12
    three = counts(18, 8)
    three[:6, 2] *= 25
    three[12:, 5] *= 40
    quiet = counts(12, 7)
    sparse = counts(16, 10, 0.4)
    sparse[:8, 0] = sparse[:8, 0] * 50 + 50
    sparse[:, 9] = 7.0  # a feature that never varies
    sparse[:, 8] = sparse[:, 7]  # two features always in the same ratio
    sparse[3] = sparse[2]  # identical samples
    sparse[sparse.sum(axis=1) == 0, 1] = 1
    small = counts(4, 6)
    small[:2, 0] *= 100
    lone = counts(5, 6)
    lone[0, 1] *= 60
    wild = counts(14, 9)
    wild[:7, 0] *= 30
    wild[2, 4] = 1e9
    wild[10, 0] = 1e8
    wild3 = counts(15, 7)
    wild3[:5, 3] *= 40
    wild3[7, 6] = 1e10
    proportions = two / two.sum(axis=1, keepdims=True)
    return [
        ("ordinary", "two_groups", two, [0] * 7 + [1] * 7),
        ("ordinary", "two_groups_as_proportions", proportions, [0] * 7 + [1] * 7),
        ("ordinary", "three_groups", three, [0] * 6 + [1] * 6 + [2] * 6),
        ("ordinary", "unequal_groups_interleaved", three, [0, 1, 0, 2, 0, 1, 0, 0, 1, 2, 0, 0, 2, 2, 2, 2, 1, 0]),
        ("ordinary", "no_feature_differs", quiet, [0] * 6 + [1] * 6),
        ("too_few", "two_samples_a_group", small, [0, 0, 1, 1]),
        ("too_few", "a_group_of_one_sample", lone, [0, 1, 1, 1, 1]),
        ("too_few", "every_group_of_one_sample", small, [0, 1, 2, 3]),
        ("too_few", "one_group", small, [0, 0, 0, 0]),
        ("too_few", "two_features", small[:, :2], [0, 0, 1, 1]),
        ("violated", "zeros_constant_feature_identical_samples", sparse, [0] * 8 + [1] * 8),
        ("violated", "zeros_three_groups", sparse, [0] * 5 + [1] * 5 + [2] * 6),
        ("violated", "every_sample_identical", np.tile(two[0], (8, 1)), [0] * 4 + [1] * 4),
        ("outlier", "extreme_counts_two_groups", wild, [0] * 7 + [1] * 7),
        ("outlier", "extreme_count_three_groups", wild3, [0] * 5 + [1] * 5 + [2] * 5),
    ]


def ancom_cases():
    from skbio.stats.composition import ancom, clr, multi_replace
    from skbio.stats.composition._ancom import _log_compare
    from statsmodels.stats.oneway import anova_oneway

    # f_oneway(equal_var=False) is Welch's ANOVA: the same as statsmodels'.
    check = [np.array([1.0, 2, 3, 4, 9]), np.array([2.0, 5, 6, 6.5]), np.array([10.0, 11, 15, 30, 31, 32])]
    ours, theirs = welch_anova(*check), anova_oneway(check, use_var="unequal", welch_correction=True)
    assert abs(ours.pvalue - theirs.pvalue) < 1e-13 and abs(ours.statistic - theirs.statistic) < 1e-11

    tests = [("anova", "f_oneway", stats.f_oneway), ("kruskal_wallis", "kruskal", stats.kruskal),
             ("welch_anova", welch_anova, welch_anova)]
    for category, name, table, grouping in ancom_tables():
        for test, sig_test, function in tests:
            def compute():
                # scikit-bio refuses zeros; STAMP replaces them as
                # multi_replace does (delta = 1 / features^2).
                replaced = np.atleast_2d(multi_replace(table)) if (table == 0).any() else table
                result, _ = ancom(replaced, grouping, alpha=0.05, sig_test=sig_test)
                w = result["W"].to_numpy()
                reject = result["Signif"].to_numpy()
                features = table.shape[1]
                # The cut-off on W, by the lines of scikit-bio's ancom
                # (it does not return it), and checked against its verdicts.
                start = w.max() / features
                cutoff = np.nan
                if start >= 0.1:
                    cuts = start - np.linspace(0.05, 0.25, 5)
                    share = (w[:, None] > features * cuts).mean(axis=0)
                    change = np.abs(share - np.roll(share, -1))
                    change[-1] = 0
                    if change[0] < 0.02 and change[1] < 0.02 and change[2] < 0.02:
                        nu = cuts[1]
                    elif change[0] >= 0.02 and change[1] < 0.02 and change[2] < 0.02:
                        nu = cuts[2]
                    elif change[1] >= 0.02 and change[2] < 0.02 and change[3] < 0.02:
                        nu = cuts[3]
                    else:
                        nu = cuts[4]
                    cutoff = nu * features
                    assert ((w >= cutoff) == reject).all()
                else:
                    assert not reject.any()
                labels = np.unique(grouping, return_inverse=True)[1]
                with warnings.catch_warnings():
                    warnings.simplefilter("ignore")
                    pairwise = _log_compare(replaced, labels, labels.max() + 1, function)
                np.fill_diagonal(pairwise, np.nan)
                # The same with the log ratios rounded to ten decimals. The
                # ratio of two features is the same in two samples that have
                # the same counts of both, but log(a) - log(b) can differ in
                # the last digit between them (the samples are scaled
                # differently), and a rank test then sees no tie.
                with warnings.catch_warnings():
                    warnings.simplefilter("ignore")
                    restored = _log_compare(replaced, labels, labels.max() + 1,
                                            lambda *samples: function(*[np.round(x, 10) for x in samples]))
                np.fill_diagonal(restored, np.nan)
                transformed = clr(replaced)
                out = {"W": w, "reject": reject, "cutoff": cutoff,
                       # p-value of the log ratio of every pair of features,
                       # before the Holm adjustment within each feature.
                       "pairwise_p": pairwise, "pairwise_p_ties_restored": restored}
                if labels.max() == 1:
                    out["difference_in_mean_clr"] = transformed[labels == 0].mean(axis=0) - transformed[labels == 1].mean(axis=0)
                return out

            shown = sig_test if isinstance(sig_test, str) else "lambda *s: scipy.stats.f_oneway(*s, equal_var=False)"
            case("ancom", category, f"{test}_{name}",
                 f"skbio.stats.composition.ancom(multi_replace(table), groups, alpha=0.05, sig_test={shown!r}) "
                 "(theta=0.1, tau=0.02, p_adjust='holm'); pairwise_p: skbio.stats.composition._ancom._log_compare",
                 {"test": test, "table": table, "groups": grouping, "alpha": 0.05}, compute)


def ancom_prevalence_cases():
    """ANCOM of the features present in enough samples. ANCOMBC (`ancom()`
    and `ancombc2()`) leaves out, before anything else, the taxa whose
    prevalence is below `prv_cut` (0.10 by default):

        prevalence = apply(feature_table, 1, function(x)
            sum(x != 0, na.rm = TRUE) / length(x[!is.na(x)]))
        tax_del = which(prevalence < prv_cut)

    ANCOMBC is not in this environment; the rule is the lines above, and
    scikit-bio's ancom is then run on the features that are left."""
    from skbio.stats.composition import ancom, multi_replace

    rng = np.random.default_rng(23)

    def counts(samples, features, zero_share):
        table = np.round(rng.lognormal(4, 1, (samples, features))) + 1
        table[rng.uniform(size=table.shape) < zero_share] = 0
        return table

    rare = counts(20, 14, 0.55)
    rare[:10, 0] = rare[:10, 0] * 40 + 40
    rare[:, 1] = 0
    rare[3, 1] = 12  # in one sample of twenty: 5%
    rare[:, 2] = 0
    rare[[1, 7], 2] = 30  # in two: exactly 10%, kept
    rare[rare.sum(axis=1) == 0, 3] = 1
    three = counts(18, 10, 0.4)
    three[:6, 4] = three[:6, 4] * 30 + 30
    three[:, 9] = 0
    three[12, 9] = 4
    # A feature absent from a whole group (a structural zero), and two
    # features always in the same ratio where present.
    absent = counts(16, 9, 0.3)
    absent[8:, 0] = 0
    absent[:, 5] = absent[:, 4]
    absent[absent.sum(axis=1) == 0, 6] = 1
    wild = counts(14, 9, 0.5)
    wild[:7, 0] = wild[:7, 0] * 30 + 30
    wild[2, 4] = 1e9
    wild[10, 0] = 1e8
    wild[wild.sum(axis=1) == 0, 1] = 1
    few = counts(8, 5, 0.0)
    few[:, 1:] = 0
    few[0, 1] = 3
    cases = [
        ("ordinary", "two_groups_at_10_percent", rare, [0] * 10 + [1] * 10, 0.10),
        # Features in exactly 40% of the samples are kept.
        ("ordinary", "two_groups_at_40_percent", rare, [0] * 10 + [1] * 10, 0.40),
        ("ordinary", "three_groups_at_10_percent", three, [0] * 6 + [1] * 6 + [2] * 6, 0.10),
        ("ordinary", "every_feature_at_0_percent", rare, [0] * 10 + [1] * 10, 0.0),
        ("too_few", "one_feature_in_enough_samples", few, [0] * 4 + [1] * 4, 0.25),
        ("violated", "absent_from_a_group", absent, [0] * 8 + [1] * 8, 0.10),
        ("violated", "absent_from_a_group_at_60_percent", absent, [0] * 8 + [1] * 8, 0.60),
        ("outlier", "extreme_counts", wild, [0] * 7 + [1] * 7, 0.10),
    ]
    for category, name, table, grouping, prv_cut in cases:
        for test, sig_test in [("anova", "f_oneway"), ("kruskal_wallis", "kruskal")]:
            def compute():
                prevalence = (table != 0).sum(axis=0) / table.shape[0]
                kept = np.flatnonzero(prevalence >= prv_cut)
                if len(kept) < 2:
                    raise ValueError(f"{len(kept)} feature(s) at or above prv_cut")
                part = table[:, kept]
                replaced = np.atleast_2d(multi_replace(part)) if (part == 0).any() else part
                result, _ = ancom(replaced, grouping, alpha=0.05, sig_test=sig_test)
                return {"kept": kept, "prevalence": prevalence, "W": result["W"].to_numpy()}

            case("ancom_prevalence", category, f"{test}_{name}",
                 f"prevalence = (table != 0).sum(axis=0) / n_samples; kept = prevalence >= {prv_cut} "
                 f"(ANCOMBC's prv_cut); skbio.stats.composition.ancom(multi_replace(table[:, kept]), "
                 f"groups, alpha=0.05, sig_test={sig_test!r})",
                 {"test": test, "table": table, "groups": grouping, "prv_cut": prv_cut}, compute)


# ---------------------------------------------------------------------------
# 7. Centred log ratio and Aitchison distance
# ---------------------------------------------------------------------------
def clr_cases():
    from skbio.stats.composition import clr, multi_replace

    rng = np.random.default_rng(10)
    whole = np.round(rng.lognormal(3, 1.2, (6, 8))) + 1
    sparse = whole.copy()
    sparse[rng.uniform(size=sparse.shape) < 0.35] = 0
    sparse[0] = whole[0]
    sparse[4] = sparse[3]
    empty = sparse.copy()
    empty[2] = 0
    wild = whole.copy()
    wild[1, 2] = 1e12
    wild[3, 0] = 0
    wild[3, 5] = 1e-9
    sets = [
        ("ordinary", "counts_without_zeros", whole),
        ("ordinary", "proportions_without_zeros", whole / whole.sum(axis=1, keepdims=True)),
        ("too_few", "one_sample", sparse[1:2]),
        ("too_few", "two_samples", sparse[1:3]),
        ("too_few", "one_feature", whole[:, :1]),
        ("too_few", "two_features", sparse[:, 1:3] + np.array([[0, 0], [1, 0], [0, 1], [1, 1], [1, 1], [5, 0]])),
        ("violated", "zeros_and_identical_samples", sparse),
        ("violated", "a_sample_with_one_feature", np.vstack([sparse[:3], [0, 0, 9, 0, 0, 0, 0, 0]])),
        ("violated", "every_feature_equal", np.full((3, 5), 4.0)),
        ("violated", "a_sample_of_zeros", empty),
        ("outlier", "extreme_values", wild),
    ]
    for category, name, table in sets:
        def compute():
            replaced = np.reshape(multi_replace(table), table.shape)
            transformed = np.reshape(clr(replaced), table.shape)
            return {"clr": transformed, "aitchison": squareform(pdist(transformed))}

        case("clr_aitchison", category, name,
             "t = skbio.stats.composition.clr(skbio.stats.composition.multi_replace(table)); "
             "scipy.spatial.distance.pdist(t) (Euclidean)",
             {"table": table}, compute)


# ---------------------------------------------------------------------------
# 8. Hierarchical clustering
# ---------------------------------------------------------------------------
def cluster_cases():
    rng = np.random.default_rng(11)
    points = rounded(np.vstack([rng.normal(0, 1, (5, 3)), rng.normal(6, 1, (4, 3)), rng.normal((0, 9, 0), 1.5, (3, 3))]))
    sets = [
        ("ordinary", "twelve_items_three_clusters", points),
        ("ordinary", "twenty_items", rounded(rng.normal(0, 1, (20, 5)))),
        ("ordinary", "one_dimension", rounded(rng.normal(0, 5, (9, 1)))),
        ("too_few", "two_items", points[:2]),
        ("too_few", "three_items", points[3:6]),
        ("too_few", "one_item", points[:1]),
        ("violated", "identical_items", np.vstack([points[:4], points[1], points[1], points[6]])),
        ("violated", "tied_distances_on_a_grid", np.array([[0.0, 0], [0, 1], [1, 0], [1, 1], [3, 0], [3, 1], [0, 4]])),
        ("violated", "equally_spaced", np.arange(6.0).reshape(-1, 1)),
        ("violated", "every_item_identical", np.tile(points[0], (4, 1))),
        ("outlier", "one_distant_item", np.vstack([points, [1e6, -1e6, 1e6]])),
    ]
    linkages = [("average", "average"), ("centroid", "centroid"), ("nearest", "single"), ("furthest", "complete"), ("ward", "ward")]
    for category, name, items in sets:
        def compute():
            out = {}
            for ours, theirs in linkages:
                z = hierarchy.linkage(pdist(items), theirs)
                out[f"{ours}_merges"] = z[:, :2].astype(int)
                out[f"{ours}_heights"] = z[:, 2]
                # Ladderized, as STAMP draws every tree: the child with
                # fewer leaves first, the first-joined when they tie.
                out[f"{ours}_leaves"] = hierarchy.dendrogram(z, no_plot=True, count_sort="ascending")["leaves"]
            # Whether two distances between items, or two merge heights, are
            # the same: the order of merging is then a matter of choice.
            d = np.sort(pdist(items))
            out["tied_distances"] = bool(len(d) > 1 and (np.diff(d) <= 1e-12 * max(d.max(), 1e-300)).any())
            # A merge lower than the one before it (the centroid linkage
            # can do this), which also leaves the order of merges open.
            out["centroid_inversions"] = bool((np.diff(out["centroid_heights"]) < 0).any())
            return out

        case("cluster", category, name,
             "z = scipy.cluster.hierarchy.linkage(scipy.spatial.distance.pdist(items), method) for average, centroid, "
             "single (nearest), complete (furthest), ward; leaves of scipy.cluster.hierarchy.dendrogram(z, count_sort='ascending')",
             {"items": items}, compute)


def cluster_distance_cases():
    """The sample dendrogram: linkage of a precomputed (Bray-Curtis or
    Jaccard) distance matrix, as the community distances give it."""
    rng = np.random.default_rng(21)
    counts = np.round(rng.lognormal(2, 1.5, (12, 15)))
    counts[rng.uniform(size=counts.shape) < 0.4] = 0
    counts[:4, :5] += 40
    counts[4:8, 5:10] += 40
    presence = (counts > 0).astype(float)
    outlier = np.vstack([counts[:8], np.r_[np.zeros(14), 1e6]])
    sets = [
        ("ordinary", "bray_curtis_twelve_samples", squareform(pdist(counts, "braycurtis"))),
        ("ordinary", "jaccard_twelve_samples", squareform(pdist(presence, "jaccard"))),
        ("too_few", "two_samples", squareform(pdist(counts[:2], "braycurtis"))),
        ("too_few", "one_sample", np.zeros((1, 1))),
        ("violated", "every_sample_identical", np.zeros((5, 5))),
        ("violated", "samples_sharing_nothing", 1.0 - np.eye(5)),
        ("violated", "not_a_metric", np.array([[0, 1, 5, 2], [1, 0, 1, 6], [5, 1, 0, 1], [2, 6, 1, 0]], float)),
        ("outlier", "one_sample_of_one_feature", squareform(pdist(outlier, "braycurtis"))),
    ]
    linkages = [("average", "average"), ("centroid", "centroid"), ("nearest", "single"), ("furthest", "complete"), ("ward", "ward")]
    for category, name, distances in sets:
        def compute():
            if len(distances) < 2:
                raise ValueError("one sample: nothing to cluster")
            condensed = squareform(distances, checks=False)
            out = {}
            for ours, theirs in linkages:
                z = hierarchy.linkage(condensed, theirs)
                out[f"{ours}_merges"] = z[:, :2].astype(int)
                out[f"{ours}_heights"] = z[:, 2]
                # Ladderized, as STAMP draws every tree: the child with
                # fewer leaves first, the first-joined when they tie.
                out[f"{ours}_leaves"] = hierarchy.dendrogram(z, no_plot=True, count_sort="ascending")["leaves"]
            d = np.sort(condensed)
            out["tied_distances"] = bool(len(d) > 1 and (np.diff(d) <= 1e-12 * max(d.max(), 1e-300)).any())
            out["centroid_inversions"] = bool((np.diff(out["centroid_heights"]) < 0).any())
            return out

        case("cluster_distances", category, name,
             "z = scipy.cluster.hierarchy.linkage(scipy.spatial.distance.squareform(distances), method) for average, "
             "centroid, single (nearest), complete (furthest), ward; leaves of scipy.cluster.hierarchy.dendrogram(z, count_sort='ascending')",
             {"distances": distances}, compute)


# ---------------------------------------------------------------------------
# 9. Principal coordinates analysis
# ---------------------------------------------------------------------------
def pcoa_cases():
    from skbio import DistanceMatrix
    from skbio.stats.ordination import pcoa

    rng = np.random.default_rng(12)
    points = rounded(rng.normal(0, 1, (8, 4)) * np.array([5, 3, 1, 0.5]))
    counts = np.round(rng.lognormal(2, 1.5, (9, 12)))
    counts[rng.uniform(size=counts.shape) < 0.3] = 0
    counts[:, 0] += 1
    far = np.vstack([points, [1e4, 1e4, -1e4, 0]])
    arbitrary = np.array([[0, 1, 1, 1, 5.0], [1, 0, 1, 1, 5], [1, 1, 0, 1, 0.5], [1, 1, 1, 0, 5], [5, 5, 0.5, 5, 0]])
    sets = [
        ("ordinary", "euclidean", squareform(pdist(points))),
        ("ordinary", "bray_curtis_with_negative_eigenvalues", squareform(pdist(counts, "braycurtis"))),
        ("ordinary", "jaccard", squareform(pdist(counts > 0, "jaccard"))),
        ("too_few", "two_samples", np.array([[0.0, 3.5], [3.5, 0.0]])),
        ("too_few", "three_samples", squareform(pdist(points[:3]))),
        ("too_few", "one_sample", np.array([[0.0]])),
        ("violated", "not_a_metric_large_negative_eigenvalues", arbitrary),
        ("violated", "identical_samples", squareform(pdist(np.vstack([points[:4], points[0], points[0]])))),
        ("violated", "every_distance_zero", np.zeros((4, 4))),
        ("violated", "every_distance_equal", 1.0 - np.eye(5)),
        ("outlier", "one_distant_sample", squareform(pdist(far))),
    ]
    for category, name, distances in sets:
        def compute():
            with warnings.catch_warnings():
                warnings.simplefilter("ignore")  # negative eigenvalues are expected
                result = pcoa(DistanceMatrix(distances))
            return {"eigenvalues": result.eigvals.to_numpy(), "proportion_explained": result.proportion_explained.to_numpy(),
                    "coordinates": result.samples.to_numpy()}

        case("pcoa", category, name, "skbio.stats.ordination.pcoa(skbio.DistanceMatrix(distances)) (method='eigh')",
             {"distances": distances}, compute)


# ---------------------------------------------------------------------------
# 10. The statistics of the plots
# ---------------------------------------------------------------------------
def plot_value_sets():
    rng = np.random.default_rng(13)
    return [
        ("ordinary", "twenty_values", rounded(rng.normal(10, 3, 20))),
        ("ordinary", "skewed_fifteen_values", rounded(rng.lognormal(0, 1, 15))),
        ("ordinary", "seven_values", rounded(rng.uniform(0, 100, 7))),
        ("too_few", "one_value", np.array([4.5])),
        ("too_few", "two_values", np.array([4.5, 1.25])),
        ("too_few", "three_values", np.array([4.5, 1.25, 2.0])),
        ("too_few", "no_values", np.array([])),
        ("violated", "every_value_equal", np.full(6, 3.5)),
        ("violated", "mostly_zeros", np.array([0, 0, 0, 0, 0, 0, 0, 0.5, 1.5, 0, 0, 2.0])),
        ("violated", "ties", np.array([1.0, 1, 2, 2, 2, 3, 3, 5, 5, 5, 5, 8])),
        ("violated", "two_distinct_values", np.array([1.0, 1, 1, 1, 9, 9])),
        ("violated", "one_value_differs", np.array([2.0, 2, 2, 2, 2, 2, 2, 9])),
        ("outlier", "one_extreme_value", np.append(rounded(rng.normal(10, 3, 12)), 1e6)),
        ("outlier", "extreme_values_both_ways", np.concatenate([rounded(rng.normal(50, 5, 14)), [-1e5, 1e5, 90.0]])),
        ("outlier", "value_just_beyond_the_fence", np.array([1.0, 2, 3, 4, 5, 6, 7, 8, 13.01, 14.0, -3.99])),
    ]


def box_cases():
    from matplotlib import cbook

    for category, name, values in plot_value_sets():
        def compute():
            s = cbook.boxplot_stats(values)[0]
            # cilo and cihi are the ends of the notch: the median give or take
            # 1.57 interquartile ranges over the square root of the number of
            # values (McGill, Tukey and Larsen 1978).
            return {"q1": s["q1"], "median": s["med"], "q3": s["q3"], "whisker_low": s["whislo"],
                    "whisker_high": s["whishi"], "outliers": np.sort(s["fliers"]),
                    "notch_low": s["cilo"], "notch_high": s["cihi"]}

        case("box_stats", category, name, "matplotlib.cbook.boxplot_stats(values)[0] (whis=1.5)", {"values": values}, compute)


def run_r(code, payload):
    """Runs R code that reads the JSON `payload` as `input` and prints JSON."""
    with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as handle:
        json.dump(payload, handle)
    script = f'suppressMessages(library(jsonlite)); options(digits = 17); input <- fromJSON("{handle.name}", simplifyVector = FALSE); {code}'
    done = subprocess.run(["Rscript", "-e", script], capture_output=True, text=True, check=True)
    return json.loads(done.stdout)


def violin_cases():
    sets = [(c, n, v) for c, n, v in plot_value_sets() if len(v) > 0]
    steps = [9, 64]
    # R gives the bandwidth (bw.nrd0) and its own density estimate, which
    # bins the values and smooths by a Fourier transform (approximate).
    code = """
    out <- lapply(input$sets, function(x) {
      x <- as.numeric(unlist(x))
      one <- tryCatch({
        bw <- bw.nrd0(x)
        dens <- lapply(input$steps, function(n) { d <- density(x, bw = "nrd0", from = min(x), to = max(x), n = n); d$y })
        list(bw = bw, density = dens)
      }, error = function(e) list(error = conditionMessage(e)))
      one
    })
    cat(toJSON(list(version = paste(R.version$major, R.version$minor, sep = "."), sets = out), digits = NA, auto_unbox = TRUE))
    """
    from_r = run_r(code, {"sets": [list(map(float, v)) for _, _, v in sets], "steps": steps})
    for (category, name, values), r in zip(sets, from_r["sets"]):
        def compute():
            if "error" in r:
                raise ValueError("R: " + r["error"])
            bandwidth = float(r["bw"])
            sd = np.std(values, ddof=1)
            out = {"bandwidth": bandwidth}
            for n, r_density in zip(steps, r["density"]):
                at = np.linspace(values.min(), values.max(), n)
                # The estimate itself, exactly: a Gaussian kernel of R's
                # bandwidth at each value.
                exact = stats.gaussian_kde(values, bw_method=bandwidth / sd)(at)
                r_density = np.array(r_density, dtype=float)
                out[f"at_{n}"] = at
                out[f"relative_width_{n}"] = exact / exact.max()
                out[f"relative_width_r_density_{n}"] = r_density / r_density.max()
            return out

        case("violin_profile", category, name,
             'R: bw <- bw.nrd0(x); density(x, bw = "nrd0", from = min(x), to = max(x), n = steps)$y; '
             "exact: scipy.stats.gaussian_kde(x, bw_method=bw / numpy.std(x, ddof=1))(numpy.linspace(min, max, steps)); "
             "each divided by its largest value",
             {"values": values, "steps": steps}, compute)
    return from_r["version"]


def quantile_cases():
    from scipy.stats import mstats

    probabilities = [0.02, 0.09, 0.25, 0.5, 0.75, 0.91, 0.98]
    for category, name, values in plot_value_sets():
        case("mquantile", category, name, "scipy.stats.mstats.mquantiles(values, prob) (alphap=0.4, betap=0.4)",
             {"values": values, "probabilities": probabilities},
             lambda: {"quantiles": np.asarray(mstats.mquantiles(values, prob=probabilities)),
                      "mean": np.mean(values) if len(values) else np.nan,
                      "sd_population": np.std(values) if len(values) else np.nan})


def r_squared_cases():
    rng = np.random.default_rng(14)
    x = rounded(rng.uniform(0, 20, 12))
    sets = [
        ("ordinary", "linear", x, rounded(1.5 * x + rng.normal(0, 3, 12))),
        ("ordinary", "none", x, rounded(rng.uniform(0, 20, 12))),
        ("ordinary", "falling", x, rounded(30 - x + rng.normal(0, 1, 12))),
        ("too_few", "one_point", np.array([1.0]), np.array([2.0])),
        ("too_few", "two_points", np.array([1.0, 3.0]), np.array([2.0, 2.5])),
        ("too_few", "three_points", np.array([1.0, 3.0, 4.0]), np.array([2.0, 2.5, 0.5])),
        ("violated", "constant_x", np.full(6, 2.0), x[:6]),
        ("violated", "constant_y", x[:6], np.full(6, 2.0)),
        ("violated", "ties_and_zeros", np.array([0, 0, 0, 1, 1, 2, 2, 5.0]), np.array([0, 1, 0, 1, 3, 3, 0, 4.0])),
        ("violated", "exactly_linear", np.arange(1.0, 8), 3 * np.arange(1.0, 8) - 2),
        ("outlier", "one_extreme_point", np.append(x, 1e6), np.append(rounded(rng.uniform(0, 20, 12)), 1e6)),
        ("outlier", "outlier_in_y", x, np.append(rounded(1.5 * x[:11]), -1e5)),
    ]
    for category, name, a, b in sets:
        case("r_squared", category, name, "scipy.stats.linregress(x, y).rvalue ** 2", {"x": a, "y": b},
             lambda: {"r_squared": stats.linregress(a, b).rvalue ** 2})


def aggregate_cases():
    for category, name, values in plot_value_sets():
        def compute():
            if len(values) == 0:
                raise ValueError("no values")
            return {"sum": np.sum(values), "mean": np.mean(values), "min": np.min(values), "max": np.max(values),
                    "median": np.median(values), "q1": np.percentile(values, 25), "q3": np.percentile(values, 75),
                    "stdev": np.std(values, ddof=1), "stdevp": np.std(values), "variance": np.var(values, ddof=1),
                    "variancep": np.var(values), "stderr": stats.sem(values)}

        case("aggregate", category, name,
             "numpy.sum, mean, min, max, median, percentile(values, 25 / 75), std(ddof=1), std, var(ddof=1), var; scipy.stats.sem",
             {"values": values}, compute)


if __name__ == "__main__":
    # "core" or "plot" as an argument writes only that file.
    wanted = set(__import__("sys").argv[1:]) or {"core", "plot"}
    if "core" in wanted:
        studentized_range_cases()
        post_hoc_cases()
        sidak_cases()
        mann_whitney_cases()
        wilcoxon_cases()
        friedman_cases()
        correlation_cases()
        co_occurrence_cases()
        ancom_cases()
        ancom_prevalence_cases()
        clr_cases()
        cluster_cases()
        cluster_distance_cases()
        pcoa_cases()
        write_cases("values/python.json", ["scipy", "numpy", "statsmodels", "scikit-bio", "scikit-posthocs"])
    if "plot" in wanted:
        box_cases()
        r_version = violin_cases()
        quantile_cases()
        r_squared_cases()
        aggregate_cases()
        write_cases("values/python_plot.json", ["matplotlib", "scipy", "numpy"], {"R": r_version})
