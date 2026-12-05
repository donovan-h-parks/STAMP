//! Profiles: the features at one hierarchical level, with their counts and
//! the counts of their parent category, for a chosen set of samples.

use std::collections::{HashMap, HashSet};

use crate::counts::Counts;
use crate::error::{Result, StampError};
use crate::metadata::{Groups, Metadata};
use crate::profile_tree::{ProfileTree, ENTIRE_SAMPLE};
use crate::stats::adjusted::Covariates;

/// What to do with features that are unclassified at the profile level:
/// those with "unclassified" in their name, whatever the case of the
/// letters (see [`is_unclassified_feature`]). Every analysis and plot is
/// given the profile this makes, so all of them treat such features alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Unclassified {
    /// Treat them like any other feature.
    Retain,
    /// Drop their reads entirely.
    Remove,
    /// Drop them as features but keep their reads in the parent totals, so
    /// the proportions of the other features are unchanged.
    ProportionsOnly,
    /// Add them together into one feature, [`POOLED_UNCLASSIFIED`]. With a
    /// parent level there is one for each parent category that has
    /// unclassified features, named for it ("Unclassified (Firmicutes)"),
    /// as each is a proportion of its own parent.
    Pool,
}

impl Unclassified {
    pub const ALL: [Unclassified; 4] = [
        Unclassified::Retain,
        Unclassified::Remove,
        Unclassified::ProportionsOnly,
        Unclassified::Pool,
    ];

    /// The name of the choice, as the window shows it.
    pub fn name(self) -> &'static str {
        match self {
            Unclassified::Retain => "Retain unclassified features",
            Unclassified::Remove => "Remove unclassified features",
            Unclassified::ProportionsOnly => "Use only for calculating feature proportions",
            Unclassified::Pool => "Pool into a single feature",
        }
    }
}

/// The name of the feature that [`Unclassified::Pool`] makes.
pub const POOLED_UNCLASSIFIED: &str = "Unclassified";

/// Whether a feature stands for sequences that could not be classified at
/// its level: "unclassified" anywhere in its name, in any case. This is
/// what the [`Unclassified`] treatments act on.
pub fn is_unclassified_feature(name: &str) -> bool {
    name.to_ascii_lowercase().contains("unclassified")
}

/// One feature of a profile.
#[derive(Debug, Clone, PartialEq)]
pub struct Feature {
    /// Name of the feature at the profile level.
    pub name: String,
    /// Names from the top hierarchical level down to the profile level.
    pub hierarchy: Vec<String>,
    /// Count in each sample of the profile; most are zero in large
    /// profiles, and only those that are not are kept.
    pub counts: Counts,
    parent: usize,
}

/// Features at one hierarchical level for an ordered set of samples.
#[derive(Debug, Clone)]
pub struct Profile {
    /// Headings of the hierarchical levels down to the profile level.
    pub hierarchy_headings: Vec<String>,
    /// Samples, in the order of the count columns.
    pub sample_names: Vec<String>,
    features: Vec<Feature>,
    index: HashMap<String, usize>,
    /// Counts per sample of every parent category.
    parents: Vec<Vec<f64>>,
}

/// Relative frequency of a feature in percent; 0 when the parent is empty.
pub fn percent(count: f64, parent_count: f64) -> f64 {
    if parent_count > 0.0 {
        count * 100.0 / parent_count
    } else {
        0.0
    }
}

impl Profile {
    /// Features in order of first appearance in the profile file's hierarchy.
    pub fn features(&self) -> &[Feature] {
        &self.features
    }

    pub fn feature(&self, name: &str) -> Option<&Feature> {
        self.index.get(name).map(|&i| &self.features[i])
    }

    pub fn num_features(&self) -> usize {
        self.features.len()
    }

    /// Count of the feature's parent category in each sample.
    pub fn parent_counts(&self, feature: &Feature) -> &[f64] {
        &self.parents[feature.parent]
    }

    /// The same profile with its samples in another order: sample `i` of
    /// the result is sample `order[i]` of this one. `order` must name every
    /// sample once.
    pub fn with_samples_in_order(&self, order: &[usize]) -> Profile {
        debug_assert_eq!(order.len(), self.sample_names.len());
        let permute = |values: &[f64]| order.iter().map(|&i| values[i]).collect::<Vec<f64>>();
        Profile {
            hierarchy_headings: self.hierarchy_headings.clone(),
            sample_names: order
                .iter()
                .map(|&i| self.sample_names[i].clone())
                .collect(),
            features: self
                .features
                .iter()
                .map(|feature| Feature {
                    name: feature.name.clone(),
                    hierarchy: feature.hierarchy.clone(),
                    counts: feature.counts.in_order(order),
                    parent: feature.parent,
                })
                .collect(),
            index: self.index.clone(),
            parents: self.parents.iter().map(|parent| permute(parent)).collect(),
        }
    }

