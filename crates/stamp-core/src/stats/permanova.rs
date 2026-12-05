//! PERMANOVA of several explanatory variables at once (multi-factor
//! PERMANOVA; McArdle & Anderson 2001): how much of the variation in the
//! distances between samples does each variable account for beyond the
//! others, and is that more than chance? It is the test of R's
//! `vegan::adonis2(..., by = "margin")`.
//!
//! The distances are turned into Gower's centred matrix
//! G = -1/2 (I - 11'/n) D² (I - 11'/n), every eigenvalue kept (negative ones
//! too, unlike the db-RDA of [`super::constrained`]), so that with a single
//! grouping variable the pseudo-F ratio is exactly that of the one-way
//! PERMANOVA of [`super::community::CommunityTest::Permanova`]. A variable's
//! statistic is what the model loses without it, per column, over what the
//! whole model leaves per residual degree of freedom. As in vegan, the
//! samples of the distances are permuted against the variables as they are,
//! and every variable is judged on the same permutations.

use super::constrained::{basis, fits_exactly, names_in_words, no_residual_df, pseudo_f, reaches};
use super::diversity::DistanceMatrix;
use super::parallel::{in_chunks, shuffle, Streams};
use super::results::{Control, Step};
use super::StampRng;

/// An explanatory variable as columns of the design matrix: one for a
/// number, an indicator for each category but the first for a categorical
/// variable.
#[derive(Debug, Clone, PartialEq)]
pub struct Term {
    pub name: String,
    pub columns: Vec<Vec<f64>>,
}

/// The test of one variable given the others.
#[derive(Debug, Clone, PartialEq)]
pub struct MarginalTest {
    /// The variable tested.
    pub name: String,
    /// The other variables, which it is tested beyond.
    pub given: Vec<String>,
    /// Its degrees of freedom: the columns it adds to the others (zero if
    /// it adds nothing).
    pub df: usize,
    /// The sum of squares it accounts for beyond the others.
    pub sum_of_squares: f64,
    /// That share of the total sum of squares.
    pub r2: f64,
    /// The pseudo-F ratio; `NaN` if undefined (the variable adds nothing,
    /// or no degrees of freedom are left).
    pub statistic: f64,
    /// `NaN` without permutations or a statistic.
    pub p_value: f64,
    pub permutations: usize,
}

/// The tests of a multi-factor PERMANOVA.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelTests {
    /// Each variable given the others, in the order given.
    pub terms: Vec<MarginalTest>,
    /// Degrees of freedom and sum of squares left by the whole model.
    pub residual_df: usize,
    pub residual_sum_of_squares: f64,
    pub total_sum_of_squares: f64,
}

/// A multi-factor PERMANOVA carried out a permutation at a time, so that
/// whatever runs it can show its progress, attend to other things in
/// between, or give up. The outcome does not depend on where it pauses.
pub struct ModelRun {
    n: usize,
    /// Gower's centred matrix, row by row.
    gower: Vec<f64>,
    terms: Vec<Term>,
    permutations: usize,
    total: f64,
    /// The basis of every column, and for each variable the basis of what
    /// it adds to the others; they stay as they are when the samples are
    /// permuted.
    full: Vec<Vec<f64>>,
    added: Vec<Vec<Vec<f64>>>,
    residual_df: usize,
    /// Whether the variables fit the samples as they are exactly, leaving
    /// no residual variation to test them against.
    fits: bool,
    /// Whether the variables take every degree of freedom the samples have
    /// (a saturated design), leaving none to test them against.
    saturated: bool,
    /// For each variable: the sum of squares it adds, and its pseudo-F.
    sums: Vec<f64>,
    observed: Vec<f64>,
    residual: f64,
    /// The random numbers of each permutation, drawn from those given.
    streams: Option<Streams>,
    as_extreme: Vec<usize>,
    done: usize,
}

