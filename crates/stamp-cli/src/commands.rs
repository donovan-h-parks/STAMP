//! Implementation of the commands.

use std::fs;
use std::io::Write;
use std::path::Path;

use stamp_core::import::profiler::{self, ProfilerFormat};
use stamp_core::import::{biom, cog, mothur, sandpiper, singlem, NamedText};
use stamp_core::metadata::Scope;
use stamp_core::stats::adjusted::Covariates;
use stamp_core::stats::community_analysis::{
    CommunityAnalysisRun, CommunityDesign, CommunityResults, CommunitySettings,
};
use stamp_core::stats::correction::Correction;
use stamp_core::stats::results::{
    run_correlation_analysis, run_group_analysis, run_multi_group_analysis, run_post_hoc,
    run_sample_analysis, CorrectionSummary, CorrelationAnalysis, CorrelationFilter, GroupAnalysis,
    GroupCountFilter, GroupFilter, MultiGroupAnalysis, MultiGroupFilter, SampleAnalysis,
    SampleCountFilter, SampleFilter,
};
use stamp_core::stats::table::{
    ancom_table, community_table, post_hoc_table, sample_table, write_correlation_table,
    write_group_table, write_multi_group_table, Table,
};
use stamp_core::stats::{rng_from_seed, StatsSettings};
use stamp_core::{Groups, Metadata, MultiGroupProfile, ProfileTree, SampleSelection, SecondGroup};

use stamp_plot::export::{export, Format};
use stamp_plot::extended_error_bar::{self, Legend, SortBy};
use stamp_plot::p_values::{p_value_text, PValueKind};

use crate::args::*;
use crate::progress::Task;

type CliResult<T = ()> = Result<T, String>;

pub fn run(cli: Cli) -> CliResult {
    match cli.command {
        Command::Info(args) => info(args),
        Command::TwoSamples(args) => drawn(args, |a| &a.plot, two_samples),
        Command::TwoGroups(args) => drawn(args, |a| &a.plot, two_groups),
        Command::MultiGroups(args) => drawn(args, |a| &a.plot, multi_groups),
        Command::PostHoc(args) => drawn(args, |a| &a.plot, post_hoc),
        Command::Correlation(args) => drawn(args, |a| &a.plot, correlation),
        Command::Ancom(args) => drawn(args, |a| &a.plot, ancom),
        Command::CoOccurrence(args) => drawn(args, |a| &a.plot, co_occurrence),
        Command::Community(args) => community(args),
        Command::Convert(args) => convert(args.format),
    }
}

/// Run a command whose plots are drawn with the font sizes it asks for
/// and, if it asks for them, with grid lines.
fn drawn<A>(args: A, plot: fn(&A) -> &PlotArgs, run: fn(A) -> CliResult) -> CliResult {
    let fonts = fonts_of(plot(&args))?;
    let grid = plot(&args).plot_grid;
    stamp_plot::axes::with_fonts(fonts, || stamp_plot::axes::with_grid(grid, || run(args)))
}

/// The font sizes of the tick labels, axis labels and legends of a plot.
fn fonts_of(plot: &PlotArgs) -> CliResult<stamp_plot::axes::Fonts> {
    for size in [
        plot.tick_font_size,
        plot.axis_label_font_size,
        plot.legend_font_size,
    ] {
        if !(1.0..=72.0).contains(&size) {
            return Err("font sizes must lie between 1 and 72 points".to_string());
        }
    }
    Ok(stamp_plot::axes::Fonts {
        tick: plot.tick_font_size,
        axis_label: plot.axis_label_font_size,
        legend: plot.legend_font_size,
        family: plot.font.into(),
    })
}

// ------------------------------------------------------------------- files

/// A file's contents, decompressed if it is gzip-compressed, so that every
/// input can be given compressed or not.
fn read_bytes(path: &Path) -> CliResult<Vec<u8>> {
    let bytes = fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    match stamp_core::text::decompress(&bytes) {
        Ok(std::borrow::Cow::Owned(decompressed)) => Ok(decompressed),
        Ok(std::borrow::Cow::Borrowed(_)) => Ok(bytes),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

fn read_text(path: &Path) -> CliResult<String> {
    Ok(stamp_core::text::decode(&read_bytes(path)?).into_owned())
}

fn write_output(path: Option<&Path>, text: &str) -> CliResult {
    match path {
        Some(path) => {
            fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
        }
        None => stdout_result(std::io::stdout().lock().write_all(text.as_bytes())),
    }
}

/// The outcome of writing to standard output. A closed pipe (for example
/// `| head`) is not an error; any other failure, such as a full disk, is.
fn stdout_result(result: std::io::Result<()>) -> CliResult {
    match result {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => {
            Err(format!("cannot write to standard output: {e}"))
        }
        _ => Ok(()),
    }
}

fn core<T>(result: stamp_core::Result<T>) -> CliResult<T> {
    result.map_err(|e| e.to_string())
}

/// Read a profile: a STAMP profile, a BIOM table (JSON or HDF5), a profiler's
/// output (SingleM, Sandpiper, mOTUs, MetaPhlAn, Kraken, Bracken, HUMAnN,
/// PICRUSt2, IMG/M), or a directory of such outputs. `format` chooses the kind
/// read from a directory holding several, and must be the kind of a file.
fn load_profile(path: &Path, format: Option<ProfilerFormat>) -> CliResult<ProfileTree> {
    let in_file = |e: String| format!("{}: {e}", path.display());
    let spf = if path.is_dir() {
        let kind = format.map_or("taxonomic or functional", ProfilerFormat::name);
        let (names, texts) = read_directory(path, kind, |f| format.is_none_or(|g| g == f))?;
        let files = named(&names, &texts);
        let formats = profiler::formats_of(&files);
        if formats.len() > 1 {
            let kinds: Vec<String> = formats
                .iter()
                .map(|(f, count)| format!("{count} {}", f.name()))
                .collect();
            return Err(format!(
                "{} holds profiles of several kinds ({}); choose the kind to load with \
                 --profile-format",
                path.display(),
                kinds.join(", ")
            ));
        }
        let _task = Task::start(&format!("Combining {} profiles", names.len()));
        core(profiler::directory_to_spf(
            &path.display().to_string(),
            &files,
            format,
        ))?
        .spf
    } else {
        let _task = Task::start(&format!("Reading {}", path.display()));
        let bytes = read_bytes(path)?;
        // Sandpiper profiles are JSON too, so check them before BIOM.
        if format.is_none()
            && !sandpiper::looks_like_sandpiper(&bytes)
            && biom::looks_like_biom(&bytes)
        {
            let fields = core(biom::metadata_fields(&bytes)).map_err(in_file)?;
            let chosen = if fields.is_empty() {
                None
            } else if fields.len() == 1 {
                Some(fields[0].as_str())
            } else if fields.iter().any(|f| f == "taxonomy") {
                Some("taxonomy")
            } else if let Some((field, _)) = biom::COMMON_METADATA_FIELDS
                .iter()
                .find(|(field, _)| fields.iter().any(|f| f == field))
            {
                Some(*field)
            } else {
                return Err(format!(
                    "{} is a BIOM table with several observation metadata fields ({}); \
                     convert it with 'stamp-cli convert biom --metadata-field FIELD' to choose one",
                    path.display(),
                    fields.join(", ")
                ));
            };
            core(biom::to_spf(&bytes, chosen)).map_err(in_file)?
        } else {
            let text = stamp_core::text::decode(&bytes).into_owned();
            let detected = ProfilerFormat::detect(&text);
            if let Some(wanted) = format {
                if detected != Some(wanted) {
                    return Err(format!(
                        "{} is not a {} profile",
                        path.display(),
                        wanted.name()
                    ));
                }
            }
            match detected {
                Some(format) => {
                    core(format.to_spf(&named(&[file_name(path)], &[text]))).map_err(in_file)?
                }
                None if format.is_none() && mothur::looks_like_mothur_taxonomy(&text) => {
                    return Err(format!(
                        "{} is a mothur taxonomy file, which also needs a groups file (and \
                         optionally a names file); convert it first with 'stamp-cli convert mothur'",
                        path.display()
                    ));
                }
                None => text,
            }
        }
    };
    core(ProfileTree::read(&spf)).map_err(in_file)
}

/// How much of a file is read to tell whether it is a profiler's output.
const DETECTION_BYTES: u64 = 65536;

/// The files directly in a directory (not in its subdirectories) that are
/// profiles of a format accepted by `keep`, in order of name. Only the start
/// of other files is read, and they are named in a note that calls the
/// files kept `kind` profiles. Hidden files are left out.
fn read_directory(
    path: &Path,
    kind: &str,
    keep: impl Fn(ProfilerFormat) -> bool,
) -> CliResult<(Vec<String>, Vec<String>)> {
    use std::io::Read;
    let _task = Task::start(&format!("Reading {}", path.display()));
    let failed = |e: std::io::Error| format!("cannot read {}: {e}", path.display());
    let mut entries: Vec<(String, std::path::PathBuf)> = Vec::new();
    for entry in fs::read_dir(path).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let file = entry.path();
        // Follows links, unlike the entry's own file type.
        if profiler::is_candidate(&name) && fs::metadata(&file).is_ok_and(|m| m.is_file()) {
            entries.push((name, file));
        }
    }
    entries.sort();
    let (mut names, mut texts, mut skipped) = (Vec::new(), Vec::new(), Vec::new());
    for (name, file) in entries {
        let mut start = Vec::new();
        fs::File::open(&file)
            .and_then(|f| f.take(DETECTION_BYTES).read_to_end(&mut start))
            .map_err(|e| format!("cannot read {}: {e}", file.display()))?;
        let start = stamp_core::text::decompressed_start(&start, DETECTION_BYTES as usize);
        match ProfilerFormat::detect(&String::from_utf8_lossy(&start)) {
            Some(format) if keep(format) => {
                texts.push(read_text(&file)?);
                names.push(name);
            }
            _ => skipped.push(name),
        }
    }
    if !skipped.is_empty() {
        let what = if skipped.len() == 1 {
            format!("1 file that is not a {kind} profile")
        } else {
            format!("{} files that are not {kind} profiles", skipped.len())
        };
        crate::progress::note(&format!(
            "note: skipped {what} in {}: {}",
            path.display(),
            skipped.join(", ")
        ));
    }
    Ok((names, texts))
}

/// A progress callback for the analyses of every feature, shown by `task`.
fn testing_features(task: &Task) -> impl FnMut(usize, usize) -> bool + '_ {
    move |done, total| {
        task.set("Testing features", done, total);
        true
    }
}

/// Carry out the slow part of a community plot, showing its progress.
fn run_community(
    run: &mut stamp_plot::community_plots::CommunityRun,
) -> stamp_plot::community_plots::CommunityOutput {
    use stamp_core::stats::results::{Control, Step};
    let task = Task::start("Computing");
    match run.advance(&mut |stage, done, total| {
        task.set(stage, done, total);
        Control::Continue
    }) {
        Step::Done(output) => output,
        Step::Paused | Step::Cancelled => unreachable!("never paused or cancelled"),
    }
}

/// The community analysis of `samples` of the tree by `design`, adjusted
/// for `covariates` (in the order of the samples), showing its progress.
/// The samples are rarefied, if they are, with the random numbers of
/// `seed`, as the plots of whole communities rarefy them.
#[allow(clippy::too_many_arguments)]
fn community_results(
    tree: &ProfileTree,
    samples: &[String],
    profile_level: &str,
    unclassified: stamp_core::Unclassified,
    design: CommunityDesign,
    covariates: Covariates,
    settings: CommunitySettings,
    seed: u64,
) -> CliResult<CommunityResults> {
    use stamp_core::stats::diversity::CommunityTable;
    use stamp_core::stats::results::{Control, Step};
    let names: Vec<&str> = samples.iter().map(String::as_str).collect();
    let mut rng = rng_from_seed(seed);
    let profile = core(tree.profile(&names, None, profile_level, unclassified))?;
    let table =
        CommunityTable::new(&profile, settings.normalisation, &mut rng).map_err(str::to_string)?;
    let mut run = CommunityAnalysisRun::new(&table, design, covariates, settings, rng);
    let task = Task::start("Community tests");
    match run.advance(&mut |stage, done, total| {
        task.set(stage, done, total);
        Control::Continue
    }) {
        Step::Done(results) => Ok(results),
        Step::Paused | Step::Cancelled => unreachable!("never paused or cancelled"),
    }
}

/// The groups of a profile of several groups, as the community analysis
/// takes them.
fn groups_design(field: &str, profile: &MultiGroupProfile, matched: bool) -> CommunityDesign {
    CommunityDesign::Groups {
        field: field.to_string(),
        names: profile.group_names.clone(),
        of_sample: profile
            .samples_in_groups()
            .iter()
            .enumerate()
            .flat_map(|(group, members)| std::iter::repeat_n(group, members.len()))
            .collect(),
        subjects: matched.then(|| matched_subjects(profile)),
    }
}

/// The subject of each sample of a profile of matched groups, which lists
/// the samples of every group subject by subject.
fn matched_subjects(profile: &MultiGroupProfile) -> Vec<usize> {
    profile
        .samples_in_groups()
        .iter()
        .flat_map(|members| 0..members.len())
        .collect()
}

/// Test whole communities, without drawing a plot: the table of the
/// community analysis.
fn community(args: CommunityCommandArgs) -> CliResult {
    use stamp_core::stats::correlation::CorrelationMethod;
    if args.profile.parent_level.is_some() {
        return Err(
            "--parent-level does not apply to the community tests, which compare whole \
             samples at --profile-level"
                .to_string(),
        );
    }
    let tree = load_profile(&args.profile.profile, args.profile.profile_format)?;
    let (_, profile_level) = levels(&tree, &args.profile);
    let unclassified = args.profile.unclassified.into();
    let method: CorrelationMethod = args.method.into();
    let settings = args.community.settings(method);
    let (samples, design, covariates) = if args.numeric {
        if !args.groups.is_empty() || args.group1.is_some() {
            return Err("--group compares groups; it cannot be used with --numeric".to_string());
        }
        if args.pair_field.is_some() {
            return Err("--pair-field pairs groups; it cannot be used with --numeric".to_string());
        }
        let metadata = load_metadata(
            &tree,
            &args.metadata.metadata,
            &args.metadata.excluded_samples,
            &args.metadata.sample_filter,
        )?;
        let field = &args.metadata.field;
        let (metadata, left_out) =
            adjusted_metadata(metadata, &args.adjust_for, field, Scope::Number(field))?;
        let profile =
            core(tree.correlation_profile(&metadata, field, None, profile_level, unclassified))
                .map_err(|e| {
                    format!(
                        "{e} Fields in the metadata file: {}.",
                        metadata.fields().join(", ")
                    )
                })?;
        if profile.values.len() < 3 {
            return Err(format!(
                "the community tests need at least three samples with a number for '{field}'; {} \
                 found",
                profile.values.len()
            ));
        }
        if profile.without_value > 0 {
            eprintln!(
                "{} of the samples have no number for '{field}' and are left out.",
                profile.without_value
            );
        }
        let covariates = covariates(&metadata, &args.adjust_for, &profile.profile, left_out)?;
        (
            profile.profile.sample_names.clone(),
            CommunityDesign::Numeric {
                field: field.clone(),
                values: profile.values.clone(),
            },
            covariates,
        )
    } else if let Some(group1) = &args.group1 {
        // Two groups, the second all other samples unless it is named.
        let metadata = load_metadata(
            &tree,
            &args.metadata.metadata,
            &args.metadata.excluded_samples,
            &args.metadata.sample_filter,
        )?;
        let field = &args.metadata.field;
        let compared: Vec<String> = std::iter::once(group1.clone())
            .chain(args.group2.clone())
            .collect();
        let scope = match &args.group2 {
            Some(_) => Scope::Groups {
                field,
                names: &compared,
            },
            None => Scope::Every,
        };
        let (metadata, left_out) = adjusted_metadata(metadata, &args.adjust_for, field, scope)?;
        let mut groups = groups_of(&metadata, field)?;
        if let Some(pair_field) = &args.pair_field {
            let second = args
                .group2
                .as_deref()
                .ok_or("paired groups need two named groups: give --group2")?;
            let pairing = core(metadata.paired_groups(&groups, group1, second, pair_field))
                .map_err(|e| with_group_names(e, &groups))?;
            eprintln!("Paired by {pair_field}: {}.", pairing.summary());
            groups = pairing.groups;
        }
        let (parent_level, _) = levels(&tree, &args.profile);
        let profile = core(tree.group_profile(
            &groups,
            group1,
            match args.group2.as_deref() {
                Some(name) => SecondGroup::Named(name),
                None => SecondGroup::AllOtherSamples,
            },
            parent_level,
            profile_level,
            unclassified,
        ))
        .map_err(|e| with_group_names(e, &groups))?;
        let first = profile.samples_in_group1().len();
        let samples = profile.profile.sample_names.clone();
        if first == 0 || first == samples.len() {
            return Err("both groups need at least one sample".to_string());
        }
        let covariates = covariates(&metadata, &args.adjust_for, &profile.profile, left_out)?;
        let design = CommunityDesign::Groups {
            field: field.clone(),
            names: vec![profile.group_name1.clone(), profile.group_name2.clone()],
            of_sample: (0..samples.len())
                .map(|i| usize::from(i >= first))
                .collect(),
            // Paired: sample i of each group is of pair i.
            subjects: args.pair_field.is_some().then(|| {
                (0..samples.len())
                    .map(|i| if i < first { i } else { i - first })
                    .collect()
            }),
        };
        (samples, design, covariates)
    } else {
        let (profile, _) = multi_group_profile_and_metadata(
            &tree,
            &args.profile,
            &args.metadata,
            &args.groups,
            args.pair_field.as_deref(),
            &args.adjust_for,
        )?;
        (
            profile.profile.sample_names.clone(),
            groups_design(&args.metadata.field, &profile, args.pair_field.is_some()),
            profile.covariates.clone(),
        )
    };
    let results = community_results(
        &tree,
        &samples,
        profile_level,
        unclassified,
        design,
        covariates,
        settings,
        args.seed,
    )?;
    if let Some(depth) = results.depth {
        eprintln!(
            "{}.",
            stamp_plot::community_plots::rarefied_note(depth, results.empty_samples)
        );
    }
    // Tests the data are not suitable for were not run; the others were,
    // and the table gives the reason in the row of each refused test. The
    // table is still written, but the exit status says that not every test
    // was run.
    let refused = results.refusals().len();
    for refusal in results.refusals() {
        eprintln!("error: {refusal}");
    }
    write_table(args.profile.output.as_deref(), &community_table(&results))?;
    match refused {
        0 => Ok(()),
        1 => Err("one test could not be run on these data; the other results were written".into()),
        n => Err(format!(
            "{n} tests could not be run on these data; the other results were written"
        )),
    }
}

