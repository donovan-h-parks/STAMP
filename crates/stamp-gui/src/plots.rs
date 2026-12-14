//! Choosing a plot and building its figure from the session's results.

use stamp_core::stats::diversity::{AlphaMetric, DistanceMatrix};
use stamp_core::stats::results::{format_fixed, format_p_value};
use stamp_core::stats::rng_from_seed;
use stamp_plot::axes::LegendPosition;
use stamp_plot::axes::AXES_COLOR;
use stamp_plot::community_plots::{self, Community};
use stamp_plot::extended_error_bar::{self, SAMPLE1_COLOR, SAMPLE2_COLOR};
use stamp_plot::p_values::{p_value_text, PValueKind};
use stamp_plot::{
    ancom_plot, co_occurrence_plot, composition, correlation_plot, dendrogram_plot,
    distance_heatmap, feature_plots, group_heatmap, heatmap, histogram, map_plot, multi_box,
    ordination_plot, post_hoc, prevalence_plot, rank_abundance, rarefaction, sample_plots, scatter,
    shared_features, volcano, Color, Figure,
};

use crate::session::{Mode, Session};

/// The slow parts of plots already computed (the layouts of the ordination
/// plots, PCoA, NMDS, db-RDA and CCA with their tests, the distances,
/// ANCOM), by what they were computed from, so that changing how a
/// plot looks (colors, shapes, sizes, fonts, the legend) draws it again
/// without computing it again.
///
/// The window builds every plot on another thread (see
/// [`with_progress`]); a slow part not kept is computed there as the plot
/// is built, reporting its progress, and kept here. A session and its
/// snapshots share the cache.
#[derive(Default)]
pub struct OrdinationCache {
    /// Most recently used last.
    entries: std::sync::Mutex<Vec<(OrdinationKey, Cached)>>,
    computed: std::sync::atomic::AtomicUsize,
    /// The number of calculations started, finished or not.
    started: std::sync::atomic::AtomicUsize,
    /// The slow parts being computed.
    computing: std::sync::Mutex<Vec<std::sync::Arc<InFlight>>>,
    /// The slow part whose calculation the user cancelled, not computed
    /// again until asked ([`forget_cancelled`](Self::forget_cancelled)):
    /// plots that need it say it was cancelled.
    cancelled: std::sync::Mutex<Option<OrdinationKey>>,
    /// The progress of the plot the user cancelled, until asked to compute
    /// it after all. A plot built on another thread may not yet have come
    /// to ask for its slow part when it is cancelled; when it does, what it
    /// asks for is cancelled as if it had been waiting for it (see
    /// [`get_or_compute`](Self::get_or_compute)). Locked only while
    /// `computing` is.
    cancelled_plot: std::sync::Mutex<Option<std::sync::Arc<crate::jobs::Progress>>>,
}

/// What an ordination layout is computed from.
#[derive(Clone)]
struct OrdinationKey {
    /// The profiles the samples come from: the layout belongs to this
    /// data, not to another loaded later (held, so that it cannot be
    /// mistaken for one that takes its place in memory).
    tree: Option<std::sync::Arc<stamp_core::ProfileTree>>,
    /// Everything else: the plot, its inputs and settings.
    inputs: String,
}

impl PartialEq for OrdinationKey {
    fn eq(&self, other: &Self) -> bool {
        let same_tree = match (&self.tree, &other.tree) {
            (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        same_tree && self.inputs == other.inputs
    }
}

/// The slow part of a plot.
#[derive(Clone)]
pub enum Cached {
    Community(Result<community_plots::Layout, String>),
    /// Distances between samples, and the depth they were rarefied to.
    Distances(std::sync::Arc<DistanceMatrix>, Option<u64>),
    /// Nothing could be computed, for the reason given.
    Unavailable(String),
}

/// A slow part of a plot being computed, by the first plot that needed
/// it, for every plot that needs it meanwhile: a plot built again while it
/// is computed (because its look or other data changed) waits for it
/// instead of starting again.
struct InFlight {
    key: OrdinationKey,
    /// The calculation's own progress.
    progress: std::sync::Arc<crate::jobs::Progress>,
    /// The progress of each plot waiting for it. It stops once all of them
    /// have been cancelled for a while (plots no longer wanted, unless a
    /// plot built again comes to wait for it).
    wanted_by: std::sync::Mutex<Vec<std::sync::Arc<crate::jobs::Progress>>>,
    /// Set when the user cancelled it: it stops at once.
    cancelled: std::sync::atomic::AtomicBool,
    /// `Some` once finished: `Some(None)` if it stopped without a result.
    outcome: std::sync::Mutex<Option<Option<Cached>>>,
    finished: std::sync::Condvar,
}

/// How long a slow part of a plot goes on being computed after no plot
/// wants it, for a plot built again meanwhile to come and wait for it.
const UNWANTED_GRACE: std::time::Duration = std::time::Duration::from_secs(1);

/// How often a slow part of a plot looks up from its work: to pass on its
/// progress to the plots waiting for it, and to learn whether they still
/// want it.
const LOOK_UP: std::time::Duration = std::time::Duration::from_millis(50);

/// Work computing the slow part of a plot, in steps: `None` while there
/// is more to do, `Some(None)` once cancelled.
type Work =
    Box<dyn FnMut(&crate::jobs::Progress, &dyn Fn() -> bool) -> Option<Option<Cached>> + Send>;

thread_local! {
    /// The progress of the plot being built on this thread, which its slow
    /// parts report to and learn of cancelling from.
    static BUILD_PROGRESS: std::cell::RefCell<Option<std::sync::Arc<crate::jobs::Progress>>> =
        const { std::cell::RefCell::new(None) };
}

/// Run `build` (building a plot) with `progress`: what is slow to compute
/// for the plot says there what it is doing, and stops once the progress
/// is cancelled, leaving the plot a placeholder.
pub fn with_progress<T>(
    progress: std::sync::Arc<crate::jobs::Progress>,
    build: impl FnOnce() -> T,
) -> T {
    let before = BUILD_PROGRESS.with(|current| current.replace(Some(progress)));
    let value = build();
    BUILD_PROGRESS.with(|current| *current.borrow_mut() = before);
    value
}

/// Layouts kept.
const ORDINATION_CACHE_SIZE: usize = 6;

/// The text of the placeholder shown while a plot is built, when there is
/// no plot before it to show instead.
pub const COMPUTING: &str = "Drawing the plot...";

/// What a plot says in its place once the calculation it needs was
/// cancelled.
pub const CANCELLED: &str = "The calculation of this plot was cancelled";

/// How a run inside a [`Work`] paces itself: it reports what it is doing,
/// stops once cancelled, pauses when its time is up, and pauses too
/// whenever it starts something new, so that the progress label says so
/// before a piece of work that cannot be divided.
fn stage_pace<'a>(
    progress: &'a crate::jobs::Progress,
    out_of_time: &'a dyn Fn() -> bool,
    last: &'a mut String,
) -> impl FnMut(&str, usize, usize) -> stamp_core::stats::results::Control + 'a {
    use stamp_core::stats::results::Control;
    move |stage, done, total| {
        if !progress.report_stage(stage, done, total) {
            Control::Cancel
        } else if last != stage {
            last.clear();
            last.push_str(stage);
            Control::Pause
        } else if out_of_time() {
            Control::Pause
        } else {
            Control::Continue
        }
    }
}

impl OrdinationCache {
    /// The slow part for `key`, if kept; otherwise computed now by `work`
    /// (or, if another plot is computing it, when that finishes), reporting
    /// to the progress of the plot being built (see [`with_progress`]), and
    /// kept. `None` if that progress was cancelled, or this calculation was
    /// cancelled by the user, now or before.
    fn get_or_compute(&self, key: OrdinationKey, work: impl FnOnce() -> Work) -> Option<Cached> {
        if let Some(value) = self.get(&key) {
            return Some(value);
        }
        if self.lock(&self.cancelled).as_ref() == Some(&key) {
            return None;
        }
        let mine: std::sync::Arc<crate::jobs::Progress> = BUILD_PROGRESS
            .with(|current| current.borrow().clone())
            .unwrap_or_default();
        let (flight, first) = {
            // Under the lock that `cancel` takes too: either this plot is
            // among those waiting when the user cancels it, or it learns
            // here that it was cancelled.
            let mut computing = self.lock(&self.computing);
            let cancelled_plot = self
                .lock(&self.cancelled_plot)
                .as_ref()
                .is_some_and(|plot| std::sync::Arc::ptr_eq(plot, &mine));
            if cancelled_plot {
                // The user cancelled this plot before it came to ask for
                // this: it is cancelled as it would have been had the plot
                // been waiting for it, so that a plot built again neither
                // waits for it to finish nor computes it again.
                for flight in computing.iter().filter(|flight| flight.key == key) {
                    flight
                        .cancelled
                        .store(true, std::sync::atomic::Ordering::Relaxed);
                    flight.progress.cancel();
                }
                *self.lock(&self.cancelled) = Some(key);
                return None;
            }
            if mine.is_cancelled() {
                return None;
            }
            match computing.iter().find(|flight| flight.key == key) {
                Some(flight) => {
                    self.lock(&flight.wanted_by).push(mine.clone());
                    (flight.clone(), false)
                }
                None => {
                    let flight = std::sync::Arc::new(InFlight {
                        key: key.clone(),
                        progress: Default::default(),
                        wanted_by: std::sync::Mutex::new(vec![mine.clone()]),
                        cancelled: Default::default(),
                        outcome: Default::default(),
                        finished: Default::default(),
                    });
                    computing.push(flight.clone());
                    self.started
                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    (flight, true)
                }
            }
        };
        let outcome = if first {
            let outcome = self.compute(&flight, work());
            self.lock(&self.computing)
                .retain(|other| !std::sync::Arc::ptr_eq(other, &flight));
            *self.lock(&flight.outcome) = Some(outcome.clone());
            flight.finished.notify_all();
            if let Some(value) = &outcome {
                self.insert(key, value.clone());
            }
            outcome
        } else {
            let mut done = self.lock(&flight.outcome);
            loop {
                if let Some(outcome) = done.as_ref() {
                    break outcome.clone();
                }
                if mine.is_cancelled() {
                    return None;
                }
                done = flight
                    .finished
                    .wait_timeout(done, LOOK_UP)
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .0;
            }
        };
        outcome.filter(|_| !mine.is_cancelled())
    }

    /// Run the work of a slow part until it has a result, passing on its
    /// progress to the plots waiting for it, and stopping once cancelled by
    /// the user or no longer wanted.
    fn compute(&self, flight: &InFlight, mut work: Work) -> Option<Cached> {
        let mut last_look = std::time::Instant::now();
        let mut unwanted_since: Option<std::time::Instant> = None;
        loop {
            let out_of_time = || last_look.elapsed() >= LOOK_UP;
            if let Some(outcome) = work(&flight.progress, &out_of_time) {
                return outcome;
            }
            last_look = std::time::Instant::now();
            let stage = flight.progress.stage();
            let (done, total) = flight.progress.counts();
            let mut wanted = false;
            for plot in self.lock(&flight.wanted_by).iter() {
                wanted |= plot.report_stage(&stage, done, total);
            }
            if wanted {
                unwanted_since = None;
            }
            let unwanted_too_long = !wanted
                && unwanted_since
                    .get_or_insert_with(std::time::Instant::now)
                    .elapsed()
                    >= UNWANTED_GRACE;
            if flight.cancelled.load(std::sync::atomic::Ordering::Relaxed) || unwanted_too_long {
                flight.progress.cancel();
            }
        }
    }

    /// Cancel what is computed for the plot built with `progress`, as the
    /// user asked: it is not computed again until asked. That includes
    /// what the plot has not yet come to ask for.
    pub fn cancel(&self, progress: &std::sync::Arc<crate::jobs::Progress>) {
        progress.cancel();
        let computing = self.lock(&self.computing);
        *self.lock(&self.cancelled_plot) = Some(progress.clone());
        for flight in computing.iter() {
            let wanted = self
                .lock(&flight.wanted_by)
                .iter()
                .any(|p| std::sync::Arc::ptr_eq(p, progress));
            if wanted {
                flight
                    .cancelled
                    .store(true, std::sync::atomic::Ordering::Relaxed);
                flight.progress.cancel();
                *self.lock(&self.cancelled) = Some(flight.key.clone());
            }
        }
    }

    /// Compute again what was cancelled, when a plot needs it.
    pub fn forget_cancelled(&self) {
        let _computing = self.lock(&self.computing);
        *self.lock(&self.cancelled_plot) = None;
        *self.lock(&self.cancelled) = None;
    }