/// Gower's centred matrix of a distance matrix, row by row.
fn gower(distances: &DistanceMatrix) -> Vec<f64> {
    let n = distances.size();
    let mut a = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..n {
            let d = distances.get(i, j);
            a[i * n + j] = -0.5 * d * d;
        }
    }
    let row_means: Vec<f64> = (0..n)
        .map(|i| a[i * n..(i + 1) * n].iter().sum::<f64>() / n as f64)
        .collect();
    let grand = row_means.iter().sum::<f64>() / n as f64;
    for i in 0..n {
        for j in 0..n {
            // The matrix is symmetric: column means are the row means.
            a[i * n + j] += grand - row_means[i] - row_means[j];
        }
    }
    a
}

/// `v'Mv` for the vector whose element `order[i]` is `q[i]`: the quadratic
/// form of the matrix with its rows and columns taken in `order`.
fn form(matrix: &[f64], n: usize, q: &[f64], order: &[usize]) -> f64 {
    let mut v = vec![0.0; n];
    for (&o, &x) in order.iter().zip(q) {
        v[o] = x;
    }
    let mut sum = 0.0;
    for i in 0..n {
        if v[i] == 0.0 {
            continue;
        }
        let row = &matrix[i * n..(i + 1) * n];
        sum += v[i] * row.iter().zip(&v).map(|(m, x)| m * x).sum::<f64>();
    }
    sum
}

/// The basis of the columns, with every sample weighted alike (which
/// centres them), added to the basis `start`.
fn basis_of(columns: &[&[f64]], n: usize, start: &[Vec<f64>]) -> Vec<Vec<f64>> {
    basis(columns, &vec![1.0 / n as f64; n], start)
}

impl ModelRun {
    /// The tests of `terms` (each a value for every sample of `distances`)
    /// with `permutations` permutations.
    pub fn new(distances: &DistanceMatrix, terms: Vec<Term>, permutations: usize) -> ModelRun {
        let n = distances.size();
        let gower = gower(distances);
        let total: f64 = (0..n).map(|i| gower[i * n + i]).sum();
        let all: Vec<&[f64]> = terms
            .iter()
            .flat_map(|t| t.columns.iter().map(Vec::as_slice))
            .collect();
        let full = basis_of(&all, n, &[]);
        let added: Vec<Vec<Vec<f64>>> = (0..terms.len())
            .map(|tested| {
                let given: Vec<&[f64]> = terms
                    .iter()
                    .enumerate()
                    .filter(|(t, _)| *t != tested)
                    .flat_map(|(_, t)| t.columns.iter().map(Vec::as_slice))
                    .collect();
                let own: Vec<&[f64]> = terms[tested].columns.iter().map(Vec::as_slice).collect();
                basis_of(&own, n, &basis_of(&given, n, &[]))
            })
            .collect();
        let count = terms.len();
        let mut run = ModelRun {
            n,
            gower,
            terms,
            permutations,
            total,
            residual_df: n.saturating_sub(full.len() + 1),
            fits: false,
            saturated: false,
            full,
            added,
            sums: Vec::new(),
            observed: Vec::new(),
            residual: 0.0,
            streams: None,
            as_extreme: vec![0; count],
            done: 0,
        };
        let identity: Vec<usize> = (0..n).collect();
        let (fitted, sums, observed) = run.statistics(&identity);
        run.residual = total - fitted;
        // A model with no residual degrees of freedom (saturated: as many
        // columns as samples less one) can test nothing, and is refused
        // (vegan's adonis2 gives the model alone, "No residual
        // component"); so is one with some that leaves no residual
        // variation.
        run.saturated = run.residual_df == 0 && !run.full.is_empty();
        run.fits = run.residual_df > 0 && fits_exactly(total - fitted, total);
        run.sums = sums;
        run.observed = observed;
        run
    }

    /// The number of variables tested.
    pub fn tests(&self) -> usize {
        self.terms.len()
    }