/// Read the metadata, report its warnings, apply the sample filter and
/// leave out the samples that were excluded.
fn load_metadata(
    tree: &ProfileTree,
    path: &Path,
    excluded: &[String],
    filter: &SampleFilterArgs,
) -> CliResult<Metadata> {
    let (mut metadata, warnings) = core(Metadata::read(&read_text(path)?, tree))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    for warning in warnings {
        eprintln!("warning: {warning}");
    }
    apply_sample_filter(&mut metadata, filter)?;
    for sample in excluded {
        if !metadata.samples().contains(sample) {
            return Err(format!(
                "cannot exclude '{sample}': no such sample in the metadata"
            ));
        }
        metadata.set_active(sample, false);
    }
    Ok(metadata)
}

/// Keep only the samples that `--where` and `--where-not` choose, and say
/// how many that is.
fn apply_sample_filter(metadata: &mut Metadata, filter: &SampleFilterArgs) -> CliResult {
    let selection = core(SampleSelection::parse(&filter.where_, &filter.where_not))?;
    if selection.is_empty() {
        return Ok(());
    }
    let description = selection.describe();
    let kept = core(metadata.set_selection(selection))?;
    eprintln!(
        "Sample filter ({description}): kept {kept} of {} samples.",
        metadata.samples().len()
    );
    if kept == 0 {
        return Err("the sample filter leaves no samples".to_string());
    }
    Ok(())
}

/// Group the samples by a metadata field.
fn groups_of(metadata: &Metadata, field: &str) -> CliResult<Groups> {
    core(metadata.groups(field)).map_err(|e| {
        format!(
            "{e} Fields in the metadata file: {}.",
            metadata.fields().join(", ")
        )
    })
}

/// The level to analyse, and the parent level as the core expects it.
fn levels<'a>(tree: &'a ProfileTree, args: &'a ProfileArgs) -> (Option<&'a str>, &'a str) {
    let profile_level = args.profile_level.as_deref().unwrap_or_else(|| {
        tree.hierarchy_headings()
            .last()
            .expect("profiles have a level")
    });
    (args.parent_level.as_deref(), profile_level)
}

fn report_correction(summary: &CorrectionSummary) {
    if summary.method != Correction::None {
        for (label, value) in &summary.info {
            eprintln!("{}: {label}: {value}", summary.method.name());
        }
    }
    if let Some(warning) = summary.warning {
        eprintln!("warning: {warning}");
    }
}

fn settings(args: &ResamplingArgs) -> StatsSettings {
    StatsSettings {
        pseudocount: args.pseudocount,
        replicates: args.replicates,
    }
}

fn check_coverage(coverage: f64) -> CliResult {
    if coverage > 0.0 && coverage < 1.0 {
        Ok(())
    } else {
        Err(format!(
            "--coverage must be between 0 and 1, for example 0.95 (got {coverage})"
        ))
    }
}

/// Up to two effect-size filters.
fn effect_size_filters<T: Copy>(
    texts: &[String],
    parse: impl Fn(&str) -> Result<(T, f64), String>,
) -> CliResult<[Option<(T, f64)>; 2]> {
    if texts.len() > 2 {
        return Err("at most two --effect-size-filter options can be given".to_string());
    }
    let mut filters = [None, None];
    for (slot, text) in filters.iter_mut().zip(texts) {
        *slot = Some(parse(text).map_err(|e| format!("--effect-size-filter: {e}"))?);
    }
    Ok(filters)
}

// ---------------------------------------------------------------- commands

fn info(args: InfoArgs) -> CliResult {
    let filter = &args.sample_filter;
    if args.metadata.is_none() && !(filter.where_.is_empty() && filter.where_not.is_empty()) {
        return Err("--where and --where-not need a metadata file (--metadata)".to_string());
    }
    let tree = load_profile(&args.profile, args.profile_format)?;
    let mut out = String::new();
    out.push_str(&format!("Profile: {}\n", args.profile.display()));
    out.push_str(&format!(
        "Hierarchical levels: {}\n",
        tree.hierarchy_headings().join(", ")
    ));
    out.push_str(&format!(
        "Features at the most specific level: {}\n",
        tree.num_leaves()
    ));
    out.push_str(&format!("Samples ({}):\n", tree.num_samples()));
    for sample in tree.sample_names() {
        let total = tree.sample_total(sample).unwrap_or(0.0);
        out.push_str(&format!("  {sample}\t{total} sequences\n"));
    }

    if let Some(path) = &args.metadata {
        let (mut metadata, warnings) = core(Metadata::read(&read_text(path)?, &tree))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        for warning in warnings {
            eprintln!("warning: {warning}");
        }
        apply_sample_filter(&mut metadata, &args.sample_filter)?;
        if !metadata.selection().is_empty() {
            out.push_str(&format!(
                "Sample filter: {} ({} of {} samples kept)\n",
                metadata.selection().describe(),
                metadata.num_selected(),
                metadata.samples().len()
            ));
        }
        out.push_str(&format!("Metadata fields ({}):\n", metadata.fields().len()));
        for field in metadata.fields() {
            let groups = core(metadata.groups(field))?;
            let sizes: Vec<String> = groups
                .names()
                .map(|g| format!("{g} ({})", groups.samples(g).map_or(0, <[String]>::len)))
                .collect();
            let shown = if sizes.len() > 12 {
                format!("{} distinct values", sizes.len())
            } else {
                sizes.join(", ")
            };
            out.push_str(&format!("  {field}: {shown}\n"));
        }
    }
    write_output(None, &out)
}

fn sample_count_filter(text: &str, option: &str) -> CliResult<SampleCountFilter> {
    let (kind, values) = parse_count_filter(text).map_err(|e| format!("{option}: {e}"))?;
    match kind.as_str() {
        "maximum" => Ok(SampleCountFilter::Maximum(values[0])),
        "minimum" => Ok(SampleCountFilter::Minimum(values[0])),
        "independent" => Ok(SampleCountFilter::Independent(values[0], values[1])),
        other => Err(format!(
            "{option}: unknown filter '{other}' (use maximum, minimum or independent)"
        )),
    }
}

fn group_count_filter(text: &str, option: &str) -> CliResult<GroupCountFilter> {
    let (kind, values) = parse_count_filter(text).map_err(|e| format!("{option}: {e}"))?;
    match kind.as_str() {
        "maximum" => Ok(GroupCountFilter::Maximum(values[0])),
        "minimum" => Ok(GroupCountFilter::Minimum(values[0])),
        "independent-minimum" => Ok(GroupCountFilter::IndependentMinimum(values[0], values[1])),
        "independent-maximum" => Ok(GroupCountFilter::IndependentMaximum(values[0], values[1])),
        other => Err(format!(
            "{option}: unknown filter '{other}' (use maximum, minimum, independent-minimum or independent-maximum)"
        )),
    }
}

fn two_samples(args: TwoSamplesArgs) -> CliResult {
    check_coverage(args.coverage)?;
    let [effect_size1, effect_size2] =
        effect_size_filters(&args.effect_size_filters, parse_sample_effect_size)?;
    let filter = SampleFilter {
        selected_features: None,
        significance: args.significance,
        sequences: args
            .sequence_filter
            .as_deref()
            .map(|t| sample_count_filter(t, "--sequence-filter"))
            .transpose()?,
        parent_sequences: args
            .parent_sequence_filter
            .as_deref()
            .map(|t| sample_count_filter(t, "--parent-sequence-filter"))
            .transpose()?,
        effect_size1,
        effect_size2,
        operator: args.effect_size_operator.into(),
    };

    let tree = load_profile(&args.profile.profile, args.profile.profile_format)?;
    let (parent_level, profile_level) = levels(&tree, &args.profile);
    let profile = core(tree.sample_profile(
        &args.sample1,
        &args.sample2,
        parent_level,
        profile_level,
        args.profile.unclassified.into(),
    ))?;

    let analysis = SampleAnalysis {
        test: args.test.into(),
        test_type: args.test_type.into(),
        ci_method: args.ci.into(),
        coverage: args.coverage,
        correction: args.correction.into(),
    };
    if !analysis.test.has_one_sided() && matches!(args.test_type, TestTypeArg::OneSided) {
        return Err(format!(
            "the {} has no one-sided p-value",
            analysis.test.name()
        ));
    }
    let settings = settings(&args.resampling);
    let mut rng = rng_from_seed(args.resampling.seed);
    let task = Task::start("Testing features");
    let results = run_sample_analysis(
        &profile,
        analysis,
        &settings,
        &mut rng,
        &mut testing_features(&task),
    )
    .expect("analysis is never cancelled");
    drop(task);
    report_correction(&results.correction);

    let rows = results.filter(&filter, &settings);
    if let Some(path) = &args.plot.plot {
        use stamp_plot::{composition, histogram, sample_plots, scatter, volcano};
        let plot = &args.plot;
        let kind = plot.plot_type.unwrap_or(PlotTypeArg::ExtendedErrorBar);
        let size = |default: f64| plot.plot_height.unwrap_or(default);
        let figure = match kind {
            PlotTypeArg::ExtendedErrorBar => {
                let data = extended_error_bar::Data::from_sample_results(
                    &profile,
                    &results,
                    rows.iter().copied(),
                );
                extended_error_bar::plot(&data, &error_bar_options(plot))
            }
            PlotTypeArg::Bar => sample_plots::stat_bar(
                &profile,
                &results,
                rows.iter().copied(),
                &sample_plots::StatBarOptions {
                    width: plot.plot_width,
                    row_height: plot.plot_row_height,
                    ..Default::default()
                },
            ),
            PlotTypeArg::ProfileBar => sample_plots::profile_bar(
                &profile,
                PValueKind::of(results.correction.method),
                rows.iter().copied(),
                &sample_plots::ProfileBarOptions {
                    height: size(6.0),
                    ..Default::default()
                },
            ),
            PlotTypeArg::Scatter => scatter::plot(
                &scatter::Data::from_sample_profile(&profile),
                &scatter::Options {
                    width: plot.plot_width,
                    height: size(7.0),
                    ..Default::default()
                },
            ),
            PlotTypeArg::SequenceHistogram => histogram::sequence_histogram(
                &profile,
                &histogram::SequenceOptions {
                    width: plot.plot_width,
                    height: size(7.0),
                    ..Default::default()
                },
            ),
            PlotTypeArg::PValueHistogram => p_value_histogram_figure(
                results
                    .rows
                    .iter()
                    .map(|r| (r.p_value, r.p_value_corrected)),
                results.correction.method,
                plot,
            ),
            PlotTypeArg::MultipleComparison => sample_plots::multiple_comparison(
                &results,
                &sample_plots::MultCompOptions {
                    width: plot.plot_width,
                    height: size(3.5),
                    ..Default::default()
                },
            ),
            PlotTypeArg::Rarefaction => {
                let names = profile.profile.sample_names.clone();
                rarefaction_figure(
                    &tree,
                    &names,
                    profile_level,
                    args.profile.unclassified.into(),
                    vec![0, 1],
                    names.clone(),
                    plot,
                )?
            }
            PlotTypeArg::Volcano => volcano::plot(
                &volcano::Data::from_sample_results(&profile, &results),
                &volcano::Options {
                    width: plot.plot_width,
                    height: size(6.0),
                    corrected: !plot.plot_uncorrected_p_values,
                    // The threshold the table is filtered at, or 0.05.
                    significance: Some(args.significance.unwrap_or(0.05)),
                    y_scale: plot.volcano_y_scale.scale(),
                    label_top: plot.volcano_label_top,
                    ..Default::default()
                },
            ),
            PlotTypeArg::Composition => composition::plot(
                &composition::Data::from_profile(
                    &profile.profile,
                    vec![0, 1],
                    profile.profile.sample_names.clone(),
                ),
                &composition::Options {
                    width: plot.plot_width,
                    height: size(5.0),
                    ..Default::default()
                },
            ),
            kind @ (PlotTypeArg::SharedFeatures | PlotTypeArg::RankAbundance) => proportion_figure(
                kind,
                &composition::Data::from_profile(
                    &profile.profile,
                    vec![0, 1],
                    profile.profile.sample_names.clone(),
                ),
                &profile.profile,
                plot,
            )?,
            other => return Err(unavailable(other, "two samples")),
        };
        write_figure(path, &figure, plot)?;
    }
    let table = sample_table(&profile, &results, rows);
    write_table(args.profile.output.as_deref(), &table)
}