    fn lock<'a, T>(&self, mutex: &'a std::sync::Mutex<T>) -> std::sync::MutexGuard<'a, T> {
        mutex
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The slow part for `key`, if kept, which makes it the most recently
    /// used.
    fn get(&self, key: &OrdinationKey) -> Option<Cached> {
        let mut entries = self.entries();
        let index = entries.iter().position(|(k, _)| k == key)?;
        let entry = entries.remove(index);
        let value = entry.1.clone();
        entries.push(entry);
        Some(value)
    }

    fn insert(&self, key: OrdinationKey, value: Cached) {
        self.computed
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut entries = self.entries();
        entries.retain(|(k, _)| *k != key);
        if entries.len() >= ORDINATION_CACHE_SIZE {
            entries.remove(0);
        }
        entries.push((key, value));
    }

    fn entries(&self) -> std::sync::MutexGuard<'_, Vec<(OrdinationKey, Cached)>> {
        self.entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The number of layouts computed so far, not counting those reused.
    pub fn computed(&self) -> usize {
        self.computed.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The number of calculations started so far, finished or not.
    pub fn started(&self) -> usize {
        self.started.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// The plots, each available in one or more modes.
/// The direction of grid lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grid {
    /// Across the plot at the ticks of its vertical axis.
    Horizontal,
    /// Up the plot at the ticks of its horizontal axis.
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PlotKind {
    ExtendedErrorBar,
    Bar,
    Box,
    ProfileBar,
    Scatter,
    SequenceHistogram,
    PValueHistogram,
    MultipleComparison,
    Heatmap,
    PostHoc,
    Rarefaction,
    Volcano,
    Composition,
    AlphaDiversity,
    Ordination,
    DistanceBox,
    /// The samples clustered by the community distance.
    Dendrogram,
    /// The community distance between every pair of samples or groups.
    DistanceHeatmap,
    CorrelationScatter,
    SharedFeatures,
    RankAbundance,
    Ancom,
    Mantel,
    GroupHeatmap,
    CoOccurrence,
    PrevalenceAbundance,
    Map,
    /// An alpha diversity measure against the numeric field (correlation).
    AlphaScatter,
    /// A plot the assistant described ([`CustomPlot`]), in any mode once
    /// there is one.
    Custom,
}

impl PlotKind {
    pub fn name(self) -> &'static str {
        match self {
            PlotKind::ExtendedErrorBar => "Extended error bar plot",
            PlotKind::Bar => "Bar plot",
            PlotKind::Box => "Box plot",
            PlotKind::ProfileBar => "Profile bar plot",
            PlotKind::Scatter => "Scatter plot",
            PlotKind::SequenceHistogram => "Sequence histogram",
            PlotKind::PValueHistogram => "p-value histogram",
            PlotKind::MultipleComparison => "Multiple comparison plots",
            PlotKind::Heatmap => "Heatmap",
            PlotKind::PostHoc => "Post-hoc plot",
            PlotKind::Rarefaction => "Rarefaction curves",
            PlotKind::Volcano => "Volcano plot",
            PlotKind::Composition => "Composition bar plot",
            PlotKind::AlphaDiversity => "Alpha diversity plot",
            PlotKind::Ordination => "Ordination plot",
            PlotKind::DistanceBox => "Distance box plot",
            PlotKind::Dendrogram => "Sample dendrogram",
            PlotKind::DistanceHeatmap => "Distance heatmap",
            PlotKind::CorrelationScatter => "Correlation scatter plot",
            PlotKind::SharedFeatures => "Shared features plot",
            PlotKind::RankAbundance => "Rank-abundance curves",
            PlotKind::Ancom => "ANCOM plot",
            PlotKind::Mantel => "Mantel test plot",
            PlotKind::GroupHeatmap => "Heatmap of groups",
            PlotKind::CoOccurrence => "Co-occurrence heatmap",
            PlotKind::PrevalenceAbundance => "Prevalence-abundance plot",
            PlotKind::Map => "Map of sample locations",
            PlotKind::AlphaScatter => "Alpha diversity scatter plot",
            PlotKind::Custom => "Custom plot",
        }
    }

    /// The group the plot is listed under in `mode`: by what it shows the
    /// results of (the tests of features, the community tests, another
    /// analysis) or, for plots of no test, that it describes the samples.
    pub fn group(self, mode: Mode) -> PlotGroup {
        use PlotKind::*;
        match self {
            // The two-sample bar plot draws a statistic of every feature.
            Bar if mode == Mode::TwoSamples => PlotGroup::AllFeatures,
            ExtendedErrorBar | Volcano | Scatter | PValueHistogram | MultipleComparison => {
                PlotGroup::AllFeatures
            }
            Bar | Box | PostHoc | CorrelationScatter => PlotGroup::OneFeature,
            AlphaDiversity | AlphaScatter | Ordination | DistanceBox | Dendrogram
            | DistanceHeatmap | Mantel => PlotGroup::Community,
            Composition | ProfileBar | Heatmap | GroupHeatmap | PrevalenceAbundance
            | SharedFeatures | SequenceHistogram | Rarefaction | RankAbundance | Map => {
                PlotGroup::Samples
            }
            Ancom | CoOccurrence => PlotGroup::Other,
            Custom => PlotGroup::Custom,
        }
    }

    /// The plots offered in a mode, by group in the order of
    /// [`PlotGroup::ALL`] and by name within a group.
    pub fn grouped(mode: Mode) -> Vec<(PlotGroup, Vec<PlotKind>)> {
        PlotGroup::ALL
            .into_iter()
            .map(|group| {
                let mut kinds: Vec<PlotKind> = Self::available(mode)
                    .iter()
                    .copied()
                    .filter(|kind| kind.group(mode) == group)
                    .collect();
                kinds.sort_by_key(|kind| kind.name().to_lowercase());
                (group, kinds)
            })
            .filter(|(_, kinds)| !kinds.is_empty())
            .collect()
    }

    /// The plots offered in a mode; the first is the default.
    pub fn available(mode: Mode) -> &'static [PlotKind] {
        match mode {
            Mode::TwoSamples => &[
                PlotKind::ExtendedErrorBar,
                PlotKind::Bar,
                PlotKind::ProfileBar,
                PlotKind::Scatter,
                PlotKind::SequenceHistogram,
                PlotKind::PValueHistogram,
                PlotKind::MultipleComparison,
                PlotKind::Rarefaction,
                PlotKind::Volcano,
                PlotKind::Composition,
                PlotKind::SharedFeatures,
                PlotKind::RankAbundance,
            ],
            Mode::TwoGroups => &[
                PlotKind::Composition,
                PlotKind::ExtendedErrorBar,
                PlotKind::Bar,
                PlotKind::Box,
                PlotKind::Scatter,
                PlotKind::Heatmap,
                PlotKind::CoOccurrence,
                PlotKind::PrevalenceAbundance,
                PlotKind::Rarefaction,
                PlotKind::Volcano,
                PlotKind::PValueHistogram,
                PlotKind::AlphaDiversity,
                PlotKind::Ordination,
                PlotKind::DistanceBox,
                PlotKind::Dendrogram,
                PlotKind::DistanceHeatmap,
                PlotKind::Ancom,
                PlotKind::SharedFeatures,
                PlotKind::RankAbundance,
                PlotKind::Map,
            ],
            Mode::Correlation => &[
                PlotKind::CorrelationScatter,
                PlotKind::Volcano,
                PlotKind::PValueHistogram,
                PlotKind::AlphaScatter,
                PlotKind::Mantel,
                PlotKind::Ordination,
                PlotKind::Dendrogram,
                PlotKind::DistanceHeatmap,
                PlotKind::Composition,
                PlotKind::Heatmap,
                PlotKind::Rarefaction,
                PlotKind::RankAbundance,
                PlotKind::CoOccurrence,
                PlotKind::Map,
            ],
            Mode::MultipleGroups => &[
                PlotKind::Composition,
                PlotKind::Ordination,
                PlotKind::Heatmap,
                PlotKind::CoOccurrence,
                PlotKind::PrevalenceAbundance,
                PlotKind::Bar,
                PlotKind::Box,
                PlotKind::PostHoc,
                PlotKind::Rarefaction,
                PlotKind::Volcano,
                PlotKind::PValueHistogram,
                PlotKind::AlphaDiversity,
                PlotKind::DistanceBox,
                PlotKind::Dendrogram,
                PlotKind::DistanceHeatmap,
                PlotKind::Ancom,
                PlotKind::SharedFeatures,
                PlotKind::RankAbundance,
                PlotKind::Map,
            ],
        }
    }

    /// The plot as the plot selector lists it: the heatmap of groups is the
    /// heatmap with groups for columns ([`PlotSettings::heatmap_columns`]).
    pub fn listed(self) -> PlotKind {
        match self {
            PlotKind::GroupHeatmap => PlotKind::Heatmap,
            kind => kind,
        }
    }

    /// True if the plot is offered in `mode`, as one of
    /// [`PlotKind::available`] or as the heatmap of groups, which is
    /// offered wherever the heatmap is and there are groups.
    pub fn is_offered(self, mode: Mode) -> bool {
        Self::available(mode).contains(&self.listed())
            && !(self == PlotKind::GroupHeatmap && !HeatmapColumns::has_groups(mode))
    }

    /// True if the plot can draw chosen features in red.
    pub fn supports_highlight(self, mode: Mode) -> bool {
        match self {
            PlotKind::ExtendedErrorBar
            | PlotKind::Scatter
            | PlotKind::ProfileBar
            | PlotKind::Volcano
            | PlotKind::Ancom
            | PlotKind::PrevalenceAbundance
            | PlotKind::GroupHeatmap
            | PlotKind::CoOccurrence => true,
            PlotKind::Bar => mode == Mode::TwoSamples,
            _ => false,
        }
    }

    /// True if the plot draws each sample, so that samples can be
    /// highlighted in it.
    pub fn shows_samples(self, mode: Mode) -> bool {
        use PlotKind::*;
        match self {
            Bar => mode != Mode::TwoSamples,
            Box | CorrelationScatter | Rarefaction | Composition | AlphaDiversity | Ordination
            | RankAbundance | Map | AlphaScatter | Heatmap | Dendrogram | DistanceHeatmap => true,
            _ => false,
        }
    }

    /// True if the Highlight controls choose samples for the plot (by
    /// group or by metadata) rather than features: it draws samples and
    /// cannot highlight features. Plots that [`PlotKind::marks_nothing`]
    /// highlight no samples.
    pub fn highlights_samples(self, mode: Mode) -> bool {
        self.shows_samples(mode) && !self.supports_highlight(mode) && !self.marks_nothing(mode)
    }

    /// True if the plot highlights nothing and marks nothing selected: the
    /// map, the rank-abundance curves (which draw the curves of the
    /// selected samples above the others instead:
    /// [`PlotSettings::raised_samples`]), the rarefaction curves and the
    /// composition plot of two samples. Its Highlight controls are switched
    /// off.
    pub fn marks_nothing(self, mode: Mode) -> bool {
        match self {
            PlotKind::Map | PlotKind::RankAbundance | PlotKind::Rarefaction => true,
            PlotKind::Composition => mode == Mode::TwoSamples,
            _ => false,
        }
    }

    /// True if the plot shows the selected feature only.
    pub fn uses_selected_feature(self, mode: Mode) -> bool {
        match self {
            PlotKind::Box | PlotKind::PostHoc | PlotKind::CorrelationScatter => true,
            PlotKind::Bar => mode != Mode::TwoSamples,
            _ => false,
        }
    }
}

/// Groups of plots, as the plot selector lists them: by the level of the
/// results they show, which are the sections of the Statistics frame (the
/// tests of features, the community tests), then the plots that describe
/// the samples without a test, and the analyses with a test of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlotGroup {
    /// The results of the tests of features, for every feature: which
    /// differ, and how much?
    AllFeatures,
    /// The same results for the selected feature: what does it look like
    /// in every sample?
    OneFeature,
    /// The results of the community tests: do the groups differ in
    /// diversity or composition, or do these follow a variable?
    Community,
    /// The samples as they are, with no test: what they are made of, how
    /// deeply they were sequenced, where they are from.
    Samples,
    /// Analyses with a test of their own: ANCOM, and the correlations
    /// between features.
    Other,
    /// A plot the assistant drew: listed only when there is one.
    Custom,
}

impl PlotGroup {
    pub const ALL: [PlotGroup; 5] = [
        PlotGroup::OneFeature,
        PlotGroup::AllFeatures,
        PlotGroup::Other,
        PlotGroup::Community,
        PlotGroup::Samples,
    ];

    pub fn name(self) -> &'static str {
        match self {
            PlotGroup::AllFeatures => "Feature tests: all features",
            PlotGroup::OneFeature => "Feature tests: one feature",
            PlotGroup::Community => "Community tests",
            PlotGroup::Samples => "Exploratory plots",
            PlotGroup::Other => "Feature tests: other methods",
            PlotGroup::Custom => "Drawn by the assistant",
        }
    }
}

/// Which features the box plot shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BoxFeatures {
    /// The feature selected in the feature table.
    Selected,
    /// The most significant features that pass the filters.
    MostSignificant,
    /// The features typed in the settings (or Ctrl+clicked in the feature
    /// table).
    Listed,
}

/// The settings of every plot, as set in the Plot panel.
/// Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PlotSettings {
    pub error_bar: extended_error_bar::Options,
    /// Show sequence counts instead of proportions in the bars of the
    /// two-sample extended error bar plot.
    pub error_bar_sequence_counts: bool,
    pub post_hoc: extended_error_bar::Options,
    /// Leave pairs of groups that do not differ significantly out of the
    /// post-hoc plot.
    pub post_hoc_only_significant: bool,
    /// The two-sample bar plot.
    pub stat_bar: sample_plots::StatBarOptions,
    pub profile_bar: sample_plots::ProfileBarOptions,
    /// Draw only the features that pass the filters in the profile bar plot.
    pub profile_bar_only_active: bool,
    /// Whether the two-sample bar plot shows only the features that pass
    /// the filters (as STAMP v2 did) or all of them.
    pub stat_bar_only_active: bool,
    pub scatter: scatter::Options,
    /// What the error bars of the two-group scatter plot span.
    pub group_spread: scatter::Spread,
    pub sequence_histogram: histogram::SequenceOptions,
    pub p_value_histogram: histogram::PValueOptions,
    /// Plot corrected rather than uncorrected p-values in the histogram.
    pub p_value_histogram_corrected: bool,
    pub multiple_comparison: sample_plots::MultCompOptions,
    /// The bar plot of one feature across groups.
    pub bar: feature_plots::BarOptions,
    pub box_plot: feature_plots::BoxOptions,
    /// Which features the box plot shows: the selected one, the most
    /// significant `box_feature_count`, or those listed in
    /// `box_feature_list` (one per line); and the metadata field whose
    /// categories may order its groups.
    pub box_features: BoxFeatures,
    pub box_feature_count: usize,
    pub box_feature_list: String,
    pub box_category_field: Option<String>,
    /// What the group bar and box plots show for each sample.
    pub feature_field: feature_plots::Field,
    pub heatmap: heatmap::Options,
    pub rarefaction: rarefaction::Options,
    pub volcano: volcano::Options,
    pub composition: composition::Options,
    pub correlation: correlation_plot::Options,
    /// The measure of the alpha diversity plots. How the samples are made
    /// comparable, the distance between them and the permutations of the
    /// tests are the community analysis's ([`Session::community`]).
    pub alpha_metric: AlphaMetric,
    pub alpha_box: feature_plots::BoxOptions,
    /// The ordination plot: its method, how it looks, whether its tests
    /// are written above it (the community tests for PCoA and NMDS; the
    /// permutation tests of db-RDA and CCA), and the explanatory variables
    /// of db-RDA and CCA (metadata fields; none: the field that defines the
    /// groups).
    pub ordination_method: community_plots::OrdinationMethod,
    /// NMDS: random starts besides the start from the PCoA layout; the
    /// layout of lowest stress is kept (0: the PCoA start alone).
    pub ordination_nmds_starts: usize,
    pub ordination: ordination_plot::Options,
    pub ordination_show_tests: bool,
    pub ordination_variables: Vec<String>,
    pub distance_box: feature_plots::BoxOptions,
    pub dendrogram: dendrogram_plot::Options,
    pub distance_heatmap: distance_heatmap::Options,
    pub mantel: correlation_plot::Options,
    pub shared: shared_features::Options,
    pub rank_abundance: rank_abundance::Options,
    /// How the ANCOM plot looks; its test and significance level are the
    /// session's ([`Session::ancom`]).
    pub ancom: ancom_plot::Options,
    /// Draw only the features that pass the filters in the volcano plot,
    /// in the scatter plot, and in the co-occurrence heatmap.
    pub volcano_only_active: bool,
    pub scatter_only_active: bool,
    pub co_occurrence_only_active: bool,
    /// Which distances the box plot of distances shows.
    pub distance_box_show: community_plots::DistanceBoxes,
    /// A metadata field drawn as a second strip above the heatmap.
    pub heatmap_annotation_field: Option<String>,
    /// Whether the heatmap's columns are the samples or the groups (in the
    /// analyses with groups); each has its own settings, `heatmap` and
    /// `group_heatmap`.
    pub heatmap_columns: HeatmapColumns,
    /// The plots drawn without horizontal grid lines, by their ids (grid
    /// lines are drawn by default; see [`PlotSettings::grid_lines`]).
    pub no_horizontal_grid: std::collections::BTreeSet<String>,
    /// The plots drawn without vertical grid lines, by their ids.
    pub no_vertical_grid: std::collections::BTreeSet<String>,
    /// Draw only the features that pass the filters in the heatmap.
    pub heatmap_only_active: bool,
    /// Show sequence counts instead of proportions in the heatmap.
    pub heatmap_sequence_counts: bool,
    /// The heatmap of groups: its appearance, what it summarises, whether
    /// only the features that pass the filters are drawn, and the metadata
    /// field whose categories label (and may order) the groups.
    pub group_heatmap: group_heatmap::Options,
    pub group_heatmap_summary: group_heatmap::Summary,
    pub group_heatmap_only_active: bool,
    pub group_heatmap_category_field: Option<String>,
    /// The co-occurrence heatmap: what is correlated, its appearance, the
    /// features always included (one per line, as typed), and the group to
    /// correlate within (`None`: every sample of the analysis).
    pub co_occurrence: co_occurrence_plot::Settings,
    pub co_occurrence_options: co_occurrence_plot::Options,
    pub co_occurrence_features: String,
    pub co_occurrence_group: Option<String>,
    /// The feature plotted against the selected one by the co-occurrence
    /// plot's scatter view; empty for the most strongly correlated.
    pub co_occurrence_pair: String,
    /// The appearance of that scatter view, which has the settings of the
    /// correlation scatter plot but is set apart from it.
    pub co_occurrence_pair_options: correlation_plot::Options,
    /// The prevalence-abundance plot: its appearance and view, the
    /// smallest proportion (%) at which a feature counts as present,
    /// whether only active features are drawn, whether the selected
    /// feature is highlighted, and other features to highlight (one per
    /// line).
    pub prevalence: prevalence_plot::Options,
    pub prevalence_min_abundance: f64,
    pub prevalence_only_active: bool,
    pub prevalence_highlight_selected: bool,
    pub prevalence_highlight: String,
    /// The map of sample locations, and the metadata fields holding the
    /// latitudes and longitudes (`None`: a field named like one).
    pub map: map_plot::Options,
    pub map_lat_field: Option<String>,
    pub map_lon_field: Option<String>,
    /// Features drawn in red by the plots that support highlighting.
    #[serde(skip)]
    pub highlighted: Vec<String>,
    /// Samples ringed in red by the plots that highlight samples.
    #[serde(skip)]
    pub highlighted_samples: Vec<String>,
    /// The samples selected, for the plots that draw them above the
    /// others rather than marking them (the rank-abundance curves).
    #[serde(skip)]
    pub raised_samples: Vec<String>,
    /// Preferences that apply to every plot: p-values below ten to this
    /// power are shown as a bound; the color of axes; and the colors of
    /// the two samples of a two-sample analysis.
    pub min_p_exponent: i32,
    pub axes_color: Color,
    /// Show a border, in the color of axes, along the edges of every
    /// figure: on screen only, not in the images saved of a plot.
    pub figure_border: bool,
    pub sample_colors: [Color; 2],
    /// The color of "Unclassified" in the composition bar plot.
    pub unclassified_color: Color,
    /// Font sizes of the tick labels, axis labels and legends of every
    /// plot, set in the preferences.
    pub fonts: stamp_plot::axes::Fonts,
}

impl PlotSettings {
    /// True if the plot `kind` of `mode` is drawn with grid lines in the
    /// direction `grid`: pale lines across it at the numbered ticks of an
    /// axis.
    pub fn grid_lines(&self, mode: Mode, kind: PlotKind, grid: Grid) -> bool {
        Self::has_grid(mode, kind, grid) && !self.no_grid(grid).contains(&format!("{kind:?}"))
    }

    /// Draw the plot `kind` with grid lines in the direction `grid` or
    /// without.
    pub fn set_grid_lines(&mut self, kind: PlotKind, grid: Grid, on: bool) {
        let key = format!("{kind:?}");
        let set = match grid {
            Grid::Horizontal => &mut self.no_horizontal_grid,
            Grid::Vertical => &mut self.no_vertical_grid,
        };
        if on {
            set.remove(&key);
        } else {
            set.insert(key);
        }
    }

    fn no_grid(&self, grid: Grid) -> &std::collections::BTreeSet<String> {
        match grid {
            Grid::Horizontal => &self.no_horizontal_grid,
            Grid::Vertical => &self.no_vertical_grid,
        }
    }