    /// With the samples in `order`: what the whole model
    /// accounts for, and for each variable the sum of squares the model
    /// loses without it and its pseudo-F ratio (`NaN` for a variable that
    /// adds nothing to the others, or with no degrees of freedom left;
    /// infinite where an order of the samples fits exactly, see
    /// [`pseudo_f`]).
    fn statistics(&self, order: &[usize]) -> (f64, Vec<f64>, Vec<f64>) {
        let of = |q: &[Vec<f64>]| -> f64 {
            q.iter()
                .map(|v| form(&self.gower, self.n, v, order))
                .sum::<f64>()
        };
        let fitted = of(&self.full);
        let left = self.total - fitted;
        // The sum over no vectors is negative zero, which would be written
        // as "-0".
        let sums: Vec<f64> = self.added.iter().map(|q| of(q) + 0.0).collect();
        let statistics = sums
            .iter()
            .zip(&self.added)
            .map(|(&sum, q)| {
                if q.is_empty() || self.residual_df == 0 {
                    f64::NAN
                } else {
                    pseudo_f(sum, q.len(), left, self.residual_df, self.total)
                }
            })
            .collect();
        (fitted, sums, statistics)
    }

    /// Whether the variables take every degree of freedom the samples have,
    /// so that none is left to test them against: [`refusal`](Self::refusal)
    /// then says so.
    pub fn saturated(&self) -> bool {
        self.saturated
    }

    /// Why the test cannot be run: the variables take every degree of
    /// freedom of the samples ([`saturated`](Self::saturated)), or fit the
    /// samples exactly (no residual variation to test them against).
    pub fn refusal(&self) -> Option<String> {
        if self.saturated {
            let names: Vec<String> = self.terms.iter().map(|t| t.name.clone()).collect();
            let columns = self.terms.iter().map(|t| t.columns.len()).sum();
            return Some(no_residual_df(
                "PERMANOVA cannot be run",
                &names,
                columns,
                self.n,
            ));
        }
        self.fits.then(|| {
            let names: Vec<String> = self.terms.iter().map(|t| t.name.clone()).collect();
            format!(
                "PERMANOVA cannot be run: {} {} for all the variation among the samples, so \
                 there is no residual variation to test {} against.",
                names_in_words(&names),
                if names.len() == 1 {
                    "accounts"
                } else {
                    "account"
                },
                if names.len() == 1 { "it" } else { "them" }
            )
        })
    }

    /// Make further permutations, drawing on `rng`, which must be the same
    /// on every call. `pace` is asked before each, with what is being done
    /// and how many of how many permutations are made. `Err` holds why the
    /// test cannot be run ([`refusal`](Self::refusal)).
    pub fn advance(
        &mut self,
        rng: &mut StampRng,
        pace: &mut dyn FnMut(&str, usize, usize) -> Control,
    ) -> Step<Result<ModelTests, String>> {
        if let Some(refusal) = self.refusal() {
            return Step::Done(Err(refusal));
        }
        if self.observed.iter().any(|f| !f.is_nan()) {
            let streams = self
                .streams
                .get_or_insert_with(|| Streams::new(rng))
                .clone();
            let run = &*self;
            let permutation = |p: usize| {
                let mut order: Vec<usize> = (0..run.n).collect();
                shuffle(&mut order, &mut streams.get(p));
                let (_, _, statistics) = run.statistics(&order);
                statistics
                    .iter()
                    .zip(&run.observed)
                    .map(|(&f, &observed)| reaches(f, observed))
                    .collect::<Vec<bool>>()
            };
            let mut as_extreme = self.as_extreme.clone();
            let mut done = self.done;
            let made = in_chunks(
                &mut done,
                self.permutations,
                &mut |done, total| pace("Multi-factor PERMANOVA", done, total),
                permutation,
                |chunk| {
                    for reached in chunk {
                        for (count, reached) in as_extreme.iter_mut().zip(reached) {
                            *count += usize::from(reached);
                        }
                    }
                },
            );
            (self.as_extreme, self.done) = (as_extreme, done);
            match made {
                Ok(()) => {}
                Err(Control::Pause) => return Step::Paused,
                Err(_) => return Step::Cancelled,
            }
        }
        let terms = self
            .terms
            .iter()
            .enumerate()
            .map(|(t, term)| MarginalTest {
                name: term.name.clone(),
                given: self
                    .terms
                    .iter()
                    .enumerate()
                    .filter(|(other, _)| *other != t)
                    .map(|(_, other)| other.name.clone())
                    .collect(),
                df: self.added[t].len(),
                sum_of_squares: self.sums[t],
                r2: self.sums[t] / self.total,
                statistic: self.observed[t],
                p_value: if self.permutations == 0 || self.observed[t].is_nan() {
                    f64::NAN
                } else {
                    (self.as_extreme[t] + 1) as f64 / (self.permutations + 1) as f64
                },
                permutations: self.permutations,
            })
            .collect();
        Step::Done(Ok(ModelTests {
            terms,
            residual_df: self.residual_df,
            residual_sum_of_squares: self.residual,
            total_sum_of_squares: self.total,
        }))
    }
}