fn two_groups(args: TwoGroupsArgs) -> CliResult {
    check_coverage(args.coverage)?;
    let [effect_size1, effect_size2] =
        effect_size_filters(&args.effect_size_filters, parse_group_effect_size)?;
    let filter = GroupFilter {
        selected_features: None,
        significance: args.significance,
        sequences: args
            .sequence_filter
            .as_deref()
            .map(|t| group_count_filter(t, "--sequence-filter"))
            .transpose()?,
        parent_sequences: args
            .parent_sequence_filter
            .as_deref()
            .map(|t| group_count_filter(t, "--parent-sequence-filter"))
            .transpose()?,
        effect_size1,
        effect_size2,
        operator: args.effect_size_operator.into(),
    };

    let tree = load_profile(&args.profile.profile, args.profile.profile_format)?;
    let metadata = load_metadata(
        &tree,
        &args.metadata.metadata,
        &args.metadata.excluded_samples,
        &args.metadata.sample_filter,
    )?;
    let test: stamp_core::stats::two_group::GroupTest = args.test.into();
    if !args.adjust_for.is_empty() && !test.can_be_adjusted() {
        return Err(cannot_adjust(
            test.name(),
            "t-test, fisher-presence or mann-whitney",
        ));
    }
    let compared: Vec<String> = std::iter::once(args.group1.clone())
        .chain(args.group2.clone())
        .collect();
    let scope = match &args.group2 {
        Some(_) => Scope::Groups {
            field: &args.metadata.field,
            names: &compared,
        },
        // Against all other samples, every sample takes part.
        None => Scope::Every,
    };
    let (metadata, left_out) =
        adjusted_metadata(metadata, &args.adjust_for, &args.metadata.field, scope)?;
    let mut groups = groups_of(&metadata, &args.metadata.field)?;
    match (test.is_paired(), &args.pair_field) {
        (true, Some(field)) => {
            let second = args
                .group2
                .as_deref()
                .ok_or("a paired test needs two named groups: give --group2")?;
            let pairing = core(metadata.paired_groups(&groups, &args.group1, second, field))
                .map_err(|e| with_group_names(e, &groups))?;
            eprintln!("Paired by {field}: {}.", pairing.summary());
            groups = pairing.groups;
        }
        (true, None) => {
            return Err(
                "a paired test needs --pair-field, the metadata field that says \
                which samples form a pair"
                    .to_string(),
            )
        }
        (false, Some(_)) => {
            return Err(
                "--pair-field is for the paired tests (--test paired-t, wilcoxon or mcnemar)"
                    .to_string(),
            )
        }
        (false, None) => {}
    }
    let transform: stamp_core::stats::results::Transform = args.transform.into();
    if transform != stamp_core::stats::results::Transform::None && !transform.applies_to(test) {
        return Err(if test.is_presence() {
            "a test of presence or absence works on counts and cannot be combined with \
             --transform"
                .to_string()
        } else {
            "White's test works on counts and cannot be combined with --transform".to_string()
        });
    }
    let (parent_level, profile_level) = levels(&tree, &args.profile);
    let group2 = match args.group2.as_deref() {
        Some(name) => SecondGroup::Named(name),
        None => SecondGroup::AllOtherSamples,
    };
    let profile = core(tree.group_profile(
        &groups,
        &args.group1,
        group2,
        parent_level,
        profile_level,
        args.profile.unclassified.into(),
    ))
    .map_err(|e| with_group_names(e, &groups))?;
    if profile.samples_in_group1().is_empty() || profile.samples_in_group2().is_empty() {
        return Err("both groups need at least one sample".to_string());
    }
    let mut profile = profile;
    profile.covariates = covariates(&metadata, &args.adjust_for, &profile.profile, left_out)?;

    let analysis = GroupAnalysis {
        test,
        test_type: args.test_type.into(),
        coverage: args.coverage,
        correction: args.correction.into(),
        transform,
    };
    let settings = settings(&args.resampling);
    let mut rng = rng_from_seed(args.resampling.seed);
    let task = Task::start("Testing features");
    let results = run_group_analysis(
        &profile,
        analysis,
        &settings,
        &mut rng,
        &mut testing_features(&task),
    )
    .expect("analysis is never cancelled");
    drop(task);
    report_adjustment(
        results.adjustment.as_ref(),
        &results.test_name(),
        results.analysis.test.name(),
    );
    report_correction(&results.correction);

    let rows = results.filter(&profile, &filter, &settings);
    if let Some(path) = &args.plot.plot {
        use stamp_plot::{composition, feature_plots, heatmap, scatter, volcano};
        let plot = &args.plot;
        let kind = plot
            .plot_type
            .unwrap_or(PlotTypeArg::ExtendedErrorBar)
            .with_columns(&args.heatmap);
        if args.boxes.box_pairs && kind == PlotTypeArg::AlphaDiversity && !test.is_paired() {
            return Err(
                "--box-pairs joins the pairs of a paired test: use --test paired-t or \
                 wilcoxon and --pair-field"
                    .to_string(),
            );
        }
        let size = |default: f64| plot.plot_height.unwrap_or(default);
        // The bar and box plots show features with their p-values.
        let ranked: Vec<String> = rows.iter().map(|r| r.feature.clone()).collect();
        let feature_data = |name: &str| -> CliResult<feature_plots::FeatureData> {
            let mut data = feature_plots::FeatureData::from_group_profile(
                &profile,
                name,
                feature_plots::Field::Proportion,
            )
            .ok_or_else(|| format!("unknown feature '{name}'"))?;
            data.p_value = results.rows.iter().find(|r| r.feature == name).map(|r| {
                let p = if plot.plot_uncorrected_p_values {
                    r.p_value
                } else {
                    r.p_value_corrected
                };
                stamp_core::stats::results::format_p_value(p, -15)
            });
            data.p_value_kind = Some(PValueKind::shown(
                results.correction.method,
                !plot.plot_uncorrected_p_values,
            ));
            // A paired test's profile holds the samples pair by pair.
            data.paired = test.is_paired();
            Ok(data)
        };
        let group_samples = [
            profile.samples_in_group1().to_vec(),
            profile.samples_in_group2().to_vec(),
        ];
        let two_group_names = [profile.group_name1.clone(), profile.group_name2.clone()];
        let figure = match kind {
            PlotTypeArg::ExtendedErrorBar => {
                let data = extended_error_bar::Data::from_group_results(
                    &profile,
                    &results,
                    rows.iter().copied(),
                );
                extended_error_bar::plot(&data, &error_bar_options(plot))
            }
            PlotTypeArg::Bar => feature_plots::bar_plot(
                &feature_data(&bar_feature(plot, &ranked)?)?,
                &feature_plots::BarOptions {
                    show_group_sizes: plot.group_sizes(false),
                    height: size(6.0),
                    log_scale: args.boxes.bar_log,
                    labels: args.boxes.bar_labels.into(),
                    bar_width_percent: args.boxes.bar_width,
                    group_order: args.boxes.bar_group_order.into(),
                    ..Default::default()
                },
            ),
            PlotTypeArg::Box => {
                let names = box_features(plot, &args.boxes, &ranked)?;
                let data = names
                    .iter()
                    .map(|name| feature_data(name))
                    .collect::<CliResult<Vec<_>>>()?;
                box_figure(
                    &data,
                    &two_group_names,
                    &group_samples,
                    &metadata,
                    plot,
                    &args.boxes,
                )?
            }
            PlotTypeArg::PrevalenceAbundance => {
                let first = profile.samples_in_group1().len();
                let sample_groups: Vec<usize> = (0..profile.profile.sample_names.len())
                    .map(|i| usize::from(i >= first))
                    .collect();
                prevalence_figure(
                    &profile.profile,
                    &sample_groups,
                    &two_group_names,
                    &ranked,
                    plot,
                    &args.prevalence,
                )?
            }
            PlotTypeArg::Scatter => scatter::plot(
                &scatter::Data::from_group_profile(&profile, scatter::Spread::Percentiles2And98),
                &scatter::Options {
                    show_group_sizes: plot.group_sizes(false),
                    width: plot.plot_width,
                    height: size(7.0),
                    ..Default::default()
                },
            ),
            PlotTypeArg::Map => {
                let first = profile.samples_in_group1().len();
                let sample_groups: Vec<usize> = (0..profile.profile.sample_names.len())
                    .map(|i| usize::from(i >= first))
                    .collect();
                map_figure(
                    &profile.profile,
                    &sample_groups,
                    two_group_names.to_vec(),
                    &metadata,
                    Some(&args.metadata.field),
                    plot,
                    &args.ordination,
                    &args.map,
                )?
            }
            PlotTypeArg::Heatmap => {
                let names: Vec<String> = rows.iter().map(|r| r.feature.clone()).collect();
                heatmap::plot(
                    &heatmap::Data::from_group_profile(&profile, Some(&names)),
                    &heatmap_options(plot, &args.heatmap, size(7.0))?,
                )
            }
            PlotTypeArg::GroupHeatmap => {
                let names: Vec<String> = rows.iter().map(|r| r.feature.clone()).collect();
                let first = profile.samples_in_group1().len();
                let sample_groups: Vec<usize> = (0..profile.profile.sample_names.len())
                    .map(|i| usize::from(i >= first))
                    .collect();
                group_heatmap_figure(
                    &profile.profile,
                    &sample_groups,
                    &[profile.group_name1.clone(), profile.group_name2.clone()],
                    &names,
                    &metadata,
                    plot,
                    &args.heatmap,
                )?
            }
            PlotTypeArg::Rarefaction => {
                let first = profile.samples_in_group1().len();
                let samples = &profile.profile.sample_names;
                rarefaction_figure(
                    &tree,
                    samples,
                    profile_level,
                    args.profile.unclassified.into(),
                    (0..samples.len())
                        .map(|i| usize::from(i >= first))
                        .collect(),
                    vec![profile.group_name1.clone(), profile.group_name2.clone()],
                    plot,
                )?
            }
            PlotTypeArg::PValueHistogram => p_value_histogram_figure(
                results
                    .rows
                    .iter()
                    .map(|r| (r.p_value, r.p_value_corrected)),
                results.correction.method,
                plot,
            ),
            PlotTypeArg::Volcano => volcano::plot(
                &volcano::Data::from_group_results(&profile, &results),
                &volcano::Options {
                    show_group_sizes: plot.group_sizes(false),
                    width: plot.plot_width,
                    height: size(6.0),
                    corrected: !plot.plot_uncorrected_p_values,
                    // The threshold the table is filtered at, or 0.05.
                    significance: Some(args.significance.unwrap_or(0.05)),
                    y_scale: plot.volcano_y_scale.scale(),
                    label_top: plot.volcano_label_top,
                    ..Default::default()
                },
            ),
            PlotTypeArg::Composition => {
                let first = profile.samples_in_group1().len();
                let samples = profile.profile.sample_names.len();
                composition::plot(
                    &composition::Data::from_profile(
                        &profile.profile,
                        (0..samples).map(|i| usize::from(i >= first)).collect(),
                        vec![profile.group_name1.clone(), profile.group_name2.clone()],
                    ),
                    &composition::Options {
                        show_group_sizes: plot.group_sizes(false),
                        width: plot.plot_width,
                        height: size(5.0),
                        group_order: plot.composition_group_order.into(),
                        ..Default::default()
                    },
                )
            }
            PlotTypeArg::SharedFeatures | PlotTypeArg::RankAbundance | PlotTypeArg::Ancom => {
                let first = profile.samples_in_group1().len();
                let sample_groups: Vec<usize> = (0..profile.profile.sample_names.len())
                    .map(|i| usize::from(i >= first))
                    .collect();
                let names = vec![profile.group_name1.clone(), profile.group_name2.clone()];
                if kind == PlotTypeArg::Ancom {
                    let result = run_ancom(
                        &profile.profile,
                        &sample_groups,
                        stamp_core::stats::multi_group::MultiGroupTest::Anova,
                        0.05,
                        stamp_core::stats::ancom::Detection::default(),
                        stamp_core::stats::ancom::DEFAULT_MIN_PREVALENCE,
                    )?;
                    ancom_figure(&profile.profile, &result, &names, plot)
                } else {
                    proportion_figure(
                        kind,
                        &composition::Data::from_profile(&profile.profile, sample_groups, names),
                        &profile.profile,
                        plot,
                    )?
                }
            }
            PlotTypeArg::AlphaDiversity
            | PlotTypeArg::Ordination
            | PlotTypeArg::DistanceBox
            | PlotTypeArg::Dendrogram
            | PlotTypeArg::DistanceHeatmap => {
                let first = profile.samples_in_group1().len();
                let samples = &profile.profile.sample_names;
                community_figure(
                    kind,
                    &profile.covariates,
                    // Paired: sample i of each group is of pair i.
                    test.is_paired().then(|| {
                        (0..samples.len())
                            .map(|i| if i < first { i } else { i - first })
                            .collect()
                    }),
                    args.boxes.box_pairs,
                    None,
                    &tree,
                    samples,
                    profile_level,
                    args.profile.unclassified.into(),
                    (0..samples.len())
                        .map(|i| usize::from(i >= first))
                        .collect(),
                    vec![profile.group_name1.clone(), profile.group_name2.clone()],
                    plot,
                    args.resampling.seed,
                    &args.ordination,
                    (&metadata, &args.metadata.field),
                    ordination_styling(
                        &args.ordination,
                        &metadata,
                        &profile.profile,
                        &args.metadata.field,
                    )?,
                )?
            }
            other => return Err(unavailable(other, "two groups")),
        };
        write_figure(path, &figure, plot)?;
    }
    write_streamed(args.profile.output.as_deref(), |out, progress| {
        write_group_table(out, &profile, &results, &rows, progress)
    })
}

fn with_group_names(error: String, groups: &Groups) -> String {
    if error.starts_with("Unknown group") {
        format!(
            "{error} Groups of '{}': {}.",
            groups.field,
            groups.names().collect::<Vec<_>>().join(", ")
        )
    } else {
        error
    }
}

/// Profile of the requested groups, or of every group with samples.
fn multi_group_profile(
    tree: &ProfileTree,
    profile_args: &ProfileArgs,
    metadata_args: &MetadataArgs,
    requested: &[String],
    pair_field: Option<&str>,
) -> CliResult<MultiGroupProfile> {
    multi_group_profile_and_metadata(
        tree,
        profile_args,
        metadata_args,
        requested,
        pair_field,
        &[],
    )
    .map(|(p, _)| p)
}

/// As [`multi_group_profile`], with the metadata it was made from. With
/// `pair_field`, only the subjects that field names once in every group are
/// kept, and each group lists its samples subject by subject. With
/// `adjust_for`, samples with no value for one of those fields are left out
/// and the profile carries them as covariates.
fn multi_group_profile_and_metadata(
    tree: &ProfileTree,
    profile_args: &ProfileArgs,
    metadata_args: &MetadataArgs,
    requested: &[String],
    pair_field: Option<&str>,
    adjust_for: &[String],
) -> CliResult<(MultiGroupProfile, Metadata)> {
    // A group named twice would be compared with itself (a matched
    // design would match each sample with itself).
    for (i, group) in requested.iter().enumerate() {
        if requested[..i].contains(group) {
            return Err(format!("'{group}' is given twice in --group"));
        }
    }
    let metadata = load_metadata(
        tree,
        &metadata_args.metadata,
        &metadata_args.excluded_samples,
        &metadata_args.sample_filter,
    )?;
    // Every group with samples, unless some are named.
    let scope = if requested.is_empty() {
        Scope::Every
    } else {
        Scope::Groups {
            field: &metadata_args.field,
            names: requested,
        }
    };
    let (metadata, left_out) =
        adjusted_metadata(metadata, adjust_for, &metadata_args.field, scope)?;
    let mut groups = groups_of(&metadata, &metadata_args.field)?;
    let (parent_level, profile_level) = levels(tree, profile_args);
    if let Some(field) = pair_field {
        let names: Vec<String> = if requested.is_empty() {
            groups
                .names()
                .filter(|g| groups.samples(g).is_some_and(|s| !s.is_empty()))
                .map(str::to_string)
                .collect()
        } else {
            requested.to_vec()
        };
        let matching = core(metadata.matched_groups(&groups, &names, field))
            .map_err(|e| with_group_names(e, &groups))?;
        if matching.pairs < 2 {
            return Err(format!(
                "fewer than two values of '{field}' have one sample in each of the {} groups",
                names.len()
            ));
        }
        eprintln!(
            "Matched by {field}: {}.",
            matching.matched_summary(names.len())
        );
        groups = matching.groups;
    }
    let active: Vec<&str> = if requested.is_empty() {
        groups
            .names()
            .filter(|g| groups.samples(g).is_some_and(|s| !s.is_empty()))
            .collect()
    } else {
        requested.iter().map(String::as_str).collect()
    };
    if active.len() < 2 {
        return Err("at least two groups are needed".to_string());
    }
    let profile = core(tree.multi_group_profile(
        &groups,
        Some(&active),
        parent_level,
        profile_level,
        profile_args.unclassified.into(),
    ))
    .map_err(|e| with_group_names(e, &groups))?;
    let mut profile = profile;
    profile.covariates = covariates(&metadata, adjust_for, &profile.profile, left_out)?;
    Ok((profile, metadata))
}

/// The error for a test that cannot be adjusted for covariates.
fn cannot_adjust(test: &str, adjustable: &str) -> String {
    format!(
        "the {test} cannot be adjusted for other fields; --adjust-for works with --test \
         {adjustable}"
    )
}