    /// True if the plot `kind` of `mode` can have grid lines in the
    /// direction `grid`: it has an axis of numbers across which they help
    /// to read values. Not the heatmaps and the map, which have no such
    /// axes, nor the composition bar plot, whose stacked bars they would
    /// cross. Plots with names along one axis have lines one way only:
    /// the extended error bar, post-hoc and two-sample bar plots (rows of
    /// features, values across) vertical ones, the bar plot of a feature's
    /// samples, the profile bar plot and the shared-features plot (the
    /// bars of its UpSet form; a Venn diagram has no axis) horizontal
    /// ones.
    pub fn has_grid(mode: Mode, kind: PlotKind, grid: Grid) -> bool {
        if Self::one_grid_switch(kind) {
            return grid == Grid::Vertical;
        }
        let none = matches!(
            kind,
            PlotKind::Heatmap
                | PlotKind::GroupHeatmap
                | PlotKind::DistanceHeatmap
                | PlotKind::CoOccurrence
                | PlotKind::Map
                | PlotKind::Composition
                | PlotKind::Custom
        );
        let rows = matches!(kind, PlotKind::ExtendedErrorBar | PlotKind::PostHoc)
            || (kind == PlotKind::Bar && mode == Mode::TwoSamples);
        let columns = matches!(kind, PlotKind::ProfileBar | PlotKind::SharedFeatures)
            || (kind == PlotKind::Bar && mode != Mode::TwoSamples);
        !none
            && match grid {
                Grid::Horizontal => !rows,
                Grid::Vertical => !columns,
            }
    }

    /// True for a plot whose grid lines run one way or the other with its
    /// layout, and so has one switch for them, "Show grid lines", kept as
    /// the vertical one: the sample dendrogram, whose lines cross its axis
    /// of distances, upright with the samples down the right side and
    /// level with them along the bottom.
    pub fn one_grid_switch(kind: PlotKind) -> bool {
        kind == PlotKind::Dendrogram
    }

    /// True for a plot whose switch for grid lines is labelled "Show grid
    /// lines", without a direction: a plot with one switch for both
    /// directions ([`PlotSettings::one_grid_switch`]), and the
    /// shared-features plot, whose only lines are those behind the bars
    /// of its UpSet form.
    pub fn plain_grid_label(kind: PlotKind) -> bool {
        Self::one_grid_switch(kind) || kind == PlotKind::SharedFeatures
    }

    /// Whether the plot `kind` is drawn with horizontal and with vertical
    /// grid lines; a plot with one switch has it for both.
    pub fn grids(&self, mode: Mode, kind: PlotKind) -> (bool, bool) {
        if Self::one_grid_switch(kind) {
            let on = self.grid_lines(mode, kind, Grid::Vertical);
            (on, on)
        } else {
            (
                self.grid_lines(mode, kind, Grid::Horizontal),
                self.grid_lines(mode, kind, Grid::Vertical),
            )
        }
    }

    /// The heatmap drawn in `mode`: of the samples, or of the groups when
    /// they are chosen for the columns and the analysis has groups.
    pub fn heatmap_kind(&self, mode: Mode) -> PlotKind {
        if self.heatmap_columns == HeatmapColumns::Groups && HeatmapColumns::has_groups(mode) {
            PlotKind::GroupHeatmap
        } else {
            PlotKind::Heatmap
        }
    }

    /// True if the plot `kind` colors samples by the abundance of the
    /// selected feature, so that it changes with the selection.
    pub fn colors_by_selected_feature(&self, kind: PlotKind) -> bool {
        use stamp_plot::ordination_style::ColorSource;
        let options = match kind {
            PlotKind::Ordination => &self.ordination,
            PlotKind::Map => {
                return self.map.color_by == ColorSource::SelectedFeature
                    || self.map.size_by == map_plot::SizeSource::SelectedFeature
            }
            _ => return false,
        };
        options.color_by == stamp_plot::ordination_style::ColorSource::SelectedFeature
    }
}

/// What the columns of the heatmap are: the samples, or the groups (each
/// a summary of its samples), which [`PlotKind::GroupHeatmap`] draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum HeatmapColumns {
    #[default]
    Samples,
    Groups,
}

impl HeatmapColumns {
    /// Whether the analyses of `mode` have groups to be columns.
    pub fn has_groups(mode: Mode) -> bool {
        matches!(mode, Mode::TwoGroups | Mode::MultipleGroups)
    }
}

/// The most random starts of NMDS that the Plot panel offers.
pub const NMDS_STARTS_MAX: usize = 1000;

impl Default for PlotSettings {
    fn default() -> Self {
        // Every plot that has a legend starts with one, placed where it
        // covers least.
        let legend = LegendPosition::Best;
        PlotSettings {
            error_bar: extended_error_bar::Options {
                legend: extended_error_bar::Legend::Below,
                ..Default::default()
            },
            error_bar_sequence_counts: false,
            post_hoc: extended_error_bar::Options::default(),
            post_hoc_only_significant: true,
            stat_bar: sample_plots::StatBarOptions {
                legend,
                ..Default::default()
            },
            profile_bar: sample_plots::ProfileBarOptions {
                legend,
                ..Default::default()
            },
            profile_bar_only_active: true,
            stat_bar_only_active: true,
            scatter: scatter::Options {
                height: 6.0,
                ..Default::default()
            },
            group_spread: scatter::Spread::Percentiles2And98,
            sequence_histogram: histogram::SequenceOptions {
                legend,
                height: 6.0,
                ..Default::default()
            },
            p_value_histogram: histogram::PValueOptions {
                height: 6.0,
                ..Default::default()
            },
            p_value_histogram_corrected: true,
            multiple_comparison: sample_plots::MultCompOptions::default(),
            bar: feature_plots::BarOptions {
                legend,
                ..Default::default()
            },
            box_plot: feature_plots::BoxOptions {
                height: 6.0,
                ..Default::default()
            },
            box_features: BoxFeatures::Selected,
            box_feature_count: 4,
            box_feature_list: String::new(),
            box_category_field: None,
            feature_field: feature_plots::Field::Proportion,
            heatmap: heatmap::Options {
                legend,
                height: 6.0,
                ..Default::default()
            },
            rarefaction: rarefaction::Options::default(),
            volcano: volcano::Options::default(),
            correlation: correlation_plot::Options::default(),
            composition: composition::Options::default(),
            alpha_metric: AlphaMetric::Shannon,
            alpha_box: feature_plots::BoxOptions {
                height: 6.0,
                ..Default::default()
            },
            ordination_method: community_plots::OrdinationMethod::Pcoa,
            ordination_nmds_starts: stamp_core::stats::diversity::NMDS_RANDOM_STARTS,
            ordination: ordination_plot::Options {
                legend,
                ..Default::default()
            },
            ordination_show_tests: true,
            ordination_variables: Vec::new(),
            distance_box: feature_plots::BoxOptions {
                height: 6.0,
                ..Default::default()
            },
            dendrogram: dendrogram_plot::Options::default(),
            distance_heatmap: distance_heatmap::Options::default(),
            mantel: correlation_plot::Options {
                unique_shapes: false,
                legend: LegendPosition::None,
                ..Default::default()
            },
            shared: shared_features::Options::default(),
            rank_abundance: rank_abundance::Options::default(),
            ancom: ancom_plot::Options::default(),
            volcano_only_active: false,
            scatter_only_active: false,
            co_occurrence_only_active: false,
            distance_box_show: community_plots::DistanceBoxes::Both,
            heatmap_annotation_field: None,
            heatmap_columns: HeatmapColumns::Samples,
            no_horizontal_grid: std::collections::BTreeSet::new(),
            no_vertical_grid: std::collections::BTreeSet::new(),
            heatmap_only_active: false,
            heatmap_sequence_counts: false,
            group_heatmap: group_heatmap::Options::default(),
            group_heatmap_summary: group_heatmap::Summary::default(),
            group_heatmap_only_active: false,
            group_heatmap_category_field: None,
            co_occurrence: co_occurrence_plot::Settings::default(),
            co_occurrence_options: co_occurrence_plot::Options::default(),
            co_occurrence_features: String::new(),
            co_occurrence_group: None,
            co_occurrence_pair: String::new(),
            co_occurrence_pair_options: correlation_plot::Options::default(),
            prevalence: prevalence_plot::Options::default(),
            prevalence_min_abundance: 0.0,
            prevalence_only_active: false,
            prevalence_highlight_selected: true,
            prevalence_highlight: String::new(),
            map: map_plot::Options::default(),
            map_lat_field: None,
            map_lon_field: None,
            highlighted: Vec::new(),
            highlighted_samples: Vec::new(),
            raised_samples: Vec::new(),
            min_p_exponent: -15,
            axes_color: AXES_COLOR,
            figure_border: false,
            sample_colors: [SAMPLE1_COLOR, SAMPLE2_COLOR],
            unclassified_color: composition::UNCLASSIFIED_COLOR,
            fonts: stamp_plot::axes::Fonts::default(),
        }
    }
}

/// The largest custom axis limit, either way.
pub const AXIS_LIMIT: f64 = 1e12;

/// Custom axis limits made usable: within [`AXIS_LIMIT`] of zero, a limit
/// that is not a number (or infinite) replaced by that of `default`, and
/// the upper above the lower.
pub fn finite_limits(limits: Option<(f64, f64)>, default: (f64, f64)) -> Option<(f64, f64)> {
    limits.map(|(low, high)| {
        let fix = |value: f64, default: f64| {
            if value.is_finite() {
                value.clamp(-AXIS_LIMIT, AXIS_LIMIT)
            } else {
                default
            }
        };
        let (low, high) = (fix(low, default.0), fix(high, default.1));
        (low, if high > low { high } else { low + 1.0 })
    })
}

impl PlotSettings {
    /// Forget the names of features typed or chosen for another dataset:
    /// the box plot's list, the co-occurrence plot's features and pair,
    /// and the features highlighted in the prevalence plot. Everything else
    /// is kept, as it is not tied to the data.
    pub fn forget_dataset(&mut self) {
        self.box_feature_list.clear();
        self.co_occurrence_features.clear();
        self.co_occurrence_pair.clear();
        self.prevalence_highlight.clear();
    }

    /// The same settings with every custom axis limit finite: a limit that
    /// is not (remembered from a build that let one be typed) makes the
    /// axis automatic again.
    pub fn with_finite_limits(mut self) -> PlotSettings {
        let fix = |limits: &mut Option<(f64, f64)>| {
            *limits = finite_limits(
                limits.filter(|(low, high)| low.is_finite() && high.is_finite()),
                (0.0, 1.0),
            );
        };
        fix(&mut self.error_bar.effect_limits);
        fix(&mut self.post_hoc.effect_limits);
        fix(&mut self.bar.value_limits);
        for boxes in [
            &mut self.box_plot,
            &mut self.alpha_box,
            &mut self.distance_box,
        ] {
            fix(&mut boxes.value_limits);
        }
        for options in [
            &mut self.correlation,
            &mut self.mantel,
            &mut self.co_occurrence_pair_options,
        ] {
            fix(&mut options.x_limits);
            fix(&mut options.y_limits);
        }
        fix(&mut self.scatter.limits);
        fix(&mut self.sequence_histogram.x_limits);
        fix(&mut self.volcano.x_limits);
        fix(&mut self.volcano.y_limits);
        self.ordination_nmds_starts = self.ordination_nmds_starts.min(NMDS_STARTS_MAX);
        self
    }

    /// Return the settings of one plot to their defaults.
    pub fn reset(&mut self, mode: Mode, kind: PlotKind) {
        let defaults = PlotSettings::default();
        self.no_horizontal_grid.remove(&format!("{kind:?}"));
        self.no_vertical_grid.remove(&format!("{kind:?}"));
        match kind {
            PlotKind::ExtendedErrorBar => {
                self.error_bar = defaults.error_bar;
                self.error_bar_sequence_counts = defaults.error_bar_sequence_counts;
            }
            PlotKind::PostHoc => {
                self.post_hoc = defaults.post_hoc;
                self.post_hoc_only_significant = defaults.post_hoc_only_significant;
            }
            PlotKind::Bar if mode == Mode::TwoSamples => {
                self.stat_bar = defaults.stat_bar;
                self.stat_bar_only_active = defaults.stat_bar_only_active;
            }
            PlotKind::Bar => {
                self.bar = defaults.bar;
                self.feature_field = defaults.feature_field;
            }
            PlotKind::Box => {
                self.box_plot = defaults.box_plot;
                self.feature_field = defaults.feature_field;
                self.box_features = defaults.box_features;
                self.box_feature_count = defaults.box_feature_count;
                self.box_feature_list = defaults.box_feature_list;
                self.box_category_field = defaults.box_category_field;
            }
            PlotKind::ProfileBar => {
                self.profile_bar = defaults.profile_bar;
                self.profile_bar_only_active = defaults.profile_bar_only_active;
            }
            PlotKind::Scatter => {
                self.scatter = defaults.scatter;
                self.group_spread = defaults.group_spread;
                self.scatter_only_active = defaults.scatter_only_active;
            }
            PlotKind::SequenceHistogram => self.sequence_histogram = defaults.sequence_histogram,
            PlotKind::PValueHistogram => {
                self.p_value_histogram = defaults.p_value_histogram;
                self.p_value_histogram_corrected = defaults.p_value_histogram_corrected;
            }
            PlotKind::MultipleComparison => self.multiple_comparison = defaults.multiple_comparison,
            PlotKind::Rarefaction => self.rarefaction = defaults.rarefaction,
            PlotKind::Volcano => {
                self.volcano = defaults.volcano;
                self.volcano_only_active = defaults.volcano_only_active;
            }
            PlotKind::CorrelationScatter => self.correlation = defaults.correlation,
            PlotKind::AlphaScatter => {
                self.correlation = defaults.correlation;
                self.alpha_metric = defaults.alpha_metric;
            }
            PlotKind::Composition => self.composition = defaults.composition,
            PlotKind::SharedFeatures => self.shared = defaults.shared,
            PlotKind::RankAbundance => self.rank_abundance = defaults.rank_abundance,
            PlotKind::Ancom => self.ancom = defaults.ancom,
            PlotKind::Dendrogram => self.dendrogram = defaults.dendrogram,
            PlotKind::DistanceHeatmap => self.distance_heatmap = defaults.distance_heatmap,
            PlotKind::AlphaDiversity
            | PlotKind::Ordination
            | PlotKind::DistanceBox
            | PlotKind::Mantel => match kind {
                PlotKind::Mantel => self.mantel = defaults.mantel,
                PlotKind::AlphaDiversity => {
                    self.alpha_metric = defaults.alpha_metric;
                    self.alpha_box = defaults.alpha_box;
                }
                PlotKind::Ordination => {
                    self.ordination_method = defaults.ordination_method;
                    self.ordination_nmds_starts = defaults.ordination_nmds_starts;
                    self.ordination = defaults.ordination;
                    self.ordination_show_tests = defaults.ordination_show_tests;
                    self.ordination_variables = defaults.ordination_variables;
                }
                _ => {
                    self.distance_box = defaults.distance_box;
                    self.distance_box_show = defaults.distance_box_show;
                }
            },
            PlotKind::Heatmap => {
                self.heatmap = defaults.heatmap;
                self.heatmap_only_active = defaults.heatmap_only_active;
                self.heatmap_sequence_counts = defaults.heatmap_sequence_counts;
                self.heatmap_annotation_field = defaults.heatmap_annotation_field;
            }
            PlotKind::GroupHeatmap => {
                self.group_heatmap = defaults.group_heatmap;
                self.group_heatmap_summary = defaults.group_heatmap_summary;
                self.group_heatmap_only_active = defaults.group_heatmap_only_active;
                self.group_heatmap_category_field = defaults.group_heatmap_category_field;
            }
            PlotKind::PrevalenceAbundance => {
                self.prevalence = defaults.prevalence;
                self.prevalence_min_abundance = defaults.prevalence_min_abundance;
                self.prevalence_only_active = defaults.prevalence_only_active;
                self.prevalence_highlight_selected = defaults.prevalence_highlight_selected;
                self.prevalence_highlight = defaults.prevalence_highlight;
            }
            PlotKind::Map => {
                self.map = defaults.map;
                self.map_lat_field = defaults.map_lat_field;
                self.map_lon_field = defaults.map_lon_field;
            }
            PlotKind::CoOccurrence => {
                self.co_occurrence = defaults.co_occurrence;
                self.co_occurrence_options = defaults.co_occurrence_options;
                self.co_occurrence_features = defaults.co_occurrence_features;
                self.co_occurrence_group = defaults.co_occurrence_group;
                self.co_occurrence_pair = defaults.co_occurrence_pair;
                self.co_occurrence_pair_options = defaults.co_occurrence_pair_options;
                self.co_occurrence_only_active = defaults.co_occurrence_only_active;
            }
            // Its look is in its description.
            PlotKind::Custom => {}
        }
    }
}

/// The group heatmap of a profile whose sample `i` is in group
/// `sample_groups[i]`; `active` are the features that pass the filters.
fn group_heatmap_figure(
    session: &Session,
    profile: &stamp_core::Profile,
    sample_groups: &[usize],
    groups: &[String],
    active: &[String],
    settings: &PlotSettings,
) -> Figure {
    let mut data = group_heatmap::Data::from_profile(
        profile,
        sample_groups,
        groups,
        settings.group_heatmap_only_active.then_some(active),
        &settings.group_heatmap_summary,
    );
    let mut options = settings.group_heatmap.clone();
    let field = settings
        .group_heatmap_category_field
        .as_ref()
        .and_then(|field| {
            let metadata = session.metadata.as_ref()?;
            metadata
                .fields()
                .iter()
                .any(|f| f == field)
                .then_some((metadata, field))
        });
    match field {
        Some((metadata, field)) => {
            let members = |group: &str| -> Vec<String> {
                profile
                    .sample_names
                    .iter()
                    .zip(sample_groups)
                    .filter(|(_, &g)| groups.get(g).is_some_and(|name| name == group))
                    .map(|(sample, _)| sample.clone())
                    .collect()
            };
            data.set_categories(metadata, field, &members);
        }
        None => {
            // Without a field there is nothing to order the groups by.
            if options.column_order == group_heatmap::ColumnOrder::Category {
                options.column_order = group_heatmap::ColumnOrder::Alphabetical;
            }
        }
    }
    group_heatmap::plot(&data, &options)
}