    /// The count of every feature in each sample, by sample and then by
    /// feature (`[sample][feature]`), with only the counts that are not zero
    /// gone through.
    pub fn counts_by_sample(&self) -> Vec<Vec<f64>> {
        let mut by_sample = vec![vec![0.0; self.features.len()]; self.sample_names.len()];
        for (f, feature) in self.features.iter().enumerate() {
            for (s, count) in feature.counts.nonzero() {
                by_sample[s][f] = count;
            }
        }
        by_sample
    }

    pub fn num_parent_categories(&self) -> usize {
        self.parents.len()
    }

    /// Number of sequences in each sample: the sum over every parent
    /// category, so the parent count when the parent is the entire sample.
    pub fn sample_totals(&self) -> Vec<f64> {
        let mut totals = vec![0.0; self.sample_names.len()];
        for parent in &self.parents {
            for (total, count) in totals.iter_mut().zip(parent) {
                *total += count;
            }
        }
        totals
    }

    /// Relative frequency (%) of a feature in each sample, against its
    /// parent category.
    pub fn percentages(&self, feature: &Feature) -> Vec<f64> {
        // A count of zero is 0% whatever its parent, so only the others are
        // worked out.
        let parents = self.parent_counts(feature);
        let mut values = vec![0.0; feature.counts.len()];
        for (s, c) in feature.counts.nonzero() {
            values[s] = percent(c, parents[s]);
        }
        values
    }

    /// [`Profile::percentages`] kept as those that are not zero.
    pub fn percentages_nonzero(&self, feature: &Feature) -> Counts {
        let parents = self.parent_counts(feature);
        Counts::from_nonzero(
            feature.counts.len(),
            feature
                .counts
                .nonzero()
                .map(|(s, c)| (s, percent(c, parents[s]))),
        )
    }
}

impl ProfileTree {
    /// Build the profile of the given samples at `profile_level`, with
    /// relative frequencies taken against `parent_level` (`None` for the
    /// entire sample).
    pub fn profile(
        &self,
        samples: &[&str],
        parent_level: Option<&str>,
        profile_level: &str,
        unclassified: Unclassified,
    ) -> Result<Profile> {
        let parent_depth = self.level_depth(parent_level)?;
        let profile_depth = self.level_depth(Some(profile_level))?;
        if profile_depth <= parent_depth {
            return Err(StampError::new(
                "The profile level must be deeper in the hierarchy than the parent level.",
            ));
        }
        let num_levels = self.hierarchy_headings().len();

        let mut columns = Vec::with_capacity(samples.len());
        for sample in samples {
            columns.push(
                self.sample_index(sample)
                    .ok_or_else(|| StampError::new(format!("Unknown sample '{sample}'.")))?,
            );
        }

        let mut features: Vec<Feature> = Vec::new();
        let mut index: HashMap<String, usize> = HashMap::new();
        let mut parents: Vec<Vec<f64>> = Vec::new();
        let mut parent_index: HashMap<&str, usize> = HashMap::new();
        // Where each sample of the tree is in the profile (a sample asked
        // for twice is in it twice), so that a leaf's counts, of which only
        // those that are not zero are kept, become those of the profile.
        let mut positions: Vec<Vec<u32>> = vec![Vec::new(); self.num_samples()];
        for (j, &col) in columns.iter().enumerate() {
            positions[col].push(j as u32);
        }
        let all_in_order = columns.len() == self.num_samples()
            && columns.iter().enumerate().all(|(j, &col)| j == col);
        let mut pairs: Vec<(u32, f64)> = Vec::new();
        // Features first met as a copy with a " - #n" suffix.
        let mut from_suffixed: HashSet<String> = HashSet::new();

        for leaf in self.leaves() {
            let node_name = self.node_name(leaf.path[profile_depth - 1]);
            // The leaf's counts in the samples of the profile, made only
            // once they are needed.
            let mut in_profile: Option<Counts> = None;
            let mut leaf_counts = || -> Counts {
                if all_in_order {
                    return leaf.counts.clone();
                }
                pairs.clear();
                for (sample, value) in leaf.counts.nonzero() {
                    for &j in &positions[sample] {
                        pairs.push((j, value));
                    }
                }
                pairs.sort_unstable_by_key(|&(j, _)| j);
                Counts::from_nonzero(
                    columns.len(),
                    pairs.iter().map(|&(j, value)| (j as usize, value)),
                )
            };

            let parent_name = if parent_depth == 0 {
                ENTIRE_SAMPLE
            } else {
                self.node_name(leaf.path[parent_depth - 1])
            };

            let mut as_feature = true;
            // The name of the feature its unclassified sequences are pooled
            // into, if they are.
            let mut pooled: Option<String> = None;
            if is_unclassified_feature(node_name) {
                match unclassified {
                    Unclassified::Retain => {}
                    Unclassified::Remove => continue,
                    Unclassified::ProportionsOnly => as_feature = false,
                    Unclassified::Pool => {
                        pooled = Some(if parent_depth == 0 {
                            POOLED_UNCLASSIFIED.to_string()
                        } else {
                            format!("{POOLED_UNCLASSIFIED} ({parent_name})")
                        });
                    }
                }
            }
            let node_name = pooled.as_deref().unwrap_or(node_name);

            let mut feature_index = None;
            if as_feature {
                // Leaf features that an importer disambiguated with a " - #n"
                // suffix are compared without it when the parent is the whole
                // sample. Only the first of each such name is kept, whether
                // or not it is the copy with the suffix; the others are
                // dropped, reads included.
                let mut name = node_name;
                let mut truncated = false;
                if profile_depth == num_levels && parent_depth == 0 {
                    if let Some(pos) = node_name.rfind(" - #") {
                        name = &node_name[..pos];
                        truncated = true;
                    }
                }

                let existing = index.get(name).copied();
                if let Some(i) = existing {
                    if truncated {
                        continue;
                    }
                    if from_suffixed.remove(name) {
                        // The original copy, met after a suffixed one: its
                        // reads are already counted, but its place in the
                        // hierarchy is the feature's.
                        if pooled.is_none() {
                            features[i].hierarchy = leaf.path[..profile_depth]
                                .iter()
                                .map(|&n| self.node_name(n).to_string())
                                .collect();
                        }
                        continue;
                    }
                }
                if truncated {
                    from_suffixed.insert(name.to_string());
                }
                let i = existing.unwrap_or_else(|| {
                    features.push(Feature {
                        name: name.to_string(),
                        hierarchy: Vec::new(),
                        counts: Counts::zeros(columns.len()),
                        parent: 0,
                    });
                    index.insert(name.to_string(), features.len() - 1);
                    features.len() - 1
                });
                let counts = in_profile.get_or_insert_with(&mut leaf_counts);
                features[i].counts.add(counts);
                feature_index = Some(i);
            }

            let p = *parent_index.entry(parent_name).or_insert_with(|| {
                parents.push(vec![0.0; columns.len()]);
                parents.len() - 1
            });
            in_profile
                .get_or_insert_with(&mut leaf_counts)
                .add_to(&mut parents[p]);

            if let Some(i) = feature_index {
                features[i].parent = p;
                // A pooled feature has the names of its parent category and
                // above, and its own name at every level beneath.
                features[i].hierarchy = leaf.path[..profile_depth]
                    .iter()
                    .enumerate()
                    .map(|(depth, &n)| match &pooled {
                        Some(name) if depth >= parent_depth => name.clone(),
                        _ => self.node_name(n).to_string(),
                    })
                    .collect();
            }
        }

        Ok(Profile {
            hierarchy_headings: self.hierarchy_headings()[..profile_depth].to_vec(),
            sample_names: samples.iter().map(|s| s.to_string()).collect(),
            features,
            index,
            parents,
        })
    }