/// The metadata of an analysis adjusted for `fields`, with the samples that
/// have no value for one of them switched off, and how many of the samples
/// of the analysis (`scope`) those are. `own` is the field the samples are
/// grouped or correlated by.
fn adjusted_metadata(
    metadata: Metadata,
    fields: &[String],
    own: &str,
    scope: Scope<'_>,
) -> CliResult<(Metadata, usize)> {
    if fields.is_empty() {
        return Ok((metadata, 0));
    }
    for (i, field) in fields.iter().enumerate() {
        if field == own {
            return Err(format!(
                "'{field}' is the field being analysed and cannot also be adjusted for"
            ));
        }
        if fields[..i].contains(field) {
            return Err(format!("'{field}' is given twice in --adjust-for"));
        }
        if !metadata.fields().iter().any(|f| f == field) {
            return Err(format!(
                "unknown metadata field '{field}' in --adjust-for. Fields in the metadata \
                 file: {}.",
                metadata.fields().join(", ")
            ));
        }
    }
    let (adjusted, left_out) = metadata.leave_out_missing(fields);
    let left_out = metadata.count_in(&left_out, scope);
    if left_out > 0 {
        eprintln!(
            "{left_out} of the samples have no value for a field of --adjust-for and are left \
             out."
        );
    }
    Ok((adjusted, left_out))
}

/// The covariates of a profile adjusted for `fields`.
fn covariates(
    metadata: &Metadata,
    fields: &[String],
    profile: &stamp_core::Profile,
    left_out: usize,
) -> CliResult<stamp_core::stats::adjusted::Covariates> {
    use stamp_core::stats::adjusted::Covariates;
    if fields.is_empty() {
        return Ok(Covariates::none());
    }
    Ok(core(Covariates::from_metadata(
        metadata,
        fields,
        &profile.sample_names,
    ))?
    .with_left_out(left_out))
}

/// Say how an adjusted analysis was carried out.
/// Say which test an adjusted analysis ran: the adjusted method takes the
/// place of the test chosen with --test or --method.
fn report_adjustment(
    adjustment: Option<&stamp_core::stats::adjusted::Adjustment>,
    name: &str,
    chosen: &str,
) {
    if adjustment.is_some() {
        eprintln!("Test: {name}; it replaces the {chosen}.");
    }
}

fn multi_groups(args: MultiGroupsArgs) -> CliResult {
    let tree = load_profile(&args.profile.profile, args.profile.profile_format)?;
    let test: stamp_core::stats::multi_group::MultiGroupTest = args.test.into();
    match (test.is_matched(), &args.pair_field) {
        (true, None) => {
            return Err(
                "the Friedman test needs --pair-field, the metadata field that says \
                which samples came from the same subject"
                    .to_string(),
            )
        }
        (false, Some(_)) => {
            return Err("--pair-field is for the Friedman test (--test friedman)".to_string())
        }
        _ => {}
    }
    if !args.adjust_for.is_empty() && !test.can_be_adjusted() {
        return Err(cannot_adjust(
            test.name(),
            "anova, chi-square-presence or kruskal-wallis",
        ));
    }
    if test.is_presence()
        && stamp_core::stats::results::Transform::from(args.transform)
            != stamp_core::stats::results::Transform::None
    {
        return Err(format!(
            "{} asks only whether each feature is present, which a transform would hide: \
             leave out --transform",
            test.name()
        ));
    }
    if args.boxes.box_pairs && args.plot.plot_type == Some(PlotTypeArg::AlphaDiversity) {
        return Err(
            "--box-pairs joins the pairs of a paired test: use two-groups with --test \
             paired-t or wilcoxon and --pair-field"
                .to_string(),
        );
    }
    let (profile, metadata) = multi_group_profile_and_metadata(
        &tree,
        &args.profile,
        &args.metadata,
        &args.groups,
        args.pair_field.as_deref(),
        &args.adjust_for,
    )?;

    let analysis = MultiGroupAnalysis {
        test: args.test.into(),
        correction: args.correction.into(),
        transform: args.transform.into(),
    };
    let mut rng = rng_from_seed(args.seed);
    let task = Task::start("Testing features");
    let results =
        run_multi_group_analysis(&profile, analysis, &mut rng, &mut testing_features(&task))
            .expect("analysis is never cancelled");
    drop(task);
    report_adjustment(
        results.adjustment.as_ref(),
        &results.test_name(),
        results.analysis.test.name(),
    );
    report_correction(&results.correction);
    // Equal spread matters to the tests of abundance in independent groups.
    let spread = results.spread();
    if !test.is_presence() && !test.is_matched() {
        eprintln!("{}", spread.describe());
    }
    if spread.is_unequal() && test == stamp_core::stats::multi_group::MultiGroupTest::Anova {
        eprintln!(
            "note: ANOVA assumes the groups are equally spread out; consider --test welch-anova \
             (and the games-howell post-hoc test)"
        );
    }

    let filter = MultiGroupFilter {
        selected_features: None,
        significance: args.significance,
        min_effect_size: args.min_effect_size,
    };
    let rows = results.filter(&filter);
    if let Some(path) = &args.plot.plot {
        use stamp_plot::{composition, feature_plots, heatmap, volcano};
        let plot = &args.plot;
        let size = |default: f64| plot.plot_height.unwrap_or(default);
        let ranked: Vec<String> = rows.iter().map(|r| r.feature.clone()).collect();
        let feature_data = |name: &str| -> CliResult<feature_plots::FeatureData> {
            let mut data = feature_plots::FeatureData::from_multi_group_profile(
                &profile,
                name,
                feature_plots::Field::Proportion,
            )
            .ok_or_else(|| format!("unknown feature '{name}'"))?;
            data.p_value = results.rows.iter().find(|r| r.feature == name).map(|r| {
                let p = if plot.plot_uncorrected_p_values {
                    r.p_value
                } else {
                    r.p_value_corrected
                };
                stamp_core::stats::results::format_p_value(p, -15)
            });
            data.p_value_kind = Some(PValueKind::shown(
                results.correction.method,
                !plot.plot_uncorrected_p_values,
            ));
            Ok(data)
        };
        let group_samples: Vec<Vec<String>> = profile
            .samples_in_groups()
            .iter()
            .map(|members| members.to_vec())
            .collect();
        let kind = plot
            .plot_type
            .unwrap_or(PlotTypeArg::Heatmap)
            .with_columns(&args.heatmap);
        let figure = match kind {
            PlotTypeArg::Heatmap => {
                let names: Vec<String> = rows.iter().map(|r| r.feature.clone()).collect();
                heatmap::plot(
                    &heatmap::Data::from_multi_group_profile(&profile, Some(&names)),
                    &heatmap_options(plot, &args.heatmap, size(7.0))?,
                )
            }
            PlotTypeArg::GroupHeatmap => {
                let names: Vec<String> = rows.iter().map(|r| r.feature.clone()).collect();
                let sample_groups: Vec<usize> = profile
                    .samples_in_groups()
                    .iter()
                    .enumerate()
                    .flat_map(|(group, members)| std::iter::repeat_n(group, members.len()))
                    .collect();
                group_heatmap_figure(
                    &profile.profile,
                    &sample_groups,
                    &profile.group_names,
                    &names,
                    &metadata,
                    plot,
                    &args.heatmap,
                )?
            }
            PlotTypeArg::Map => {
                let sample_groups: Vec<usize> = profile
                    .samples_in_groups()
                    .iter()
                    .enumerate()
                    .flat_map(|(group, members)| std::iter::repeat_n(group, members.len()))
                    .collect();
                map_figure(
                    &profile.profile,
                    &sample_groups,
                    profile.group_names.clone(),
                    &metadata,
                    Some(&args.metadata.field),
                    plot,
                    &args.ordination,
                    &args.map,
                )?
            }
            PlotTypeArg::Bar => feature_plots::bar_plot(
                &feature_data(&bar_feature(plot, &ranked)?)?,
                &feature_plots::BarOptions {
                    show_group_sizes: plot.group_sizes(false),
                    height: size(6.0),
                    log_scale: args.boxes.bar_log,
                    labels: args.boxes.bar_labels.into(),
                    bar_width_percent: args.boxes.bar_width,
                    group_order: args.boxes.bar_group_order.into(),
                    ..Default::default()
                },
            ),
            PlotTypeArg::Box => {
                let names = box_features(plot, &args.boxes, &ranked)?;
                let data = names
                    .iter()
                    .map(|name| feature_data(name))
                    .collect::<CliResult<Vec<_>>>()?;
                box_figure(
                    &data,
                    &profile.group_names,
                    &group_samples,
                    &metadata,
                    plot,
                    &args.boxes,
                )?
            }
            PlotTypeArg::PrevalenceAbundance => {
                let sample_groups: Vec<usize> = profile
                    .samples_in_groups()
                    .iter()
                    .enumerate()
                    .flat_map(|(group, members)| std::iter::repeat_n(group, members.len()))
                    .collect();
                prevalence_figure(
                    &profile.profile,
                    &sample_groups,
                    &profile.group_names,
                    &ranked,
                    plot,
                    &args.prevalence,
                )?
            }
            PlotTypeArg::Rarefaction => rarefaction_figure(
                &tree,
                &profile.profile.sample_names,
                levels(&tree, &args.profile).1,
                args.profile.unclassified.into(),
                profile
                    .samples_in_groups()
                    .iter()
                    .enumerate()
                    .flat_map(|(group, members)| std::iter::repeat_n(group, members.len()))
                    .collect(),
                profile.group_names.clone(),
                plot,
            )?,
            PlotTypeArg::PValueHistogram => p_value_histogram_figure(
                results
                    .rows
                    .iter()
                    .map(|r| (r.p_value, r.p_value_corrected)),
                results.correction.method,
                plot,
            ),
            PlotTypeArg::Volcano => volcano::plot(
                &volcano::Data::from_multi_group_results(&results),
                &volcano::Options {
                    width: plot.plot_width,
                    height: plot.plot_height.unwrap_or(6.0),
                    corrected: !plot.plot_uncorrected_p_values,
                    // The threshold the table is filtered at, or 0.05.
                    significance: Some(args.significance.unwrap_or(0.05)),
                    y_scale: plot.volcano_y_scale.scale(),
                    label_top: plot.volcano_label_top,
                    ..Default::default()
                },
            ),
            PlotTypeArg::Composition => composition::plot(
                &composition::Data::from_profile(
                    &profile.profile,
                    profile
                        .samples_in_groups()
                        .iter()
                        .enumerate()
                        .flat_map(|(group, members)| std::iter::repeat_n(group, members.len()))
                        .collect(),
                    profile.group_names.clone(),
                ),
                &composition::Options {
                    show_group_sizes: plot.group_sizes(false),
                    width: plot.plot_width,
                    height: plot.plot_height.unwrap_or(5.0),
                    group_order: plot.composition_group_order.into(),
                    ..Default::default()
                },
            ),
            kind @ (PlotTypeArg::SharedFeatures
            | PlotTypeArg::RankAbundance
            | PlotTypeArg::Ancom) => {
                let sample_groups: Vec<usize> = profile
                    .samples_in_groups()
                    .iter()
                    .enumerate()
                    .flat_map(|(group, members)| std::iter::repeat_n(group, members.len()))
                    .collect();
                if kind == PlotTypeArg::Ancom {
                    let result = run_ancom(
                        &profile.profile,
                        &sample_groups,
                        stamp_core::stats::multi_group::MultiGroupTest::Anova,
                        0.05,
                        stamp_core::stats::ancom::Detection::default(),
                        stamp_core::stats::ancom::DEFAULT_MIN_PREVALENCE,
                    )?;
                    ancom_figure(&profile.profile, &result, &profile.group_names, plot)
                } else {
                    proportion_figure(
                        kind,
                        &composition::Data::from_profile(
                            &profile.profile,
                            sample_groups,
                            profile.group_names.clone(),
                        ),
                        &profile.profile,
                        plot,
                    )?
                }
            }
            kind @ (PlotTypeArg::AlphaDiversity
            | PlotTypeArg::Ordination
            | PlotTypeArg::DistanceBox
            | PlotTypeArg::Dendrogram
            | PlotTypeArg::DistanceHeatmap) => community_figure(
                kind,
                &profile.covariates,
                test.is_matched().then(|| matched_subjects(&profile)),
                false,
                None,
                &tree,
                &profile.profile.sample_names,
                levels(&tree, &args.profile).1,
                args.profile.unclassified.into(),
                profile
                    .samples_in_groups()
                    .iter()
                    .enumerate()
                    .flat_map(|(group, members)| std::iter::repeat_n(group, members.len()))
                    .collect(),
                profile.group_names.clone(),
                plot,
                args.seed,
                &args.ordination,
                (&metadata, &args.metadata.field),
                ordination_styling(
                    &args.ordination,
                    &metadata,
                    &profile.profile,
                    &args.metadata.field,
                )?,
            )?,
            other => return Err(unavailable(other, "several groups")),
        };
        warn_of_repeated_colors(profile.group_names.len());
        write_figure(path, &figure, plot)?;
    }
    write_streamed(args.profile.output.as_deref(), |out, progress| {
        write_multi_group_table(out, &profile, &results, &rows, progress)
    })
}

fn post_hoc(args: PostHocArgs) -> CliResult {
    check_coverage(args.coverage)?;
    let tree = load_profile(&args.profile.profile, args.profile.profile_format)?;
    let test: stamp_core::stats::post_hoc::PostHocTest = args.test.into();
    match (test.is_matched(), &args.pair_field) {
        (true, None) => {
            return Err(
                "the Wilcoxon signed-rank post-hoc test needs --pair-field, the metadata \
                field that says which samples came from the same subject"
                    .to_string(),
            )
        }
        (false, Some(_)) => {
            return Err(
                "--pair-field is for the matched post-hoc test (--test wilcoxon)".to_string(),
            )
        }
        _ => {}
    }
    let profile = multi_group_profile(
        &tree,
        &args.profile,
        &args.metadata,
        &args.groups,
        args.pair_field.as_deref(),
    )?;

    let mut combined: Option<Table> = None;
    for feature in &args.features {
        let result = core(run_post_hoc(
            &profile,
            feature,
            args.test.into(),
            args.coverage,
        ))?;
        if let (Some(path), true) = (&args.plot.plot, combined.is_none()) {
            match args.plot.plot_type.unwrap_or(PlotTypeArg::PostHoc) {
                PlotTypeArg::PostHoc => {}
                other => return Err(unavailable(other, "the post-hoc command")),
            }
            if args.features.len() > 1 {
                eprintln!("warning: the plot shows the first feature only ({feature})");
            }
            let figure = stamp_plot::post_hoc::plot(
                &profile,
                feature,
                &result,
                args.coverage,
                false,
                &error_bar_options(&args.plot),
            );
            write_figure(path, &figure, &args.plot)?;
        }
        let table = post_hoc_table(feature, &result, args.coverage);
        match &mut combined {
            Some(all) => all.rows.extend(table.rows),
            None => combined = Some(table),
        }
    }
    write_table(
        args.profile.output.as_deref(),
        &combined.expect("at least one feature is required"),
    )
}