thread_local! {
    /// The feature the co-occurrence scatter plot last drew against the
    /// selected one when none was chosen (the most strongly correlated),
    /// for the settings to show ([`take_pair_partner`]).
    static PAIR_PARTNER: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// The most strongly correlated feature found while the last figure was
/// built, if it drew the co-occurrence scatter plot without a feature
/// chosen; cleared by taking it.
pub fn take_pair_partner() -> Option<String> {
    PAIR_PARTNER.with(|p| p.take())
}

/// The features typed in the co-occurrence settings, one per line.
pub fn typed_features(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// The co-occurrence heatmap (or the correlations of the selected feature)
/// of a profile, within one group if the settings name one of `groups`;
/// `active` are the features that pass the filters.
fn co_occurrence_figure(
    session: &Session,
    profile: &stamp_core::Profile,
    sample_groups: &[usize],
    groups: &[String],
    active: &[String],
    settings: &PlotSettings,
) -> Figure {
    let columns: Option<Vec<usize>> = settings
        .co_occurrence_group
        .as_ref()
        .and_then(|name| groups.iter().position(|g| g == name))
        .map(|group| {
            (0..sample_groups.len())
                .filter(|&i| sample_groups[i] == group)
                .collect()
        });
    let co = co_occurrence_plot::Settings {
        forced: typed_features(&settings.co_occurrence_features),
        only: settings.co_occurrence_only_active.then(|| active.to_vec()),
        ..settings.co_occurrence.clone()
    };
    let options = &co_occurrence_plot::Options {
        min_p_value_exponent: settings.min_p_exponent,
        highlighted: settings.highlighted.clone(),
        ..settings.co_occurrence_options.clone()
    };
    let samples = columns
        .as_ref()
        .map_or(profile.sample_names.len(), Vec::len);
    match co.view {
        co_occurrence_plot::View::Matrix => {
            match co_occurrence_plot::Data::compute(profile, columns.as_deref(), &co) {
                Ok(data) => co_occurrence_plot::matrix_plot(&data, &co, options),
                Err(message) => Figure::message(&message),
            }
        }
        co_occurrence_plot::View::OneFeature => {
            let Some(feature) = &session.selected_feature else {
                return Figure::message(NO_FEATURE);
            };
            match co_occurrence_plot::compute_partners(profile, columns.as_deref(), feature, &co) {
                Ok(found) => {
                    co_occurrence_plot::partner_plot(feature, &found, samples, co.clr, &co, options)
                }
                Err(message) => Figure::message(&message),
            }
        }
        co_occurrence_plot::View::Pair => {
            let Some(feature) = &session.selected_feature else {
                return Figure::message(NO_FEATURE);
            };
            // The first name typed; without one, the most strongly
            // correlated feature, which the settings then show.
            let typed = typed_features(&settings.co_occurrence_pair);
            let chosen = match typed.first() {
                Some(name) => Some(name.clone()),
                None => {
                    let partner = co_occurrence_plot::strongest_partner(
                        profile,
                        columns.as_deref(),
                        feature,
                        &co,
                    )
                    .ok();
                    PAIR_PARTNER.with(|p| p.replace(partner.clone()));
                    partner
                }
            };
            let other = chosen.as_deref().unwrap_or("");
            let colors: Vec<Color> = groups.iter().map(|g| session.group_color(g)).collect();
            let markers = session.group_markers(groups);
            co_occurrence_plot::pair_plot(
                profile,
                columns.as_deref(),
                feature,
                (!other.is_empty()).then_some(other),
                (!groups.is_empty()).then_some(co_occurrence_plot::PairGroups {
                    sample_groups,
                    names: groups,
                    colors: &colors,
                    markers: &markers,
                }),
                &co,
                &settings.co_occurrence_pair_options,
            )
        }
    }
}

/// The features of the box plot: the selected one, the most significant of
/// `ranked` (features that pass the filters, most significant first), or
/// those listed in the settings.
pub fn box_feature_names(
    settings: &PlotSettings,
    selected: Option<&str>,
    ranked: &[String],
) -> Vec<String> {
    match settings.box_features {
        BoxFeatures::Selected => selected.map(str::to_string).into_iter().collect(),
        BoxFeatures::MostSignificant => ranked
            .iter()
            .take(settings.box_feature_count.max(1))
            .cloned()
            .collect(),
        BoxFeatures::Listed => typed_features(&settings.box_feature_list),
    }
}

/// The box plot of the features chosen in the settings; `data_of` gives a
/// feature's values in each group (`None` for an unknown feature), and
/// `group_samples` the samples of each group, by name.
fn box_figure(
    session: &Session,
    settings: &PlotSettings,
    ranked: &[String],
    data_of: &dyn Fn(&str) -> Option<feature_plots::FeatureData>,
    group_samples: &dyn Fn(&str) -> Vec<String>,
) -> Figure {
    let names = box_feature_names(settings, session.selected_feature.as_deref(), ranked);
    let data: Vec<feature_plots::FeatureData> = names.iter().filter_map(|n| data_of(n)).collect();
    if data.is_empty() {
        return Figure::message(match settings.box_features {
            BoxFeatures::Selected => NO_FEATURE,
            BoxFeatures::MostSignificant => "No feature passes the filters",
            BoxFeatures::Listed => {
                "List features in the Plot panel, or Ctrl+click them in the Features panel"
            }
        });
    }
    let categories = settings.box_category_field.as_ref().and_then(|field| {
        let metadata = session.metadata.as_ref()?;
        if !metadata.fields().iter().any(|f| f == field) {
            return None;
        }
        let lists: Vec<Vec<String>> = data[0]
            .groups
            .iter()
            .map(|g| group_samples(&g.name))
            .collect();
        let slices: Vec<&[String]> = lists.iter().map(Vec::as_slice).collect();
        Some(stamp_core::stats::group_summary::majority_values(
            metadata, &slices, field,
        ))
    });
    multi_box::plot(&data, categories.as_deref(), &settings.box_plot)
}

/// The prevalence-abundance plot of a profile whose sample `i` is in group
/// `sample_groups[i]`; `active` are the features that pass the filters.
fn prevalence_figure(
    session: &Session,
    profile: &stamp_core::Profile,
    sample_groups: &[usize],
    groups: &[String],
    colors: Vec<Color>,
    active: &[String],
    settings: &PlotSettings,
) -> Figure {
    let mut data = prevalence_plot::Data::from_profile(
        profile,
        sample_groups,
        groups,
        settings.prevalence_only_active.then_some(active),
        settings.prevalence_min_abundance,
    );
    data.group_colors = colors;
    let mut highlighted = typed_features(&settings.prevalence_highlight);
    highlighted.extend(settings.highlighted.iter().cloned());
    if settings.prevalence_highlight_selected {
        highlighted.extend(session.selected_feature.iter().cloned());
    }
    highlighted.sort();
    highlighted.dedup();
    data.highlighted = highlighted;
    prevalence_plot::plot(&data, &settings.prevalence)
}

const NO_RESULTS: &str = "Load a profile to begin";
const NO_METADATA: &str = "Load a metadata file to compare groups of samples";
const NO_FEATURE: &str = "Select a feature in the feature table";

/// A plot the assistant described in a subset of Vega-Lite
/// ([`stamp_plot::custom`]), with the data of STAMP's that it uses, taken
/// when it was drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomPlot {
    /// What it is listed as, under "Drawn by the assistant": unique among
    /// the custom plots.
    pub name: String,
    pub spec: serde_json::Value,
    pub tables: std::collections::HashMap<String, std::sync::Arc<stamp_plot::custom::Table>>,
    /// Tells custom plots apart, for the figure cache.
    pub id: u64,
}

impl CustomPlot {
    /// A plot named `name` of `spec`, with the tables it uses.
    pub fn new(
        name: String,
        spec: serde_json::Value,
        tables: std::collections::HashMap<String, std::sync::Arc<stamp_plot::custom::Table>>,
    ) -> CustomPlot {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        CustomPlot {
            name,
            spec,
            tables,
            id,
        }
    }

    /// The title of the plot `spec` describes, if it has one.
    pub fn title_of(spec: &serde_json::Value) -> Option<&str> {
        match spec.get("title")? {
            serde_json::Value::String(title) => Some(title),
            other => other.get("text")?.as_str(),
        }
    }

    /// Draw it. Groups take the colors they have in STAMP's other plots.
    pub fn build(&self, session: &Session) -> Result<stamp_plot::custom::Built, String> {
        let mut colors = std::collections::HashMap::new();
        if let Some(groups) = session.grouping() {
            for name in groups.names() {
                let position = groups.position(name).unwrap_or(0);
                colors.insert(name.to_string(), session.group_color_at(name, position));
            }
        }
        stamp_plot::custom::plot(&self.spec, &self.tables, &colors)
    }
}

/// The names of STAMP's data that custom plots can use.
pub const CUSTOM_DATA: [&str; 3] = ["profile", "samples", "results"];

/// The table `name` of [`CUSTOM_DATA`], from the session; `results` is the
/// Results table (headings and rows of text) for the "results" data.
///
/// * "profile": one row per sample (switched on) and feature at the
///   current profile level: sample, feature, count, proportion (percent of
///   the parent level, as STAMP's plots show it), group (the sample's value
///   of the field the samples are grouped by), and a column for each higher
///   level of the hierarchy, named by its heading.
/// * "samples": one row per sample: sample, switched_on, total (its count)
///   and a column for each metadata field.
/// * "results": the Results table, its first column called "feature".
pub fn custom_table(
    session: &Session,
    name: &str,
    results: (&[String], &[Vec<String>]),
) -> Result<stamp_plot::custom::Table, String> {
    use stamp_plot::custom::{Cell, Table};
    let tree = session.tree.as_ref().ok_or("No profile is loaded.")?;
    let metadata = session.metadata.as_ref();
    let active = |sample: &str| metadata.is_none_or(|m| m.is_active(sample));
    match name {
        "profile" => {
            let samples: Vec<&str> = tree
                .sample_names()
                .iter()
                .map(String::as_str)
                .filter(|s| active(s))
                .collect();
            let profile = tree
                .profile(
                    &samples,
                    session.parent_level.as_deref(),
                    &session.profile_level,
                    session.unclassified,
                )
                .map_err(|e| e.to_string())?;
            let higher: Vec<String> = profile
                .hierarchy_headings
                .iter()
                .take(profile.hierarchy_headings.len().saturating_sub(1))
                .cloned()
                .collect();
            let mut columns: Vec<String> = ["sample", "feature", "count", "proportion", "group"]
                .map(String::from)
                .to_vec();
            columns.extend(higher.iter().cloned());
            let mut table = Table::new(columns);
            let names: Vec<Cell> = profile.sample_names.iter().map(|s| Cell::text(s)).collect();
            let groups: Vec<Cell> = profile
                .sample_names
                .iter()
                .map(|s| match (metadata, session.group_field.as_deref()) {
                    (Some(m), Some(field)) => m.value(s, field).map_or(Cell::Null, Cell::text),
                    _ => Cell::Null,
                })
                .collect();
            for feature in profile.features() {
                let name = Cell::text(&feature.name);
                let levels: Vec<Cell> = feature
                    .hierarchy
                    .iter()
                    .take(higher.len())
                    .map(|h| Cell::text(h))
                    .collect();
                let percentages = profile.percentages(feature);
                for (i, count) in feature.counts.iter().enumerate() {
                    let mut row = vec![
                        names[i].clone(),
                        name.clone(),
                        Cell::Num(*count),
                        Cell::Num(percentages[i]),
                        groups[i].clone(),
                    ];
                    row.extend(levels.iter().cloned());
                    row.resize(table.columns.len(), Cell::Null);
                    table.rows.push(row);
                }
            }
            Ok(table)
        }
        "samples" => {
            let fields: &[String] = metadata.map_or(&[], |m| m.fields());
            let mut columns: Vec<String> = ["sample", "switched_on", "total"]
                .map(String::from)
                .to_vec();
            columns.extend(
                fields
                    .iter()
                    .filter(|f| !columns.contains(f))
                    .cloned()
                    .collect::<Vec<_>>(),
            );
            let mut table = Table::new(columns.clone());
            for sample in tree.sample_names() {
                let mut row = vec![
                    Cell::text(sample),
                    Cell::Bool(active(sample)),
                    tree.sample_total(sample).map_or(Cell::Null, Cell::Num),
                ];
                for field in &columns[3..] {
                    row.push(
                        metadata
                            .and_then(|m| m.value(sample, field))
                            .map_or(Cell::Null, typed_cell),
                    );
                }
                table.rows.push(row);
            }
            Ok(table)
        }
        "results" => {
            let (headings, rows) = results;
            if headings.is_empty() {
                return Err("There are no results yet: the analysis has not been run.".to_string());
            }
            let mut columns: Vec<String> = headings.to_vec();
            // The first column names the feature, whatever its heading.
            if !columns.iter().any(|c| c == "feature") {
                columns[0] = "feature".to_string();
            }
            let mut table = Table::new(columns);
            for row in rows {
                let mut cells: Vec<Cell> = row.iter().map(|v| typed_cell(v)).collect();
                if let Some(first) = cells.first_mut() {
                    *first = Cell::text(&row[0]);
                }
                cells.resize(table.columns.len(), Cell::Null);
                table.rows.push(cells);
            }
            Ok(table)
        }
        other => Err(format!(
            "STAMP has no data named '{other}'; it has {}",
            CUSTOM_DATA.join(", ")
        )),
    }
}

/// A number if the text reads as one, otherwise the text.
fn typed_cell(text: &str) -> stamp_plot::custom::Cell {
    use stamp_plot::custom::Cell;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Cell::Null;
    }
    // STAMP writes minus signs as U+2212 in places.
    match trimmed.replace('\u{2212}', "-").parse::<f64>() {
        Ok(n) => Cell::Num(n),
        Err(_) => Cell::text(text),
    }
}

/// Build the figure for the current results of `mode`.
pub fn build(session: &Session, mode: Mode, kind: PlotKind, settings: &PlotSettings) -> Figure {
    // The plots whose groups can be drawn "As in Groups list" are told the
    // order of that list: the two groups of a comparison are first and
    // second as chosen for the test, whichever the list has first.
    let listed;
    let settings = if mode != Mode::TwoSamples
        && matches!(
            kind,
            PlotKind::Box | PlotKind::Bar | PlotKind::AlphaDiversity | PlotKind::DistanceBox
        ) {
        let order = session.group_order();
        let mut with_list = settings.clone();
        with_list.box_plot.groups_list = order.clone();
        with_list.alpha_box.groups_list = order.clone();
        with_list.distance_box.groups_list = order.clone();
        with_list.bar.groups_list = order;
        listed = with_list;
        &listed
    } else {
        settings
    };
    let (horizontal, vertical) = settings.grids(mode, kind);
    let mut figure = stamp_plot::axes::with_fonts(settings.fonts, || {
        stamp_plot::axes::with_grids(horizontal, vertical, || {
            build_plain(session, mode, kind, settings)
        })
    });
    // The colors chosen in the preferences replace the built-in ones: the
    // grey of axes wherever it draws lines or text, and, for two samples,
    // the colors the plots give the first and second sample.
    let samples = settings.sample_colors;
    let recolor_samples = mode == Mode::TwoSamples && samples != [SAMPLE1_COLOR, SAMPLE2_COLOR];
    if recolor_samples || settings.axes_color != AXES_COLOR {
        figure.map_colors(|color, fill| {
            if !fill && color == AXES_COLOR {
                settings.axes_color
            } else if recolor_samples && color == SAMPLE1_COLOR {
                samples[0]
            } else if recolor_samples && color == SAMPLE2_COLOR {
                samples[1]
            } else {
                color
            }
        });
    }
    if kind.highlights_samples(mode) {
        figure.highlight_samples(&settings.highlighted_samples);
    }
    // The group heatmap outlines the rows of highlighted features.
    if kind == PlotKind::GroupHeatmap {
        figure.highlight_features(&settings.highlighted);
    }
    describe_group_legends(session, &mut figure);
    // For the screen only: it is not in the images saved of the figure.
    if settings.figure_border {
        figure.border(settings.axes_color);
    }
    figure
}

/// Give each entry of a legend that names a group of the group field a
/// tooltip saying how many samples the group holds (and how many are
/// switched on, when not all), and that a click selects them.
fn describe_group_legends(session: &Session, figure: &mut Figure) {
    if figure.legend.is_empty() {
        return;
    }
    let (Some(metadata), groups) = (&session.metadata, session.group_order()) else {
        return;
    };
    for entry in &mut figure.legend {
        // The group named, with or without its size after its name.
        let is_group = |name: &str| groups.iter().any(|group| group == name);
        let Some(group) = stamp_plot::axes::group_of_label(&entry.item, is_group) else {
            continue;
        };
        let members = session.group_members(group);
        let active = members.iter().filter(|s| metadata.is_active(s)).count();
        let count = match members.len() {
            1 => "1 sample".to_string(),
            n => format!("{n} samples"),
        };
        let on = if active < members.len() {
            format!(" ({active} switched on)")
        } else {
            String::new()
        };
        entry.tooltip = format!("{group}: {count}{on}\nClick to select them in the Metadata panel");
    }
}

