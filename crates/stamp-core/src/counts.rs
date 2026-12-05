//! The counts of a feature in each sample, of which only those that are
//! not zero are kept.
//!
//! Profiles of many features are mostly zeros (a profile of 46,529 OTUs in
//! 540 samples has 99.6% of its counts zero), so keeping every count takes
//! hundreds of megabytes per copy and makes every pass over a profile visit
//! hundreds of times more values than it needs to. [`Counts`] reads like
//! the vector of every count it replaces (indexing, iterating over every
//! sample, its length), so that what looks at one feature at a time is
//! unchanged, while what goes through whole profiles visits only the counts
//! that are not zero ([`Counts::nonzero`]).
//!
//! Sums over the counts that are not zero are the same, to the last bit,
//! as sums over every count in the same order: adding zero changes no
//! number (counts are never negative zero).

use std::ops::Index;

static ZERO: f64 = 0.0;

/// The count of a feature in each of `len` samples, kept as the samples
/// whose count is not zero, in increasing order, with their counts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Counts {
    len: usize,
    samples: Vec<u32>,
    values: Vec<f64>,
}

impl Counts {
    /// Counts of zero in `len` samples.
    pub fn zeros(len: usize) -> Counts {
        Counts {
            len,
            samples: Vec::new(),
            values: Vec::new(),
        }
    }

    /// Counts from the count in every sample.
    pub fn from_dense(values: &[f64]) -> Counts {
        values.iter().copied().collect()
    }

    /// Counts in `len` samples from the samples whose count is not zero,
    /// in increasing order, and their counts. Zeros among them are left
    /// out.
    pub fn from_nonzero(len: usize, nonzero: impl IntoIterator<Item = (usize, f64)>) -> Counts {
        let mut counts = Counts::zeros(len);
        for (sample, value) in nonzero {
            debug_assert!(sample < len);
            debug_assert!(counts
                .samples
                .last()
                .is_none_or(|&last| (last as usize) < sample));
            if value != 0.0 {
                counts.samples.push(sample as u32);
                counts.values.push(value);
            }
        }
        counts
    }

    /// The number of samples.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The count in sample `sample` (zero past the end).
    pub fn get(&self, sample: usize) -> f64 {
        self.position(sample).map_or(0.0, |k| self.values[k])
    }

    fn position(&self, sample: usize) -> Option<usize> {
        let sample = u32::try_from(sample).ok()?;
        self.samples.binary_search(&sample).ok()
    }