/// Correlate every feature with a numeric metadata field.
fn correlation(args: CorrelationArgs) -> CliResult {
    let tree = load_profile(&args.profile.profile, args.profile.profile_format)?;
    let metadata = load_metadata(
        &tree,
        &args.metadata,
        &args.excluded_samples,
        &args.sample_filter,
    )?;
    let method: stamp_core::stats::correlation::CorrelationMethod = args.method.into();
    if !args.adjust_for.is_empty() && !method.can_be_adjusted() {
        return Err(format!(
            "{} cannot be adjusted for other fields; --adjust-for works with --method pearson",
            method.name()
        ));
    }
    let (metadata, left_out) = adjusted_metadata(
        metadata,
        &args.adjust_for,
        &args.field,
        Scope::Number(&args.field),
    )?;
    let (parent_level, profile_level) = levels(&tree, &args.profile);
    let profile = core(tree.correlation_profile(
        &metadata,
        &args.field,
        parent_level,
        profile_level,
        args.profile.unclassified.into(),
    ))
    .map_err(|e| {
        format!(
            "{e} Fields in the metadata file: {}.",
            metadata.fields().join(", ")
        )
    })?;
    if profile.values.len() < 3 {
        return Err(format!(
            "a correlation needs at least three samples with a number for '{}'; {} found",
            args.field,
            profile.values.len()
        ));
    }
    if profile.without_value > 0 {
        eprintln!(
            "{} of the samples have no number for '{}' and are left out.",
            profile.without_value, args.field
        );
    }
    let mut profile = profile;
    profile.covariates = covariates(&metadata, &args.adjust_for, &profile.profile, left_out)?;

    let analysis = CorrelationAnalysis {
        method: args.method.into(),
        correction: args.correction.into(),
    };
    let mut rng = rng_from_seed(args.seed);
    let task = Task::start("Testing features");
    let results =
        run_correlation_analysis(&profile, analysis, &mut rng, &mut testing_features(&task))
            .expect("analysis is never cancelled");
    drop(task);
    report_adjustment(
        results.adjustment.as_ref(),
        &results.test_name(),
        results.analysis.method.name(),
    );
    report_correction(&results.correction);
    let filter = CorrelationFilter {
        selected_features: None,
        significance: args.significance,
        min_coefficient: args.min_correlation,
    };
    let rows = results.filter(&filter);

    if let Some(path) = &args.plot.plot {
        use stamp_plot::{correlation_plot, volcano};
        let plot = &args.plot;
        let height = plot.plot_height.unwrap_or(6.0);
        // The Mantel and alpha diversity plots correlate as the analysis
        // does.
        let method = analysis.method;
        let settings = plot.community.settings(method);
        if plot.plot_type == Some(PlotTypeArg::Heatmap)
            && args.heatmap.heatmap_columns == crate::args::HeatmapColumnsArg::Groups
        {
            return Err(
                "--heatmap-columns groups needs groups: the correlation command has none"
                    .to_string(),
            );
        }
        let figure = match plot.plot_type.unwrap_or(PlotTypeArg::CorrelationScatter) {
            PlotTypeArg::CorrelationScatter => {
                let ranked: Vec<String> = rows.iter().map(|r| r.feature.clone()).collect();
                let name = bar_feature(plot, &ranked)?;
                let mut data = correlation_plot::Data::from_profile(&profile, &name)
                    .ok_or_else(|| format!("unknown feature '{name}'"))?;
                if let Some(field) = &args.group_field {
                    let groups = groups_of(&metadata, field)?;
                    let names: Vec<String> = groups.names().map(str::to_string).collect();
                    for point in &mut data.points {
                        point.group = names.iter().position(|g| {
                            groups
                                .samples(g)
                                .is_some_and(|members| members.contains(&point.sample))
                        });
                    }
                    data.groups = names;
                }
                data.statistics = results.rows.iter().find(|r| r.feature == name).map(|r| {
                    format!(
                        "{} = {:.3}, {} (n = {})",
                        analysis.method.coefficient_name(),
                        r.coefficient,
                        p_value_text(
                            &stamp_core::stats::results::format_p_value(r.p_value_corrected, -15),
                            Some(PValueKind::of(results.correction.method))
                        ),
                        profile.values.len()
                    )
                });
                correlation_plot::plot(
                    &data,
                    &correlation_plot::Options {
                        show_group_sizes: plot.group_sizes(false),
                        width: plot.plot_width,
                        height,
                        ..Default::default()
                    },
                )
            }
            PlotTypeArg::Volcano => volcano::plot(
                &volcano::Data::from_correlation_results(&results, &profile.field),
                &volcano::Options {
                    width: plot.plot_width,
                    height,
                    corrected: !plot.plot_uncorrected_p_values,
                    // The threshold the table is filtered at, or 0.05.
                    significance: Some(args.significance.unwrap_or(0.05)),
                    y_scale: plot.volcano_y_scale.scale(),
                    label_top: plot.volcano_label_top,
                    ..Default::default()
                },
            ),
            PlotTypeArg::PValueHistogram => p_value_histogram_figure(
                results
                    .rows
                    .iter()
                    .map(|r| (r.p_value, r.p_value_corrected)),
                results.correction.method,
                plot,
            ),
            PlotTypeArg::AlphaDiversity => {
                use stamp_plot::community_plots::{self, Community};
                let samples = &profile.profile.sample_names;
                let community = Community::from_tree(
                    &tree,
                    samples,
                    profile_level,
                    args.profile.unclassified.into(),
                    vec![0; samples.len()],
                    vec![String::new()],
                    settings.normalisation,
                    &mut rng_from_seed(args.seed),
                )?;
                let data = community_plots::alpha_correlation(
                    &community,
                    alpha_metric_of(plot),
                    &profile.field,
                    &profile.values,
                    &profile.covariates,
                    &settings,
                )?;
                if let Some(statistics) = &data.statistics {
                    eprintln!("{} against {}: {statistics}", data.feature, data.field);
                }
                correlation_plot::plot(
                    &data,
                    &correlation_plot::Options {
                        show_group_sizes: plot.group_sizes(false),
                        width: plot.plot_width,
                        height,
                        ..Default::default()
                    },
                )
            }
            PlotTypeArg::Mantel => {
                use stamp_plot::community_plots::{self, Community};
                let samples = &profile.profile.sample_names;
                let results = community_results(
                    &tree,
                    samples,
                    profile_level,
                    args.profile.unclassified.into(),
                    CommunityDesign::Numeric {
                        field: profile.field.clone(),
                        values: profile.values.clone(),
                    },
                    Covariates::none(),
                    settings,
                    args.seed,
                )?;
                let distance = settings.distance;
                let test = results.mantel;
                if let Some(test) = &test {
                    eprintln!(
                        "Mantel test of {} distance against difference in {}: {} = {:.4}, p = {} \
                         ({} permutations)",
                        distance.name(),
                        profile.field,
                        method.coefficient_name(),
                        test.statistic,
                        stamp_core::stats::results::format_p_value(test.p_value, -15),
                        test.permutations
                    );
                }
                let community = Community {
                    samples: samples.clone(),
                    sample_groups: vec![0; samples.len()],
                    groups: vec![String::new()],
                    group_colors: Vec::new(),
                    group_markers: Vec::new(),
                    styling: Default::default(),
                    profile_level: profile_level.to_string(),
                    table: stamp_core::stats::diversity::CommunityTable {
                        abundances: Vec::new(),
                        set_aside: Vec::new(),
                        depth: results.depth,
                    },
                };
                community_plots::draw_mantel(
                    &community,
                    &profile.field,
                    distance,
                    method,
                    &results.distances,
                    &community_plots::differences_of(&profile.values),
                    test.as_ref(),
                    &correlation_plot::Options {
                        show_group_sizes: plot.group_sizes(false),
                        width: plot.plot_width,
                        height,
                        unique_shapes: false,
                        legend: stamp_plot::axes::LegendPosition::None,
                        ..Default::default()
                    },
                )
            }
            kind @ (PlotTypeArg::Ordination
            | PlotTypeArg::Dendrogram
            | PlotTypeArg::DistanceHeatmap) => {
                // Colored by the numeric field unless asked otherwise; the
                // groups of --group-field, if any, give the shapes.
                use stamp_plot::ordination_style::{resolve, ColorSource};
                let samples = &profile.profile.sample_names;
                let (sample_groups, groups) =
                    field_groups(&metadata, args.group_field.as_deref(), samples)?;
                let color = match ColorSource::parse(&args.ordination.color_by)
                    .map_err(|e| format!("--color-by {e}"))?
                {
                    ColorSource::Group => ColorSource::Field(args.field.clone()),
                    other => other,
                };
                let styling = resolve(
                    &color,
                    args.ordination.shape_by.as_deref(),
                    Some(&metadata),
                    Some(&profile.profile),
                    None,
                    args.group_field.as_deref(),
                )?;
                community_figure(
                    kind,
                    &profile.covariates,
                    None,
                    false,
                    Some((&profile.values, method)),
                    &tree,
                    samples,
                    profile_level,
                    args.profile.unclassified.into(),
                    sample_groups,
                    groups,
                    plot,
                    args.seed,
                    &args.ordination,
                    (&metadata, &args.field),
                    styling,
                )?
            }
            kind @ (PlotTypeArg::Composition | PlotTypeArg::RankAbundance) => {
                // One row of samples, in the order of the numeric field.
                use stamp_plot::composition;
                let samples = profile.profile.sample_names.len();
                let mut data = composition::Data::from_profile(
                    &profile.profile,
                    vec![0; samples],
                    vec![format!(
                        "Samples by {}",
                        stamp_plot::axes::field_label(&profile.field)
                    )],
                );
                data.sort_keys = profile.values.iter().map(|v| v.to_string()).collect();
                if kind == PlotTypeArg::Composition {
                    composition::plot(
                        &data,
                        &composition::Options {
                            width: plot.plot_width,
                            height: plot.plot_height.unwrap_or(5.0),
                            sample_order: composition::SampleOrder::MetadataField,
                            ..Default::default()
                        },
                    )
                } else {
                    proportion_figure(kind, &data, &profile.profile, plot)?
                }
            }
            PlotTypeArg::Rarefaction => {
                let samples = &profile.profile.sample_names;
                let (sample_groups, groups) =
                    field_groups(&metadata, args.group_field.as_deref(), samples)?;
                rarefaction_figure(
                    &tree,
                    samples,
                    profile_level,
                    args.profile.unclassified.into(),
                    sample_groups,
                    groups,
                    plot,
                )?
            }
            PlotTypeArg::Heatmap => {
                // The samples in the order of the numeric field (as they
                // are drawn with --heatmap-column-order original), with the
                // groups of --group-field in the color bar.
                use stamp_plot::heatmap;
                let samples = &profile.profile.sample_names;
                let (sample_groups, groups) =
                    field_groups(&metadata, args.group_field.as_deref(), samples)?;
                let names: Vec<String> = rows.iter().map(|r| r.feature.clone()).collect();
                let mut data = heatmap::Data::from_profile(
                    &profile.profile,
                    sample_groups,
                    groups,
                    Some(&names),
                    false,
                );
                let mut order: Vec<usize> = (0..profile.values.len()).collect();
                order.sort_by(|&a, &b| profile.values[a].total_cmp(&profile.values[b]));
                data.samples = order.iter().map(|&i| data.samples[i].clone()).collect();
                data.sample_groups = order.iter().map(|&i| data.sample_groups[i]).collect();
                for row in &mut data.values {
                    *row = order.iter().map(|&i| row[i]).collect();
                }
                heatmap::plot(
                    &data,
                    &heatmap_options(plot, &args.heatmap, plot.plot_height.unwrap_or(7.0))?,
                )
            }
            PlotTypeArg::Map => {
                let samples = &profile.profile.sample_names;
                let (sample_groups, groups) =
                    field_groups(&metadata, args.group_field.as_deref(), samples)?;
                map_figure(
                    &profile.profile,
                    &sample_groups,
                    groups,
                    &metadata,
                    args.group_field.as_deref(),
                    plot,
                    &args.ordination,
                    &args.map,
                )?
            }
            other => return Err(unavailable(other, "a correlation")),
        };
        write_figure(path, &figure, plot)?;
    }
    write_streamed(args.profile.output.as_deref(), |out, progress| {
        write_correlation_table(out, &profile, &results, &rows, progress)
    })
}

/// Options of the heatmap of samples from the command line.
/// The one feature of a bar or correlation scatter plot: the one named, or
/// the most significant of `ranked` (features in order of significance).
fn bar_feature(plot: &PlotArgs, ranked: &[String]) -> CliResult<String> {
    match plot.plot_feature.as_slice() {
        [] => ranked.first().cloned().ok_or_else(|| {
            "no feature passes the filters; name one with --plot-feature".to_string()
        }),
        [one] => Ok(one.clone()),
        _ => Err("this plot shows one feature; give --plot-feature once \
             (several are for the box plot)"
            .to_string()),
    }
}

/// The features of a box plot: those named, or the `--box-top` most
/// significant of `ranked`.
fn box_features(plot: &PlotArgs, boxes: &BoxArgs, ranked: &[String]) -> CliResult<Vec<String>> {
    if !plot.plot_feature.is_empty() {
        return Ok(plot.plot_feature.clone());
    }
    if boxes.box_top == 0 {
        return Err("--box-top must be at least 1".to_string());
    }
    if ranked.is_empty() {
        return Err("no feature passes the filters; name one with --plot-feature".to_string());
    }
    Ok(ranked.iter().take(boxes.box_top).cloned().collect())
}

/// The box plot of some features in groups whose samples are
/// `group_samples` (in the order of `group_names`).
fn box_figure(
    data: &[stamp_plot::feature_plots::FeatureData],
    group_names: &[String],
    group_samples: &[Vec<String>],
    metadata: &Metadata,
    plot: &PlotArgs,
    args: &BoxArgs,
) -> CliResult<stamp_plot::Figure> {
    use stamp_plot::feature_plots::{BoxLayout, BoxOptions, GroupOrder};
    if args.box_pairs && !data.iter().all(|d| d.paired) {
        return Err(
            "--box-pairs joins the pairs of a paired test: use two-groups with --test \
             paired-t or wilcoxon and --pair-field"
                .to_string(),
        );
    }
    let group_order = match (args.box_group_order, &args.box_order_field) {
        (Some(GroupOrderArg::Field), None) => {
            return Err(
                "--box-group-order field needs --box-order-field, the field that orders the \
                 groups"
                    .to_string(),
            )
        }
        (Some(GroupOrderArg::Given), _) => GroupOrder::AsGiven,
        (Some(GroupOrderArg::Alphabetical), _) => GroupOrder::Alphabetical,
        (Some(GroupOrderArg::Median), _) => GroupOrder::Median,
        (Some(GroupOrderArg::Field), Some(_)) | (None, Some(_)) => GroupOrder::Category,
        (None, None) => GroupOrder::AsGiven,
    };
    let categories = match &args.box_order_field {
        Some(field) => {
            if !metadata.fields().iter().any(|f| f == field) {
                return Err(format!(
                    "unknown metadata field '{field}' for --box-order-field. Fields in the \
                     metadata file: {}.",
                    metadata.fields().join(", ")
                ));
            }
            // In the order of the groups of the features.
            let slices: Vec<&[String]> = data
                .first()
                .map(|f| {
                    f.groups
                        .iter()
                        .map(|g| {
                            group_names
                                .iter()
                                .position(|n| *n == g.name)
                                .map_or(&[][..], |i| group_samples[i].as_slice())
                        })
                        .collect()
                })
                .unwrap_or_default();
            Some(stamp_core::stats::group_summary::majority_values(
                metadata, &slices, field,
            ))
        }
        None => None,
    };
    let options = BoxOptions {
        width: plot.plot_width,
        height: plot
            .plot_height
            .unwrap_or(if data.len() > 1 { 5.0 } else { 7.0 }),
        style: plot.box_style.into(),
        log_scale: args.box_log,
        show_points: args.box_points,
        show_group_sizes: args.box_counts || plot.group_sizes(false),
        horizontal: args.box_horizontal,
        layout: match args.box_layout {
            BoxLayoutArg::Grouped => BoxLayout::Grouped,
            BoxLayoutArg::Panels => BoxLayout::Panels,
        },
        shared_axis: !args.box_independent_axes,
        group_order,
        show_pairs: args.box_pairs,
        ..Default::default()
    };
    Ok(stamp_plot::multi_box::plot(
        data,
        categories.as_deref(),
        &options,
    ))
}

/// The prevalence-abundance plot of a profile whose sample `i` is in group
/// `sample_groups[i]`; `filtered` are the features that pass the filters.
/// Also writes `--prevalence-table` if given.
fn prevalence_figure(
    profile: &stamp_core::Profile,
    sample_groups: &[usize],
    group_names: &[String],
    filtered: &[String],
    plot: &PlotArgs,
    args: &PrevalenceArgs,
) -> CliResult<stamp_plot::Figure> {
    use stamp_core::stats::prevalence::MeanOver;
    use stamp_plot::prevalence_plot::{Data, Options, View};
    if !(args.prevalence_min_abundance >= 0.0 && args.prevalence_min_abundance <= 100.0) {
        return Err("--prevalence-min-abundance must be a percentage from 0 to 100".to_string());
    }
    if !(args.prevalence_specificity >= 0.0 && args.prevalence_specificity <= 100.0) {
        return Err("--prevalence-specificity must be from 0 to 100 percentage points".to_string());
    }
    if let Some(group) = &args.prevalence_group {
        if !group_names.contains(group) {
            return Err(format!(
                "--prevalence-group '{group}' is not a group of the analysis. Groups: {}.",
                group_names.join(", ")
            ));
        }
    }
    for feature in &args.highlight {
        if profile.feature(feature).is_none() {
            return Err(format!(
                "--highlight: unknown feature '{feature}' at this profile level"
            ));
        }
    }
    let mut data = Data::from_profile(
        profile,
        sample_groups,
        group_names,
        args.prevalence_only_filtered.then_some(filtered),
        args.prevalence_min_abundance,
    );
    data.highlighted = args.highlight.clone();
    if let Some(path) = &args.prevalence_table {
        let table = stamp_core::stats::table::prevalence_table(&data.features, group_names);
        write_table(Some(path), &table)?;
    }
    let options = Options {
        show_group_sizes: plot.group_sizes(true),
        width: plot.plot_width,
        height: plot.plot_height.unwrap_or(7.0),
        view: match args.prevalence_view {
            PrevalenceViewArg::Panels => View::Panels,
            PrevalenceViewArg::Combined => View::Combined,
            PrevalenceViewArg::Specificity => View::Specificity,
        },
        group_order: args.prevalence_group_order.into(),
        mean_over: match args.prevalence_mean {
            MeanOverArg::All => MeanOver::AllSamples,
            MeanOverArg::Present => MeanOver::PresentSamples,
        },
        group: args.prevalence_group.clone(),
        specificity: args.prevalence_specificity,
        ..Default::default()
    };
    Ok(stamp_plot::prevalence_plot::plot(&data, &options))
}