/// The map of where the samples of `profile` were taken, sample `i` being
/// in group `sample_groups[i]` of `groups`, drawn in `colors`.
fn map_figure(
    session: &Session,
    profile: &stamp_core::Profile,
    sample_groups: &[usize],
    groups: Vec<String>,
    colors: Vec<Color>,
    settings: &PlotSettings,
) -> Figure {
    let Some(metadata) = session.metadata.as_ref() else {
        return Figure::message(NO_METADATA);
    };
    let (lat, lon) = map_fields(metadata, settings);
    let (Some(lat), Some(lon)) = (lat, lon) else {
        return Figure::message(
            "No metadata field looks like a latitude or longitude; choose them in the Plot panel",
        );
    };
    let options = &settings.map;
    let styling = match stamp_plot::ordination_style::resolve(
        &options.color_by,
        options.shape_by.as_deref(),
        Some(metadata),
        Some(profile),
        session.selected_feature.as_deref(),
        session.group_field.as_deref(),
    ) {
        Ok(styling) => styling,
        Err(message) => return Figure::message(&message),
    };
    let sizes = match options.size_by.resolve(
        Some(metadata),
        Some(profile),
        session.selected_feature.as_deref(),
    ) {
        Ok(sizes) => sizes,
        Err(message) => return Figure::message(&message),
    };
    match map_plot::Data::new(
        &profile.sample_names,
        sample_groups,
        groups,
        metadata,
        &lat,
        &lon,
    ) {
        Ok(data) => map_plot::plot(
            &map_plot::Data {
                group_colors: colors,
                styling,
                sizes,
                ..data
            },
            options,
        ),
        Err(message) => Figure::message(&message),
    }
}

/// The latitude and longitude fields of the map: those chosen, or else
/// fields named like them.
pub fn map_fields(
    metadata: &stamp_core::Metadata,
    settings: &PlotSettings,
) -> (Option<String>, Option<String>) {
    let (lat, lon) = map_plot::coordinate_fields(metadata);
    let chosen = |field: &Option<String>| {
        field
            .clone()
            .filter(|f| metadata.fields().iter().any(|m| m == f))
    };
    (
        chosen(&settings.map_lat_field).or(lat),
        chosen(&settings.map_lon_field).or(lon),
    )
}

/// What colors and shapes the samples of an ordination plot, as its
/// options ask, from the session's metadata and `profile` (the analysis
/// profile, for a feature's relative abundance).
fn ordination_styling(
    session: &Session,
    options: &ordination_plot::Options,
    profile: &stamp_core::Profile,
) -> Result<stamp_plot::ordination_style::Styling, String> {
    stamp_plot::ordination_style::resolve(
        &options.color_by,
        options.shape_by.as_deref(),
        session.metadata.as_ref(),
        Some(profile),
        session.selected_feature.as_deref(),
        session.group_field.as_deref(),
    )
}

/// The explanatory variables of the constrained ordinations: those chosen,
/// or else the field of the analysis: the one that defines the groups, or
/// the numeric field of a correlation.
pub fn ordination_fields(session: &Session, mode: Mode, settings: &PlotSettings) -> Vec<String> {
    if !settings.ordination_variables.is_empty() {
        return settings.ordination_variables.clone();
    }
    let field = match mode {
        Mode::Correlation => &session.correlation.field,
        _ => &session.group_field,
    };
    field.iter().cloned().collect()
}

/// A slow part computed for samples in the order `order` gives (sample
/// `k` of the calculation is sample `order[k]` of those shown), put in
/// the order of the samples shown.
fn in_order_shown(cached: Cached, order: &[usize]) -> Cached {
    let mut position = vec![0; order.len()];
    for (k, &i) in order.iter().enumerate() {
        position[i] = k;
    }
    match cached {
        Cached::Community(Ok(mut layout)) if layout.positions.len() == order.len() => {
            layout.positions = position
                .iter()
                .map(|&k| layout.positions[k].clone())
                .collect();
            Cached::Community(Ok(layout))
        }
        Cached::Distances(matrix, depth) if matrix.size() == order.len() => {
            let shown =
                DistanceMatrix::from_fn(order.len(), |i, j| matrix.get(position[i], position[j]));
            Cached::Distances(std::sync::Arc::new(shown), depth)
        }
        other => other,
    }
}

/// The lines of the community tests written above an unconstrained
/// ordination of `mode`: the community analysis's tests, or what it is
/// doing while it runs.
fn community_test_lines(session: &Session, mode: Mode) -> Vec<String> {
    match session.community_outcome(mode) {
        Some(Ok(results)) => community_plots::community_test_lines(results),
        Some(Err(message)) => vec![format!("Community tests: {message}")],
        None => vec!["Community tests: running...".to_string()],
    }
}

/// One of the plots of whole communities, for some samples and their groups
/// (`covariates`, in the order of the samples, adjust the diversity test).
#[allow(clippy::too_many_arguments)]
fn community_plot(
    session: &Session,
    mode: Mode,
    kind: PlotKind,
    covariates: &stamp_core::stats::adjusted::Covariates,
    samples: &[String],
    sample_groups: Vec<usize>,
    groups: Vec<String>,
    colors: Vec<Color>,
    profile: &stamp_core::Profile,
    settings: &PlotSettings,
) -> Figure {
    use stamp_plot::ordination_style::ColorSource;
    let Some(tree) = &session.tree else {
        return Figure::message(NO_RESULTS);
    };
    // What colors and shapes the samples of the ordinations, found first
    // so that a mistake (a feature name being typed) is reported at once.
    let styling = if kind == PlotKind::Ordination {
        // Samples along a variable are colored by it, unless something
        // else is chosen; the groups of the group field, if wanted, are a
        // field like any other.
        let mut options = settings.ordination.clone();
        if let (Mode::Correlation, ColorSource::Group, Some(field)) =
            (mode, &options.color_by, &session.correlation.field)
        {
            options.color_by = ColorSource::Field(field.clone());
        }
        match ordination_styling(session, &options, profile) {
            Ok(styling) => styling,
            Err(message) => return Figure::message(&message),
        }
    } else {
        Default::default()
    };
    let distance = session.community.distance;
    let method = settings.ordination_method;
    // The slow plots (ordinations, distances) are kept by what they are
    // computed from, so that a change of colors, shapes or sizes does not
    // compute them again, and computed in a job.
    if matches!(
        kind,
        PlotKind::Ordination
            | PlotKind::DistanceBox
            | PlotKind::Dendrogram
            | PlotKind::DistanceHeatmap
    ) {
        // The permutation tests of db-RDA and CCA; the community tests
        // of PCoA and NMDS are the community analysis's.
        let tests = settings
            .ordination_show_tests
            .then_some(session.community.permutations);
        // A constrained ordination keeps the samples with a value for every
        // explanatory variable.
        let (mut samples, mut sample_groups) = (samples.to_vec(), sample_groups);
        let job = match (kind, method.constrained()) {
            (PlotKind::Ordination, Some(constrained)) => {
                let Some(metadata) = &session.metadata else {
                    return Figure::message(NO_METADATA);
                };
                let fields = ordination_fields(session, mode, settings);
                let explanatory =
                    match community_plots::explanatory_variables(metadata, &fields, &samples) {
                        Ok(explanatory) => explanatory,
                        Err(message) => return Figure::message(&message),
                    };
                samples = explanatory
                    .kept
                    .iter()
                    .map(|&i| samples[i].clone())
                    .collect();
                sample_groups = explanatory.kept.iter().map(|&i| sample_groups[i]).collect();
                community_plots::CommunityJob::Constrained {
                    method: constrained,
                    variables: explanatory.variables,
                    tests,
                    notes: explanatory.note.into_iter().collect(),
                }
            }
            (PlotKind::Ordination, None) => match method {
                community_plots::OrdinationMethod::Nmds => community_plots::CommunityJob::Nmds {
                    random_starts: settings.ordination_nmds_starts.min(NMDS_STARTS_MAX),
                },
                _ => community_plots::CommunityJob::Pcoa,
            },
            _ => community_plots::CommunityJob::Distances,
        };
        // CCA does not use the distance.
        let distance_key = if kind == PlotKind::Ordination && !method.uses_distance() {
            None
        } else {
            Some(distance)
        };
        // Distances, PCoA and NMDS do not depend on the groups, and are
        // computed for the samples in an order that does not depend on the
        // order of the groups ([`Session::computing_order`]), so that
        // putting the groups (and so the samples) in another order changes
        // neither what is computed nor the layout drawn, which is put in the
        // order of the samples shown. The explanatory variables of a
        // constrained ordination are in the order of the samples.
        let sorted: Option<Vec<usize>> = match job {
            community_plots::CommunityJob::Constrained { .. } => None,
            _ => Some(session.computing_order(mode, &samples)),
        };
        let (run_samples, run_groups, run_names) = match &sorted {
            Some(order) => (
                order.iter().map(|&i| samples[i].clone()).collect(),
                vec![0; samples.len()],
                vec![String::new()],
            ),
            None => (samples.clone(), sample_groups.clone(), groups.clone()),
        };
        // The plots of the distances alone share them.
        let computed = match kind {
            PlotKind::Dendrogram | PlotKind::DistanceHeatmap => PlotKind::DistanceBox,
            _ => kind,
        };
        let key = community_key(
            session,
            tree,
            computed,
            distance_key,
            &run_samples,
            &run_groups,
            &job,
        );
        let work = || community_work(session, tree, &run_samples, run_groups, run_names, job);
        let cached = match session.ordinations.get_or_compute(key, work) {
            Some(cached) => cached,
            None => return Figure::message(CANCELLED),
        };
        let cached = match &sorted {
            Some(order) => in_order_shown(cached, order),
            None => cached,
        };
        // What drawing needs of the community: its samples, groups and how
        // they look, not their abundances.
        let group_markers = session.group_markers(&groups);
        let mut community = Community {
            samples,
            sample_groups,
            groups,
            group_colors: colors,
            group_markers,
            styling,
            profile_level: session.profile_level.clone(),
            table: stamp_core::stats::diversity::CommunityTable::of_features(Vec::new()),
        };
        let options = &settings.ordination;
        let tests = settings
            .ordination_show_tests
            .then(|| community_test_lines(session, mode));
        return match (kind, cached) {
            (PlotKind::Ordination, Cached::Community(Ok(layout))) => match method {
                community_plots::OrdinationMethod::Pcoa => {
                    community_plots::draw_pcoa(&community, &layout, tests.as_deref(), options)
                }
                community_plots::OrdinationMethod::Nmds => {
                    community_plots::draw_nmds(&community, &layout, tests.as_deref(), options)
                }
                _ => community_plots::draw_constrained(&community, &layout, options),
            },
            (PlotKind::DistanceHeatmap, Cached::Distances(matrix, depth)) => {
                community.table.depth = depth;
                distance_heatmap::draw_distance_heatmap(
                    &community,
                    distance,
                    &matrix,
                    &settings.distance_heatmap,
                )
            }
            (PlotKind::Dendrogram, Cached::Distances(matrix, depth)) => {
                community.table.depth = depth;
                dendrogram_plot::draw_dendrogram(
                    &community,
                    distance,
                    &matrix,
                    &settings.dendrogram,
                )
            }
            (_, Cached::Distances(matrix, depth)) => {
                community.table.depth = depth;
                let permdisp = session
                    .community_results(mode)
                    .and_then(|results| community_plots::permdisp_p_value(results));
                community_plots::draw_distance_box(
                    &community,
                    distance,
                    &matrix,
                    permdisp,
                    settings.distance_box_show,
                    &settings.distance_box,
                )
            }
            (_, Cached::Community(Err(message)) | Cached::Unavailable(message)) => {
                Figure::message(&message)
            }
            _ => Figure::message(NO_RESULTS),
        };
    }
    let mut rng = rng_from_seed(session.seed);
    let community = Community::from_tree(
        tree,
        samples,
        &session.profile_level,
        session.unclassified,
        sample_groups,
        groups,
        session.community.normalisation,
        &mut rng,
    );
    let mut community = match community {
        Ok(community) => community,
        Err(message) => return Figure::message(&message),
    };
    community.group_colors = colors;
    community_plots::alpha_plot(
        &community,
        settings.alpha_metric,
        covariates,
        &session.community_settings(),
        session.community_subjects(mode).as_deref(),
        &settings.alpha_box,
    )
}

/// What a slow part of a community plot is kept by: the plot it is
/// computed for (`computed`), the data and settings it is computed from,
/// the samples in the order they are taken, and the job.
fn community_key(
    session: &Session,
    tree: &std::sync::Arc<stamp_core::ProfileTree>,
    computed: PlotKind,
    distance: Option<stamp_core::stats::diversity::Distance>,
    samples: &[String],
    groups: &[usize],
    job: &community_plots::CommunityJob,
) -> OrdinationKey {
    OrdinationKey {
        tree: Some(tree.clone()),
        inputs: format!(
            "{computed:?}|{}|{:?}|{:?}|{}|{distance:?}|{samples:?}|{groups:?}|{job:?}",
            session.profile_level,
            session.unclassified,
            session.community.normalisation,
            session.seed,
        ),
    }
}

/// The distances between the samples of an analysis.
pub struct SampleDistances {
    pub distance: stamp_core::stats::diversity::Distance,
    /// The samples, in the order of the analysis's profile.
    pub samples: Vec<String>,
    /// The group of each sample (none in a correlation).
    pub groups: Vec<Option<String>>,
    /// Between sample `i` and sample `j` of `samples`.
    pub matrix: std::sync::Arc<DistanceMatrix>,
    /// The depth the samples were rarefied to, if they were.
    pub depth: Option<u64>,
}

/// The distance between every pair of samples of the community analysis of
/// `mode`: the distances the distance heatmap, the sample dendrogram and
/// the distance box plot draw, kept with theirs so that they are computed
/// once. `distance` is the measure, the analysis's if `None`. Computed
/// here and now if not kept.
pub fn sample_distances(
    session: &Session,
    mode: Mode,
    distance: Option<stamp_core::stats::diversity::Distance>,
) -> Result<SampleDistances, String> {
    let tree = session
        .tree
        .as_ref()
        .ok_or_else(|| "No profile is loaded.".to_string())?;
    let (samples, groups) = session.community_samples(mode).ok_or_else(|| {
        if mode == Mode::TwoSamples {
            "Distances are between the samples of a two-group, multiple-group or correlation \
             analysis: the two-sample analysis has only its two samples."
                .to_string()
        } else {
            "The analysis has no results yet, so no samples to measure the distances between."
                .to_string()
        }
    })?;
    // Another measure: the same calculation, by a copy of the session that
    // has it (and shares what is kept).
    let other;
    let session = match distance {
        Some(distance) if distance != session.community.distance => {
            let mut copy = session.snapshot();
            copy.community.distance = distance;
            other = copy;
            &other
        }
        _ => session,
    };
    let distance = session.community.distance;
    // As the plots take them ([`community_plot`]).
    let order = session.computing_order(mode, &samples);
    let run_samples: Vec<String> = order.iter().map(|&i| samples[i].clone()).collect();
    let run_groups = vec![0; samples.len()];
    let job = community_plots::CommunityJob::Distances;
    let key = community_key(
        session,
        tree,
        PlotKind::DistanceBox,
        Some(distance),
        &run_samples,
        &run_groups,
        &job,
    );
    let work = || {
        community_work(
            session,
            tree,
            &run_samples,
            run_groups.clone(),
            vec![String::new()],
            job,
        )
    };
    let cached = session
        .ordinations
        .get_or_compute(key, work)
        .map(|cached| in_order_shown(cached, &order));
    match cached {
        Some(Cached::Distances(matrix, depth)) => Ok(SampleDistances {
            distance,
            samples,
            groups,
            matrix,
            depth,
        }),
        Some(Cached::Unavailable(message) | Cached::Community(Err(message))) => Err(message),
        _ => Err(format!("{CANCELLED}.")),
    }
}

/// The work of computing `job` for some samples of the session's profiles,
/// in pieces: first the community table (with the session's seed, so that
/// the same samples are drawn when rarefying and the same permutations
/// made every time), then what the job needs.
fn community_work(
    session: &Session,
    tree: &std::sync::Arc<stamp_core::ProfileTree>,
    samples: &[String],
    sample_groups: Vec<usize>,
    groups: Vec<String>,
    job: community_plots::CommunityJob,
) -> Work {
    use stamp_core::stats::results::Step;
    let tree = tree.clone();
    let samples = samples.to_vec();
    let level = session.profile_level.clone();
    let unclassified = session.unclassified;
    let (normalisation, distance, seed) = (
        session.community.normalisation,
        session.community.distance,
        session.seed,
    );
    let mut job = Some(job);
    let mut run: Option<community_plots::CommunityRun> = None;
    let mut last = String::new();
    Box::new(move |progress, out_of_time| {
        if run.is_none() {
            let stage = "Reading the samples";
            if !progress.report_stage(stage, 0, 0) {
                return Some(None);
            }
            if last != stage {
                // Said first, so that the progress label shows it.
                last = stage.to_string();
                return None;
            }
            let mut rng = rng_from_seed(seed);
            match Community::from_tree(
                &tree,
                &samples,
                &level,
                unclassified,
                sample_groups.clone(),
                groups.clone(),
                normalisation,
                &mut rng,
            ) {
                Ok(community) => {
                    let job = job.take()?;
                    run = Some(community_plots::CommunityRun::new(
                        community, distance, job, rng,
                    ));
                }
                Err(message) => return Some(Some(Cached::Unavailable(message))),
            }
        }
        let current = run.as_mut()?;
        let depth = current.depth();
        match current.advance(&mut stage_pace(progress, out_of_time, &mut last)) {
            Step::Done(output) => Some(Some(match output {
                community_plots::CommunityOutput::Layout(layout) => Cached::Community(layout),
                community_plots::CommunityOutput::Distances(matrix) => {
                    Cached::Distances(std::sync::Arc::new(matrix), depth)
                }
            })),
            Step::Paused => None,
            Step::Cancelled => Some(None),
        }
    })
}