    /// The count in every sample, in order, zeros included.
    pub fn iter(&self) -> Iter<'_> {
        Iter {
            counts: self,
            sample: 0,
            next: 0,
            end: self.len,
        }
    }

    /// The samples whose count is not zero, in increasing order, with their
    /// counts.
    pub fn nonzero(
        &self,
    ) -> impl ExactSizeIterator<Item = (usize, f64)> + DoubleEndedIterator + Clone + '_ {
        self.samples
            .iter()
            .zip(&self.values)
            .map(|(&sample, &value)| (sample as usize, value))
    }

    /// The number of samples whose count is not zero.
    pub fn num_nonzero(&self) -> usize {
        self.samples.len()
    }

    /// The counts that are not zero, in the order of their samples.
    pub fn nonzero_values(&self) -> &[f64] {
        &self.values
    }

    /// The samples whose count is not zero, in increasing order.
    pub fn nonzero_indices(&self) -> &[u32] {
        &self.samples
    }

    /// Go through the samples where these counts or `other`'s (which has as
    /// many samples) are not zero, in increasing order, with the count of
    /// each (zero where one has none).
    pub fn union_with(&self, other: &Counts, mut each: impl FnMut(usize, f64, f64)) {
        let (a, b) = (&self.samples, &other.samples);
        let (mut p, mut q) = (0, 0);
        while p < a.len() || q < b.len() {
            let x = a.get(p).copied().unwrap_or(u32::MAX);
            let y = b.get(q).copied().unwrap_or(u32::MAX);
            let sample = x.min(y);
            let u = if x == sample { self.values[p] } else { 0.0 };
            let v = if y == sample { other.values[q] } else { 0.0 };
            each(sample as usize, u, v);
            p += usize::from(x == sample);
            q += usize::from(y == sample);
        }
    }

    /// The count in every sample.
    pub fn to_vec(&self) -> Vec<f64> {
        let mut dense = vec![0.0; self.len];
        for (sample, value) in self.nonzero() {
            dense[sample] = value;
        }
        dense
    }

    /// The sum of the counts, the same as the sum of every count in order,
    /// to the sign of a zero: a sum starts from -0.0, which adding a zero
    /// count turns into 0.0.
    pub fn sum(&self) -> f64 {
        let sum: f64 = self.values.iter().sum();
        if sum == 0.0 && self.values.len() < self.len {
            0.0
        } else {
            sum
        }
    }

    /// The same counts with the samples in another order, or some of them:
    /// sample `k` of the result is sample `order[k]` of these. `order` names
    /// each sample at most once.
    pub fn in_order(&self, order: &[usize]) -> Counts {
        debug_assert!(order.len() <= self.len);
        let mut position = vec![u32::MAX; self.len];
        for (k, &sample) in order.iter().enumerate() {
            debug_assert_eq!(position[sample], u32::MAX, "sample {sample} twice");
            position[sample] = k as u32;
        }
        let mut pairs: Vec<(u32, f64)> = self
            .samples
            .iter()
            .zip(&self.values)
            .map(|(&sample, &value)| (position[sample as usize], value))
            .filter(|&(sample, _)| sample != u32::MAX)
            .collect();
        pairs.sort_unstable_by_key(|&(sample, _)| sample);
        Counts {
            len: order.len(),
            samples: pairs.iter().map(|&(sample, _)| sample).collect(),
            values: pairs.iter().map(|&(_, value)| value).collect(),
        }
    }

    /// Add `other`, which has as many samples, to these counts, sample by
    /// sample.
    pub fn add(&mut self, other: &Counts) {
        debug_assert_eq!(self.len, other.len);
        if other.samples.is_empty() {
            return;
        }
        if self.samples.is_empty() {
            self.samples.clone_from(&other.samples);
            self.values.clone_from(&other.values);
            return;
        }
        let capacity = self.samples.len() + other.samples.len();
        let (mut samples, mut values) =
            (Vec::with_capacity(capacity), Vec::with_capacity(capacity));
        let (mut a, mut b) = (0, 0);
        while a < self.samples.len() || b < other.samples.len() {
            let next_a = self.samples.get(a).copied().unwrap_or(u32::MAX);
            let next_b = other.samples.get(b).copied().unwrap_or(u32::MAX);
            let (sample, value) = if next_a < next_b {
                a += 1;
                (next_a, self.values[a - 1])
            } else if next_b < next_a {
                b += 1;
                (next_b, other.values[b - 1])
            } else {
                a += 1;
                b += 1;
                (next_a, self.values[a - 1] + other.values[b - 1])
            };
            if value != 0.0 {
                samples.push(sample);
                values.push(value);
            }
        }
        self.samples = samples;
        self.values = values;
    }

    /// Add these counts to `totals`, which has a place for every sample.
    pub fn add_to(&self, totals: &mut [f64]) {
        for (sample, value) in self.nonzero() {
            totals[sample] += value;
        }
    }

    /// The memory the counts take, in bytes, beyond the struct itself.
    pub fn heap_size(&self) -> usize {
        self.samples.capacity() * std::mem::size_of::<u32>()
            + self.values.capacity() * std::mem::size_of::<f64>()
    }
}

impl Index<usize> for Counts {
    type Output = f64;

    /// The count in sample `sample`.
    ///
    /// # Panics
    ///
    /// If there is no such sample, as a vector would.
    fn index(&self, sample: usize) -> &f64 {
        assert!(
            sample < self.len,
            "index {sample} out of range for counts of {} samples",
            self.len
        );
        match self.position(sample) {
            Some(k) => &self.values[k],
            None => &ZERO,
        }
    }
}

/// Counts equal the count in every sample when they are the same, sample by
/// sample.
impl PartialEq<[f64]> for Counts {
    fn eq(&self, other: &[f64]) -> bool {
        self.len == other.len() && self.iter().zip(other).all(|(a, b)| a == b)
    }
}

impl PartialEq<Vec<f64>> for Counts {
    fn eq(&self, other: &Vec<f64>) -> bool {
        *self == other[..]
    }
}

impl<const N: usize> PartialEq<[f64; N]> for Counts {
    fn eq(&self, other: &[f64; N]) -> bool {
        *self == other[..]
    }
}

impl PartialEq<&[f64]> for Counts {
    fn eq(&self, other: &&[f64]) -> bool {
        *self == **other
    }
}

impl FromIterator<f64> for Counts {
    /// Counts from the count in every sample, in order.
    fn from_iter<I: IntoIterator<Item = f64>>(values: I) -> Counts {
        let mut counts = Counts::default();
        for (sample, value) in values.into_iter().enumerate() {
            if value != 0.0 {
                counts.samples.push(sample as u32);
                counts.values.push(value);
            }
            counts.len = sample + 1;
        }
        counts
    }
}

impl From<Vec<f64>> for Counts {
    fn from(values: Vec<f64>) -> Counts {
        Counts::from_dense(&values)
    }
}

impl From<&[f64]> for Counts {
    fn from(values: &[f64]) -> Counts {
        Counts::from_dense(values)
    }
}

impl<'a> IntoIterator for &'a Counts {
    type Item = &'a f64;
    type IntoIter = Iter<'a>;