    /// Profile of two samples.
    pub fn sample_profile(
        &self,
        sample1: &str,
        sample2: &str,
        parent_level: Option<&str>,
        profile_level: &str,
        unclassified: Unclassified,
    ) -> Result<SampleProfile> {
        let profile = self.profile(
            &[sample1, sample2],
            parent_level,
            profile_level,
            unclassified,
        )?;
        Ok(SampleProfile { profile })
    }

    /// Profile of the active samples that have a number in a metadata
    /// field, with those numbers, for correlating features with the field.
    pub fn correlation_profile(
        &self,
        metadata: &Metadata,
        field: &str,
        parent_level: Option<&str>,
        profile_level: &str,
        unclassified: Unclassified,
    ) -> Result<CorrelationProfile> {
        if !metadata.fields().iter().any(|f| f == field) {
            return Err(StampError::new(format!(
                "Unknown metadata field '{field}'."
            )));
        }
        let mut numbered = metadata.numeric_values(field);
        numbered.sort_by(|a, b| a.0.cmp(b.0));
        let samples: Vec<&str> = numbered.iter().map(|(sample, _)| *sample).collect();
        let profile = self.profile(&samples, parent_level, profile_level, unclassified)?;
        Ok(CorrelationProfile {
            profile,
            field: field.to_string(),
            values: numbered.iter().map(|(_, value)| *value).collect(),
            without_value: metadata.active_samples().len() - numbered.len(),
            covariates: Covariates::none(),
        })
    }

    /// Profile of two groups of samples.
    pub fn group_profile(
        &self,
        groups: &Groups,
        group1: &str,
        group2: SecondGroup<'_>,
        parent_level: Option<&str>,
        profile_level: &str,
        unclassified: Unclassified,
    ) -> Result<GroupProfile> {
        let unknown = |g: &str| StampError::new(format!("Unknown group '{g}'."));
        let samples1 = groups
            .samples(group1)
            .ok_or_else(|| unknown(group1))?
            .to_vec();
        if group2 == SecondGroup::Named(group1) {
            return Err(StampError::new(format!(
                "Group '{group1}' cannot be compared with itself."
            )));
        }
        let (name2, samples2) = match group2 {
            SecondGroup::Named(g) => (
                g.to_string(),
                groups.samples(g).ok_or_else(|| unknown(g))?.to_vec(),
            ),
            SecondGroup::AllOtherSamples => (
                ALL_OTHER_SAMPLES.to_string(),
                groups.all_other_samples(group1),
            ),
        };

        let samples: Vec<&str> = samples1
            .iter()
            .chain(&samples2)
            .map(String::as_str)
            .collect();
        let profile = self.profile(&samples, parent_level, profile_level, unclassified)?;
        Ok(GroupProfile {
            profile,
            group_name1: group1.to_string(),
            group_name2: name2,
            size1: samples1.len(),
            covariates: Covariates::none(),
        })
    }