fn heatmap_options(
    plot: &PlotArgs,
    args: &HeatmapArgs,
    height: f64,
) -> CliResult<stamp_plot::heatmap::Options> {
    use stamp_plot::heatmap::{ColorMap, Options, Order};
    let linkage = args.heatmap_linkage.into();
    let row_order = match args.heatmap_row_order {
        RowOrderArg::Cluster => Order::Cluster(linkage),
        RowOrderArg::MeanAbundance => Order::MeanAbundance,
        RowOrderArg::Alphabetical => Order::Alphabetical,
        RowOrderArg::Original => Order::Original,
    };
    let column_order = match args.heatmap_column_order.unwrap_or(ColumnOrderArg::Cluster) {
        ColumnOrderArg::Cluster => Order::Cluster(linkage),
        ColumnOrderArg::Alphabetical => Order::Alphabetical,
        ColumnOrderArg::Original => Order::Original,
        ColumnOrderArg::Category => {
            return Err(
                "--heatmap-column-order category is for the heatmap of groups \
                 (--heatmap-columns groups)"
                    .to_string(),
            )
        }
    };
    Ok(Options {
        show_group_sizes: plot.group_sizes(false),
        width: plot.plot_width,
        height,
        row_order,
        column_order,
        show_row_dendrogram: !args.heatmap_no_dendrograms,
        show_column_dendrogram: !args.heatmap_no_dendrograms,
        color_map: args.heatmap_color_map.map_or(ColorMap::Blues, Into::into),
        color_range: plot.color_range.into(),
        color_limits: plot.color_limits,
        labels: args.heatmap_labels.into(),
        // Every feature that passes the filters (the window shows the 25
        // most abundant by default).
        max_features: None,
        ..Default::default()
    })
}

/// The group heatmap of the features `features` of a profile whose sample
/// `i` is in group `sample_groups[i]`; also writes its values to
/// `--heatmap-table` if given.
fn group_heatmap_figure(
    profile: &stamp_core::Profile,
    sample_groups: &[usize],
    group_names: &[String],
    features: &[String],
    metadata: &Metadata,
    plot: &PlotArgs,
    args: &HeatmapArgs,
) -> CliResult<stamp_plot::Figure> {
    use stamp_plot::group_heatmap::{ColumnOrder, Data, NumberFormat, Options, Scale, Summary};
    use stamp_plot::heatmap::Order;
    if !(args.heatmap_min_abundance >= 0.0 && args.heatmap_min_abundance <= 100.0) {
        return Err("--heatmap-min-abundance must be a percentage from 0 to 100".to_string());
    }
    if args.heatmap_log_floor.is_nan() || args.heatmap_log_floor <= 0.0 {
        return Err("--heatmap-log-floor must be above zero".to_string());
    }
    if !(args.heatmap_cell_width > 0.0 && args.heatmap_cell_height > 0.0) {
        return Err(
            "--heatmap-cell-width and --heatmap-cell-height must be above zero".to_string(),
        );
    }
    let summary = Summary {
        statistic: args.heatmap_statistic.into(),
        min_abundance: args.heatmap_min_abundance,
        max_features: (args.heatmap_top > 0).then_some(args.heatmap_top),
    };
    let mut data = Data::from_profile(
        profile,
        sample_groups,
        group_names,
        Some(features),
        &summary,
    );
    if let Some(field) = &args.heatmap_order_field {
        if !metadata.fields().iter().any(|f| f == field) {
            return Err(format!(
                "unknown metadata field '{field}' for --heatmap-order-field. Fields in the \
                 metadata file: {}.",
                metadata.fields().join(", ")
            ));
        }
        let members = |group: &str| -> Vec<String> {
            profile
                .sample_names
                .iter()
                .zip(sample_groups)
                .filter(|(_, &g)| group_names.get(g).is_some_and(|name| name == group))
                .map(|(sample, _)| sample.clone())
                .collect()
        };
        data.set_categories(metadata, field, &members);
    }
    let linkage = args.heatmap_linkage.into();
    let column_order = match args.heatmap_column_order {
        Some(ColumnOrderArg::Cluster) => ColumnOrder::Cluster(linkage),
        Some(ColumnOrderArg::Alphabetical) => ColumnOrder::Alphabetical,
        Some(ColumnOrderArg::Original) => ColumnOrder::Original,
        Some(ColumnOrderArg::Category) if args.heatmap_order_field.is_none() => {
            return Err(
                "--heatmap-column-order category needs --heatmap-order-field, the field \
                 that orders the groups"
                    .to_string(),
            )
        }
        Some(ColumnOrderArg::Category) => ColumnOrder::Category,
        None if args.heatmap_order_field.is_some() => ColumnOrder::Category,
        None => ColumnOrder::Cluster(linkage),
    };
    let options = Options {
        show_group_sizes: plot.group_sizes(true),
        width: plot.plot_width,
        height: plot.plot_height.unwrap_or(6.0),
        fit_to_cells: !args.heatmap_fixed_size,
        cell_width: args.heatmap_cell_width,
        cell_height: args.heatmap_cell_height,
        scale: match args.heatmap_scale {
            ScaleArg::Linear => Scale::Linear,
            ScaleArg::Log10 => Scale::Log10,
        },
        log_floor: args.heatmap_log_floor,
        color_map: args
            .heatmap_color_map
            .map_or(Options::default().color_map, Into::into),
        color_range: plot.color_range.into(),
        color_limits: plot.color_limits,
        grey_zeros: !args.heatmap_no_grey_zeros,
        show_values: args.heatmap_values,
        number_format: match args.heatmap_value_format {
            NumberFormatArg::Decimals => NumberFormat::Decimals,
            NumberFormatArg::Significant => NumberFormat::Significant,
        },
        digits: args.heatmap_value_digits,
        row_order: match args.heatmap_row_order {
            RowOrderArg::Cluster => Order::Cluster(linkage),
            RowOrderArg::MeanAbundance => Order::MeanAbundance,
            RowOrderArg::Alphabetical => Order::Alphabetical,
            RowOrderArg::Original => Order::Original,
        },
        column_order,
        show_row_dendrogram: !args.heatmap_no_dendrograms,
        show_column_dendrogram: !args.heatmap_no_dendrograms,
        ..Default::default()
    };
    if let Some(path) = &args.heatmap_table {
        let table = stamp_core::stats::table::group_summary_table(
            summary.statistic.name(),
            &data.features,
            &data.groups,
            &data.values,
        );
        write_table(Some(path), &table)?;
    }
    Ok(stamp_plot::group_heatmap::plot(&data, &options))
}

/// Correlations between features across samples.
fn co_occurrence(args: CoOccurrenceArgs) -> CliResult {
    use stamp_plot::co_occurrence_plot::{self, Settings, View};
    use stamp_plot::heatmap::Order;
    if let Some(kind) = args.plot.plot_type {
        return Err(unavailable(kind, "co-occurrence"));
    }
    if args.against.is_some() && args.with.is_none() {
        return Err("--against needs --with".to_string());
    }
    if !(args.q_threshold > 0.0 && args.q_threshold <= 1.0) {
        return Err("--q-threshold must lie between 0 and 1".to_string());
    }
    if args.cell_size.is_nan() || args.cell_size <= 0.0 {
        return Err("--cell-size must be above zero".to_string());
    }
    if !(0.0..=100.0).contains(&args.min_feature_prevalence) {
        return Err("--min-feature-prevalence must be a percentage from 0 to 100".to_string());
    }
    let tree = load_profile(&args.profile.profile, args.profile.profile_format)?;
    let (parent_level, profile_level) = levels(&tree, &args.profile);
    // The samples: those the metadata keeps (and of one group), or all.
    let samples: Vec<String> = match &args.metadata {
        Some(path) => {
            let metadata = load_metadata(&tree, path, &args.excluded_samples, &args.sample_filter)?;
            match (&args.field, &args.group) {
                (Some(field), Some(group)) => {
                    let groups = groups_of(&metadata, field)?;
                    groups
                        .samples(group)
                        .ok_or_else(|| {
                            with_group_names(format!("Unknown group '{group}'."), &groups)
                        })?
                        .to_vec()
                }
                (None, Some(_)) => return Err("--group needs --field".to_string()),
                (Some(_), None) => {
                    return Err(
                        "--field names the field of --group: give --group too, or leave out \
                         --field to correlate across all samples"
                            .to_string(),
                    )
                }
                _ => metadata
                    .active_samples()
                    .iter()
                    .map(|s| s.to_string())
                    .collect(),
            }
        }
        None => {
            if args.field.is_some()
                || args.group.is_some()
                || !args.excluded_samples.is_empty()
                || !args.sample_filter.where_.is_empty()
                || !args.sample_filter.where_not.is_empty()
            {
                return Err(
                    "--field, --group, --exclude-sample, --where and --where-not need --metadata"
                        .to_string(),
                );
            }
            tree.sample_names().to_vec()
        }
    };
    let names: Vec<&str> = samples.iter().map(String::as_str).collect();
    let profile = core(tree.profile(
        &names,
        parent_level,
        profile_level,
        args.profile.unclassified.into(),
    ))?;
    let settings = Settings {
        method: args.method.into(),
        clr: args.clr,
        ranking: args.rank_by.into(),
        top: args.top,
        forced: args.features.clone(),
        view: if args.with.is_some() {
            View::OneFeature
        } else {
            View::Matrix
        },
        partner_count: args.partners,
        mark_significant: !args.no_marks,
        q_threshold: args.q_threshold,
        mark_min_coefficient: args.mark_min_coefficient,
        min_prevalence: args.min_feature_prevalence,
        only: None,
    };
    let options = co_occurrence_plot::Options {
        width: args.plot.plot_width,
        height: args.plot.plot_height.unwrap_or(7.0),
        fit_to_cells: !args.fixed_size,
        cell_size: args.cell_size,
        order: match args.order {
            CoOrderArg::Cluster => Order::Cluster(stamp_core::stats::cluster::Linkage::Average),
            CoOrderArg::Original => Order::Original,
        },
        show_dendrogram: !args.no_dendrograms,
        color_map: args.color_map.into(),
        color_range: args.plot.color_range.into(),
        color_limits: args.plot.color_limits,
        show_values: args.show_values,
        ..Default::default()
    };
    eprintln!(
        "Correlating features in {} samples at the {profile_level} level.",
        profile.sample_names.len()
    );
    // The figure is drawn only when it is written.
    let plotting = args.plot.plot.is_some();
    let (table, figure) = match &args.with {
        Some(feature) => {
            let task = Task::start("Correlating features");
            let found = co_occurrence_plot::compute_partners(&profile, None, feature, &settings)?;
            drop(task);
            let figure = match &args.against {
                // The two features themselves, a point for each sample.
                Some(other) => {
                    let data = co_occurrence_plot::pair_data(
                        &profile,
                        None,
                        feature,
                        Some(other),
                        None,
                        &settings,
                    )?;
                    if let Some(statistics) = &data.statistics {
                        eprintln!("{}: {statistics}", data.feature);
                    }
                    plotting.then(|| {
                        stamp_plot::correlation_plot::plot(
                            &data,
                            &stamp_plot::correlation_plot::Options {
                                show_group_sizes: args.plot.group_sizes(false),
                                width: args.plot.plot_width,
                                height: args.plot.plot_height.unwrap_or(6.0),
                                ..Default::default()
                            },
                        )
                    })
                }
                None => plotting.then(|| {
                    co_occurrence_plot::partner_plot(
                        feature,
                        &found,
                        profile.sample_names.len(),
                        settings.clr,
                        &settings,
                        &options,
                    )
                }),
            };
            (
                stamp_core::stats::table::partner_table(feature, settings.method, &found),
                figure,
            )
        }
        None => {
            let task = Task::start("Correlating features");
            let data = co_occurrence_plot::Data::compute(&profile, None, &settings)?;
            drop(task);
            let figure =
                plotting.then(|| co_occurrence_plot::matrix_plot(&data, &settings, &options));
            (
                stamp_core::stats::table::co_occurrence_table(&data.result),
                figure,
            )
        }
    };
    if let (Some(path), Some(figure)) = (&args.plot.plot, &figure) {
        write_figure(path, figure, &args.plot)?;
    }
    write_table(args.profile.output.as_deref(), &table)
}

fn unavailable(kind: PlotTypeArg, context: &str) -> String {
    let name = clap::ValueEnum::to_possible_value(&kind)
        .map(|v| v.get_name().to_string())
        .unwrap_or_default();
    format!("the {name} plot is not available for {context}")
}

/// The group of each of some samples by a metadata field, and the names of
/// the groups; samples in no group are put in a last group, "No group".
/// Without a field, one group, "Samples".
fn field_groups(
    metadata: &Metadata,
    field: Option<&str>,
    samples: &[String],
) -> CliResult<(Vec<usize>, Vec<String>)> {
    let Some(field) = field else {
        return Ok((vec![0; samples.len()], vec!["Samples".to_string()]));
    };
    let groups = groups_of(metadata, field)?;
    let mut names: Vec<String> = groups.names().map(str::to_string).collect();
    let sample_groups: Vec<usize> = samples
        .iter()
        .map(|sample| {
            names
                .iter()
                .position(|g| {
                    groups
                        .samples(g)
                        .is_some_and(|members| members.contains(sample))
                })
                .unwrap_or(usize::MAX)
        })
        .collect();
    if !sample_groups.contains(&usize::MAX) {
        return Ok((sample_groups, names));
    }
    names.push("No group".to_string());
    let last = names.len() - 1;
    Ok((
        sample_groups
            .into_iter()
            .map(|g| if g == usize::MAX { last } else { g })
            .collect(),
        names,
    ))
}

/// The measure of the alpha diversity plots.
fn alpha_metric_of(plot: &PlotArgs) -> stamp_core::stats::diversity::AlphaMetric {
    use stamp_core::stats::diversity::AlphaMetric;
    match plot.alpha_metric {
        AlphaMetricArg::Observed => AlphaMetric::Observed,
        AlphaMetricArg::Shannon => AlphaMetric::Shannon,
        AlphaMetricArg::Simpson => AlphaMetric::Simpson,
        AlphaMetricArg::Chao1 => AlphaMetric::Chao1,
    }
}