    fn into_iter(self) -> Iter<'a> {
        self.iter()
    }
}

/// The count in every sample, in order, zeros included
/// ([`Counts::iter`]).
#[derive(Debug, Clone)]
pub struct Iter<'a> {
    counts: &'a Counts,
    /// The next sample from the front.
    sample: usize,
    /// The next sample with a count, from the front.
    next: usize,
    /// One past the last sample not yet given from the back.
    end: usize,
}

impl<'a> Iterator for Iter<'a> {
    type Item = &'a f64;

    fn next(&mut self) -> Option<&'a f64> {
        if self.sample >= self.end {
            return None;
        }
        let sample = self.sample;
        self.sample += 1;
        match self.counts.samples.get(self.next) {
            Some(&s) if s as usize == sample => {
                self.next += 1;
                Some(&self.counts.values[self.next - 1])
            }
            _ => Some(&ZERO),
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.end - self.sample;
        (left, Some(left))
    }
}

impl ExactSizeIterator for Iter<'_> {}

impl DoubleEndedIterator for Iter<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.end <= self.sample {
            return None;
        }
        self.end -= 1;
        Some(&self.counts[self.end])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_read_like_every_count() {
        let dense = [0.0, 3.0, 0.0, 0.0, 1.5, 0.0];
        let counts = Counts::from_dense(&dense);
        assert_eq!(counts.len(), 6);
        assert_eq!(counts.num_nonzero(), 2);
        assert_eq!(counts.to_vec(), dense);
        assert_eq!(counts.iter().copied().collect::<Vec<_>>(), dense);
        assert_eq!(counts.iter().len(), 6);
        assert_eq!(
            counts.iter().rev().copied().collect::<Vec<_>>(),
            [0.0, 1.5, 0.0, 0.0, 3.0, 0.0]
        );
        for (i, &value) in dense.iter().enumerate() {
            assert_eq!(counts[i], value);
            assert_eq!(counts.get(i), value);
        }
        assert_eq!(counts.get(99), 0.0);
        assert_eq!(counts.nonzero().collect::<Vec<_>>(), [(1, 3.0), (4, 1.5)]);
        assert_eq!(counts.sum(), 4.5);
        assert_eq!(Counts::zeros(3).to_vec(), [0.0; 3]);
        assert_eq!(
            Counts::from_nonzero(4, [(0, 1.0), (2, 0.0), (3, 2.0)]).to_vec(),
            [1.0, 0.0, 0.0, 2.0]
        );
        let empty: Counts = std::iter::empty().collect();
        assert!(empty.is_empty());
    }

    #[test]
    #[should_panic(expected = "out of range")]
    fn indexing_past_the_end_panics() {
        let _ = Counts::zeros(2)[2];
    }

    #[test]
    fn counts_are_reordered_and_added_like_every_count() {
        let a = [0.0, 1.0, 2.0, 0.0, 4.0];
        let b = [5.0, 0.0, 0.5, 0.0, 0.0];
        let order = [4, 2, 0, 3, 1];
        let reordered = Counts::from_dense(&a).in_order(&order);
        assert_eq!(reordered.to_vec(), order.map(|i| a[i]));
        let mut sum = Counts::from_dense(&a);
        sum.add(&Counts::from_dense(&b));
        let expected: Vec<f64> = a.iter().zip(&b).map(|(x, y)| x + y).collect();
        assert_eq!(sum.to_vec(), expected);
        assert_eq!(sum, Counts::from_dense(&expected));
        let mut totals = vec![1.0; 5];
        Counts::from_dense(&b).add_to(&mut totals);
        assert_eq!(totals, [6.0, 1.0, 1.5, 1.0, 1.0]);
        // Sums are those of every count, to the last bit.
        let small = [0.1, 0.0, 0.2, 0.0, 0.3];
        assert_eq!(
            Counts::from_dense(&small).sum().to_bits(),
            small.iter().sum::<f64>().to_bits()
        );
        // Even the sign of a sum of zeros, and of an empty sum.
        for dense in [vec![0.0; 3], Vec::new(), vec![2.0]] {
            assert_eq!(
                Counts::from_dense(&dense).sum().to_bits(),
                dense.iter().sum::<f64>().to_bits(),
                "{dense:?}"
            );
        }
        // Some of the samples, in another order.
        let some = [3, 4, 1];
        let picked = Counts::from_dense(&a).in_order(&some);
        assert_eq!(picked.len(), 3);
        assert_eq!(picked.to_vec(), some.map(|i| a[i]));
        // Going through what either of two has.
        let mut seen = Vec::new();
        Counts::from_dense(&a).union_with(&Counts::from_dense(&b), |s, u, v| seen.push((s, u, v)));
        assert_eq!(
            seen,
            [(0, 0.0, 5.0), (1, 1.0, 0.0), (2, 2.0, 0.5), (4, 4.0, 0.0)]
        );
    }
}