    /// Profile of several groups of samples. `active_groups` restricts the
    /// profile to the named groups, each of which must have samples (a
    /// group whose samples are all excluded would make every test
    /// degenerate); `None` uses every group, even one with no samples.
    pub fn multi_group_profile(
        &self,
        groups: &Groups,
        active_groups: Option<&[&str]>,
        parent_level: Option<&str>,
        profile_level: &str,
        unclassified: Unclassified,
    ) -> Result<MultiGroupProfile> {
        let mut group_names = Vec::new();
        let mut group_sizes = Vec::new();
        let mut samples: Vec<&str> = Vec::new();
        for name in groups.names() {
            if active_groups.is_some_and(|active| !active.contains(&name)) {
                continue;
            }
            let members = groups.samples(name).unwrap_or(&[]);
            if members.is_empty() && active_groups.is_some() {
                return Err(StampError::new(format!(
                    "Group '{name}' has no samples: they are all excluded or switched off."
                )));
            }
            group_names.push(name.to_string());
            group_sizes.push(members.len());
            samples.extend(members.iter().map(String::as_str));
        }
        if let Some(active) = active_groups {
            if let Some(missing) = active.iter().find(|a| !group_names.iter().any(|g| g == *a)) {
                return Err(StampError::new(format!("Unknown group '{missing}'.")));
            }
        }

        let profile = self.profile(&samples, parent_level, profile_level, unclassified)?;
        Ok(MultiGroupProfile {
            profile,
            group_names,
            group_sizes,
            covariates: Covariates::none(),
        })
    }
}

/// Name shown for the pseudo-group of all samples outside the first group.
pub const ALL_OTHER_SAMPLES: &str = "<All other samples>";

/// The second group of a two-group comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecondGroup<'a> {
    Named(&'a str),
    /// Every sample that is not in the first group.
    AllOtherSamples,
}

/// A profile of two samples.
#[derive(Debug, Clone)]
pub struct SampleProfile {
    pub profile: Profile,
}

/// Counts of one feature in a two-sample profile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampleCounts {
    pub seq1: f64,
    pub seq2: f64,
    pub parent_seq1: f64,
    pub parent_seq2: f64,
}

impl SampleProfile {
    pub fn counts(&self, feature: &Feature) -> SampleCounts {
        let parents = self.profile.parent_counts(feature);
        SampleCounts {
            seq1: feature.counts[0],
            seq2: feature.counts[1],
            parent_seq1: parents[0],
            parent_seq2: parents[1],
        }
    }
}

impl SampleCounts {
    /// Relative frequencies (%) as reported in the results table; zero for
    /// a parent count of zero. (STAMP v2 treated a parent count below one
    /// as one, so a fractional count got too small a proportion.)
    pub fn percentages(&self) -> (f64, f64) {
        (
            percent(self.seq1, self.parent_seq1),
            percent(self.seq2, self.parent_seq2),
        )
    }
}

/// A profile of samples that each have a number in a metadata field.
#[derive(Debug, Clone)]
pub struct CorrelationProfile {
    pub profile: Profile,
    /// The metadata field.
    pub field: String,
    /// The value of the field for each sample of the profile, in order.
    pub values: Vec<f64>,
    /// Active samples left out because the field holds no number for them.
    pub without_value: usize,
    /// Covariates the analysis is adjusted for (none by default).
    pub covariates: Covariates,
}

/// A profile of two groups of samples. The samples of the first group come
/// first in the profile's columns.
#[derive(Debug, Clone)]
pub struct GroupProfile {
    pub profile: Profile,
    pub group_name1: String,
    pub group_name2: String,
    size1: usize,
    /// Covariates the analysis is adjusted for (none by default).
    pub covariates: Covariates,
}

impl GroupProfile {
    /// Size of the first group.
    pub fn size1(&self) -> usize {
        self.size1
    }

    pub fn samples_in_group1(&self) -> &[String] {
        &self.profile.sample_names[..self.size1]
    }

    pub fn samples_in_group2(&self) -> &[String] {
        &self.profile.sample_names[self.size1..]
    }

    /// Counts of a feature in the samples of each group.
    pub fn counts(&self, feature: &Feature) -> (Vec<f64>, Vec<f64>) {
        let mut first = feature.counts.to_vec();
        let second = first.split_off(self.size1);
        (first, second)
    }

