//! Hierarchical clustering, for ordering the rows and columns of a heatmap
//! and for the sample dendrogram.

use super::diversity::DistanceMatrix;

/// How the distance between two clusters is measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Linkage {
    /// Mean distance between members (UPGMA).
    Average,
    Centroid,
    /// Distance between the closest members.
    Nearest,
    /// Distance between the furthest members.
    Furthest,
    Ward,
}

impl Linkage {
    pub const ALL: [Linkage; 5] = [
        Linkage::Average,
        Linkage::Centroid,
        Linkage::Nearest,
        Linkage::Furthest,
        Linkage::Ward,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Linkage::Average => "Average neighbour (UPGMA)",
            Linkage::Centroid => "Centroid",
            Linkage::Nearest => "Nearest neighbour",
            Linkage::Furthest => "Furthest neighbour",
            Linkage::Ward => "Ward",
        }
    }
}

/// One merge of two clusters. Clusters `0..n` are the original items;
/// cluster `n + i` is the result of merge `i`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Merge {
    pub left: usize,
    pub right: usize,
    /// Distance at which the two clusters were joined.
    pub height: f64,
}

/// A clustering of `n` items, ladderized: of the two clusters each merge
/// joins, the one with fewer items is `left` (the first in the order of
/// the leaves), the one joined first when they have as many. So the
/// smaller branches come first at every fork and the larger ones follow,
/// down to the right of a tree with its leaves along the bottom (or down
/// to the bottom of one with its leaves down the side). This is SciPy's
/// `dendrogram(..., count_sort="ascending")`.
#[derive(Debug, Clone, PartialEq)]
pub struct Dendrogram {
    pub merges: Vec<Merge>,
    /// The items in the order of the dendrogram's leaves.
    pub order: Vec<usize>,
}

impl Dendrogram {
    pub fn max_height(&self) -> f64 {
        self.merges.iter().map(|m| m.height).fold(0.0, f64::max)
    }
}

/// Cluster items by the Euclidean distance between their vectors. Returns
/// `None` for fewer than two items or vectors of differing length.
pub fn cluster(items: &[Vec<f64>], linkage: Linkage) -> Option<Dendrogram> {
    let n = items.len();
    if n < 2 || items.iter().any(|v| v.len() != items[0].len()) {
        return None;
    }
    let mut condensed = Vec::with_capacity(n * (n - 1) / 2);
    // Profiles of many features are mostly zeros (an OTU table of tens of
    // thousands of features has a few thousand in each sample), and a
    // feature that is zero in both items adds exactly nothing to the sum:
    // only the features that are not zero in one of them are summed, in
    // the same order, which gives the very same distances in a fraction
    // of the time.
    let nonzero: Vec<Vec<usize>> = items
        .iter()
        .map(|v| (0..v.len()).filter(|&k| v[k] != 0.0).collect())
        .collect();
    for i in 0..n {
        for j in i + 1..n {
            condensed.push(squared_distance(&items[i], &items[j], &nonzero[i], &nonzero[j]).sqrt());
        }
    }
    Some(from_condensed(condensed, n, linkage))
}

/// Cluster items given the distance between every pair of them (for
/// example the Bray-Curtis distances between samples). Returns `None` for
/// fewer than two items or if a distance is not a number.
///
/// The centroid and Ward linkages are defined for Euclidean distances; for
/// others they are worked out by the same formulas (Lance and Williams'),
/// as SciPy and R's `hclust` work them out.
pub fn cluster_distances(distances: &DistanceMatrix, linkage: Linkage) -> Option<Dendrogram> {
    let n = distances.size();
    if n < 2 {
        return None;
    }
    let mut condensed = Vec::with_capacity(n * (n - 1) / 2);
    for i in 0..n {
        for j in i + 1..n {
            condensed.push(distances.get(i, j));
        }
    }
    if condensed.iter().any(|d| !d.is_finite()) {
        return None;
    }
    Some(from_condensed(condensed, n, linkage))
}