/// One of the plots of whole communities; `subjects` gives the subject of
/// each sample when the groups are paired or matched (their samples then
/// listed subject by subject; `join_pairs` joins the two samples of each
/// pair in the alpha diversity plot), and `numeric` the number of each sample when
/// the analysis is a correlation with a numeric field (`explain.1`), which
/// the community tests are then against. The community tests the plot
/// shows (PCoA and NMDS: PERMANOVA, ANOSIM and PERMDISP; the distance box
/// plot: PERMDISP), or the permutation tests of db-RDA and CCA, are also
/// reported. `covariates` (in the order of the samples) adjust the
/// diversity test and add a multi-factor PERMANOVA. `explain` gives the
/// metadata and the field of the analysis, which defines the groups and is
/// the default explanatory variable of db-RDA and CCA.
#[allow(clippy::too_many_arguments)]
fn community_figure(
    kind: PlotTypeArg,
    covariates: &Covariates,
    subjects: Option<Vec<usize>>,
    join_pairs: bool,
    // The values of the samples along a numeric field (a correlation), and
    // how the analysis correlates.
    numeric: Option<(&[f64], stamp_core::stats::correlation::CorrelationMethod)>,
    tree: &ProfileTree,
    samples: &[String],
    profile_level: &str,
    unclassified: stamp_core::Unclassified,
    sample_groups: Vec<usize>,
    groups: Vec<String>,
    plot: &PlotArgs,
    seed: u64,
    ordination: &OrdinationArgs,
    explain: (&Metadata, &str),
    styling: stamp_plot::ordination_style::Styling,
) -> CliResult<stamp_plot::Figure> {
    use stamp_core::stats::correlation::CorrelationMethod;
    use stamp_plot::community_plots::{self, Community, OrdinationMethod};
    use stamp_plot::feature_plots;

    // The Mantel test correlates as the analysis does; group comparisons
    // do not use the method.
    let correlation = numeric.map_or(CorrelationMethod::Spearman, |(_, method)| method);
    let numeric = numeric.map(|(values, _)| values);
    let settings = plot.community.settings(correlation);
    let method = OrdinationMethod::from(ordination.ordination);
    let boxes = feature_plots::BoxOptions {
        show_group_sizes: plot.group_sizes(false),
        width: plot.plot_width,
        height: plot.plot_height.unwrap_or(6.0),
        style: plot.box_style.into(),
        show_pairs: join_pairs,
        ..Default::default()
    };
    // The community tests of the samples and groups of the analysis, which
    // the unconstrained ordinations and the distance box plot show.
    let tests = match (kind, method.constrained()) {
        (PlotTypeArg::Ordination, None) | (PlotTypeArg::DistanceBox, _) => {
            // Samples along a numeric field (a correlation) are tested
            // against it; otherwise the groups are compared.
            let design = match numeric {
                Some(values) => CommunityDesign::Numeric {
                    field: explain.1.to_string(),
                    values: values.to_vec(),
                },
                None => CommunityDesign::Groups {
                    field: explain.1.to_string(),
                    names: groups.clone(),
                    of_sample: sample_groups.clone(),
                    subjects: subjects.clone(),
                },
            };
            Some(community_results(
                tree,
                samples,
                profile_level,
                unclassified,
                design,
                covariates.clone(),
                settings,
                seed,
            )?)
        }
        _ => None,
    };
    // db-RDA and CCA keep the samples with a value for every explanatory
    // variable.
    let (mut samples, mut sample_groups) = (samples.to_vec(), sample_groups);
    let mut explanatory = None;
    if kind == PlotTypeArg::Ordination && method.constrained().is_some() {
        let fields = if ordination.constrain.is_empty() {
            vec![explain.1.to_string()]
        } else {
            ordination.constrain.clone()
        };
        let found = community_plots::explanatory_variables(explain.0, &fields, &samples)?;
        samples = found.kept.iter().map(|&i| samples[i].clone()).collect();
        sample_groups = found.kept.iter().map(|&i| sample_groups[i]).collect();
        explanatory = Some(found);
    }
    let mut rng = rng_from_seed(seed);
    let mut community = Community::from_tree(
        tree,
        &samples,
        profile_level,
        unclassified,
        sample_groups,
        groups,
        settings.normalisation,
        &mut rng,
    )?;
    community.styling = styling;
    let ordination_options = ordination_options(plot, ordination)?;
    let distance = settings.distance;
    Ok(match kind {
        PlotTypeArg::AlphaDiversity => {
            let metric = alpha_metric_of(plot);
            let test = community_plots::alpha_test(
                &community,
                metric,
                covariates,
                &settings,
                subjects.as_deref(),
            );
            if !test.p_value.is_nan() {
                eprintln!(
                    "{}: {} ({})",
                    metric.name(),
                    stamp_plot::p_values::p_value_text(
                        &stamp_core::stats::results::format_p_value(test.p_value, -15),
                        None
                    ),
                    test.test
                );
            }
            community_plots::alpha_plot(
                &community,
                metric,
                covariates,
                &settings,
                subjects.as_deref(),
                &boxes,
            )
        }
        kind => {
            use community_plots::{CommunityJob, CommunityOutput, CommunityRun};
            let job = match (kind, method.constrained(), explanatory) {
                (PlotTypeArg::Ordination, Some(constrained), Some(found)) => {
                    CommunityJob::Constrained {
                        method: constrained,
                        variables: found.variables,
                        tests: Some(settings.permutations),
                        notes: found.note.into_iter().collect(),
                    }
                }
                (PlotTypeArg::Ordination, _, _) if method == OrdinationMethod::Nmds => {
                    CommunityJob::Nmds {
                        random_starts: ordination.nmds_starts,
                    }
                }
                (PlotTypeArg::Ordination, _, _) => CommunityJob::Pcoa,
                _ => CommunityJob::Distances,
            };
            let lines = tests.as_ref().map(community_plots::community_test_lines);
            if kind == PlotTypeArg::Ordination {
                for line in lines.iter().flatten() {
                    eprintln!("{line}");
                }
                // Every pair, however many: the plot lists only a few.
                if let Some(results) = &tests {
                    let pairs = community_plots::pairwise_permanova(results);
                    if pairs.len() > 6 {
                        eprintln!("Every pair:");
                        for pair in &pairs {
                            eprintln!("  {}", pair.line());
                        }
                    }
                }
            }
            let mut run = CommunityRun::new(community, distance, job, rng_from_seed(seed));
            let output = run_community(&mut run);
            let community = run.community();
            match output {
                CommunityOutput::Layout(Ok(layout)) => {
                    // What db-RDA and CCA explain, any samples left out,
                    // and their tests.
                    if method.constrained().is_some() {
                        for line in layout.notes.iter().chain(layout.tests.iter().flatten()) {
                            eprintln!("{line}");
                        }
                    }
                    match method {
                        OrdinationMethod::Pcoa => community_plots::draw_pcoa(
                            community,
                            &layout,
                            lines.as_deref(),
                            &ordination_options,
                        ),
                        OrdinationMethod::Nmds => community_plots::draw_nmds(
                            community,
                            &layout,
                            lines.as_deref(),
                            &ordination_options,
                        ),
                        OrdinationMethod::DbRda | OrdinationMethod::Cca => {
                            community_plots::draw_constrained(
                                community,
                                &layout,
                                &ordination_options,
                            )
                        }
                    }
                }
                CommunityOutput::Distances(matrix) if kind == PlotTypeArg::Dendrogram => {
                    let options = stamp_plot::dendrogram_plot::Options {
                        show_group_sizes: plot.group_sizes(false),
                        width: plot.plot_width,
                        height: plot.plot_height.unwrap_or(7.0),
                        linkage: ordination.dendrogram_linkage.into(),
                        horizontal: !ordination.dendrogram_vertical,
                        ..Default::default()
                    };
                    stamp_plot::dendrogram_plot::draw_dendrogram(
                        community, distance, &matrix, &options,
                    )
                }
                CommunityOutput::Distances(matrix) if kind == PlotTypeArg::DistanceHeatmap => {
                    use stamp_plot::distance_heatmap::{self, Cells, Order};
                    let options = distance_heatmap::Options {
                        show_group_sizes: plot.group_sizes(false),
                        color_range: plot.color_range.into(),
                        color_limits: plot.color_limits,
                        width: plot.plot_width,
                        height: plot.plot_height.unwrap_or(7.5),
                        cells: if ordination.distance_heatmap_groups {
                            Cells::Groups
                        } else {
                            Cells::Samples
                        },
                        order: if ordination.distance_heatmap_by_group {
                            Order::Groups
                        } else {
                            Order::Cluster(ordination.dendrogram_linkage.into())
                        },
                        ..Default::default()
                    };
                    distance_heatmap::draw_distance_heatmap(community, distance, &matrix, &options)
                }
                CommunityOutput::Distances(matrix) => {
                    if let Some(line) = tests.as_ref().and_then(community_plots::permdisp_line) {
                        eprintln!("{line}");
                    }
                    let permdisp = tests.as_ref().and_then(community_plots::permdisp_p_value);
                    community_plots::draw_distance_box(
                        community,
                        distance,
                        &matrix,
                        permdisp,
                        community_plots::DistanceBoxes::Both,
                        &boxes,
                    )
                }
                CommunityOutput::Layout(Err(message)) => stamp_plot::Figure::message(&message),
            }
        }
    })
}

/// The map of where the samples of `profile` were taken, `sample_groups[i]`
/// being the group (in `groups`) of its sample `i`; `group_field` names the
/// groups.
#[allow(clippy::too_many_arguments)]
fn map_figure(
    profile: &stamp_core::Profile,
    sample_groups: &[usize],
    groups: Vec<String>,
    metadata: &Metadata,
    group_field: Option<&str>,
    plot: &PlotArgs,
    ordination: &OrdinationArgs,
    args: &MapArgs,
) -> CliResult<stamp_plot::Figure> {
    use stamp_plot::geo::{Projection, Resolution};
    use stamp_plot::map_plot::{self, Extent, SiteValue, SizeSource};
    let (lat, lon) = map_plot::coordinate_fields(metadata);
    let fields = || metadata.fields().join(", ");
    let lat = args.map_lat_field.clone().or(lat).ok_or_else(|| {
        format!(
            "no latitude field found in the metadata; name it with --map-lat-field. Fields: {}.",
            fields()
        )
    })?;
    let lon = args.map_lon_field.clone().or(lon).ok_or_else(|| {
        format!(
            "no longitude field found in the metadata; name it with --map-lon-field. Fields: {}.",
            fields()
        )
    })?;
    let mut data = map_plot::Data::new(
        &profile.sample_names,
        sample_groups,
        groups,
        metadata,
        &lat,
        &lon,
    )
    .map_err(|e| format!("{e}. Fields: {}.", fields()))?;
    data.styling = ordination_styling(
        ordination,
        metadata,
        profile,
        group_field.unwrap_or("Group"),
    )?;
    if group_field.is_none() {
        data.styling.group_label = Some("Samples".to_string());
    }
    let size_by = SizeSource::parse(&args.map_size_by).map_err(|e| format!("--map-size-by {e}"))?;
    data.sizes = size_by
        .resolve(Some(metadata), Some(profile), None)
        .map_err(|e| format!("--map-size-by: {e}"))?;
    let located = data.samples.iter().filter(|s| s.location.is_some()).count();
    if located < data.samples.len() {
        eprintln!(
            "{} of {} samples have no latitude and longitude in '{lat}' and '{lon}' and are not on the map.",
            data.samples.len() - located,
            data.samples.len()
        );
    }
    let style = ordination_options(plot, ordination)?;
    if args
        .map_site_precision
        .is_some_and(|p| p.is_nan() || p <= 0.0)
    {
        return Err("--map-site-precision must be above 0".into());
    }
    if args.map_max_marker_size.is_nan() || args.map_max_marker_size <= 0.0 {
        return Err("--map-max-marker-size must be above 0".into());
    }
    let options = map_plot::Options {
        show_group_sizes: plot.group_sizes(true),
        width: plot.plot_width,
        projection: match args.map_projection {
            MapProjectionArg::EqualEarth => Projection::EqualEarth,
            MapProjectionArg::Robinson => Projection::Robinson,
            MapProjectionArg::Equirectangular => Projection::Equirectangular,
            MapProjectionArg::Mercator => Projection::Mercator,
        },
        extent: Extent::parse(&args.map_extent).map_err(|e| format!("--map-extent {e}"))?,
        resolution: match args.map_resolution {
            MapResolutionArg::Auto => Resolution::Auto,
            MapResolutionArg::Low => Resolution::Low,
            MapResolutionArg::Medium => Resolution::Medium,
        },
        aggregate: !args.no_map_aggregate,
        site_precision: args.map_site_precision.unwrap_or(0.0),
        jitter: args.map_jitter,
        size_by,
        marker_size: style.marker_size,
        max_marker_size: args.map_max_marker_size,
        size_log: args.map_size_log,
        site_value: match args.map_site_value {
            MapSiteValueArg::Mean => SiteValue::Mean,
            MapSiteValueArg::Max => SiteValue::Maximum,
        },
        color_by: style.color_by,
        shape_by: style.shape_by,
        color_map: style.color_map,
        color_scale: style.color_scale,
        color_limits: plot.color_limits,
        draw_order: style.draw_order,
        opacity: style.opacity,
        ocean: !args.no_map_ocean,
        graticule: !args.no_map_graticule,
        borders: !args.no_map_borders,
        ..Default::default()
    };
    Ok(map_plot::plot(&data, &options))
}

/// The appearance of the ordination plot.
fn ordination_options(
    plot: &PlotArgs,
    args: &OrdinationArgs,
) -> CliResult<stamp_plot::ordination_plot::Options> {
    use stamp_plot::ordination_style::{ColorScale, ColorSource, DrawOrder};
    if !(args.opacity > 0.0 && args.opacity <= 1.0) {
        return Err("--opacity must be above 0 and at most 1".into());
    }
    if args.marker_size.is_nan() || args.marker_size <= 0.0 {
        return Err("--marker-size must be above 0".into());
    }
    Ok(stamp_plot::ordination_plot::Options {
        show_group_sizes: plot.group_sizes(false),
        width: plot.plot_width,
        height: plot.plot_height.unwrap_or(6.0),
        // A legend of the groups, placed where it is clearest, as in the
        // graphical application; beside the plot when the samples are
        // colored or shaped by anything else.
        legend: stamp_plot::axes::LegendPosition::Best,
        marker_size: args.marker_size,
        opacity: args.opacity,
        group_outline: match args.group_outline {
            GroupOutlineArg::None => stamp_plot::ordination_plot::GroupOutline::None,
            GroupOutlineArg::Ellipses => stamp_plot::ordination_plot::GroupOutline::Ellipse,
            GroupOutlineArg::Hulls => stamp_plot::ordination_plot::GroupOutline::Hull,
        },
        color_by: ColorSource::parse(&args.color_by).map_err(|e| format!("--color-by {e}"))?,
        shape_by: args.shape_by.clone(),
        color_limits: plot.color_limits,
        color_map: args.color_map.into(),
        color_scale: match args.color_scale {
            ColorScaleArg::Linear => ColorScale::Linear,
            ColorScaleArg::Log10 => ColorScale::Log10,
        },
        draw_order: match args.draw_order {
            DrawOrderArg::HighOnTop => DrawOrder::HighOnTop,
            DrawOrderArg::LowOnTop => DrawOrder::LowOnTop,
            DrawOrderArg::SampleOrder => DrawOrder::AsGiven,
        },
        ..Default::default()
    })
}

/// What colors and shapes the samples of the ordination plot, from
/// the metadata and `profile` (for a feature's relative abundance).
fn ordination_styling(
    args: &OrdinationArgs,
    metadata: &Metadata,
    profile: &stamp_core::Profile,
    group_field: &str,
) -> CliResult<stamp_plot::ordination_style::Styling> {
    use stamp_plot::ordination_style::{resolve, ColorSource};
    let color = ColorSource::parse(&args.color_by).map_err(|e| format!("--color-by {e}"))?;
    resolve(
        &color,
        args.shape_by.as_deref(),
        Some(metadata),
        Some(profile),
        None,
        Some(group_field),
    )
}

/// Warn when there are more groups than colors, so that some share one.
fn warn_of_repeated_colors(groups: usize) {
    if let Some(note) = stamp_plot::axes::repeated_colors_note(groups) {
        eprintln!("Warning: {note}");
    }
}