/// [`ModelRun`] carried out in one piece.
pub fn permanova_model(
    distances: &DistanceMatrix,
    terms: Vec<Term>,
    permutations: usize,
    rng: &mut StampRng,
) -> Result<ModelTests, String> {
    match ModelRun::new(distances, terms, permutations)
        .advance(rng, &mut |_, _, _| Control::Continue)
    {
        Step::Done(tests) => tests,
        Step::Paused | Step::Cancelled => unreachable!("never paused or cancelled"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::community::CommunityTest;
    use crate::stats::diversity::{distances, Distance};
    use crate::stats::rng_from_seed;
    use crate::stats::two_sample::random_index;

    // The data of the constrained-ordination section of
    // tests/reference/reference_values.R (Bray-Curtis distances between the
    // proportions); values from vegan 2.7.5 (R 4.5.3): adonis2(d ~ Site + pH +
    // Temp, by = "margin") and permutest of dbrda with given permutations.
    const COUNTS: [[f64; 6]; 10] = [
        [10.0, 0.0, 3.0, 5.0, 8.0, 1.0],
        [4.0, 2.0, 9.0, 0.0, 3.0, 7.0],
        [0.0, 5.0, 6.0, 2.0, 1.0, 9.0],
        [7.0, 7.0, 1.0, 3.0, 0.0, 2.0],
        [3.0, 1.0, 0.0, 8.0, 6.0, 4.0],
        [12.0, 3.0, 2.0, 1.0, 9.0, 0.0],
        [1.0, 9.0, 4.0, 4.0, 2.0, 6.0],
        [5.0, 0.0, 8.0, 6.0, 1.0, 3.0],
        [2.0, 6.0, 3.0, 9.0, 4.0, 1.0],
        [8.0, 4.0, 5.0, 0.0, 7.0, 5.0],
    ];
    const PH: [f64; 10] = [5.1, 6.2, 7.0, 5.5, 6.8, 4.9, 7.3, 6.0, 6.5, 5.2];
    const TEMP: [f64; 10] = [12.0, 15.0, 9.0, 20.0, 11.0, 14.0, 8.0, 17.0, 10.0, 19.0];
    const SITE: &str = "ABCABCABCA";

    fn bray_curtis() -> DistanceMatrix {
        let table: Vec<Vec<f64>> = COUNTS.iter().map(|row| row.to_vec()).collect();
        distances(&table, Distance::BrayCurtis)
    }

    fn site() -> Term {
        Term {
            name: "Site".to_string(),
            columns: ['B', 'C']
                .iter()
                .map(|&c| SITE.chars().map(|s| f64::from(u8::from(s == c))).collect())
                .collect(),
        }
    }

    fn number(name: &str, values: &[f64]) -> Term {
        Term {
            name: name.to_string(),
            columns: vec![values.to_vec()],
        }
    }

    fn terms() -> Vec<Term> {
        vec![site(), number("pH", &PH), number("Temp", &TEMP)]
    }

    fn close(a: f64, b: f64, tolerance: f64) {
        assert!((a - b).abs() <= tolerance, "{a} vs {b}");
    }

    #[test]
    fn marginal_tests_match_vegan_adonis2() {
        let tests = permanova_model(&bray_curtis(), terms(), 0, &mut rng_from_seed(1)).unwrap();
        let f = [1.53808904737791, 4.51629449194679, 1.27579062824628];
        let r2 = [0.223993465696127, 0.328856270409076, 0.0928973406353475];
        let ss = [0.23090438348525, 0.339002542498628, 0.0957635219409665];
        for (k, test) in tests.terms.iter().enumerate() {
            close(test.statistic, f[k], 1e-9);
            close(test.r2, r2[k], 1e-9);
            close(test.sum_of_squares, ss[k], 1e-9);
            assert!(test.p_value.is_nan(), "no permutations, no p-value");
        }
        assert_eq!(
            tests.terms.iter().map(|t| t.df).collect::<Vec<_>>(),
            [2, 1, 1]
        );
        assert_eq!(tests.terms[0].given, ["pH", "Temp"]);
        assert_eq!(tests.residual_df, 5);
        close(tests.residual_sum_of_squares, 0.375310493041496, 1e-9);
        close(tests.total_sum_of_squares, 1.0308532115776, 1e-9);
    }

    // Rows: the sample each position takes (R's permutations less one).
    const PERMUTATIONS: [[usize; 10]; 3] = [
        [1, 2, 3, 4, 5, 6, 7, 8, 9, 0],
        [9, 8, 7, 6, 5, 4, 3, 2, 1, 0],
        [2, 0, 1, 5, 3, 4, 8, 6, 7, 9],
    ];

    #[test]
    fn permuted_statistics_match_vegan() {
        // As anova(dbrda(...), by = "margin") computes them, from permutest
        // of the model with and without the variable.
        let cases = [
            (0, [1.14341254614938, 1.04981532242254, 0.882915785639368]),
            (1, [1.12827691340819, 1.03999214774509, 0.515043666731514]),
        ];
        let run = ModelRun::new(&bray_curtis(), terms(), 9);
        for (tested, vegan) in cases {
            for (order, f) in PERMUTATIONS.iter().zip(vegan) {
                close(run.statistics(order).2[tested], f, 1e-9);
            }
        }
    }

    /// Batch is partly nested in Site (every sample of site A is of batch
    /// p, and no other is), so each has one degree of freedom given the
    /// other. Values from adonis2(d ~ Site + Batch, by = "margin") and the
    /// permuted statistics of dbrda. Tested against columns that moved with
    /// the samples, the permuted statistics were nearly all larger than the
    /// observed one (the coal seam gas environments given the company:
    /// p = 0.999 where adonis2 gives 0.065).
    #[test]
    fn nested_variables_are_tested_as_vegan_tests_them() {
        let batch = Term {
            name: "Batch".to_string(),
            columns: ['q', 'r']
                .iter()
                .map(|&c| {
                    "pqrprqpqrp"
                        .chars()
                        .map(|s| f64::from(u8::from(s == c)))
                        .collect()
                })
                .collect(),
        };
        let run = ModelRun::new(&bray_curtis(), vec![site(), batch.clone()], 9);
        let vegan = [
            (
                1.07264400989313,
                [0.962241111761766, 1.07264400989313, 1.67336533247424],
            ),
            (
                1.22912039385935,
                [3.41505458757069, 1.22912039385935, 0.8751596244838],
            ),
        ];
        for (tested, (observed, permuted)) in vegan.into_iter().enumerate() {
            close(run.observed[tested], observed, 1e-9);
            for (order, f) in PERMUTATIONS.iter().zip(permuted) {
                close(run.statistics(order).2[tested], f, 1e-9);
            }
        }
        let tests = permanova_model(
            &bray_curtis(),
            vec![site(), batch],
            199,
            &mut rng_from_seed(1),
        )
        .unwrap();
        assert_eq!(tests.terms.iter().map(|t| t.df).collect::<Vec<_>>(), [1, 1]);
        assert_eq!(tests.residual_df, 6);
        close(tests.terms[0].r2, 0.117011934483671, 1e-9);
        close(tests.terms[1].r2, 0.134081534667912, 1e-9);
        assert!(tests.terms.iter().all(|t| t.p_value < 0.95), "{tests:?}");
    }

    #[test]
    fn with_one_grouping_it_is_the_one_way_permanova() {
        // With nothing else to be given, the one variable is tested against
        // the samples permuted freely, as the one-way test does.
        let d = bray_curtis();
        let groups: Vec<usize> = SITE.bytes().map(|b| usize::from(b - b'A')).collect();
        let one_way = CommunityTest::Permanova.run(&d, &groups, 99, &mut rng_from_seed(3));
        let model = permanova_model(&d, vec![site()], 99, &mut rng_from_seed(3)).unwrap();
        close(model.terms[0].statistic, one_way.statistic, 1e-9);
        close(model.terms[0].statistic, 0.938211958762242, 1e-9);
        close(model.terms[0].r2, 0.211394130672366, 1e-9);
        assert!(model.terms[0].given.is_empty());
    }

    #[test]
    fn the_tests_do_not_depend_on_where_they_pause() {
        let d = bray_curtis();
        let whole = permanova_model(&d, terms(), 49, &mut rng_from_seed(7)).unwrap();
        let mut run = ModelRun::new(&d, terms(), 49);
        let mut rng = rng_from_seed(7);
        let mut calls = 0;
        let paused = loop {
            match run.advance(&mut rng, &mut |_, done, _| {
                calls += 1;
                if calls % 5 == 0 && done > 0 {
                    Control::Pause
                } else {
                    Control::Continue
                }
            }) {
                Step::Done(tests) => break tests.unwrap(),
                Step::Paused => {}
                Step::Cancelled => unreachable!(),
            }
        };
        assert_eq!(whole, paused);
        assert!(whole
            .terms
            .iter()
            .all(|t| t.p_value > 0.0 && t.p_value <= 1.0));
    }

    #[test]
    fn a_variable_that_adds_nothing_has_no_statistic() {
        let doubled: Vec<f64> = PH.iter().map(|v| 2.0 * v + 1.0).collect();
        let tests = permanova_model(
            &bray_curtis(),
            vec![number("pH", &PH), number("pH again", &doubled)],
            19,
            &mut rng_from_seed(1),
        )
        .unwrap();
        assert!(tests
            .terms
            .iter()
            .all(|t| t.df == 0 && t.statistic.is_nan()));
        assert!(tests.terms.iter().all(|t| t.p_value.is_nan()));
    }

    // Two profiles, each in four identical samples, the group of a sample
    // its profile: with the group among the variables, the model fits
    // exactly.
    fn two_profiles() -> DistanceMatrix {
        let a = [30.0, 20.0, 10.0, 5.0, 5.0, 2.0, 1.0, 0.0];
        let b = [10.0, 25.0, 5.0, 15.0, 2.0, 6.0, 1.0, 2.0];
        let table: Vec<Vec<f64>> = (0..8).map(|i| if i < 4 { a } else { b }.to_vec()).collect();
        distances(&table, Distance::BrayCurtis)
    }

    fn indicator(name: &str, values: &str) -> Term {
        Term {
            name: name.to_string(),
            columns: vec![values
                .chars()
                .map(|c| f64::from(u8::from(c == 'b')))
                .collect()],
        }
    }

    const PH8: [f64; 8] = [4.9, 5.6, 5.4, 6.3, 6.1, 7.2, 7.0, 6.6];
    const TEMP8: [f64; 8] = [14.0, 9.0, 17.0, 12.0, 20.0, 11.0, 16.0, 13.0];

    /// The group given another variable, when the model fits exactly: no
    /// residual variation to test the variables against, so the test is
    /// refused, saying why. adonis2 gives a pseudo-F of 1e31 or -5 made by
    /// rounding, and STAMP gave -4e15 with p = 0.996.
    #[test]
    fn a_model_that_fits_exactly_is_refused() {
        let given = [
            number("pH", &PH8),
            number("Temp", &TEMP8),
            indicator("Soil", "abababab"),
        ];
        for other in given {
            let name = other.name.clone();
            let terms = vec![indicator("Group", "aaaabbbb"), other];
            let mut run = ModelRun::new(&two_profiles(), terms.clone(), 99);
            // What rounding leaves of the exact fit is no residual.
            assert!(run.residual.abs() < 1e-15, "{}", run.residual);
            let mut asked = 0;
            let refused = match run.advance(&mut rng_from_seed(5), &mut |_, _, _| {
                asked += 1;
                Control::Continue
            }) {
                Step::Done(tests) => tests.unwrap_err(),
                Step::Paused | Step::Cancelled => unreachable!(),
            };
            // No permutations were made.
            assert_eq!(asked, 0);
            assert_eq!(
                refused,
                format!(
                    "PERMANOVA cannot be run: Group and {name} account for all the variation \
                     among the samples, so there is no residual variation to test them against."
                )
            );
            assert_eq!(
                permanova_model(&two_profiles(), terms, 99, &mut rng_from_seed(5)),
                Err(refused)
            );
        }
    }

    /// A saturated design: the variables take every degree of freedom of
    /// the samples (three sites, two columns, and three numbers for six
    /// samples), so none is left to test them against. vegan's adonis2
    /// gives the model alone ("No residual component"); STAMP gave every
    /// variable an undefined statistic, shown as "adds nothing to the
    /// other variables", and now refuses, saying why, without permuting.
    #[test]
    fn a_saturated_design_is_refused() {
        let six: Vec<Vec<f64>> = COUNTS[..6].iter().map(|row| row.to_vec()).collect();
        let d = distances(&six, Distance::BrayCurtis);
        let site6 = Term {
            name: "Site".to_string(),
            columns: ['B', 'C']
                .iter()
                .map(|&c| {
                    "ABCABC"
                        .chars()
                        .map(|s| f64::from(u8::from(s == c)))
                        .collect()
                })
                .collect(),
        };
        let terms = vec![
            site6,
            number("pH", &PH[..6]),
            number("Temp", &TEMP[..6]),
            number("Depth", &[1.0, 3.0, 2.0, 5.0, 4.0, 6.0]),
        ];
        let mut run = ModelRun::new(&d, terms.clone(), 99);
        assert!(run.saturated());
        let mut asked = 0;
        let refused = match run.advance(&mut rng_from_seed(5), &mut |_, _, _| {
            asked += 1;
            Control::Continue
        }) {
            Step::Done(tests) => tests.unwrap_err(),
            Step::Paused | Step::Cancelled => unreachable!(),
        };
        assert_eq!(asked, 0);
        assert_eq!(
            refused,
            "PERMANOVA cannot be run: with 6 samples, Site, pH, Temp and Depth leave no residual \
             degrees of freedom to test them against (6 samples have 5, and they take 5: one for \
             each number and one for each category but the first); at least 7 samples are \
             needed, or fewer variables or categories."
        );
        // More columns than the samples have degrees of freedom: the same.
        let mut more = terms.clone();
        more.push(number("Moisture", &[0.2, 0.9, 0.4, 0.1, 0.7, 0.3]));
        let refused = permanova_model(&d, more, 99, &mut rng_from_seed(5)).unwrap_err();
        assert!(
            refused.contains("(6 samples have 5, and they take 6:")
                && refused.contains("at least 8 samples"),
            "{refused}"
        );
        // With one degree of freedom left the variables are tested.
        let tested = permanova_model(&d, terms[..3].to_vec(), 99, &mut rng_from_seed(5)).unwrap();
        assert_eq!(tested.residual_df, 1);
        assert!(tested.terms.iter().all(|t| t.statistic.is_finite()));
    }

    /// Orders of the samples that fit exactly while the samples as they
    /// are do not: an infinite ratio, which counts as more extreme.
    #[test]
    fn permuted_orders_that_fit_exactly_are_infinitely_extreme() {
        let terms = vec![indicator("Soil", "abababab"), number("pH", &PH8)];
        let run = ModelRun::new(&two_profiles(), terms, 0);
        assert!(run.observed.iter().all(|f| f.is_finite()));
        let permuted = run.statistics(&[0, 4, 1, 5, 2, 6, 3, 7]).2;
        assert_eq!(permuted[0], f64::INFINITY);
        assert!(permuted[1].is_nan());
    }

    /// With the group alone, the multi-factor test is the one-way test,
    /// exact fit included: both refuse.
    #[test]
    fn an_exact_fit_of_one_grouping_is_refused_as_by_the_one_way_permanova() {
        let d = two_profiles();
        let groups = [0, 0, 0, 0, 1, 1, 1, 1];
        let one_way = CommunityTest::Permanova.run(&d, &groups, 999, &mut rng_from_seed(3));
        assert!(one_way.statistic.is_nan() && one_way.refused.is_some());
        let model = permanova_model(
            &d,
            vec![indicator("Group", "aaaabbbb")],
            999,
            &mut rng_from_seed(3),
        );
        assert_eq!(
            model.unwrap_err(),
            "PERMANOVA cannot be run: Group accounts for all the variation among the samples, \
             so there is no residual variation to test it against."
        );
    }

    /// Samples that vary a little within their groups: a large pseudo-F,
    /// and orders that only move samples within the groups give it again
    /// but for rounding, which an absolute tolerance (vegan's) does not
    /// allow for. With the group alone, 1 order in 35 keeps the groups
    /// together (2 x 4! x 4! of the 8!), and no other gives a pseudo-F as
    /// large, so the p-value is 1/35.
    #[test]
    fn a_nearly_exact_fit_counts_the_orders_that_keep_the_groups() {
        let a = [30.0, 20.0, 10.0, 5.0, 5.0, 2.0, 1.0, 0.0];
        let b = [10.0, 25.0, 5.0, 15.0, 2.0, 6.0, 1.0, 2.0];
        let table: Vec<Vec<f64>> = (0..8)
            .map(|i| {
                let profile = if i < 4 { a } else { b };
                (0..8)
                    .map(|j| profile[j] * (0.01 * ((7 * i + 3 * j) as f64).sin()).exp())
                    .collect()
            })
            .collect();
        let d = distances(&table, Distance::BrayCurtis);
        let run = ModelRun::new(&d, vec![indicator("Group", "aaaabbbb")], 0);
        let observed = run.observed[0];
        assert!(observed > 1e4, "{observed}");
        // Every order of the samples within their groups, and with the
        // groups exchanged, ties the observed statistic.
        let mut largest = 0.0f64;
        let mut reached = 0;
        let mut rng = rng_from_seed(11);
        for k in 0..200 {
            let mut first: Vec<usize> = (0..4).collect();
            let mut second: Vec<usize> = (4..8).collect();
            for i in (1..4).rev() {
                first.swap(i, random_index(&mut rng, i + 1));
                second.swap(i, random_index(&mut rng, i + 1));
            }
            let order = if k % 2 == 1 {
                [second, first].concat()
            } else {
                [first, second].concat()
            };
            let f = run.statistics(&order).2[0];
            largest = largest.max((f - observed).abs());
            if reaches(f, observed) {
                reached += 1;
            }
        }
        assert_eq!(reached, 200, "rounding of {largest}");
        let p = permanova_model(
            &d,
            vec![indicator("Group", "aaaabbbb")],
            3499,
            &mut rng_from_seed(5),
        )
        .unwrap()
        .terms[0]
            .p_value;
        // 3500 / 35 = 100 orders expected, with a standard deviation of 9.8.
        close(p, 1.0 / 35.0, 5.0 * 9.8 / 3500.0);
    }
}