/// The plots drawn from the proportions of every feature in some samples
/// and their groups: shared features and rank-abundance curves.
/// Each sample's value of the metadata field the composition plot sorts
/// its samples by, if it sorts them by one.
fn composition_sort_keys(
    session: &Session,
    settings: &PlotSettings,
    samples: &[String],
) -> Vec<String> {
    let options = &settings.composition;
    let (Some(field), Some(metadata)) = (&options.sort_field, &session.metadata) else {
        return Vec::new();
    };
    if options.sample_order != composition::SampleOrder::MetadataField {
        return Vec::new();
    }
    samples
        .iter()
        .map(|s| metadata.value(s, field).unwrap_or("").to_string())
        .collect()
}

/// The options of the composition bar plot, with the color of
/// "Unclassified" chosen in the preferences.
fn composition_options(settings: &PlotSettings) -> composition::Options {
    composition::Options {
        unclassified_color: settings.unclassified_color,
        ..settings.composition.clone()
    }
}

/// The shared-features plot or the rank-abundance curves of `data`, whose
/// features are of the level `level`.
fn proportion_plot(
    kind: PlotKind,
    data: &composition::Data,
    settings: &PlotSettings,
    level: &str,
) -> Figure {
    match kind {
        PlotKind::SharedFeatures => {
            let shared = shared_features::Data::from_composition(data, settings.shared.rule())
                .with_level(level);
            shared_features::plot(&shared, &settings.shared)
        }
        _ => rank_abundance::plot(
            data,
            &rank_abundance::Options {
                on_top: settings.raised_samples.clone(),
                ..settings.rank_abundance.clone()
            },
        ),
    }
}

/// The ANCOM plot of the groups of `mode`: a view of the session's ANCOM
/// results ([`Session::update_ancom`]), which the window keeps up to date
/// while the plot is shown.
fn ancom_figure(
    session: &Session,
    mode: Mode,
    profile: &stamp_core::Profile,
    groups: &[String],
    settings: &PlotSettings,
) -> Figure {
    match session.ancom_outcome(mode) {
        Some(Ok(result)) => {
            let names: Vec<String> = profile.features().iter().map(|f| f.name.clone()).collect();
            if names.len() != result.features {
                return Figure::message(COMPUTING_ANCOM);
            }
            let options = ancom_plot::Options {
                highlighted: settings.highlighted.clone(),
                ..settings.ancom.clone()
            };
            ancom_plot::plot(result, &names, groups, &options)
        }
        Some(Err(message)) => Figure::message(message),
        None => Figure::message(COMPUTING_ANCOM),
    }
}

/// The text of the placeholder drawn while ANCOM runs (its progress is in
/// the status bar).
pub const COMPUTING_ANCOM: &str = "Running ANCOM...";

/// The Mantel plot of a correlation analysis: the distances computed in a
/// job, the test the community analysis's.
fn mantel_figure(
    session: &Session,
    profile: &stamp_core::CorrelationProfile,
    settings: &PlotSettings,
) -> Figure {
    let Some(tree) = &session.tree else {
        return Figure::message(NO_RESULTS);
    };
    let samples = &profile.profile.sample_names;
    if samples.len() < 3 {
        return Figure::message("The Mantel test needs at least three samples");
    }
    let (distance, method) = (
        session.community.distance,
        session.community_settings().correlation,
    );
    let key = OrdinationKey {
        tree: Some(tree.clone()),
        inputs: format!(
            "Mantel|{}|{:?}|{:?}|{}|{distance:?}|{samples:?}",
            session.profile_level,
            session.unclassified,
            session.community.normalisation,
            session.seed,
        ),
    };
    let work = || {
        community_work(
            session,
            tree,
            samples,
            vec![0; samples.len()],
            vec![String::new()],
            community_plots::CommunityJob::Distances,
        )
    };
    match session.ordinations.get_or_compute(key, work) {
        Some(Cached::Distances(matrix, depth)) => {
            let community = Community {
                samples: samples.clone(),
                sample_groups: vec![0; samples.len()],
                groups: vec![String::new()],
                group_colors: Vec::new(),
                group_markers: Vec::new(),
                styling: Default::default(),
                profile_level: session.profile_level.clone(),
                table: stamp_core::stats::diversity::CommunityTable {
                    abundances: Vec::new(),
                    set_aside: Vec::new(),
                    depth,
                },
            };
            let test = session
                .community_results(Mode::Correlation)
                .and_then(|results| results.mantel);
            community_plots::draw_mantel(
                &community,
                &profile.field,
                distance,
                method,
                &matrix,
                &community_plots::differences_of(&profile.values),
                test.as_ref(),
                &settings.mantel,
            )
        }
        Some(Cached::Unavailable(message)) => Figure::message(&message),
        Some(_) => Figure::message(NO_RESULTS),
        None => Figure::message(CANCELLED),
    }
}

/// The rarefaction curves of some samples, colored by group.
fn rarefaction_curves(
    session: &Session,
    samples: &[String],
    sample_groups: Vec<usize>,
    groups: Vec<String>,
    colors: Vec<Color>,
    settings: &PlotSettings,
) -> Figure {
    let Some(tree) = &session.tree else {
        return Figure::message(NO_RESULTS);
    };
    match rarefaction::Data::from_tree(
        tree,
        samples,
        &session.profile_level,
        session.unclassified,
        sample_groups,
        groups,
    ) {
        Ok(mut data) => {
            data.group_colors = colors;
            rarefaction::plot(&data, &settings.rarefaction)
        }
        Err(message) => Figure::message(&message),
    }
}

/// The group of each of some samples, and the groups' names, by the
/// session's group field: one group, "Samples", without one, and a last
/// group "No group" for samples that belong to none.
fn correlation_groups(session: &Session, samples: &[String]) -> (Vec<usize>, Vec<String>) {
    let Some(grouping) = session.grouping() else {
        return (vec![0; samples.len()], vec!["Samples".to_string()]);
    };
    let mut names: Vec<String> = grouping.names().map(str::to_string).collect();
    let mut sample_groups: Vec<usize> = samples
        .iter()
        .map(|sample| {
            names
                .iter()
                .position(|g| {
                    grouping
                        .samples(g)
                        .is_some_and(|members| members.contains(sample))
                })
                .unwrap_or(usize::MAX)
        })
        .collect();
    if sample_groups.contains(&usize::MAX) {
        names.push("No group".to_string());
        for g in &mut sample_groups {
            if *g == usize::MAX {
                *g = names.len() - 1;
            }
        }
    }
    (sample_groups, names)
}

/// The histogram of the p-values of an analysis: `(uncorrected, corrected)`
/// for each feature.
fn p_value_figure(
    p_values: impl Iterator<Item = (f64, f64)>,
    correction: stamp_core::stats::correction::Correction,
    settings: &PlotSettings,
) -> Figure {
    let corrected = settings.p_value_histogram_corrected;
    let values: Vec<f64> = p_values
        .map(|(p, q)| if corrected { q } else { p })
        .collect();
    histogram::p_value_histogram(
        &values,
        &histogram::PValueOptions {
            label: PValueKind::shown(correction, corrected).label().to_string(),
            ..settings.p_value_histogram.clone()
        },
    )
}

/// Leave only the points of the features named in `active`.
fn keep_active<'a, P>(
    points: &mut Vec<P>,
    active: impl Iterator<Item = &'a str>,
    feature: impl Fn(&P) -> &str,
) {
    let active: std::collections::HashSet<&str> = active.collect();
    points.retain(|point| active.contains(feature(point)));
}

/// The second strip of the heatmap: the values, for its samples, of the
/// metadata field chosen in the settings.
fn heatmap_annotation(
    session: &Session,
    settings: &PlotSettings,
    samples: &[String],
) -> Option<heatmap::Annotation> {
    let field = settings.heatmap_annotation_field.as_ref()?;
    let metadata = session.metadata.as_ref()?;
    metadata
        .fields()
        .iter()
        .any(|f| f == field)
        .then(|| heatmap::Annotation {
            field: field.clone(),
            values: samples
                .iter()
                .map(|sample| metadata.value(sample, field).unwrap_or("").to_string())
                .collect(),
        })
}

/// The post-hoc comparisons of the groups of one feature, for the brackets
/// of the box plot: those of the session's post-hoc test.
fn post_hoc_comparisons(
    session: &Session,
    profile: &stamp_core::MultiGroupProfile,
    feature: &str,
    min_p_exponent: i32,
) -> Vec<feature_plots::PairComparison> {
    let Ok(result) = stamp_core::stats::results::run_post_hoc(
        profile,
        feature,
        session.multi.post_hoc_test,
        session.multi.post_hoc_coverage,
    ) else {
        return Vec::new();
    };
    let names = &profile.group_names;
    let mut found = Vec::new();
    for first in 0..names.len() {
        for second in first + 1..names.len() {
            let label = format!("{} : {}", names[first], names[second]);
            let Some(comparison) = result.comparisons.iter().find(|c| c.label == label) else {
                continue;
            };
            let stamp_core::stats::post_hoc::PostHocP::Value(p_value) = comparison.p_value;
            found.push(feature_plots::PairComparison {
                first,
                second,
                p_value,
                text: format_p_value(p_value, min_p_exponent),
            });
        }
    }
    found
}