/// The plots drawn from the proportions of every feature: shared features
/// and rank-abundance curves.
fn proportion_figure(
    kind: PlotTypeArg,
    data: &stamp_plot::composition::Data,
    profile: &stamp_core::Profile,
    plot: &PlotArgs,
) -> CliResult<stamp_plot::Figure> {
    use stamp_plot::{rank_abundance, shared_features};
    // The level the features are of, for the axis of the UpSet plot.
    let level = profile.hierarchy_headings.last().map_or("", String::as_str);
    if !(0.0..=100.0).contains(&plot.min_prevalence) {
        return Err("--min-prevalence must be a percentage, from 0 to 100".to_string());
    }
    if plot
        .absent_below
        .is_some_and(|a| !(0.0..=100.0).contains(&a))
    {
        return Err("--absent-below must be a percentage, from 0 to 100".to_string());
    }
    Ok(match kind {
        PlotTypeArg::SharedFeatures => {
            let options = shared_features::Options {
                width: plot.plot_width,
                height: plot.plot_height.unwrap_or(5.0),
                style: match plot.shared_style {
                    SharedStyleArg::Upset => shared_features::Style::UpSet,
                    SharedStyleArg::Venn => shared_features::Style::Venn,
                },
                group_order: plot.shared_group_order.into(),
                presence_filter: !plot.no_presence_filter,
                min_prevalence: plot.min_prevalence,
                absence_filter: plot.absent_below.is_some(),
                absence_threshold: plot.absent_below.unwrap_or(50.0),
                show_shared_counts: !plot.no_shared_counts,
                show_group_counts: !plot.no_shared_group_counts,
                ..Default::default()
            };
            shared_features::plot(
                &shared_features::Data::from_composition(data, options.rule()).with_level(level),
                &options,
            )
        }
        _ => rank_abundance::plot(
            data,
            &rank_abundance::Options {
                show_group_sizes: plot.group_sizes(false),
                width: plot.plot_width,
                height: plot.plot_height.unwrap_or(5.0),
                curves: match plot.rank_curves {
                    RankCurvesArg::Samples => rank_abundance::Curves::Samples,
                    RankCurvesArg::Groups => rank_abundance::Curves::Groups,
                    RankCurvesArg::GroupMedians => rank_abundance::Curves::GroupMedians,
                },
                x_scale: plot.rank_x_scale.scale(),
                y_scale: plot.rank_y_scale.scale(),
                ..Default::default()
            },
        ),
    })
}

/// ANCOM on a profile whose sample `i` is in group `sample_groups[i]`.
fn run_ancom(
    profile: &stamp_core::Profile,
    sample_groups: &[usize],
    test: stamp_core::stats::multi_group::MultiGroupTest,
    alpha: f64,
    detection: stamp_core::stats::ancom::Detection,
    min_prevalence: f64,
) -> CliResult<stamp_core::stats::ancom::AncomResult> {
    if !(alpha > 0.0 && alpha < 1.0) {
        return Err("--alpha must lie between 0 and 1".to_string());
    }
    let samples = profile.counts_by_sample();
    let mut run = stamp_core::stats::ancom::AncomRun::new(
        &samples,
        sample_groups,
        test,
        alpha,
        detection,
        min_prevalence,
    )
    .map_err(|refusal| refusal.message())?;
    let task = Task::start("ANCOM");
    match run.advance(&mut |done, total| {
        task.set("ANCOM: log ratios of feature", done, total);
        stamp_core::stats::results::Control::Continue
    }) {
        stamp_core::stats::results::Step::Done(result) => Ok(result),
        _ => unreachable!("never paused or cancelled"),
    }
}

fn ancom_figure(
    profile: &stamp_core::Profile,
    result: &stamp_core::stats::ancom::AncomResult,
    groups: &[String],
    plot: &PlotArgs,
) -> stamp_plot::Figure {
    let names: Vec<String> = profile.features().iter().map(|f| f.name.clone()).collect();
    stamp_plot::ancom_plot::plot(
        result,
        &names,
        groups,
        &stamp_plot::ancom_plot::Options {
            width: plot.plot_width,
            height: plot.plot_height.unwrap_or(6.0),
            ..Default::default()
        },
    )
}

/// ANCOM between groups, written as a table.
fn ancom(args: AncomArgs) -> CliResult {
    let test: stamp_core::stats::multi_group::MultiGroupTest = args.test.into();
    if !stamp_core::stats::ancom::TESTS.contains(&test) {
        return Err(format!(
            "ANCOM tests the log ratio of every pair of features between independent groups: \
             --test must be anova, welch-anova or kruskal-wallis ({} does not apply)",
            test.name()
        ));
    }
    let tree = load_profile(&args.profile.profile, args.profile.profile_format)?;
    let profile = multi_group_profile(&tree, &args.profile, &args.metadata, &args.groups, None)?;
    let sample_groups: Vec<usize> = profile
        .samples_in_groups()
        .iter()
        .enumerate()
        .flat_map(|(group, members)| std::iter::repeat_n(group, members.len()))
        .collect();
    let result = run_ancom(
        &profile.profile,
        &sample_groups,
        test,
        args.alpha,
        args.detection.into(),
        args.present_in / 100.0,
    )?;
    let rule = match result.detection.share() {
        Some(share) => format!("W above {share} of the other features"),
        None => "scikit-bio's empirical cut-off on W".to_string(),
    };
    eprintln!(
        "ANCOM: {} of {} features differ between the groups ({rule}).",
        result.rejected(),
        result.rows.len()
    );
    if result.left_out() > 0 {
        eprintln!(
            "ANCOM: {} features present in fewer than {}% of the samples were not tested.",
            result.left_out(),
            args.present_in
        );
    }
    if let Some(path) = &args.plot.plot {
        let figure = match args.plot.plot_type.unwrap_or(PlotTypeArg::Ancom) {
            PlotTypeArg::Ancom => {
                ancom_figure(&profile.profile, &result, &profile.group_names, &args.plot)
            }
            other => return Err(unavailable(other, "the ancom command")),
        };
        write_figure(path, &figure, &args.plot)?;
    }
    let table = ancom_table(&profile.profile, &result, profile.group_names.len());
    write_table(args.profile.output.as_deref(), &table)
}

/// Rarefaction curves of some samples of a profile, colored by group.
fn rarefaction_figure(
    tree: &ProfileTree,
    samples: &[String],
    profile_level: &str,
    unclassified: stamp_core::Unclassified,
    sample_groups: Vec<usize>,
    groups: Vec<String>,
    plot: &PlotArgs,
) -> CliResult<stamp_plot::Figure> {
    use stamp_plot::rarefaction;
    let data = rarefaction::Data::from_tree(
        tree,
        samples,
        profile_level,
        unclassified,
        sample_groups,
        groups,
    )?;
    let options = rarefaction::Options {
        show_group_sizes: plot.group_sizes(false),
        curves: match plot.rarefaction_curves {
            RarefactionCurvesArg::Samples => rarefaction::Curves::Samples,
            RarefactionCurvesArg::Pooled => rarefaction::Curves::GroupsPooled,
            RarefactionCurvesArg::Accumulated => rarefaction::Curves::GroupsAccumulated,
        },
        width: plot.plot_width,
        height: plot.plot_height.unwrap_or(5.0),
        ..Default::default()
    };
    // A profile without counts gives only the curves by number of samples.
    if let Some(why) = data.refusal(&options) {
        return Err(if why == rarefaction::NOT_COUNTS_BUT_SAMPLES {
            format!("{why} (--rarefaction-curves accumulated)")
        } else {
            why.to_string()
        });
    }
    Ok(rarefaction::plot(&data, &options))
}

/// Options of the extended error bar (and post-hoc) plot from the command line.
fn error_bar_options(args: &PlotArgs) -> extended_error_bar::Options {
    extended_error_bar::Options {
        show_group_sizes: args.group_sizes(false),
        width: args.plot_width,
        row_height: args.plot_row_height,
        sort_by: match args.plot_sort_by {
            PlotSortArg::PValues => SortBy::PValues,
            PlotSortArg::EffectSizes => SortBy::EffectSizes,
            PlotSortArg::FeatureLabels => SortBy::FeatureLabels,
            PlotSortArg::Given => SortBy::AsGiven,
        },
        legend: match args.plot_legend {
            PlotLegendArg::None => Legend::None,
            PlotLegendArg::Above => Legend::Above,
            PlotLegendArg::Below => Legend::Below,
            PlotLegendArg::Left => Legend::Left,
            PlotLegendArg::Right => Legend::Right,
            PlotLegendArg::Best => Legend::Best,
            PlotLegendArg::UpperRight => Legend::UpperRight,
            PlotLegendArg::CentreRight => Legend::CentreRight,
            PlotLegendArg::LowerRight => Legend::LowerRight,
            PlotLegendArg::UpperLeft => Legend::UpperLeft,
            PlotLegendArg::CentreLeft => Legend::CentreLeft,
            PlotLegendArg::LowerLeft => Legend::LowerLeft,
        },
        show_corrected_p_values: !args.plot_uncorrected_p_values,
        ..Default::default()
    }
}

/// Save a figure in the format of the file's extension.
fn write_figure(path: &Path, figure: &stamp_plot::Figure, plot: &PlotArgs) -> CliResult {
    let dpi = plot.plot_dpi;
    // On no page, if asked for.
    let clear;
    let figure = if plot.plot_transparent {
        clear = figure.clone().without_background();
        &clear
    } else {
        figure
    };
    let format = Format::from_file_name(&path.to_string_lossy()).ok_or_else(|| {
        format!(
            "cannot tell the image format of {}: use a .png, .svg or .pdf extension",
            path.display()
        )
    })?;
    // A figure holding only a message, of one line or several: nothing
    // could be plotted.
    let lines: Option<Vec<&str>> = figure
        .shapes
        .iter()
        .map(|shape| match shape {
            stamp_plot::Shape::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    if let Some(lines) = lines.filter(|lines| figure.regions.is_empty() && !lines.is_empty()) {
        eprintln!("warning: the plot is empty: {}", lines.join(" "));
    }
    let _task = Task::start(&format!("Writing {}", path.display()));
    let bytes = export(figure, format, dpi).map_err(|e| e.to_string())?;
    fs::write(path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn write_table(path: Option<&Path>, table: &Table) -> CliResult {
    write_output(path, &table.to_tsv())
}

/// Write a table row by row to a file, or else to standard output, as
/// `write` produces it, showing its progress: tables with a column for every
/// sample are too large to build whole in memory first.
fn write_streamed(
    path: Option<&Path>,
    write: impl FnOnce(&mut dyn Write, &mut dyn FnMut(usize, usize)) -> std::io::Result<()>,
) -> CliResult {
    let task = Task::start("Writing the results table");
    let mut progress = |done, total| task.count(done, total);
    match path {
        Some(path) => {
            let failed = |e: std::io::Error| format!("cannot write {}: {e}", path.display());
            let file = fs::File::create(path).map_err(failed)?;
            let mut out = std::io::BufWriter::new(file);
            write(&mut out, &mut progress)
                .and_then(|()| out.flush())
                .map_err(failed)
        }
        None => {
            let mut out = std::io::BufWriter::new(std::io::stdout().lock());
            stdout_result(write(&mut out, &mut progress).and_then(|()| out.flush()))
        }
    }
}

/// File name of a path, for converters that name samples after their files.
fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn convert(format: ConvertFormat) -> CliResult {
    let task = Task::start("Converting");
    let (spf, output) = match format {
        ConvertFormat::Mothur {
            taxonomy,
            groups,
            names,
            output,
        } => {
            let names = names.as_deref().map(read_text).transpose()?;
            let spf = mothur::to_spf(
                &read_text(&taxonomy)?,
                &read_text(&groups)?,
                names.as_deref(),
            );
            (core(spf)?, output)
        }
        ConvertFormat::Biom {
            input,
            metadata_field,
            output,
        } => (
            core(biom::to_spf(
                &read_bytes(&input)?,
                metadata_field.as_deref(),
            ))?,
            output,
        ),
        ConvertFormat::Profiles {
            inputs,
            format,
            output,
        } => {
            let (names, texts) = read_any_profiles(&inputs, format)?;
            let files = named(&names, &texts);
            let spf = match format {
                Some(format) => core(format.to_spf(&files))?,
                None => match core(profiler::combine(&files))? {
                    Some((_, spf)) => spf,
                    None => {
                        let other = files
                            .iter()
                            .find(|f| ProfilerFormat::detect(f.text).is_none())
                            .map_or("a file", |f| f.name);
                        return Err(format!(
                            "{other} is not a profile written by SingleM, Sandpiper, mOTUs, \
                             MetaPhlAn, Kraken, Bracken, HUMAnN or PICRUSt2, or an IMG/M \
                             function table"
                        ));
                    }
                },
            };
            (spf, output)
        }
        ConvertFormat::Singlem { inputs, output } => {
            let (names, texts) = read_profiles(&inputs, ProfilerFormat::SingleM)?;
            (core(singlem::to_spf(&named(&names, &texts)))?, output)
        }
        ConvertFormat::Sandpiper { inputs, output } => {
            let (names, texts) = read_profiles(&inputs, ProfilerFormat::Sandpiper)?;
            (core(sandpiper::to_spf(&named(&names, &texts)))?, output)
        }
        ConvertFormat::Cog {
            input,
            assign_to_each_code,
            output,
        } => {
            let treatment = if assign_to_each_code {
                cog::MultiCodeTreatment::AssignToEachCode
            } else {
                cog::MultiCodeTreatment::AsFeature
            };
            (
                core(cog::append_categories(&read_text(&input)?, treatment))?,
                output,
            )
        }
    };

    // Tell the user now if STAMP will not be able to load the result.
    task.set("Checking the profile", 0, 0);
    let problem = ProfileTree::read(&spf).err();
    drop(task);
    if let Some(problem) = problem {
        eprintln!("warning: the converted profile cannot be loaded by STAMP as it is: {problem}");
    }
    write_output(output.output.as_deref(), &spf)
}

fn read_named(paths: &[std::path::PathBuf]) -> CliResult<(Vec<String>, Vec<String>)> {
    let _task = Task::start(&format!("Reading {} files", paths.len()));
    let names = paths.iter().map(|p| file_name(p)).collect();
    let texts = paths
        .iter()
        .map(|p| read_text(p))
        .collect::<CliResult<Vec<String>>>()?;
    Ok((names, texts))
}

/// Read SingleM or Sandpiper profiles given as files or directories; from a
/// directory, only the files that are profiles of this format.
fn read_profiles(
    paths: &[std::path::PathBuf],
    format: ProfilerFormat,
) -> CliResult<(Vec<String>, Vec<String>)> {
    let (mut names, mut texts) = (Vec::new(), Vec::new());
    for path in paths {
        let (n, t) = if path.is_dir() {
            let (n, t) = read_directory(path, format.name(), |f| f == format)?;
            if n.is_empty() {
                return Err(format!(
                    "{} holds no {} profiles",
                    path.display(),
                    format.name()
                ));
            }
            (n, t)
        } else {
            read_named(std::slice::from_ref(path))?
        };
        names.extend(n);
        texts.extend(t);
    }
    Ok((names, texts))
}

/// Read profiles of any of the formats, given as files or directories. From
/// a directory, the files of `format`, or without it the profiles of the one
/// format the directory holds.
fn read_any_profiles(
    paths: &[std::path::PathBuf],
    format: Option<ProfilerFormat>,
) -> CliResult<(Vec<String>, Vec<String>)> {
    let (mut names, mut texts) = (Vec::new(), Vec::new());
    for path in paths {
        let (n, t) = if path.is_dir() {
            let kind = format.map_or("taxonomic or functional", ProfilerFormat::name);
            let (n, t) = read_directory(path, kind, |f| format.is_none_or(|g| g == f))?;
            let formats = profiler::formats_of(&named(&n, &t));
            if formats.len() > 1 {
                let kinds: Vec<String> = formats
                    .iter()
                    .map(|(f, count)| format!("{count} {}", f.name()))
                    .collect();
                return Err(format!(
                    "{} holds profiles of several kinds ({}); choose one with --format",
                    path.display(),
                    kinds.join(", ")
                ));
            }
            if n.is_empty() {
                return Err(format!("{} holds no {kind} profiles", path.display()));
            }
            (n, t)
        } else {
            read_named(std::slice::from_ref(path))?
        };
        names.extend(n);
        texts.extend(t);
    }
    Ok((names, texts))
}

fn named<'a>(names: &'a [String], texts: &'a [String]) -> Vec<NamedText<'a>> {
    names
        .iter()
        .zip(texts)
        .map(|(name, text)| NamedText { name, text })
        .collect()
}

/// The histogram of an analysis's p-values, `(uncorrected, corrected)` for
/// each feature: the corrected ones unless `--plot-uncorrected-p-values`.
fn p_value_histogram_figure(
    p_values: impl Iterator<Item = (f64, f64)>,
    correction: stamp_core::stats::correction::Correction,
    plot: &PlotArgs,
) -> stamp_plot::Figure {
    let uncorrected = plot.plot_uncorrected_p_values;
    let values: Vec<f64> = p_values
        .map(|(p, q)| if uncorrected { p } else { q })
        .collect();
    stamp_plot::histogram::p_value_histogram(
        &values,
        &stamp_plot::histogram::PValueOptions {
            label: PValueKind::shown(correction, !uncorrected)
                .label()
                .to_string(),
            width: plot.plot_width,
            height: plot.plot_height.unwrap_or(7.0),
            ..Default::default()
        },
    )
}