    /// Parent counts of a feature in the samples of each group.
    pub fn parent_counts(&self, feature: &Feature) -> (&[f64], &[f64]) {
        self.profile.parent_counts(feature).split_at(self.size1)
    }

    /// Values given for every sample of the profile, divided between the
    /// groups.
    pub fn split<'a, T>(&self, values: &'a [T]) -> (&'a [T], &'a [T]) {
        values.split_at(self.size1)
    }

    /// Relative frequencies (%) of a feature in the samples of each group.
    pub fn percentages(&self, feature: &Feature) -> (Vec<f64>, Vec<f64>) {
        let mut first = self.profile.percentages(feature);
        let second = first.split_off(self.size1);
        (first, second)
    }
}

/// A profile of several groups of samples. Columns are ordered by group.
#[derive(Debug, Clone)]
pub struct MultiGroupProfile {
    pub profile: Profile,
    /// Names of the groups, sorted.
    pub group_names: Vec<String>,
    group_sizes: Vec<usize>,
    /// Covariates the analysis is adjusted for (none by default).
    pub covariates: Covariates,
}

impl MultiGroupProfile {
    /// Number of samples in each group, in group order.
    pub fn group_sizes(&self) -> &[usize] {
        &self.group_sizes
    }

    /// Samples of each group, in group order.
    pub fn samples_in_groups(&self) -> Vec<&[String]> {
        self.split(&self.profile.sample_names)
    }

    pub fn smallest_group(&self) -> usize {
        self.group_sizes.iter().copied().min().unwrap_or(0)
    }

    /// Counts of a feature in the samples of each group.
    pub fn counts(&self, feature: &Feature) -> Vec<Vec<f64>> {
        let counts = feature.counts.to_vec();
        self.split(&counts)
            .into_iter()
            .map(<[f64]>::to_vec)
            .collect()
    }

    /// Parent counts of a feature in the samples of each group.
    pub fn parent_counts(&self, feature: &Feature) -> Vec<&[f64]> {
        self.split(self.profile.parent_counts(feature))
    }

    /// Relative frequencies (%) of a feature in the samples of each group.
    pub fn percentages(&self, feature: &Feature) -> Vec<Vec<f64>> {
        let all = self.profile.percentages(feature);
        self.split(&all).into_iter().map(<[f64]>::to_vec).collect()
    }

    /// The same profile with its groups in the order of `names`, which must
    /// name each of its groups once, and the position each group had: the
    /// samples of each group keep their order. `None` if `names` are not
    /// its groups. No test of the groups depends on their order, so the
    /// results of an analysis can be put in the new order
    /// ([`MultiGroupResults::with_groups_in_order`]) instead of computed
    /// again.
    ///
    /// [`MultiGroupResults::with_groups_in_order`]: crate::stats::results::MultiGroupResults::with_groups_in_order
    pub fn with_groups_in_order(
        &self,
        names: &[String],
    ) -> Option<(MultiGroupProfile, Vec<usize>)> {
        if names.len() != self.group_names.len() {
            return None;
        }
        let from: Vec<usize> = names
            .iter()
            .map(|name| self.group_names.iter().position(|g| g == name))
            .collect::<Option<_>>()?;
        let mut seen = vec![false; from.len()];
        for &group in &from {
            if std::mem::replace(&mut seen[group], true) {
                return None;
            }
        }
        let starts: Vec<usize> = self
            .group_sizes
            .iter()
            .scan(0, |start, &size| {
                let first = *start;
                *start += size;
                Some(first)
            })
            .collect();
        let order: Vec<usize> = from
            .iter()
            .flat_map(|&group| starts[group]..starts[group] + self.group_sizes[group])
            .collect();
        let profile = MultiGroupProfile {
            profile: self.profile.with_samples_in_order(&order),
            group_names: names.to_vec(),
            group_sizes: from.iter().map(|&group| self.group_sizes[group]).collect(),
            covariates: self.covariates.with_samples_in_order(&order),
        };
        Some((profile, from))
    }