/// The clustering of `n` items from the distances between them, row by row
/// above the diagonal.
fn from_condensed(mut condensed: Vec<f64>, n: usize, linkage: Linkage) -> Dendrogram {
    let method = match linkage {
        Linkage::Average => kodama::Method::Average,
        Linkage::Centroid => kodama::Method::Centroid,
        Linkage::Nearest => kodama::Method::Single,
        Linkage::Furthest => kodama::Method::Complete,
        Linkage::Ward => kodama::Method::Ward,
    };
    let result = kodama::linkage(&mut condensed, n, method);
    // Ladderized: the smaller of the two clusters of each merge on the
    // left (see `Dendrogram`).
    let mut size: Vec<usize> = vec![1; n];
    let merges: Vec<Merge> = result
        .steps()
        .iter()
        .map(|s| {
            let (a, b) = (s.cluster1, s.cluster2);
            size.push(size[a] + size[b]);
            let (left, right) = if size[a] > size[b] { (b, a) } else { (a, b) };
            Merge {
                left,
                right,
                height: s.dissimilarity,
            }
        })
        .collect();

    // Leaf order: depth-first from the last merge, left branch first.
    let mut order = Vec::with_capacity(n);
    let mut stack = vec![n + merges.len() - 1];
    while let Some(cluster) = stack.pop() {
        if cluster < n {
            order.push(cluster);
        } else {
            let merge = merges[cluster - n];
            stack.push(merge.right);
            stack.push(merge.left);
        }
    }
    Dendrogram { merges, order }
}