fn build_plain(session: &Session, mode: Mode, kind: PlotKind, settings: &PlotSettings) -> Figure {
    if kind == PlotKind::Custom {
        return match session.custom_plot() {
            Some(custom) => custom.build(session).map_or_else(
                |e| Figure::message(&format!("The custom plot could not be drawn:\n{e}")),
                |b| b.figure,
            ),
            None => Figure::message("There is no custom plot: ask the assistant to draw one"),
        };
    }
    if session.tree.is_none() {
        return Figure::message(NO_RESULTS);
    }
    let highlighted = || settings.highlighted.clone();
    let error_bar = extended_error_bar::Options {
        min_p_value_exponent: settings.min_p_exponent,
        highlighted: highlighted(),
        ..settings.error_bar.clone()
    };
    let scatter_options = scatter::Options {
        highlighted: highlighted(),
        ..settings.scatter.clone()
    };
    let p_text = |p: f64| format_p_value(p, settings.min_p_exponent);
    let volcano_options = volcano::Options {
        highlighted: highlighted(),
        min_p_value_exponent: settings.min_p_exponent,
        ..settings.volcano.clone()
    };
    let field = settings.feature_field;
    let feature = session.selected_feature.as_deref();

    match mode {
        Mode::TwoSamples => {
            let Some((profile, results)) = &session.samples.output else {
                return Figure::message(
                    session
                        .error(Mode::TwoSamples)
                        .unwrap_or("Running the two-sample analysis..."),
                );
            };
            let rows = session.sample_rows();
            match kind {
                PlotKind::ExtendedErrorBar => {
                    let mut data = extended_error_bar::Data::from_sample_results(
                        profile,
                        results,
                        rows.iter().copied(),
                    );
                    if settings.error_bar_sequence_counts {
                        data = data.with_sequence_counts(rows);
                    }
                    extended_error_bar::plot(&data, &error_bar)
                }
                PlotKind::Bar => sample_plots::stat_bar(
                    profile,
                    results,
                    if settings.stat_bar_only_active {
                        rows
                    } else {
                        results.rows.iter().collect()
                    },
                    &sample_plots::StatBarOptions {
                        highlighted: highlighted(),
                        ..settings.stat_bar.clone()
                    },
                ),
                PlotKind::ProfileBar => sample_plots::profile_bar(
                    profile,
                    PValueKind::of(results.correction.method),
                    if settings.profile_bar_only_active {
                        rows
                    } else {
                        results.rows.iter().collect()
                    },
                    &sample_plots::ProfileBarOptions {
                        highlighted: highlighted(),
                        ..settings.profile_bar.clone()
                    },
                ),
                PlotKind::Scatter => {
                    let mut data = scatter::Data::from_sample_profile(profile);
                    if settings.scatter_only_active {
                        keep_active(
                            &mut data.points,
                            rows.iter().map(|r| r.feature.as_str()),
                            |p| &p.feature,
                        );
                    }
                    // Looked up by name: a search of the rows for each point
                    // took features x features comparisons.
                    let by_name: std::collections::HashMap<&str, _> = results
                        .rows
                        .iter()
                        .map(|r| (r.feature.as_str(), r))
                        .collect();
                    data.add_p_values(PValueKind::of(results.correction.method), |feature| {
                        let row = by_name.get(feature)?;
                        Some((p_text(row.p_value), p_text(row.p_value_corrected)))
                    });
                    scatter::plot(&data, &scatter_options)
                }
                PlotKind::SequenceHistogram => {
                    histogram::sequence_histogram(profile, &settings.sequence_histogram)
                }
                PlotKind::PValueHistogram => p_value_figure(
                    results
                        .rows
                        .iter()
                        .map(|r| (r.p_value, r.p_value_corrected)),
                    results.correction.method,
                    settings,
                ),
                PlotKind::MultipleComparison => {
                    sample_plots::multiple_comparison(results, &settings.multiple_comparison)
                }
                PlotKind::Rarefaction => {
                    // Each sample is its own "group"; their colors are the
                    // two sample colors.
                    let names = profile.profile.sample_names.clone();
                    // With two samples there are only the samples to draw.
                    let mut settings = settings.clone();
                    settings.rarefaction.curves = rarefaction::Curves::Samples;
                    rarefaction_curves(
                        session,
                        &names,
                        vec![0, 1],
                        names.clone(),
                        vec![SAMPLE1_COLOR, SAMPLE2_COLOR],
                        &settings,
                    )
                }
                PlotKind::Volcano => {
                    let mut data = volcano::Data::from_sample_results(profile, results);
                    if settings.volcano_only_active {
                        keep_active(
                            &mut data.points,
                            rows.iter().map(|r| r.feature.as_str()),
                            |p| &p.feature,
                        );
                    }
                    volcano::plot(&data, &volcano_options)
                }
                PlotKind::Composition | PlotKind::SharedFeatures | PlotKind::RankAbundance => {
                    let mut data = composition::Data::from_profile(
                        &profile.profile,
                        vec![0, 1],
                        profile.profile.sample_names.clone(),
                    );
                    data.group_colors = vec![SAMPLE1_COLOR, SAMPLE2_COLOR];
                    if matches!(kind, PlotKind::SharedFeatures | PlotKind::RankAbundance) {
                        return proportion_plot(kind, &data, settings, &session.profile_level);
                    }
                    // With two samples there are only the samples to draw.
                    composition::plot(
                        &data,
                        &composition::Options {
                            bars: composition::Bars::Samples,
                            ..composition_options(settings)
                        },
                    )
                }
                _ => Figure::message("This plot is not available for two samples"),
            }
        }
        Mode::TwoGroups => {
            if session.metadata.is_none() {
                return Figure::message(NO_METADATA);
            }
            let Some((profile, results)) = &session.groups.output else {
                return Figure::message(
                    session
                        .error(Mode::TwoGroups)
                        .unwrap_or("Running the two-group analysis..."),
                );
            };
            let rows = session.group_rows();
            let color1 = session.group_color(&profile.group_name1);
            let color2 = session.group_color(&profile.group_name2);
            let data_of = |name: &str| {
                let mut data =
                    feature_plots::FeatureData::from_group_profile(profile, name, field)?;
                data.groups[0].color = color1;
                data.groups[1].color = color2;
                let row = results.rows.iter().find(|r| r.feature == name);
                data.p_value =
                    row.map(|r| format_p_value(r.p_value_corrected, settings.min_p_exponent));
                data.p_value_kind = Some(PValueKind::of(results.correction.method));
                // The one pair of groups, for a bracket above their boxes.
                data.comparisons = row
                    .map(|r| feature_plots::PairComparison {
                        first: 0,
                        second: 1,
                        p_value: r.p_value_corrected,
                        text: format_p_value(r.p_value_corrected, settings.min_p_exponent),
                    })
                    .into_iter()
                    .collect();
                // A paired test's profile holds the samples pair by pair.
                data.paired = results.analysis.test.is_paired();
                Some(data)
            };
            let feature_data = || data_of(feature?);
            let ranked: Vec<String> = rows.iter().map(|r| r.feature.clone()).collect();
            let first = profile.samples_in_group1().len();
            // The two groups as the Groups list orders them, for the plots
            // that name the groups rather than set the first against the
            // second: the one listed first is first (and has the first
            // place in a legend), whichever is Group 1 of the test. "All
            // other samples" is not in the list and stays second.
            let list = session.group_order();
            let place = |name: &str| list.iter().position(|group| group == name);
            let swapped = matches!(
                (place(&profile.group_name1), place(&profile.group_name2)),
                (Some(first), Some(second)) if second < first
            );
            let (listed_groups, listed_colors) = if swapped {
                (
                    vec![profile.group_name2.clone(), profile.group_name1.clone()],
                    vec![color2, color1],
                )
            } else {
                (
                    vec![profile.group_name1.clone(), profile.group_name2.clone()],
                    vec![color1, color2],
                )
            };
            // The group of each sample, as an index into `listed_groups`.
            let listed_sample_groups: Vec<usize> = (0..profile.profile.sample_names.len())
                .map(|i| usize::from((i >= first) != swapped))
                .collect();
            match kind {
                PlotKind::ExtendedErrorBar => {
                    let mut data =
                        extended_error_bar::Data::from_group_results(profile, results, rows);
                    (data.color1, data.color2) = (color1, color2);
                    extended_error_bar::plot(&data, &error_bar)
                }
                PlotKind::Bar => match feature_data() {
                    Some(data) => feature_plots::bar_plot(&data, &settings.bar),
                    None => Figure::message(NO_FEATURE),
                },
                PlotKind::Box => box_figure(session, settings, &ranked, &data_of, &|group| {
                    if group == profile.group_name1 {
                        profile.samples_in_group1().to_vec()
                    } else {
                        profile.samples_in_group2().to_vec()
                    }
                }),
                PlotKind::PrevalenceAbundance => prevalence_figure(
                    session,
                    &profile.profile,
                    &listed_sample_groups,
                    &listed_groups,
                    listed_colors,
                    &ranked,
                    settings,
                ),
                PlotKind::Scatter => {
                    let mut data = scatter::Data {
                        x_color: color1,
                        y_color: color2,
                        ..scatter::Data::from_group_profile(profile, settings.group_spread)
                    };
                    if settings.scatter_only_active {
                        keep_active(
                            &mut data.points,
                            rows.iter().map(|r| r.feature.as_str()),
                            |p| &p.feature,
                        );
                    }
                    // Looked up by name: a search of the rows for each point
                    // took features x features comparisons.
                    let by_name: std::collections::HashMap<&str, _> = results
                        .rows
                        .iter()
                        .map(|r| (r.feature.as_str(), r))
                        .collect();
                    data.add_p_values(PValueKind::of(results.correction.method), |feature| {
                        let row = by_name.get(feature)?;
                        Some((p_text(row.p_value), p_text(row.p_value_corrected)))
                    });
                    scatter::plot(&data, &scatter_options)
                }
                PlotKind::Map => map_figure(
                    session,
                    &profile.profile,
                    &listed_sample_groups,
                    listed_groups,
                    listed_colors,
                    settings,
                ),
                PlotKind::Heatmap => {
                    let names: Vec<String> = rows.iter().map(|r| r.feature.clone()).collect();
                    let mut data = heatmap::Data::from_profile(
                        &profile.profile,
                        listed_sample_groups,
                        listed_groups,
                        settings.heatmap_only_active.then_some(names.as_slice()),
                        settings.heatmap_sequence_counts,
                    );
                    data.group_colors = listed_colors;
                    data.annotation = heatmap_annotation(session, settings, &data.samples);
                    heatmap::plot(&data, &settings.heatmap)
                }
                PlotKind::GroupHeatmap | PlotKind::CoOccurrence => {
                    let (sample_groups, groups) = (listed_sample_groups, listed_groups);
                    let names: Vec<String> = rows.iter().map(|r| r.feature.clone()).collect();
                    if kind == PlotKind::GroupHeatmap {
                        group_heatmap_figure(
                            session,
                            &profile.profile,
                            &sample_groups,
                            &groups,
                            &names,
                            settings,
                        )
                    } else {
                        co_occurrence_figure(
                            session,
                            &profile.profile,
                            &sample_groups,
                            &groups,
                            &names,
                            settings,
                        )
                    }
                }
                PlotKind::Rarefaction => rarefaction_curves(
                    session,
                    &profile.profile.sample_names,
                    listed_sample_groups,
                    listed_groups,
                    listed_colors,
                    settings,
                ),
                PlotKind::PValueHistogram => p_value_figure(
                    results
                        .rows
                        .iter()
                        .map(|r| (r.p_value, r.p_value_corrected)),
                    results.correction.method,
                    settings,
                ),
                PlotKind::Volcano => {
                    let mut data = volcano::Data::from_group_results(profile, results);
                    if settings.volcano_only_active {
                        keep_active(
                            &mut data.points,
                            rows.iter().map(|r| r.feature.as_str()),
                            |p| &p.feature,
                        );
                    }
                    data.sides = Some([
                        (profile.group_name1.clone(), color1),
                        (profile.group_name2.clone(), color2),
                    ]);
                    volcano::plot(&data, &volcano_options)
                }
                PlotKind::Composition | PlotKind::SharedFeatures | PlotKind::RankAbundance => {
                    let mut data = composition::Data::from_profile(
                        &profile.profile,
                        listed_sample_groups,
                        listed_groups,
                    );
                    data.group_colors = listed_colors;
                    data.sort_keys = composition_sort_keys(session, settings, &data.samples);
                    if kind == PlotKind::Composition {
                        composition::plot(&data, &composition_options(settings))
                    } else {
                        proportion_plot(kind, &data, settings, &session.profile_level)
                    }
                }
                PlotKind::Ancom => ancom_figure(
                    session,
                    Mode::TwoGroups,
                    &profile.profile,
                    &[profile.group_name1.clone(), profile.group_name2.clone()],
                    settings,
                ),
                PlotKind::AlphaDiversity
                | PlotKind::Ordination
                | PlotKind::DistanceBox
                | PlotKind::Dendrogram
                | PlotKind::DistanceHeatmap => community_plot(
                    session,
                    Mode::TwoGroups,
                    kind,
                    &profile.covariates,
                    &profile.profile.sample_names,
                    listed_sample_groups,
                    listed_groups,
                    listed_colors,
                    &profile.profile,
                    settings,
                ),
                _ => Figure::message("This plot is not available for two groups"),
            }
        }
        Mode::Correlation => {
            if session.metadata.is_none() {
                return Figure::message(NO_METADATA);
            }
            if session.correlation.field.is_none() {
                return Figure::message(
                    "No metadata field holds a number for at least three samples",
                );
            }
            let Some((profile, results)) = &session.correlation.output else {
                return Figure::message(
                    session
                        .error(Mode::Correlation)
                        .unwrap_or("Running the correlation analysis..."),
                );
            };
            match kind {
                PlotKind::CorrelationScatter => {
                    let Some(mut data) = feature
                        .and_then(|name| correlation_plot::Data::from_profile(profile, name))
                    else {
                        return Figure::message(NO_FEATURE);
                    };
                    // Colored by the groups of the group field, if any.
                    if let Some(groups) = session.grouping() {
                        let names: Vec<String> = groups.names().map(str::to_string).collect();
                        for point in &mut data.points {
                            point.group = names.iter().position(|g| {
                                groups
                                    .samples(g)
                                    .is_some_and(|members| members.contains(&point.sample))
                            });
                        }
                        data.group_colors = names.iter().map(|g| session.group_color(g)).collect();
                        data.group_markers = session.group_markers(&names);
                        data.groups = names;
                    }
                    data.statistics =
                        results
                            .rows
                            .iter()
                            .find(|r| r.feature == data.feature)
                            .map(|r| {
                                format!(
                                    "{} = {}, {} (n = {})",
                                    results.analysis.method.coefficient_name(),
                                    format_fixed(r.coefficient, 3),
                                    p_value_text(
                                        &p_text(r.p_value_corrected),
                                        Some(PValueKind::of(results.correction.method))
                                    ),
                                    profile.values.len()
                                )
                            });
                    correlation_plot::plot(&data, &settings.correlation)
                }
                PlotKind::Volcano => {
                    let mut data = volcano::Data::from_correlation_results(results, &profile.field);
                    if settings.volcano_only_active {
                        keep_active(
                            &mut data.points,
                            session
                                .correlation_rows()
                                .iter()
                                .map(|r| r.feature.as_str()),
                            |p| &p.feature,
                        );
                    }
                    volcano::plot(&data, &volcano_options)
                }
                PlotKind::PValueHistogram => p_value_figure(
                    results
                        .rows
                        .iter()
                        .map(|r| (r.p_value, r.p_value_corrected)),
                    results.correction.method,
                    settings,
                ),
                PlotKind::Mantel => mantel_figure(session, profile, settings),
                PlotKind::AlphaScatter => {
                    let Some(tree) = &session.tree else {
                        return Figure::message(NO_RESULTS);
                    };
                    // Colored by the groups of the group field, if any.
                    let samples = &profile.profile.sample_names;
                    let (sample_groups, groups) = correlation_groups(session, samples);
                    let community = Community::from_tree(
                        tree,
                        samples,
                        &session.profile_level,
                        session.unclassified,
                        sample_groups,
                        groups,
                        session.community.normalisation,
                        &mut rng_from_seed(session.seed),
                    );
                    let data = community.and_then(|mut community| {
                        community.group_colors = community
                            .groups
                            .iter()
                            .map(|g| session.group_color(g))
                            .collect();
                        community.group_markers = session.group_markers(&community.groups);
                        community_plots::alpha_correlation(
                            &community,
                            settings.alpha_metric,
                            &profile.field,
                            &profile.values,
                            &profile.covariates,
                            &session.community_settings(),
                        )
                    });
                    match data {
                        Ok(data) => correlation_plot::plot(&data, &settings.correlation),
                        Err(message) => Figure::message(&message),
                    }
                }
                PlotKind::Ordination | PlotKind::Dendrogram | PlotKind::DistanceHeatmap => {
                    // The samples by the groups of the group field, if any
                    // (their shapes; their colors follow the numeric field
                    // unless something else is chosen).
                    let samples = &profile.profile.sample_names;
                    let (sample_groups, groups) = correlation_groups(session, samples);
                    let colors = groups.iter().map(|g| session.group_color(g)).collect();
                    community_plot(
                        session,
                        Mode::Correlation,
                        kind,
                        &profile.covariates,
                        samples,
                        sample_groups,
                        groups,
                        colors,
                        &profile.profile,
                        settings,
                    )
                }
                PlotKind::Composition | PlotKind::RankAbundance => {
                    // One row of samples, along the numeric field (unless
                    // the composition plot is asked to sort them by another
                    // field).
                    let samples = profile.profile.sample_names.len();
                    let mut data = composition::Data::from_profile(
                        &profile.profile,
                        vec![0; samples],
                        vec![format!(
                            "Samples by {}",
                            stamp_plot::axes::field_label(&profile.field)
                        )],
                    );
                    data.group_colors = vec![stamp_plot::axes::group_color(0)];
                    let mut options = composition_options(settings);
                    // The samples are one group, so there is nothing to
                    // average (the dialog does not offer "Bars for").
                    options.bars = composition::Bars::Samples;
                    let chosen = composition_sort_keys(session, settings, &data.samples);
                    data.sort_keys = if chosen.is_empty() {
                        options.sample_order = composition::SampleOrder::MetadataField;
                        profile.values.iter().map(|v| v.to_string()).collect()
                    } else {
                        chosen
                    };
                    if kind == PlotKind::Composition {
                        composition::plot(&data, &options)
                    } else {
                        proportion_plot(kind, &data, settings, &session.profile_level)
                    }
                }
                PlotKind::Heatmap => {
                    // The samples in the order of the numeric field (shown
                    // when the samples are not clustered), with the groups
                    // of the group field, if any, in the color bar.
                    let mut order: Vec<usize> = (0..profile.values.len()).collect();
                    order.sort_by(|&a, &b| profile.values[a].total_cmp(&profile.values[b]));
                    let names = &profile.profile.sample_names;
                    let (sample_groups, groups) = correlation_groups(session, names);
                    let active: Vec<String> = session
                        .correlation_rows()
                        .iter()
                        .map(|r| r.feature.clone())
                        .collect();
                    let mut data = heatmap::Data::from_profile(
                        &profile.profile,
                        sample_groups,
                        groups,
                        settings.heatmap_only_active.then_some(active.as_slice()),
                        settings.heatmap_sequence_counts,
                    );
                    data.samples = order.iter().map(|&i| data.samples[i].clone()).collect();
                    data.sample_groups = order.iter().map(|&i| data.sample_groups[i]).collect();
                    for row in &mut data.values {
                        *row = order.iter().map(|&i| row[i]).collect();
                    }
                    data.group_colors =
                        data.groups.iter().map(|g| session.group_color(g)).collect();
                    data.annotation = heatmap_annotation(session, settings, &data.samples);
                    heatmap::plot(&data, &settings.heatmap)
                }
                PlotKind::Rarefaction => {
                    let samples = &profile.profile.sample_names;
                    let (sample_groups, groups) = correlation_groups(session, samples);
                    let colors = groups.iter().map(|g| session.group_color(g)).collect();
                    rarefaction_curves(session, samples, sample_groups, groups, colors, settings)
                }
                PlotKind::Map => {
                    // By the groups of the group field, if any.
                    let samples = &profile.profile.sample_names;
                    let (sample_groups, groups) = correlation_groups(session, samples);
                    let colors = groups.iter().map(|g| session.group_color(g)).collect();
                    map_figure(
                        session,
                        &profile.profile,
                        &sample_groups,
                        groups,
                        colors,
                        settings,
                    )
                }
                PlotKind::CoOccurrence => {
                    let active: Vec<String> = session
                        .correlation_rows()
                        .iter()
                        .map(|r| r.feature.clone())
                        .collect();
                    co_occurrence_figure(
                        session,
                        &profile.profile,
                        &vec![0; profile.profile.sample_names.len()],
                        &[],
                        &active,
                        settings,
                    )
                }
                _ => Figure::message("This plot is not available for correlations"),
            }
        }
        Mode::MultipleGroups => {
            if session.metadata.is_none() {
                return Figure::message(NO_METADATA);
            }
            let Some((profile, results)) = &session.multi.output else {
                return Figure::message(
                    session
                        .error(Mode::MultipleGroups)
                        .unwrap_or("Running the multiple-group analysis..."),
                );
            };
            let rows = session.multi_rows();
            let colors: Vec<Color> = profile
                .group_names
                .iter()
                .map(|g| session.group_color(g))
                .collect();
            let data_of = |name: &str| {
                let mut data =
                    feature_plots::FeatureData::from_multi_group_profile(profile, name, field)?;
                for (group, color) in data.groups.iter_mut().zip(&colors) {
                    group.color = *color;
                }
                let row = results.rows.iter().find(|r| r.feature == name);
                data.p_value =
                    row.map(|r| format_p_value(r.p_value_corrected, settings.min_p_exponent));
                data.p_value_kind = Some(PValueKind::of(results.correction.method));
                // The Kruskal-Wallis H test is shown with its H and the
                // eta-squared from it, the effect size of the table.
                data.statistics = row.and_then(|r| Some((r.h?, r.effect_size))).map_or(
                    Vec::new(),
                    |(h, effect_size)| {
                        stamp_core::stats::multi_group::h_and_effect_size(h, effect_size)
                    },
                );
                // Every pair of groups, for brackets above their boxes.
                if kind == PlotKind::Box && settings.box_plot.show_brackets {
                    data.comparisons =
                        post_hoc_comparisons(session, profile, name, settings.min_p_exponent);
                }
                Some(data)
            };
            let feature_data = || data_of(feature?);
            let ranked: Vec<String> = rows.iter().map(|r| r.feature.clone()).collect();
            match kind {
                PlotKind::Map => {
                    let sample_groups: Vec<usize> = profile
                        .samples_in_groups()
                        .iter()
                        .enumerate()
                        .flat_map(|(group, members)| std::iter::repeat_n(group, members.len()))
                        .collect();
                    map_figure(
                        session,
                        &profile.profile,
                        &sample_groups,
                        profile.group_names.clone(),
                        colors.clone(),
                        settings,
                    )
                }
                PlotKind::Heatmap => {
                    let names: Vec<String> = rows.iter().map(|r| r.feature.clone()).collect();
                    let mut data = heatmap::Data::from_multi_group_profile_field(
                        profile,
                        settings.heatmap_only_active.then_some(names.as_slice()),
                        settings.heatmap_sequence_counts,
                    );
                    data.group_colors = colors.clone();
                    data.annotation = heatmap_annotation(session, settings, &data.samples);
                    heatmap::plot(&data, &settings.heatmap)
                }
                PlotKind::GroupHeatmap | PlotKind::CoOccurrence => {
                    let sample_groups: Vec<usize> = profile
                        .samples_in_groups()
                        .iter()
                        .enumerate()
                        .flat_map(|(group, members)| std::iter::repeat_n(group, members.len()))
                        .collect();
                    let names: Vec<String> = rows.iter().map(|r| r.feature.clone()).collect();
                    if kind == PlotKind::GroupHeatmap {
                        group_heatmap_figure(
                            session,
                            &profile.profile,
                            &sample_groups,
                            &profile.group_names,
                            &names,
                            settings,
                        )
                    } else {
                        co_occurrence_figure(
                            session,
                            &profile.profile,
                            &sample_groups,
                            &profile.group_names,
                            &names,
                            settings,
                        )
                    }
                }
                PlotKind::Bar => match feature_data() {
                    Some(data) => feature_plots::bar_plot(&data, &settings.bar),
                    None => Figure::message(NO_FEATURE),
                },
                PlotKind::Box => box_figure(session, settings, &ranked, &data_of, &|group| {
                    profile
                        .group_names
                        .iter()
                        .position(|g| g == group)
                        .map(|i| profile.samples_in_groups()[i].to_vec())
                        .unwrap_or_default()
                }),
                PlotKind::PrevalenceAbundance => {
                    let sample_groups: Vec<usize> = profile
                        .samples_in_groups()
                        .iter()
                        .enumerate()
                        .flat_map(|(group, members)| std::iter::repeat_n(group, members.len()))
                        .collect();
                    prevalence_figure(
                        session,
                        &profile.profile,
                        &sample_groups,
                        &profile.group_names,
                        colors.clone(),
                        &ranked,
                        settings,
                    )
                }
                PlotKind::PostHoc => match (feature, session.post_hoc()) {
                    (Some(name), Some(Ok(result))) => post_hoc::plot_with_colors(
                        profile,
                        name,
                        &result,
                        session.multi.post_hoc_coverage,
                        settings.post_hoc_only_significant,
                        &colors,
                        &extended_error_bar::Options {
                            min_p_value_exponent: settings.min_p_exponent,
                            ..settings.post_hoc.clone()
                        },
                    ),
                    (_, Some(Err(message))) => Figure::message(&message),
                    _ => Figure::message(NO_FEATURE),
                },
                PlotKind::Rarefaction => rarefaction_curves(
                    session,
                    &profile.profile.sample_names,
                    profile
                        .samples_in_groups()
                        .iter()
                        .enumerate()
                        .flat_map(|(group, members)| std::iter::repeat_n(group, members.len()))
                        .collect(),
                    profile.group_names.clone(),
                    colors.clone(),
                    settings,
                ),
                PlotKind::PValueHistogram => p_value_figure(
                    results
                        .rows
                        .iter()
                        .map(|r| (r.p_value, r.p_value_corrected)),
                    results.correction.method,
                    settings,
                ),
                PlotKind::Volcano => {
                    let mut data = volcano::Data::from_multi_group_results(results);
                    if settings.volcano_only_active {
                        keep_active(
                            &mut data.points,
                            rows.iter().map(|r| r.feature.as_str()),
                            |p| &p.feature,
                        );
                    }
                    volcano::plot(&data, &volcano_options)
                }
                PlotKind::Composition | PlotKind::SharedFeatures | PlotKind::RankAbundance => {
                    let mut data = composition::Data::from_profile(
                        &profile.profile,
                        profile
                            .samples_in_groups()
                            .iter()
                            .enumerate()
                            .flat_map(|(group, members)| std::iter::repeat_n(group, members.len()))
                            .collect(),
                        profile.group_names.clone(),
                    );
                    data.group_colors = colors.clone();
                    data.sort_keys = composition_sort_keys(session, settings, &data.samples);
                    if kind == PlotKind::Composition {
                        composition::plot(&data, &composition_options(settings))
                    } else {
                        proportion_plot(kind, &data, settings, &session.profile_level)
                    }
                }
                PlotKind::Ancom => ancom_figure(
                    session,
                    Mode::MultipleGroups,
                    &profile.profile,
                    &profile.group_names,
                    settings,
                ),
                PlotKind::AlphaDiversity
                | PlotKind::Ordination
                | PlotKind::DistanceBox
                | PlotKind::Dendrogram
                | PlotKind::DistanceHeatmap => community_plot(
                    session,
                    Mode::MultipleGroups,
                    kind,
                    &profile.covariates,
                    &profile.profile.sample_names,
                    profile
                        .samples_in_groups()
                        .iter()
                        .enumerate()
                        .flat_map(|(group, members)| std::iter::repeat_n(group, members.len()))
                        .collect(),
                    profile.group_names.clone(),
                    colors.clone(),
                    &profile.profile,
                    settings,
                ),
                _ => Figure::message("This plot is not available for multiple groups"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restored_settings_have_usable_limits() {
        let mut settings = PlotSettings::default();
        settings.co_occurrence_pair_options.x_limits = Some((f64::NAN, 2.0));
        settings.co_occurrence_pair_options.y_limits = Some((3.0, 1.0));
        settings.mantel.x_limits = Some((0.0, f64::INFINITY));
        let settings = settings.with_finite_limits();
        // Limits that are not numbers are dropped (automatic limits) and
        // reversed ones made one unit wide.
        assert_eq!(settings.co_occurrence_pair_options.x_limits, None);
        assert_eq!(
            settings.co_occurrence_pair_options.y_limits,
            Some((3.0, 4.0))
        );
        assert_eq!(settings.mantel.x_limits, None);
    }

    fn session() -> Session {
        let spf = "F\tA1\tA2\tA3\tB1\tB2\tB3\tC1\tC2\tC3\n\
            x\t10\t12\t11\t30\t33\t31\t20\t21\t19\n\
            y\t50\t48\t52\t50\t49\t51\t50\t50\t50\n\
            z\t40\t40\t37\t20\t18\t18\t30\t29\t31\n\
            w\t5\t9\t2\t8\t3\t6\t4\t7\t5\n";
        let meta = "Id\tGroup\tDepth\nA1\tA\t1\nA2\tA\t2\nA3\tA\t4\nB1\tB\t3\nB2\tB\t6\n\
            B3\tB\t5\nC1\tC\t9\nC2\tC\t7\nC3\tC\t8\n";
        let mut session = Session::default();
        session.load_profile("t.spf", spf).unwrap();
        session.load_metadata("t.tsv", meta).unwrap();
        for mode in Mode::ALL {
            session.run_to_completion(mode);
        }
        // ANCOM is an analysis of the session, run when asked for (and
        // checked against the results as they now are).
        for mode in Mode::ALL {
            while session.update_ancom(mode, true) {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
        session
    }

    /// The slow part of a plot reports what it is doing to the progress
    /// it is built with and is kept for the next build; when that progress
    /// is cancelled the plot says so. (Cancelling by the user, which keeps
    /// it from being computed again until asked, is tested in tests/ui.rs.)
    #[test]
    fn slow_parts_of_plots_report_progress_and_are_kept() {
        let session = session();
        use community_plots::OrdinationMethod;
        for (kind, method) in [
            (PlotKind::Ordination, OrdinationMethod::Pcoa),
            (PlotKind::Ordination, OrdinationMethod::Nmds),
            (PlotKind::Ordination, OrdinationMethod::DbRda),
            (PlotKind::Ordination, OrdinationMethod::Cca),
            (PlotKind::DistanceBox, OrdinationMethod::Pcoa),
        ] {
            let settings = PlotSettings {
                ordination_method: method,
                ..PlotSettings::default()
            };
            let build_with = |progress: &std::sync::Arc<crate::jobs::Progress>| {
                with_progress(progress.clone(), || {
                    build(&session, Mode::MultipleGroups, kind, &settings)
                })
            };
            let computed = session.ordinations.computed();
            let cancelled = std::sync::Arc::new(crate::jobs::Progress::default());
            cancelled.cancel();
            let figure = build_with(&cancelled);
            assert_eq!(figure.shapes.len(), 1, "{kind:?} {method:?}");
            assert_eq!(session.ordinations.computed(), computed);

            let progress = std::sync::Arc::new(crate::jobs::Progress::default());
            let figure = build_with(&progress);
            assert!(
                !figure.regions.is_empty(),
                "{kind:?} {method:?}: {:?}",
                figure.shapes.first()
            );
            assert!(!progress.stage().is_empty(), "{kind:?} {method:?}");
            assert_eq!(session.ordinations.computed(), computed + 1);
            build_with(&std::sync::Arc::new(crate::jobs::Progress::default()));
            assert_eq!(session.ordinations.computed(), computed + 1);
        }
        // The dendrogram draws the distances the distance box plot found.
        let computed = session.ordinations.computed();
        let settings = PlotSettings::default();
        let figure = build(
            &session,
            Mode::MultipleGroups,
            PlotKind::Dendrogram,
            &settings,
        );
        assert!(!figure.regions.is_empty(), "{:?}", figure.shapes.first());
        assert_eq!(session.ordinations.computed(), computed);
    }

    /// A plot is built on a thread of its own, which may not yet have come
    /// to ask for its slow part when the user cancels the plot (it was
    /// started a moment before, replacing another). Once it does, the
    /// calculation is cancelled as if the plot had been waiting for it: a
    /// plot built again meanwhile (as one is when the community tests are
    /// cancelled) says it was cancelled instead of waiting for it to finish,
    /// and it is not computed again until asked.
    #[test]
    fn a_plot_cancelled_before_it_asks_for_its_slow_part_cancels_it() {
        use crate::jobs::Progress;
        use std::sync::Arc;
        use std::time::{Duration, Instant};
        let cache = Arc::new(OrdinationCache::default());
        let key = || OrdinationKey {
            tree: None,
            inputs: "slow".into(),
        };
        // Finishes after a while unless cancelled.
        let slow = || -> Work {
            let started = Instant::now();
            Box::new(move |progress, _| {
                if !progress.report_stage("Working", 0, 0) {
                    return Some(None);
                }
                std::thread::sleep(Duration::from_millis(1));
                (started.elapsed() > Duration::from_secs(5))
                    .then(|| Some(Cached::Unavailable("finished".into())))
            })
        };
        let ask = |progress: &Arc<Progress>| {
            let (cache, progress) = (cache.clone(), progress.clone());
            std::thread::spawn(move || {
                with_progress(progress, || cache.get_or_compute(key(), slow))
                    .map(|cached| matches!(cached, Cached::Unavailable(_)))
            })
        };
        let wanted_by = |plots: usize| {
            let deadline = Instant::now() + Duration::from_secs(30);
            while cache
                .lock(&cache.computing)
                .first()
                .is_none_or(|flight| cache.lock(&flight.wanted_by).len() < plots)
            {
                assert!(Instant::now() < deadline, "not waited for");
                std::thread::sleep(Duration::from_millis(1));
            }
        };

        // A plot computes it.
        let computing = ask(&Arc::new(Progress::default()));
        wanted_by(1);
        // Another plot is built; the user cancels it before it asks.
        let cancelled = Arc::new(Progress::default());
        cache.cancel(&cancelled);
        // A plot built again comes to wait for the calculation.
        let again = ask(&Arc::new(Progress::default()));
        wanted_by(2);
        // The plot cancelled comes to ask for it.
        assert_eq!(ask(&cancelled).join().unwrap(), None);
        assert_eq!(again.join().unwrap(), None);
        assert_eq!(computing.join().unwrap(), None);
        assert_eq!(cache.computed(), 0);

        // Not computed again until asked.
        let started = cache.started.load(std::sync::atomic::Ordering::Relaxed);
        assert_eq!(ask(&Arc::new(Progress::default())).join().unwrap(), None);
        assert_eq!(
            cache.started.load(std::sync::atomic::Ordering::Relaxed),
            started
        );
        cache.forget_cancelled();
        let quick = || -> Work { Box::new(|_, _| Some(Some(Cached::Unavailable(String::new())))) };
        let progress = Arc::new(Progress::default());
        let computed = with_progress(progress, || cache.get_or_compute(key(), quick));
        assert!(computed.is_some());
    }

    #[test]
    fn every_plot_of_every_mode_draws_something() {
        let session = session();
        for mode in Mode::ALL {
            // The heatmap of groups too, which the heatmap's columns choose.
            let group_heatmap = HeatmapColumns::has_groups(mode).then_some(PlotKind::GroupHeatmap);
            for kind in PlotKind::available(mode)
                .iter()
                .copied()
                .chain(group_heatmap)
            {
                let figure = build(&session, mode, kind, &PlotSettings::default());
                if kind == PlotKind::Map {
                    // The test metadata has no coordinates; the map is
                    // tested with data that has them in tests/ui.rs.
                    assert!(
                        matches!(&figure.shapes[..], [stamp_plot::Shape::Text { text, .. }]
                        if text.contains("latitude or longitude"))
                    );
                    continue;
                }
                assert!(
                    figure.shapes.len() > 5,
                    "{mode:?} {kind:?} drew {} shapes",
                    figure.shapes.len()
                );
                assert!(!kind.name().is_empty());
            }
        }
    }

    #[test]
    fn explains_what_is_missing() {
        let message = |figure: Figure| match &figure.shapes[0] {
            stamp_plot::Shape::Text { text, .. } => text.clone(),
            _ => String::new(),
        };
        let empty = Session::default();
        assert_eq!(
            message(build(
                &empty,
                Mode::TwoSamples,
                PlotKind::Scatter,
                &PlotSettings::default()
            )),
            NO_RESULTS
        );

        let mut no_metadata = Session::default();
        no_metadata
            .load_profile("t", "F\tA\tB\nx\t1\t2\ny\t3\t4\n")
            .unwrap();
        assert_eq!(
            message(build(
                &no_metadata,
                Mode::TwoGroups,
                PlotKind::Ordination,
                &PlotSettings::default()
            )),
            NO_METADATA
        );

        let mut session = session();
        session.selected_feature = None;
        assert_eq!(
            message(build(
                &session,
                Mode::TwoGroups,
                PlotKind::Box,
                &PlotSettings::default()
            )),
            NO_FEATURE
        );
        assert!(PlotKind::Bar.uses_selected_feature(Mode::TwoGroups));
        assert!(!PlotKind::Bar.uses_selected_feature(Mode::TwoSamples));
    }

    #[test]
    fn group_colors_chosen_by_the_user_reach_the_plots() {
        let mut session = session();
        let pink = Color::rgb(255, 0, 200);
        session.set_group_color("B", pink);
        let uses_pink = |figure: &Figure| {
            figure.shapes.iter().any(|shape| match shape {
                stamp_plot::Shape::Rect { fill, .. }
                | stamp_plot::Shape::Circle { fill, .. }
                | stamp_plot::Shape::Polygon { fill, .. } => *fill == Some(pink),
                _ => false,
            })
        };
        for (mode, kind) in [
            (Mode::TwoGroups, PlotKind::ExtendedErrorBar),
            (Mode::TwoGroups, PlotKind::Bar),
            (Mode::TwoGroups, PlotKind::Box),
            (Mode::TwoGroups, PlotKind::Scatter),
            (Mode::TwoGroups, PlotKind::Ordination),
            (Mode::TwoGroups, PlotKind::Heatmap),
            (Mode::MultipleGroups, PlotKind::Ordination),
            (Mode::MultipleGroups, PlotKind::Dendrogram),
            (Mode::MultipleGroups, PlotKind::DistanceHeatmap),
            (Mode::MultipleGroups, PlotKind::Heatmap),
            (Mode::MultipleGroups, PlotKind::Bar),
            (Mode::MultipleGroups, PlotKind::Box),
            (Mode::MultipleGroups, PlotKind::PostHoc),
        ] {
            let figure = build(&session, mode, kind, &PlotSettings::default());
            assert!(
                uses_pink(&figure),
                "{mode:?} {kind:?} ignores the chosen color"
            );
        }
        // Groups without a chosen color keep theirs from the palette.
        assert_eq!(session.group_color("A"), stamp_plot::axes::group_color(0));
        assert_eq!(session.group_color("C"), stamp_plot::axes::group_color(2));
    }

    #[test]
    fn every_plot_is_listed_once_under_its_group() {
        for mode in Mode::ALL {
            let grouped = PlotKind::grouped(mode);
            let listed: Vec<PlotKind> = grouped.iter().flat_map(|(_, k)| k.clone()).collect();
            assert_eq!(listed.len(), PlotKind::available(mode).len(), "{mode:?}");
            for kind in PlotKind::available(mode) {
                assert_eq!(listed.iter().filter(|k| *k == kind).count(), 1);
            }
            for (group, kinds) in &grouped {
                assert!(kinds.iter().all(|k| k.group(mode) == *group));
                // Plots are in alphabetical order within their group.
                let names: Vec<String> = kinds.iter().map(|k| k.name().to_lowercase()).collect();
                assert!(names.windows(2).all(|w| w[0] < w[1]), "{mode:?} {names:?}");
            }
            // Groups appear in their fixed order.
            let order: Vec<usize> = grouped
                .iter()
                .map(|(g, _)| PlotGroup::ALL.iter().position(|a| a == g).unwrap())
                .collect();
            assert!(order.windows(2).all(|w| w[0] < w[1]));
        }
        // Two samples have no groups of samples to compare.
        let two_samples: Vec<PlotGroup> = PlotKind::grouped(Mode::TwoSamples)
            .iter()
            .map(|(g, _)| *g)
            .collect();
        assert!(!two_samples.contains(&PlotGroup::Community));
        assert!(!two_samples.contains(&PlotGroup::OneFeature));
        // The two-sample bar plot shows every feature, as the scatter plot
        // does: both are with the results of the tests.
        let differences = &PlotKind::grouped(Mode::TwoSamples)[0];
        assert_eq!(differences.0, PlotGroup::AllFeatures);
        assert_eq!(
            differences.1,
            &[
                PlotKind::Bar,
                PlotKind::ExtendedErrorBar,
                PlotKind::MultipleComparison,
                PlotKind::PValueHistogram,
                PlotKind::Scatter,
                PlotKind::Volcano,
            ]
        );
        // ANCOM and the correlations between features test for themselves.
        let groups = PlotKind::grouped(Mode::MultipleGroups);
        let other = &groups
            .iter()
            .find(|(g, _)| *g == PlotGroup::Other)
            .unwrap()
            .1;
        assert_eq!(other, &[PlotKind::Ancom, PlotKind::CoOccurrence]);
        // The groups of the feature tests come first.
        let order: Vec<PlotGroup> = groups.iter().map(|(g, _)| *g).collect();
        assert_eq!(
            order,
            [
                PlotGroup::OneFeature,
                PlotGroup::AllFeatures,
                PlotGroup::Other,
                PlotGroup::Community,
                PlotGroup::Samples,
            ]
        );
    }
}