    /// Values given for every sample of the profile, divided between the
    /// groups.
    pub fn split<'a, T>(&self, values: &'a [T]) -> Vec<&'a [T]> {
        let mut out = Vec::with_capacity(self.group_sizes.len());
        let mut start = 0;
        for &size in &self.group_sizes {
            out.push(&values[start..start + size]);
            start += size;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::Metadata;

    const SPF: &str = "Phylum\tGenus\tS1\tS2\tS3\tS4\n\
        Firmicutes\tBacillus\t10\t20\t30\t40\n\
        Firmicutes\tunclassified\t5\t5\t5\t5\n\
        Proteobacteria\tEscherichia\t1\t2\t3\t4\n\
        Proteobacteria\tSalmonella\t4\t3\t2\t1\n";

    fn tree() -> ProfileTree {
        ProfileTree::read(SPF).unwrap()
    }

    fn names(profile: &Profile) -> Vec<&str> {
        profile.features().iter().map(|f| f.name.as_str()).collect()
    }

    #[test]
    fn unclassified_features_are_pooled_into_one() {
        let spf = "Phylum\tFamily\tGenus\tS1\tS2\n\
            Firmicutes\tBacillaceae\tBacillus\t10\t20\n\
            Firmicutes\tBacillaceae\tunclassified f__Bacillaceae\t5\t0\n\
            Firmicutes\tunclassified p__Firmicutes\tunclassified p__Firmicutes\t3\t4\n\
            Proteobacteria\tEnterobacteriaceae\tEscherichia\t1\t2\n\
            Proteobacteria\tEnterobacteriaceae\tUNCLASSIFIED\t1\t4\n";
        let tree = ProfileTree::read(spf).unwrap();
        let profile = |parent, unclassified| {
            tree.profile(&["S1", "S2"], parent, "Genus", unclassified)
                .unwrap()
        };

        // Against the entire sample: one feature, last where the first
        // unclassified one was, holding the sum of them all.
        let pooled = profile(None, Unclassified::Pool);
        assert_eq!(names(&pooled), ["Bacillus", "Unclassified", "Escherichia"]);
        let feature = pooled.feature(POOLED_UNCLASSIFIED).unwrap();
        assert_eq!(feature.counts, [9.0, 8.0]);
        assert_eq!(feature.hierarchy, ["Unclassified"; 3]);
        assert_eq!(pooled.percentages(feature), [45.0, 80.0 / 3.0]);
        // Everything of the sample is in a feature, as when retained.
        let total = |p: &Profile, sample: usize| -> f64 {
            p.features().iter().map(|f| p.percentages(f)[sample]).sum()
        };
        assert!((total(&pooled, 0) - 100.0).abs() < 1e-9);
        let retained = profile(None, Unclassified::Retain);
        assert_eq!(retained.num_features(), 5);
        // The named features are as they are with any other treatment that
        // keeps the unclassified sequences in the totals.
        let set_aside = profile(None, Unclassified::ProportionsOnly);
        assert_eq!(names(&set_aside), ["Bacillus", "Escherichia"]);
        for feature in set_aside.features() {
            let same = pooled.feature(&feature.name).unwrap();
            assert_eq!(set_aside.percentages(feature), pooled.percentages(same));
        }

        // With a parent level: one for each parent category, named for it,
        // as a proportion of that parent.
        let by_phylum = profile(Some("Phylum"), Unclassified::Pool);
        assert_eq!(
            names(&by_phylum),
            [
                "Bacillus",
                "Unclassified (Firmicutes)",
                "Escherichia",
                "Unclassified (Proteobacteria)"
            ]
        );
        let firmicutes = by_phylum.feature("Unclassified (Firmicutes)").unwrap();
        assert_eq!(firmicutes.counts, [8.0, 4.0]);
        assert_eq!(
            firmicutes.hierarchy,
            [
                "Firmicutes",
                "Unclassified (Firmicutes)",
                "Unclassified (Firmicutes)"
            ]
        );
        assert_eq!(by_phylum.percentages(firmicutes)[0], 800.0 / 18.0);
        let proteobacteria = by_phylum.feature("Unclassified (Proteobacteria)").unwrap();
        assert_eq!(by_phylum.percentages(proteobacteria), [50.0, 400.0 / 6.0]);

        assert!(is_unclassified_feature("unclassified f__Bacillaceae"));
        assert!(is_unclassified_feature("Unclassified"));
        assert!(!is_unclassified_feature("Bacillus"));
        assert_eq!(Unclassified::Pool.name(), "Pool into a single feature");
    }

    #[test]
    fn leaf_level_against_entire_sample() {
        let p = tree()
            .sample_profile("S1", "S2", None, "Genus", Unclassified::Retain)
            .unwrap();
        assert_eq!(
            names(&p.profile),
            [
                "Bacillus",
                "Unclassified Firmicutes",
                "Escherichia",
                "Salmonella"
            ]
        );
        let bacillus = p.profile.feature("Bacillus").unwrap();
        assert_eq!(bacillus.hierarchy, ["Firmicutes", "Bacillus"]);
        let c = p.counts(bacillus);
        assert_eq!(
            (c.seq1, c.seq2, c.parent_seq1, c.parent_seq2),
            (10.0, 20.0, 20.0, 30.0)
        );
        assert_eq!(c.percentages().0, 50.0);
        assert_eq!(p.profile.num_parent_categories(), 1);
    }

    #[test]
    fn higher_level_sums_children() {
        let p = tree()
            .sample_profile("S3", "S4", None, "Phylum", Unclassified::Retain)
            .unwrap();
        assert_eq!(names(&p.profile), ["Firmicutes", "Proteobacteria"]);
        assert_eq!(
            p.profile.feature("Firmicutes").unwrap().counts,
            [35.0, 45.0]
        );
        assert_eq!(p.profile.hierarchy_headings, ["Phylum"]);
    }

    #[test]
    fn parent_level_sets_the_denominator() {
        let p = tree()
            .sample_profile("S1", "S2", Some("Phylum"), "Genus", Unclassified::Retain)
            .unwrap();
        let c = p.counts(p.profile.feature("Escherichia").unwrap());
        assert_eq!((c.parent_seq1, c.parent_seq2), (5.0, 5.0));
        assert_eq!(p.profile.num_parent_categories(), 2);
    }

    #[test]
    fn unclassified_treatments() {
        let t = tree();
        let removed = t
            .sample_profile("S1", "S2", None, "Genus", Unclassified::Remove)
            .unwrap();
        assert_eq!(
            names(&removed.profile),
            ["Bacillus", "Escherichia", "Salmonella"]
        );
        let bacillus = removed.profile.feature("Bacillus").unwrap();
        assert_eq!(removed.counts(bacillus).parent_seq1, 15.0);

        let freq = t
            .sample_profile("S1", "S2", None, "Genus", Unclassified::ProportionsOnly)
            .unwrap();
        assert_eq!(
            names(&freq.profile),
            ["Bacillus", "Escherichia", "Salmonella"]
        );
        let bacillus = freq.profile.feature("Bacillus").unwrap();
        assert_eq!(freq.counts(bacillus).parent_seq1, 20.0);
    }

    #[test]
    fn unclassified_entries_under_a_name_used_on_two_levels_stay_apart() {
        // A phylum and a class both named Actinobacteria: the genus left
        // unclassified under the class and the one under an unclassified
        // class were one feature, "Unclassified Actinobacteria", whose 100
        // reads were set against one parent of 90.
        let spf = "Phylum\tClass\tGenus\tS1\tS2\n\
            Actinobacteria\tActinobacteria\tunclassified\t10\t10\n\
            Actinobacteria\tunclassified\tunclassified\t90\t90\n\
            Firmicutes\tBacilli\tBacillus\t50\t50\n";
        let t = ProfileTree::read(spf).unwrap();
        let p = t
            .sample_profile("S1", "S2", Some("Class"), "Genus", Unclassified::Retain)
            .unwrap();
        assert_eq!(
            names(&p.profile),
            [
                "Unclassified Actinobacteria (Class)",
                "Unclassified Actinobacteria (Phylum)",
                "Bacillus"
            ]
        );
        for feature in p.profile.features() {
            let counts = p.counts(feature);
            assert_eq!(counts.seq1, counts.parent_seq1, "{}", feature.name);
        }
        // Names used on one level only are unchanged.
        let spf =
            "Phylum\tGenus\tS1\tS2\nFirmicutes\tunclassified\t5\t5\nProteobacteria\tE\t1\t1\n";
        let t = ProfileTree::read(spf).unwrap();
        let p = t
            .sample_profile("S1", "S2", None, "Genus", Unclassified::Retain)
            .unwrap();
        assert_eq!(names(&p.profile), ["Unclassified Firmicutes", "E"]);
    }

    #[test]
    fn empty_cells_and_blank_lines_name_nothing() {
        // An empty cell on the second level and a blank line at the end
        // (read as an empty name on the first) made "" a name used on two
        // levels, and the top-level Unclassified became
        // "Unclassified  (Phylum)".
        let spf = "Phylum\tClass\tS1\tS2\n\
            Unclassified\tUnclassified\t1\t1\n\
            Firmicutes\t\t2\t2\n\
            Firmicutes\tBacilli\t3\t3\n\n";
        let t = ProfileTree::read(spf).unwrap();
        let p = t
            .sample_profile("S1", "S2", None, "Phylum", Unclassified::Retain)
            .unwrap();
        assert_eq!(names(&p.profile), ["Unclassified", "Firmicutes"]);
        let p = t
            .sample_profile("S1", "S2", None, "Class", Unclassified::Retain)
            .unwrap();
        assert!(
            names(&p.profile).contains(&"Unclassified"),
            "{:?}",
            names(&p.profile)
        );
    }

    #[test]
    fn rejects_bad_levels_and_samples() {
        let t = tree();
        assert!(t
            .sample_profile("S1", "S2", Some("Genus"), "Phylum", Unclassified::Retain)
            .is_err());
        assert!(t
            .sample_profile("S1", "S2", Some("Genus"), "Genus", Unclassified::Retain)
            .is_err());
        assert!(t
            .sample_profile("S1", "S2", None, "Species", Unclassified::Retain)
            .is_err());
        assert!(t
            .sample_profile("S1", "S9", None, "Genus", Unclassified::Retain)
            .is_err());
    }

    #[test]
    fn disambiguated_leaf_names_keep_only_the_first() {
        let spf = "L1\tFunction\tA\tB\n\
            x\tKinase\t1\t2\n\
            y\tKinase - #1\t10\t20\n\
            y\tOther\t5\t5\n";
        let t = ProfileTree::read(spf).unwrap();
        let p = t
            .sample_profile("A", "B", None, "Function", Unclassified::Retain)
            .unwrap();
        assert_eq!(names(&p.profile), ["Kinase", "Other"]);
        let kinase = p.profile.feature("Kinase").unwrap();
        assert_eq!(kinase.counts, [1.0, 2.0]);
        // The dropped duplicate does not count towards the sample total either.
        assert_eq!(p.counts(kinase).parent_seq1, 6.0);

        // The copy with the suffix may come first in the hierarchy; the
        // other is still dropped rather than added to it.
        let spf = "L1\tFunction\tA\tB\n\
            y\tKinase - #1\t1\t2\n\
            x\tKinase\t1\t2\n\
            y\tOther\t5\t5\n";
        let first = ProfileTree::read(spf).unwrap();
        let q = first
            .sample_profile("A", "B", None, "Function", Unclassified::Retain)
            .unwrap();
        assert_eq!(names(&q.profile), ["Kinase", "Other"]);
        let kinase = q.profile.feature("Kinase").unwrap();
        assert_eq!(kinase.counts, [1.0, 2.0]);
        // It is placed where the copy without the suffix is.
        assert_eq!(kinase.hierarchy, ["x", "Kinase"]);
        assert_eq!(q.counts(kinase).parent_seq1, 6.0);

        // With a parent level the suffixed name is a feature in its own right.
        let p = t
            .sample_profile("A", "B", Some("L1"), "Function", Unclassified::Retain)
            .unwrap();
        assert_eq!(names(&p.profile), ["Kinase", "Kinase - #1", "Other"]);
    }

    const META: &str = "Id\tDiet\nS1\tChow\nS2\tHigh fat\nS3\tChow\nS4\tWestern\n";

    #[test]
    fn two_groups_and_all_other_samples() {
        let t = tree();
        let (meta, _) = Metadata::read(META, &t).unwrap();
        let groups = meta.groups("Diet").unwrap();

        let g = t
            .group_profile(
                &groups,
                "Chow",
                SecondGroup::Named("Western"),
                None,
                "Phylum",
                Unclassified::Retain,
            )
            .unwrap();
        assert_eq!(g.samples_in_group1(), ["S1", "S3"]);
        assert_eq!(g.samples_in_group2(), ["S4"]);
        let firmicutes = g.profile.feature("Firmicutes").unwrap();
        assert_eq!(g.counts(firmicutes), (vec![15.0, 35.0], vec![45.0]));
        assert_eq!(
            g.parent_counts(firmicutes),
            (&[20.0, 40.0][..], &[50.0][..])
        );
        assert_eq!(g.percentages(firmicutes), (vec![75.0, 87.5], vec![90.0]));

        let g = t
            .group_profile(
                &groups,
                "Chow",
                SecondGroup::AllOtherSamples,
                None,
                "Phylum",
                Unclassified::Retain,
            )
            .unwrap();
        assert_eq!(g.group_name2, ALL_OTHER_SAMPLES);
        assert_eq!(g.samples_in_group2(), ["S2", "S4"]);

        // A group is not compared with itself.
        let same = t.group_profile(
            &groups,
            "Chow",
            SecondGroup::Named("Chow"),
            None,
            "Phylum",
            Unclassified::Retain,
        );
        assert!(same.unwrap_err().to_string().contains("with itself"));
    }

    #[test]
    fn multiple_groups_and_active_subset() {
        let t = tree();
        let (meta, _) = Metadata::read(META, &t).unwrap();
        let groups = meta.groups("Diet").unwrap();

        let m = t
            .multi_group_profile(&groups, None, None, "Phylum", Unclassified::Retain)
            .unwrap();
        assert_eq!(m.group_names, ["Chow", "High fat", "Western"]);
        assert_eq!(m.smallest_group(), 1);
        let proteo = m.profile.feature("Proteobacteria").unwrap();
        assert_eq!(m.counts(proteo), [&[5.0, 5.0][..], &[5.0][..], &[5.0][..]]);
        assert_eq!(m.percentages(proteo)[0], [25.0, 12.5]);

        let m = t
            .multi_group_profile(
                &groups,
                Some(&["Western", "Chow"]),
                None,
                "Phylum",
                Unclassified::Retain,
            )
            .unwrap();
        assert_eq!(m.group_names, ["Chow", "Western"]);
        assert_eq!(m.samples_in_groups(), [&["S1", "S3"][..], &["S4"][..]]);
        assert!(t
            .multi_group_profile(
                &groups,
                Some(&["Nope"]),
                None,
                "Phylum",
                Unclassified::Retain
            )
            .is_err());

        // A chosen group whose samples are all switched off is refused.
        let (mut meta, _) = Metadata::read(META, &t).unwrap();
        meta.set_active("S4", false);
        let groups = meta.groups("Diet").unwrap();
        let empty = t.multi_group_profile(
            &groups,
            Some(&["Western", "Chow"]),
            None,
            "Phylum",
            Unclassified::Retain,
        );
        assert!(empty
            .unwrap_err()
            .to_string()
            .contains("'Western' has no samples"));
    }
}