/// The squared Euclidean distance between `a` and `b`, summed in the order
/// of the features, given the features at which each is not zero (`NaN`
/// counts as not zero).
fn squared_distance(a: &[f64], b: &[f64], in_a: &[usize], in_b: &[usize]) -> f64 {
    let term = |k: usize| (a[k] - b[k]) * (a[k] - b[k]);
    // Every term is zero or more, so starting from zero and leaving out the
    // features that are zero in both changes nothing.
    let mut sum = 0.0;
    if in_a.len() + in_b.len() > a.len() / 4 {
        for k in 0..a.len() {
            sum += term(k);
        }
        return sum;
    }
    let (mut x, mut y) = (0, 0);
    while x < in_a.len() || y < in_b.len() {
        let k = match (in_a.get(x), in_b.get(y)) {
            (Some(&p), Some(&q)) if p == q => {
                x += 1;
                y += 1;
                p
            }
            (Some(&p), Some(&q)) if p < q => {
                x += 1;
                p
            }
            (Some(_), Some(&q)) => {
                y += 1;
                q
            }
            (Some(&p), None) => {
                x += 1;
                p
            }
            (None, Some(&q)) => {
                y += 1;
                q
            }
            (None, None) => unreachable!(),
        };
        sum += term(k);
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items() -> Vec<Vec<f64>> {
        vec![vec![0.0], vec![10.0], vec![1.0], vec![11.0], vec![30.0]]
    }

    #[test]
    fn close_items_are_adjacent_in_the_leaf_order() {
        for linkage in Linkage::ALL {
            let d = cluster(&items(), linkage).unwrap();
            assert_eq!(d.merges.len(), 4, "{linkage:?}");
            let position = |item: usize| d.order.iter().position(|&x| x == item).unwrap();
            assert_eq!(position(0).abs_diff(position(2)), 1, "{linkage:?}");
            assert_eq!(position(1).abs_diff(position(3)), 1, "{linkage:?}");
            let mut sorted = d.order.clone();
            sorted.sort_unstable();
            assert_eq!(sorted, [0, 1, 2, 3, 4]);
        }
    }

    // scipy.cluster.hierarchy.linkage(pdist(x), 'average') for the same data.
    /// At every fork the branch with fewer leaves comes first, so the
    /// order of the leaves walks down the ladder: here the pairs (0, 2) and
    /// (1, 3) join, then the item 4 joins them last, and comes first.
    #[test]
    fn trees_are_ladderized() {
        let d = cluster(&items(), Linkage::Average).unwrap();
        let mut size = vec![1usize; 5];
        for merge in &d.merges {
            assert!(size[merge.left] <= size[merge.right], "{merge:?}");
            size.push(size[merge.left] + size[merge.right]);
        }
        assert_eq!(d.order[0], 4);
        assert_eq!(d.order.len(), 5);
        // A chain of items each further from the rest: a ladder, the
        // newest item first, all the way down.
        let chain: Vec<Vec<f64>> = [0.0, 1.0, 3.0, 7.0, 15.0, 31.0]
            .iter()
            .map(|&x| vec![x])
            .collect();
        let d = cluster(&chain, Linkage::Average).unwrap();
        assert_eq!(d.order, [5, 4, 3, 2, 0, 1]);
    }

    #[test]
    fn average_linkage_heights_match_scipy() {
        let d = cluster(&items(), Linkage::Average).unwrap();
        let heights: Vec<f64> = d.merges.iter().map(|m| m.height).collect();
        for (a, e) in heights.iter().zip([1.0, 1.0, 10.0, 24.5]) {
            assert!((a - e).abs() < 1e-12, "{heights:?}");
        }
        assert_eq!(d.max_height(), 24.5);
    }

    /// Clustering the Euclidean distances gives the clustering of the items.
    #[test]
    fn clustering_distances_is_clustering_the_items() {
        let items = items();
        let distances =
            DistanceMatrix::from_fn(items.len(), |i, j| (items[i][0] - items[j][0]).abs());
        for linkage in Linkage::ALL {
            assert_eq!(
                cluster_distances(&distances, linkage),
                cluster(&items, linkage),
                "{linkage:?}"
            );
        }
    }

    /// Summing only where one of the items is not zero gives exactly the
    /// distance summed over every feature, whichever way it is summed.
    #[test]
    fn distances_of_sparse_profiles_are_exact() {
        let mut state = 7u64;
        let mut next = || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) as f64 / (1u64 << 31) as f64
        };
        for density in [0.01, 0.05, 0.3, 0.9] {
            let items: Vec<Vec<f64>> = (0..12)
                .map(|_| {
                    (0..400)
                        .map(|_| {
                            if next() < density {
                                next() * 37.0
                            } else if next() < 0.01 {
                                -0.0
                            } else {
                                0.0
                            }
                        })
                        .collect()
                })
                .collect();
            let nonzero: Vec<Vec<usize>> = items
                .iter()
                .map(|v| (0..v.len()).filter(|&k| v[k] != 0.0).collect())
                .collect();
            for i in 0..items.len() {
                for j in 0..items.len() {
                    let whole: f64 = items[i]
                        .iter()
                        .zip(&items[j])
                        .map(|(a, b)| (a - b) * (a - b))
                        .sum();
                    let sparse = squared_distance(&items[i], &items[j], &nonzero[i], &nonzero[j]);
                    assert_eq!(sparse.to_bits(), whole.to_bits(), "{density} {i} {j}");
                }
            }
        }
        // Missing values are not zero, and make the distance missing.
        let a = [0.0, f64::NAN, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let b = [0.0; 9];
        assert!(squared_distance(&a, &b, &[1], &[]).is_nan());
    }

    #[test]
    fn too_few_items() {
        let one = DistanceMatrix::from_fn(1, |_, _| 0.0);
        assert!(cluster_distances(&one, Linkage::Average).is_none());
        let missing = DistanceMatrix::from_fn(3, |i, j| if i + j == 1 { f64::NAN } else { 1.0 });
        assert!(cluster_distances(&missing, Linkage::Average).is_none());
        assert!(cluster(&[vec![1.0]], Linkage::Average).is_none());
        assert!(cluster(&[vec![1.0], vec![1.0, 2.0]], Linkage::Average).is_none());
        assert!(cluster(&[vec![1.0], vec![1.0]], Linkage::Ward).is_some());
    }
}
