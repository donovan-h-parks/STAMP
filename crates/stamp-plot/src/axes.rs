//! Drawing of plot frames: axis lines, ticks, labels, legends and markers.

use crate::axis::{LinearScale, Ticks};
use crate::figure::{Color, Figure, HAlign, Stroke, TextStyle, VAlign};
use crate::text;

pub const INCH: f64 = 72.0;

/// Default size, in points, of the titles particular to a kind of plot (a
/// feature's name above its bar plot, say).
pub const TITLE_SIZE: f64 = 9.0;
/// Default size, in points, of other text particular to a kind of plot:
/// notes, statistics written on the plot, and labels inside it.
pub const NOTE_SIZE: f64 = 8.0;

/// Font sizes, in points, of the text that every plot shares. The sizes in
/// force while a figure is built are set with [`with_fonts`]; text that is
/// particular to one kind of plot is sized by that plot's options instead.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Fonts {
    /// Numbers and names at the ticks of an axis.
    pub tick: f64,
    /// The name of an axis.
    pub axis_label: f64,
    /// The text of a legend.
    pub legend: f64,
    /// The font of all plot text.
    pub family: crate::text::PlotFont,
}

impl Default for Fonts {
    fn default() -> Self {
        Fonts {
            tick: 8.0,
            axis_label: 9.0,
            legend: 9.0,
            family: crate::text::PlotFont::default(),
        }
    }
}

thread_local! {
    static FONTS: std::cell::Cell<Fonts> = std::cell::Cell::new(Fonts::default());
}

/// The shared font sizes in force.
pub fn fonts() -> Fonts {
    FONTS.with(std::cell::Cell::get)
}

/// Build something, a figure, with the shared font sizes `fonts`; the sizes
/// in force before are restored afterwards, even if building panics.
pub fn with_fonts<R>(fonts: Fonts, build: impl FnOnce() -> R) -> R {
    struct Restore(Fonts);
    impl Drop for Restore {
        fn drop(&mut self) {
            FONTS.with(|f| f.set(self.0));
        }
    }
    let _restore = Restore(FONTS.with(|f| f.replace(fonts)));
    build()
}

/// The white space every plot leaves between what it draws and each edge
/// of its figure: a tenth of an inch (ten pixels in a PNG of 100 dots per
/// inch, seven on screen at 100% zoom).
pub const FIGURE_MARGIN: f64 = 7.2;

/// What [`fitted`] keeps while a plot is being built.
#[derive(Clone, Copy)]
struct Fit {
    /// The room added to a figure's set width and height.
    extra: (f64, f64),
    /// The width and height the plot took from its settings ([`set_width`],
    /// [`set_height`]), in points; `None` for one that follows what the
    /// plot draws.
    set: (Option<f64>, Option<f64>),
    /// The least room across and down the plot said it has beyond what it
    /// needs ([`room`]); negative where it is short.
    spare: (f64, f64),
    /// The plot's shape is fixed and both its width and height are limits
    /// ([`SizedBy::Smaller`]): its figure is cut to it, smaller than one
    /// of them.
    shaped: bool,
}

thread_local! {
    static FIT: std::cell::Cell<Option<Fit>> = const { std::cell::Cell::new(None) };
}

/// The width in points of a figure whose settings ask for `inches`. A plot
/// takes the width of its figure from here (or from
/// [`Figure::with_size_inches`]), so that [`fitted`] can hold the figure to
/// that width: it gives the plot the room that would otherwise be white
/// space beside it, and takes away the room of what the plot draws outside
/// the figure it laid out (a legend beside the plot).
pub fn set_width(inches: f64) -> f64 {
    let points = inches * 72.0;
    let extra = FIT.with(|fit| {
        let mut state = fit.get();
        if let Some(state) = &mut state {
            state.set.0.get_or_insert(points);
        }
        fit.set(state);
        state.map_or(0.0, |state| state.extra.0)
    });
    (points + extra).max(1.0)
}

/// The height in points of a figure whose settings ask for `inches`; see
/// [`set_width`].
pub fn set_height(inches: f64) -> f64 {
    let points = inches * 72.0;
    let extra = FIT.with(|fit| {
        let mut state = fit.get();
        if let Some(state) = &mut state {
            state.set.1.get_or_insert(points);
        }
        fit.set(state);
        state.map_or(0.0, |state| state.extra.1)
    });
    (points + extra).max(1.0)
}

/// Which of the width and height set for a plot of fixed shape (a square
/// of cells) decides how large it is drawn. The other cannot be met as
/// well: the figure is as wide, or as high, as the plot then comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum SizedBy {
    /// Both are limits: the plot is as large as fits in the two, and the
    /// figure is smaller than one of them.
    #[default]
    Smaller,
    /// The figure is as wide as set, and as high as the plot needs.
    Width,
    /// The figure is as high as set, and as wide as the plot needs.
    Height,
}

impl SizedBy {
    /// A figure of the width and height in inches that a plot's settings
    /// ask for; the one that does not decide the size is only a start,
    /// which [`SizedBy::close`] replaces.
    pub fn figure(self, width: f64, height: f64) -> Figure {
        match self {
            SizedBy::Smaller => {
                FIT.with(|fit| {
                    if let Some(mut state) = fit.get() {
                        state.shaped = true;
                        fit.set(Some(state));
                    }
                });
                Figure::with_size_inches(width, height)
            }
            SizedBy::Width => Figure::new(set_width(width), height * 72.0),
            SizedBy::Height => Figure::new(width * 72.0, set_height(height)),
        }
    }

    /// The side of a square with `across` and `down` of room.
    pub fn side(self, across: f64, down: f64) -> f64 {
        match self {
            SizedBy::Smaller => across.min(down),
            SizedBy::Width => across,
            SizedBy::Height => down,
        }
    }

    /// What [`room`] is told when the square needs `least` each way:
    /// the room to spare across and down, of which only what decides the
    /// size can be short.
    pub fn spare(self, across: f64, down: f64, least: f64) -> (f64, f64) {
        match self {
            SizedBy::Smaller => (across - least, down - least),
            SizedBy::Width => (across - least, f64::INFINITY),
            SizedBy::Height => (f64::INFINITY, down - least),
        }
    }

    /// Make `figure` as wide, or as high, as a square of `side` needs,
    /// where it had `across` and `down` of room and that length does not
    /// decide the size. The plot is laid out from the left and the top.
    pub fn close(self, figure: &mut Figure, across: f64, down: f64, side: f64) {
        match self {
            SizedBy::Smaller => {}
            SizedBy::Width => figure.height -= down - side,
            SizedBy::Height => figure.width -= across - side,
        }
    }
}

/// Whether a plot has room to be drawn: `width` and `height` are the room
/// in points it has across and down beyond the least it can be drawn in
/// (negative where it is short; infinite for a direction that sets no
/// limit). A plot calls this where it decides whether its figure is large
/// enough and shows a message when it is not. From what is short,
/// [`fitted`] works out the smallest figure the plot fits in, and its
/// message names that size instead.
pub fn room(width: f64, height: f64) -> bool {
    FIT.with(|fit| {
        if let Some(mut state) = fit.get() {
            state.spare = (state.spare.0.min(width), state.spare.1.min(height));
            fit.set(Some(state));
        }
    });
    width >= 0.0 && height >= 0.0
}

/// The figure `build` makes, with [`FIGURE_MARGIN`] of white space between
/// what it draws and each of its edges, whatever margins the plot itself
/// leaves, and no larger than its settings ask.
///
/// A plot whose width or height is set (not worked out from the rows or
/// columns it draws) is held to that size, with everything it draws
/// inside it: it is built again with the white space beyond the margin
/// added to that size, so that the plot grows into it, or with the room
/// of what reached outside the figure (a legend beside the plot, names
/// longer than the room left for them) taken away, and then cut back.
/// Where what is drawn does not grow with the figure (a map or an
/// ordination with a fixed scale, a square of cells), and for sizes that
/// follow the content, the figure is cut to what is drawn and the margin,
/// so it can be smaller than asked but not larger.
///
/// A plot that cannot be drawn in the size set (it says so with [`room`],
/// or what it draws stays larger however little room the plot is given)
/// becomes a message naming the smallest width and height it can be drawn
/// in ([`too_small`]). A figure that holds only text (a message in place
/// of a plot) is left as it is.
///
/// Text is measured here, so this is called with the plot's fonts in
/// force ([`with_fonts`]). A call inside another builds once: the outer
/// one fits.
pub fn fitted(mut build: impl FnMut() -> Figure) -> Figure {
    if FIT.with(std::cell::Cell::get).is_some() {
        return build();
    }
    // The tests of this crate look at plots as they lay themselves out,
    // unless they ask for the fitting ([`fitting`]).
    #[cfg(test)]
    if !FIT_IN_TESTS.with(std::cell::Cell::get) {
        return build();
    }
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) {
            FIT.with(|fit| fit.set(None));
        }
    }
    let _clear = Clear;
    let built = std::cell::Cell::new(0_usize);
    let mut run = |extra: (f64, f64)| {
        built.set(built.get() + 1);
        FIT.with(|fit| {
            fit.set(Some(Fit {
                extra,
                set: (None, None),
                spare: (f64::INFINITY, f64::INFINITY),
                shaped: false,
            }))
        });
        let figure = build();
        let fit = FIT.with(std::cell::Cell::get).expect("set above");
        (figure, fit)
    };
    let first = run((0.0, 0.0));
    let set = first.1.set;
    let shaped = first.1.shaped;
    let asked = (set.0.unwrap_or(0.0), set.1.unwrap_or(0.0));
    let is_set = (set.0.is_some(), set.1.is_some());
    let mut figure = match fit_in(&mut run, asked, is_set, asked, Some(first)) {
        Fitted::Fits(figure) => figure,
        Fitted::Message(figure) => return figure,
        Fitted::Needs(needed) => {
            return match least_size(&mut run, &built, asked, is_set, needed) {
                Ok(needed) => too_small(set, needed),
                Err(message) => *message,
            }
        }
    };
    // The figure is the size set, with the plot in the middle of whatever
    // room it could not take up (a layout that jumps past the size leaves
    // a few points). Only a plot of fixed shape held to both a width and
    // a height is cut smaller than one of them.
    cut(&mut figure, set, !shaped);
    figure.set_size = set;
    figure
}

/// What came of fitting a plot in a figure of one size ([`fit_in`]).
enum Fitted {
    /// The plot, no larger than the size where that is set; not yet cut
    /// to its margins.
    Fits(Figure),
    /// A message in place of the plot that is not for want of room.
    Message(Figure),
    /// The plot cannot be drawn in that size: it takes at least this
    /// width and height (an estimate; the size on trial where that way
    /// there was room).
    Needs((f64, f64)),
}

/// Build a plot and measure it: `run` is given the room to add to the set
/// width and height, and gives the figure and what the plot reported.
type Run<'a> = &'a mut dyn FnMut((f64, f64)) -> (Figure, Fit);

/// Fit a plot in a figure of the size `trial` (in points, across and
/// down; only the directions in `is_set` are held to it): build it with
/// more or less room than `trial` until what it draws, with the margin, is
/// that size. `asked` is the size the plot's settings ask for, which `run`
/// adds to, and `first` the plot as built with no room added, where that
/// has been done.
fn fit_in(
    run: Run,
    asked: (f64, f64),
    is_set: (bool, bool),
    trial: (f64, f64),
    first: Option<(Figure, Fit)>,
) -> Fitted {
    use crate::figure::Shape;
    // How close a set size is brought to what was asked: within this, the
    // margins take the difference.
    const CLOSE: f64 = 0.5;
    // The most times the plot is built. Most plots are right after two.
    const MOST: usize = 10;
    // The size of a figure cut to what it draws and the margin.
    let cut_size = |figure: &Figure| {
        let plot = figure
            .shapes
            .iter()
            .any(|shape| !matches!(shape, Shape::Text { .. }));
        let (left, top, right, bottom) = content_bounds(figure).filter(|_| plot)?;
        Some((
            right - left + 2.0 * FIGURE_MARGIN,
            bottom - top + 2.0 * FIGURE_MARGIN,
        ))
    };
    let base = (trial.0 - asked.0, trial.1 - asked.1);
    // The room given to the plot beyond the size on trial, and the least
    // it can be given: less, and the plot said it was short ([`room`]).
    let mut given = (0.0, 0.0);
    let mut least = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut adjusting = is_set;
    let mut last: Option<((f64, f64), (f64, f64))> = None;
    let short = |set: bool, spare: f64| {
        if set && spare.is_finite() {
            (-spare).max(0.0)
        } else {
            0.0
        }
    };
    // The room given at each build so far, and the most of it among the
    // builds that were within the size on trial: a plot whose layout jumps
    // (a note that wraps, a legend that moves) can go back and forth
    // across that size, and is then left a little smaller than it.
    let mut tried: Vec<(f64, f64)> = Vec::new();
    let mut within: Option<(f64, f64)> = None;
    // The most room given each way with the plot within the size that way.
    let mut widest: (Option<f64>, Option<f64>) = (None, None);
    let (mut figure, mut fit) = first.unwrap_or_else(|| run(base));
    for built in 1.. {
        let Some(size) = cut_size(&figure) else {
            // A message. Where it is for want of room in a size that is
            // set, the plot is given the room it is short of.
            let short = (short(is_set.0, fit.spare.0), short(is_set.1, fit.spare.1));
            if short == (0.0, 0.0) {
                return Fitted::Message(figure);
            }
            if built >= MOST {
                return Fitted::Needs((trial.0 + short.0, trial.1 + short.1));
            }
            if short.0 > 0.0 {
                least.0 = given.0 + short.0 + 0.05;
                given.0 = least.0;
            }
            if short.1 > 0.0 {
                least.1 = given.1 + short.1 + 0.05;
                given.1 = least.1;
            }
            last = None;
            (figure, fit) = run((base.0 + given.0, base.1 + given.1));
            continue;
        };
        // How one direction is moved towards the size on trial: the room
        // to add, and whether the plot is still being adjusted that way.
        let step = |set: bool, adjusting: bool, trial: f64, size: f64, last: Option<(f64, f64)>| {
            if !set {
                return (0.0, false);
            }
            let over = size - trial;
            // Whether what is drawn followed the room it was last given.
            let followed = last.is_none_or(|(before, added)| {
                added == 0.0 || (size - before) * added.signum() >= 0.25 * added.abs()
            });
            match last {
                // What is drawn did not shrink and is still too large: it
                // may be limited the other way (a square), so more is taken.
                Some((_, added)) if !followed && over > CLOSE => (2.0 * added.min(-over), true),
                // It did not grow: its shape is fixed, and it is left
                // smaller than asked.
                _ if !followed => (0.0, false),
                _ if adjusting && over.abs() > CLOSE => (-over, true),
                _ => (0.0, adjusting),
            }
        };
        let (add_x, on_x) = step(
            is_set.0,
            adjusting.0,
            trial.0,
            size.0,
            last.map(|(size, added)| (size.0, added.0)),
        );
        let (add_y, on_y) = step(
            is_set.1,
            adjusting.1,
            trial.1,
            size.1,
            last.map(|(size, added)| (size.1, added.1)),
        );
        adjusting = (on_x, on_y);
        // Not less room than the plot can be drawn in.
        let add = (add_x.max(least.0 - given.0), add_y.max(least.1 - given.1));
        let over = |set: bool, trial: f64, size: f64| set && size > trial + 1.0;
        let over = (
            over(is_set.0, trial.0, size.0),
            over(is_set.1, trial.1, size.1),
        );
        let next = (given.0 + add.0, given.1 + add.1);
        // Back where it has been: the layout jumps across the size.
        let again = tried
            .iter()
            .any(|been| (been.0 - next.0).abs() < 0.25 && (been.1 - next.1).abs() < 0.25);
        let most = |best: Option<f64>, given: f64| Some(best.map_or(given, |best| best.max(given)));
        if !over.0 {
            widest.0 = most(widest.0, given.0);
        }
        if !over.1 {
            widest.1 = most(widest.1, given.1);
        }
        if add == (0.0, 0.0) || again || built >= MOST {
            let fits = !(over.0 || over.1);
            if add == (0.0, 0.0) && fits {
                return Fitted::Fits(figure);
            }
            // Not settled: the most room each way that kept the plot
            // within the size, if together they still do; else the
            // largest of the plots that were within it.
            let settled = (widest.0.unwrap_or(given.0), widest.1.unwrap_or(given.1));
            if settled == given && fits {
                return Fitted::Fits(figure);
            }
            if add != (0.0, 0.0) && settled != given {
                let (figure, _) = run((base.0 + settled.0, base.1 + settled.1));
                let fits = cut_size(&figure).is_some_and(|size| {
                    !(is_set.0 && size.0 > trial.0 + 1.0 || is_set.1 && size.1 > trial.1 + 1.0)
                });
                if fits {
                    return Fitted::Fits(figure);
                }
            }
            if let Some(best) = within.filter(|_| add != (0.0, 0.0)) {
                return Fitted::Fits(run((base.0 + best.0, base.1 + best.1)).0);
            }
            if fits {
                return Fitted::Fits(figure);
            }
            // Larger than the size on trial where nothing more can be
            // taken from the plot: that much is needed.
            return Fitted::Needs((
                if over.0 { size.0 } else { trial.0 },
                if over.1 { size.1 } else { trial.1 },
            ));
        }
        tried.push(given);
        if !(over.0 || over.1) && within.is_none_or(|best| given.0 + given.1 > best.0 + best.1) {
            within = Some(given);
        }
        given = next;
        last = Some((size, add));
        (figure, fit) = run((base.0 + given.0, base.1 + given.1));
    }
    unreachable!("the loop returns")
}

/// The width and height named as the least a plot can be drawn in are
/// whole numbers of this: a twentieth of an inch.
const SIZE_STEP: f64 = 3.6;

/// The least width and height, in points, that a plot which does not fit
/// in the size `asked` can be drawn in, starting from the estimate
/// `needed` of [`fit_in`]: first a size it does fit in, then, one
/// direction at a time, the smallest multiple of [`SIZE_STEP`] that it
/// still fits in (the estimate is usually that already, which one more
/// fitting a step smaller shows). The size given was fitted in, the way a
/// plot set to it would be, unless that took too many builds. `Err` holds
/// the message of a plot that turned out not to be drawn for another
/// reason.
fn least_size(
    run: Run,
    built: &std::cell::Cell<usize>,
    asked: (f64, f64),
    is_set: (bool, bool),
    needed: (f64, f64),
) -> Result<(f64, f64), Box<Figure>> {
    // The most times the plot is built before the search settles for the
    // size it has.
    const MOST: usize = 60;
    let up = |points: f64| (points / SIZE_STEP - 1e-6).ceil() * SIZE_STEP;
    let fits = |run: Run, size: (f64, f64)| match fit_in(run, asked, is_set, size, None) {
        Fitted::Fits(_) => Ok(None),
        Fitted::Needs(needed) => Ok(Some(needed)),
        Fitted::Message(message) => Err(Box::new(message)),
    };
    // A size it fits in: the size asked where that does, a whole number
    // of steps where more is needed.
    let more = |size: f64, needed: f64| {
        if needed > size {
            up(needed).max(up(size + 1e-3))
        } else {
            size
        }
    };
    let mut size = (more(asked.0, needed.0), more(asked.1, needed.1));
    let mut found = false;
    for _ in 0..12 {
        match fits(run, size)? {
            None => {
                found = true;
                break;
            }
            Some(needed) => {
                let next = (more(size.0, needed.0), more(size.1, needed.1));
                size = if next == size {
                    // No estimate of more: a step each way that is set.
                    let step = |set: bool, size: f64| if set { up(size + 1e-3) } else { size };
                    (step(is_set.0, size.0), step(is_set.1, size.1))
                } else {
                    next
                };
            }
        }
    }
    if !found {
        return Ok(size);
    }
    // The least of each, the other as found so far: steps down, twice as
    // far each time, until it no longer fits, then halving between.
    for across in [true, false] {
        let (asked_one, most) = if across {
            (asked.0, size.0)
        } else {
            (asked.1, size.1)
        };
        if most <= asked_one {
            continue;
        }
        let with = |size: (f64, f64), one: f64| {
            if across {
                (one, size.1)
            } else {
                (size.0, one)
            }
        };
        // In steps: the least that is more than the size asked, the
        // largest known not to fit, and the smallest known to fit.
        let first = (asked_one / SIZE_STEP + 1e-6).floor() + 1.0;
        let mut high = (most / SIZE_STEP).round();
        let mut low = None;
        let mut down = 1.0;
        while low.is_none() && high > first && built.get() < MOST {
            let next = (high - down).max(first);
            if fits(run, with(size, next * SIZE_STEP))?.is_none() {
                high = next;
                down *= 2.0;
            } else {
                low = Some(next);
            }
        }
        match low {
            Some(mut low) => {
                while high - low > 1.0 && built.get() < MOST {
                    let middle = ((low + high) / 2.0).floor();
                    if fits(run, with(size, middle * SIZE_STEP))?.is_none() {
                        high = middle;
                    } else {
                        low = middle;
                    }
                }
                size = with(size, high * SIZE_STEP);
            }
            // Down to the first step above the size asked: that size
            // itself may do, now that the other is large enough.
            None if built.get() < MOST && fits(run, with(size, asked_one))?.is_none() => {
                size = with(size, asked_one);
            }
            None => size = with(size, high * SIZE_STEP),
        }
    }
    Ok(size)
}

/// The message shown in place of a plot that does not fit in the size its
/// settings ask for (`set`, in points; `None` for a width or height that
/// follows what is drawn): it names the least width and height the plot
/// can be drawn in (`needed`, in points), in inches rounded up to the
/// next twentieth.
pub fn too_small(set: (Option<f64>, Option<f64>), needed: (f64, f64)) -> Figure {
    let inches = |points: f64| (points / SIZE_STEP - 1e-6).ceil() * SIZE_STEP / 72.0;
    let more = |set: Option<f64>, needed: f64| {
        set.filter(|&set| needed > set + 1e-9)
            .map(|_| format!("{:.2} in", inches(needed)))
    };
    let needs = match (more(set.0, needed.0), more(set.1, needed.1)) {
        (Some(width), Some(height)) => {
            format!("It needs a width of at least {width} and a height of at least {height}.")
        }
        (Some(width), None) => format!("It needs a width of at least {width}."),
        (None, Some(height)) => format!("It needs a height of at least {height}."),
        (None, None) => String::new(),
    };
    Figure::message(&format!(
        "The plot does not fit in the figure size set.\n{needs}"
    ))
}

/// Cut a figure to what it draws and [`FIGURE_MARGIN`] around it, moving
/// everything in it. A width or height given in `keep` is kept exactly,
/// with what is drawn in the middle, if the cut comes within a point of
/// it. A figure that holds only text (a message) is left as it is.
/// [`fitted`] does this last; a plot whose size follows what it draws
/// (the custom plots) needs no more.
pub fn cut_to_margin(figure: &mut Figure, keep: (Option<f64>, Option<f64>)) {
    cut(figure, keep, false);
}

/// [`cut_to_margin`]; with `fill`, a width or height in `keep` is kept
/// whenever what is drawn is no larger, however much smaller it is.
fn cut(figure: &mut Figure, keep: (Option<f64>, Option<f64>), fill: bool) {
    use crate::figure::Shape;
    let plot = figure
        .shapes
        .iter()
        .any(|shape| !matches!(shape, Shape::Text { .. }));
    let Some((left, top, right, bottom)) = content_bounds(figure).filter(|_| plot) else {
        return;
    };
    let fit_axis = |low: f64, high: f64, keep: Option<f64>| {
        let size = high - low + 2.0 * FIGURE_MARGIN;
        match keep {
            Some(kept) if (size - kept).abs() <= 1.0 || fill && size < kept => {
                (FIGURE_MARGIN - low + (kept - size) / 2.0, kept)
            }
            _ => (FIGURE_MARGIN - low, size),
        }
    };
    let (dx, width) = fit_axis(left, right, keep.0);
    let (dy, height) = fit_axis(top, bottom, keep.1);
    figure.translate(dx, dy);
    figure.width = width;
    figure.height = height;
}

#[cfg(test)]
thread_local! {
    static FIT_IN_TESTS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Run a test with plots fitted to their margins, as they are outside the
/// tests of this crate.
#[cfg(test)]
pub(crate) fn fitting<R>(run: impl FnOnce() -> R) -> R {
    FIT_IN_TESTS.with(|on| on.set(true));
    let result = run();
    FIT_IN_TESTS.with(|on| on.set(false));
    result
}

thread_local! {
    /// Horizontal and vertical grid lines.
    static GRID: std::cell::Cell<(bool, bool)> = const { std::cell::Cell::new((false, false)) };
}

/// Color of grid lines.
pub const GRID_COLOR: Color = Color::rgb(0xe4, 0xe4, 0xe4);

/// True if axes are drawing horizontal grid lines, at the ticks of a
/// vertical axis of numbers ([`with_grids`]).
pub fn horizontal_grid() -> bool {
    GRID.with(std::cell::Cell::get).0
}

/// True if axes are drawing vertical grid lines, at the ticks of a
/// horizontal axis of numbers ([`with_grids`]).
pub fn vertical_grid() -> bool {
    GRID.with(std::cell::Cell::get).1
}

/// Build something, a figure, with grid lines in both directions or none
/// ([`with_grids`]).
pub fn with_grid<R>(on: bool, build: impl FnOnce() -> R) -> R {
    with_grids(on, on, build)
}

/// Build something, a figure, with or without horizontal and vertical grid
/// lines: pale lines across the plot at the numbered ticks of its axes,
/// beneath everything else. What was in force before is restored
/// afterwards, even if building panics.
pub fn with_grids<R>(horizontal: bool, vertical: bool, build: impl FnOnce() -> R) -> R {
    struct Restore((bool, bool));
    impl Drop for Restore {
        fn drop(&mut self) {
            GRID.with(|g| g.set(self.0));
        }
    }
    let _restore = Restore(GRID.with(|g| g.replace((horizontal, vertical))));
    build()
}

/// True if a tick label is a number, so that its axis is one of values
/// rather than of names.
fn is_number(label: &str) -> bool {
    let plain = label.trim().replace('\u{2212}', "-").replace(',', "");
    let plain = plain.strip_suffix('%').unwrap_or(&plain);
    !plain.is_empty() && plain.parse::<f64>().is_ok()
}

/// A grid line, beneath everything drawn so far.
fn grid_line(figure: &mut Figure, from: (f64, f64), to: (f64, f64)) {
    figure.shapes.insert(
        0,
        crate::figure::Shape::Line {
            points: vec![from, to],
            stroke: Stroke::solid(GRID_COLOR, 0.5),
        },
    );
}

/// A metadata field's name as written on a plot: underscores read as
/// spaces ("Mountain_range" is "Mountain range").
pub fn field_label(name: &str) -> String {
    name.replace('_', " ")
}

/// Text at the ticks of an axis.
pub fn tick_style() -> TextStyle {
    TextStyle::new(fonts().tick)
}

/// The name of an axis.
/// The name of a group as a plot writes it: shortened to `truncate`
/// characters (see [`text::truncate`]) and, when `size` is given, followed
/// by the number of its samples in parentheses, "Greenland (7)". Plots
/// give the size when their *Show samples in group* option is on.
pub fn group_label(name: &str, truncate: Option<usize>, size: Option<usize>) -> String {
    let name = match truncate {
        Some(length) => text::truncate(name, length),
        None => name.to_string(),
    };
    match size {
        Some(samples) => format!("{name} ({samples})"),
        None => name,
    }
}

/// The group an entry of a legend names, where the entry may be a name
/// written by [`group_label`] with the group's size after it: the entry
/// itself if `is_group` knows it, else the entry without its " (7)" if
/// that is a group. (A group whose own name ends in a number in
/// parentheses is found first, as itself.)
pub fn group_of_label(entry: &str, is_group: impl Fn(&str) -> bool) -> Option<&str> {
    if is_group(entry) {
        return Some(entry);
    }
    let (name, size) = entry.strip_suffix(')')?.rsplit_once(" (")?;
    (!size.is_empty() && size.bytes().all(|b| b.is_ascii_digit()) && is_group(name)).then_some(name)
}

/// An axis title, marked as logarithmic when the axis is.
pub fn scale_label(label: &str, log: bool) -> String {
    if log {
        format!("{label} (log scale)")
    } else {
        label.to_string()
    }
}

pub fn axis_label_style() -> TextStyle {
    TextStyle::new(fonts().axis_label)
}

/// The text of a legend.
pub fn legend_style() -> TextStyle {
    TextStyle::new(fonts().legend)
}

/// Height of a line of text of a size.
pub fn line_height(size: f64) -> f64 {
    text::ascent(size) + text::descent(size)
}
/// Default color of axis lines and ticks.
pub const AXES_COLOR: Color = Color::rgb(0x7f, 0x7f, 0x7f);
pub const TICK_LENGTH: f64 = 4.0;
pub const TICK_PAD: f64 = 4.0;

/// Colors given to groups, in order. The first ten are STAMP v2's (which
/// drew every further group black); the next ten are the strong colors of
/// Tableau 10 without its grey, which the first ten already have, and a
/// yellow from ColorBrewer's Set3, so that twenty groups are told apart.
/// Groups beyond the twentieth take the colors again from the start
/// ([`group_color`]); plots with markers also give them other shapes.
pub const GROUP_COLORS: [Color; 20] = [
    Color::rgb(128, 177, 211),
    Color::rgb(253, 180, 98),
    Color::rgb(179, 222, 105),
    Color::rgb(190, 186, 218),
    Color::rgb(141, 211, 199),
    Color::rgb(251, 128, 114),
    Color::rgb(252, 205, 229),
    Color::rgb(127, 127, 127),
    Color::rgb(188, 128, 189),
    Color::rgb(204, 235, 197),
    Color::rgb(31, 119, 180),
    Color::rgb(255, 127, 14),
    Color::rgb(44, 160, 44),
    Color::rgb(214, 39, 40),
    Color::rgb(148, 103, 189),
    Color::rgb(140, 86, 75),
    Color::rgb(227, 119, 194),
    Color::rgb(188, 189, 34),
    Color::rgb(23, 190, 207),
    Color::rgb(255, 237, 111),
];

/// Color of the group at `index`: the palette's colors in order, again
/// from the start after the twentieth.
pub fn group_color(index: usize) -> Color {
    GROUP_COLORS[index % GROUP_COLORS.len()]
}

/// The colors of the groups, chosen in the Groups section of the window:
/// STAMP's own list ([`GROUP_COLORS`]) or one of the lists of colors the
/// composition bar plot offers for features. A group takes the color at
/// its place among the groups in alphabetical order, from the start again
/// after the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum GroupPalette {
    #[default]
    Standard,
    Classic,
    ClassicMuted,
    Paired,
    Pastel,
    Vivid,
    /// Written `ColourBlindSafe` in settings saved before the spelling
    /// changed, which are still read.
    #[serde(alias = "ColourBlindSafe")]
    ColorBlindSafe,
}

impl GroupPalette {
    /// In the order they are offered.
    pub const ALL: [GroupPalette; 7] = [
        GroupPalette::Standard,
        GroupPalette::Classic,
        GroupPalette::ClassicMuted,
        GroupPalette::Paired,
        GroupPalette::Pastel,
        GroupPalette::Vivid,
        GroupPalette::ColorBlindSafe,
    ];

    /// The palette of features with the same colors, if any.
    fn feature_palette(self) -> Option<crate::composition::Palette> {
        use crate::composition::Palette;
        match self {
            GroupPalette::Standard => None,
            GroupPalette::Classic => Some(Palette::Classic),
            GroupPalette::ClassicMuted => Some(Palette::ClassicMuted),
            GroupPalette::Paired => Some(Palette::Paired),
            GroupPalette::Pastel => Some(Palette::Pastel),
            GroupPalette::Vivid => Some(Palette::Vivid),
            GroupPalette::ColorBlindSafe => Some(Palette::ColorBlindSafe),
        }
    }

    pub fn name(self) -> &'static str {
        self.feature_palette().map_or("Standard", |p| p.name())
    }

    /// The name with the number of colors: "Standard (20 colors)".
    pub fn label(self) -> String {
        format!("{} ({} colors)", self.name(), self.colors().len())
    }

    pub fn colors(self) -> &'static [Color] {
        self.feature_palette()
            .and_then(|p| p.colors())
            .unwrap_or(&GROUP_COLORS)
    }

    /// The color of the group at `index` (its place in alphabetical order).
    pub fn color(self, index: usize) -> Color {
        let colors = self.colors();
        colors[index % colors.len()]
    }
}

/// How far a continuous color scale reaches when no limits are set for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum ColorRange {
    /// The whole range the values can take: 0 to 1 for the Bray-Curtis
    /// dissimilarity, -1 to 1 for a correlation; from zero to the largest
    /// value where there is no such bound.
    #[default]
    Full,
    /// From the smallest value drawn to the largest.
    Data,
}

/// The ends of a color scale: the `limits` set for it (in the units the
/// scale is drawn in), or else the `full` range or the range of the
/// `data`, as `range` says. Ends the wrong way round are swapped, and a
/// scale of no width is widened.
pub fn color_scale_ends(
    range: ColorRange,
    limits: Option<(f64, f64)>,
    full: (f64, f64),
    data: (f64, f64),
) -> (f64, f64) {
    let (low, high) = match limits.filter(|(a, b)| a.is_finite() && b.is_finite()) {
        Some((a, b)) => (a.min(b), a.max(b)),
        None => match range {
            ColorRange::Full => full,
            ColorRange::Data => data,
        },
    };
    let (low, high) = if low.is_finite() && high.is_finite() {
        (low, high)
    } else {
        (0.0, 1.0)
    };
    if high > low {
        (low, high)
    } else {
        (low, low + low.abs().max(1.0) * 0.1)
    }
}

/// A note for a plot whose groups (or categories) outnumber the palette,
/// so that some share a color; `None` if every one has its own.
pub fn repeated_colors_note(count: usize) -> Option<String> {
    (count > GROUP_COLORS.len()).then(|| {
        format!(
            "{count} groups but {} colors: colors repeat after the {}th",
            GROUP_COLORS.len(),
            GROUP_COLORS.len()
        )
    })
}

/// The rectangle a plot's data is drawn in, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Frame {
    pub fn width(&self) -> f64 {
        self.right - self.left
    }

    pub fn height(&self) -> f64 {
        self.bottom - self.top
    }

    pub fn x_scale(&self, min: f64, max: f64) -> LinearScale {
        LinearScale::new(min, max, self.left, self.right)
    }

    /// A y scale that grows upwards.
    pub fn y_scale(&self, min: f64, max: f64) -> LinearScale {
        LinearScale::new(min, max, self.bottom, self.top)
    }
}

/// How far a name `width` wide, written beneath its tick at `angle`
/// degrees from level, reaches to the left of the tick: half of it when
/// it is written across and centred, `width · cos(angle)` when it is
/// turned to end at the tick, and nothing to speak of when it is upright.
pub(crate) fn name_reach(width: f64, angle: f64) -> f64 {
    if angle <= 0.0 {
        width / 2.0
    } else if angle >= 90.0 {
        0.0
    } else {
        width * angle.to_radians().cos()
    }
}

/// Room to add on the left of a plot so that none of the names beneath it
/// starts left of `edge`. Each name is given as `(tick, reach, moves)`:
/// where its tick is with no room added, how far the name reaches to the
/// left of it ([`name_reach`]), and how far the tick moves to the right
/// for each point of room. A plot that keeps its width moves over whole
/// (`moves` 1); one that narrows to make the room moves its ticks less,
/// the more so the further right they are. Any of the names, not only the
/// first, can reach furthest: a long name in the second place reaches
/// past a short first one.
pub(crate) fn room_for_names(edge: f64, names: impl IntoIterator<Item = (f64, f64, f64)>) -> f64 {
    names
        .into_iter()
        .filter(|&(_, _, moves)| moves > 0.0)
        .map(|(tick, reach, moves)| (edge + reach - tick) / moves)
        .fold(0.0, f64::max)
}

/// The left of the leftmost text whose words start with `prefix`, as its
/// letters take it, for tests that names stay inside the figure.
#[cfg(test)]
pub(crate) fn left_of_text(figure: &crate::figure::Figure, prefix: &str) -> f64 {
    figure
        .shapes
        .iter()
        .filter_map(|s| match s {
            crate::figure::Shape::Text { x, y, text, style } if text.starts_with(prefix) => {
                Some(text_box(*x, *y, text, style).0)
            }
            _ => None,
        })
        .fold(f64::INFINITY, f64::min)
}

/// How x tick labels are turned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LabelRotation {
    Horizontal,
    /// Reading upwards, ending at the tick.
    Vertical,
    /// At 45 degrees, ending at the tick.
    Diagonal,
    /// At this many degrees from level (between 0 and 90), ending at the
    /// tick.
    Angle(f64),
}

impl LabelRotation {
    /// Labels at `angle` degrees from level: level at 0 or less, upright
    /// at 90 or more.
    pub fn at(angle: f64) -> LabelRotation {
        if !angle.is_finite() || angle <= 0.0 {
            LabelRotation::Horizontal
        } else if angle >= 90.0 {
            LabelRotation::Vertical
        } else {
            LabelRotation::Angle(angle)
        }
    }

    /// The angle from level, in degrees.
    pub fn degrees(self) -> f64 {
        match self {
            LabelRotation::Horizontal => 0.0,
            LabelRotation::Vertical => 90.0,
            LabelRotation::Diagonal => 45.0,
            LabelRotation::Angle(angle) => angle,
        }
    }

    /// Whether the labels are slanted, and so reach to the left of their
    /// ticks.
    pub fn is_slanted(self) -> bool {
        let angle = self.degrees();
        angle > 0.0 && angle < 90.0
    }

    /// How far below the ticks' room the longest of labels `widest` wide
    /// reaches, for a line of text `line` high.
    pub fn depth(self, widest: f64, line: f64) -> f64 {
        match self {
            LabelRotation::Horizontal => line,
            LabelRotation::Vertical => widest,
            slanted => {
                let (sin, cos) = slanted.degrees().to_radians().sin_cos();
                widest * sin + line * cos
            }
        }
    }
}

/// Bottom axis: line, ticks pointing into the plot, tick labels and an
/// optional axis label. Returns the y coordinate below everything drawn.
pub fn x_axis(
    figure: &mut Figure,
    frame: &Frame,
    ticks: &[(f64, String)],
    label: Option<&str>,
    rotation: LabelRotation,
    color: Color,
) -> f64 {
    let stroke = Stroke::solid(color, 1.0);
    figure.line(
        &[(frame.left, frame.bottom), (frame.right, frame.bottom)],
        stroke,
    );
    let sizes = fonts();
    let style = tick_style();
    let mut below = frame.bottom + TICK_PAD;
    let line_height = line_height(sizes.tick);
    let mut deepest: f64 = 0.0;
    for (x, tick_label) in ticks {
        if tick_label.is_empty() {
            continue;
        }
        // Not over the line of the y axis.
        if vertical_grid() && is_number(tick_label) && (*x - frame.left).abs() > 0.5 {
            grid_line(figure, (*x, frame.top), (*x, frame.bottom));
        }
        let width = text::width(tick_label, sizes.tick);
        match rotation {
            LabelRotation::Horizontal => {
                figure.line(
                    &[(*x, frame.bottom), (*x, frame.bottom - TICK_LENGTH)],
                    stroke,
                );
                figure.text(
                    *x,
                    below,
                    tick_label.clone(),
                    style.align(HAlign::Center, VAlign::Top),
                );
                deepest = deepest.max(line_height);
            }
            LabelRotation::Vertical => {
                figure.text(
                    *x,
                    below,
                    tick_label.clone(),
                    style.align(HAlign::Right, VAlign::Middle).rotated(90.0),
                );
                deepest = deepest.max(width);
            }
            LabelRotation::Diagonal | LabelRotation::Angle(_) => {
                figure.line(
                    &[(*x, frame.bottom), (*x, frame.bottom - TICK_LENGTH)],
                    stroke,
                );
                figure.text(
                    *x,
                    below,
                    tick_label.clone(),
                    style
                        .align(HAlign::Right, VAlign::Top)
                        .rotated(rotation.degrees()),
                );
                deepest = deepest.max(rotation.depth(width, line_height));
            }
        }
    }
    below += deepest;
    if let Some(label) = label {
        below += 3.0;
        figure.text(
            (frame.left + frame.right) / 2.0,
            below,
            label,
            axis_label_style().align(HAlign::Center, VAlign::Top),
        );
        below += self::line_height(sizes.axis_label);
    }
    below
}

/// Left axis: line, ticks pointing into the plot, tick labels and an optional
/// axis label reading upwards. Returns the x coordinate left of everything
/// drawn.
pub fn y_axis(
    figure: &mut Figure,
    frame: &Frame,
    ticks: &[(f64, String)],
    label: Option<&str>,
    color: Color,
) -> f64 {
    let stroke = Stroke::solid(color, 1.0);
    figure.line(
        &[(frame.left, frame.top), (frame.left, frame.bottom)],
        stroke,
    );
    let sizes = fonts();
    let mut widest: f64 = 0.0;
    for (y, tick_label) in ticks {
        // Not over the line of the x axis.
        if horizontal_grid() && is_number(tick_label) && (*y - frame.bottom).abs() > 0.5 {
            grid_line(figure, (frame.left, *y), (frame.right, *y));
        }
        figure.line(&[(frame.left, *y), (frame.left + TICK_LENGTH, *y)], stroke);
        figure.text(
            frame.left - TICK_PAD,
            *y,
            tick_label.clone(),
            tick_style().align(HAlign::Right, VAlign::Middle),
        );
        widest = widest.max(text::width(tick_label, sizes.tick));
    }
    let mut left = frame.left - TICK_PAD - widest;
    if let Some(label) = label {
        left -= 4.0;
        figure.text(
            left,
            (frame.top + frame.bottom) / 2.0,
            label,
            axis_label_style()
                .align(HAlign::Center, VAlign::Bottom)
                .rotated(90.0),
        );
        left -= line_height(sizes.axis_label);
    }
    left
}

/// Tick positions in figure coordinates paired with their labels.
pub fn scaled_ticks(ticks: &Ticks, scale: &LinearScale) -> Vec<(f64, String)> {
    ticks
        .positions
        .iter()
        .map(|&p| scale.map(p))
        .zip(ticks.labels())
        .collect()
}

/// Width needed left of a frame for y tick labels and an axis label.
pub fn y_axis_width(ticks: &Ticks, has_label: bool) -> f64 {
    let sizes = fonts();
    let widest = ticks
        .labels()
        .iter()
        .map(|l| text::width(l, sizes.tick))
        .fold(0.0, f64::max);
    let label = if has_label {
        4.0 + line_height(sizes.axis_label)
    } else {
        0.0
    };
    TICK_PAD + widest + label
}

/// Height needed below a frame for horizontal x tick labels and an axis
/// label.
pub fn x_axis_height(has_label: bool) -> f64 {
    let sizes = fonts();
    let label = if has_label {
        3.0 + line_height(sizes.axis_label)
    } else {
        0.0
    };
    TICK_PAD + line_height(sizes.tick) + label
}

/// Room to leave below a frame for an x axis with horizontal tick labels
/// and an axis label: at least 0.4 inch, more for large fonts.
pub fn x_axis_room() -> f64 {
    (x_axis_height(true) + 2.0).max(0.4 * INCH)
}

/// Title centred above a frame, `size` points high.
pub fn title(figure: &mut Figure, frame: &Frame, text: &str, size: f64) {
    figure.text(
        (frame.left + frame.right) / 2.0,
        frame.top - 5.0,
        text,
        TextStyle::new(size).align(HAlign::Center, VAlign::Baseline),
    );
}

/// A note in the top-right corner of a frame, such as a p-value.
pub fn corner_note(figure: &mut Figure, frame: &Frame, text: &str, size: f64) {
    figure.text(
        frame.right,
        frame.top - 5.0,
        text,
        TextStyle::new(size).align(HAlign::Right, VAlign::Baseline),
    );
}

/// Color of the names written beside points, and beside those that are
/// highlighted.
pub const POINT_LABEL_COLOR: Color = Color::rgb(60, 60, 60);
pub const HIGHLIGHT_LABEL_COLOR: Color = Color::rgb(170, 0, 0);

/// The name of a point, to be written beside it.
#[derive(Debug, Clone, PartialEq)]
pub struct PointLabel {
    /// Centre and radius of the point.
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub text: String,
    pub color: Color,
    /// The order names are placed in, smallest first: the names placed
    /// first get the places nearest their points (for example the
    /// p-value, so that the most significant features are named best).
    pub priority: f64,
}

/// Names beside points of a frame, keeping clear of the named points; see
/// [`point_labels_avoiding`].
pub fn point_labels(figure: &mut Figure, frame: &Frame, labels: &[PointLabel], size: f64) {
    let points: Vec<(f64, f64, f64)> = labels.iter().map(|l| (l.x, l.y, l.radius)).collect();
    point_labels_avoiding(figure, frame, labels, &points, size);
}

/// A rectangle: left, top, width and height.
type Place = (f64, f64, f64, f64);

/// A line from a point to its name: its two ends and color.
type Leader = ((f64, f64), (f64, f64), Color);

/// The rectangles already taken, in a grid of square cells over the
/// frame, so that a place is compared only with those near it. Rectangles
/// beyond the frame count in its edge cells.
struct Taken {
    cell: f64,
    left: f64,
    top: f64,
    columns: usize,
    rows: usize,
    places: Vec<Place>,
    cells: Vec<Vec<usize>>,
    /// For each place, the last query that met it, so that a place in
    /// several cells is counted once.
    seen: Vec<usize>,
    query: usize,
}

impl Taken {
    fn new(frame: &Frame, cell: f64) -> Taken {
        let count = |length: f64| ((length.max(0.0) / cell).ceil() as usize).max(1);
        let (columns, rows) = (count(frame.width()), count(frame.height()));
        Taken {
            cell,
            left: frame.left,
            top: frame.top,
            columns,
            rows,
            places: Vec::new(),
            cells: vec![Vec::new(); columns * rows],
            seen: Vec::new(),
            query: 0,
        }
    }

    /// The cells a rectangle lies in: first and last column and row.
    fn span(&self, (x, y, w, h): Place) -> (usize, usize, usize, usize) {
        let column = |v: f64| {
            (((v - self.left) / self.cell).floor().max(0.0) as usize).min(self.columns - 1)
        };
        let row =
            |v: f64| (((v - self.top) / self.cell).floor().max(0.0) as usize).min(self.rows - 1);
        (column(x), column(x + w), row(y), row(y + h))
    }

    fn add(&mut self, place: Place) {
        let index = self.places.len();
        self.places.push(place);
        self.seen.push(0);
        let (x0, x1, y0, y1) = self.span(place);
        for j in y0..=y1 {
            for i in x0..=x1 {
                self.cells[j * self.columns + i].push(index);
            }
        }
    }

    /// The area of `place` covered by the places taken.
    fn covered(&mut self, place: Place) -> f64 {
        self.query += 1;
        let (x0, x1, y0, y1) = self.span(place);
        let mut area = 0.0;
        for j in y0..=y1 {
            for i in x0..=x1 {
                for &index in &self.cells[j * self.columns + i] {
                    if self.seen[index] == self.query {
                        continue;
                    }
                    self.seen[index] = self.query;
                    let other = self.places[index];
                    let w = (place.0 + place.2).min(other.0 + other.2) - place.0.max(other.0);
                    let h = (place.1 + place.3).min(other.1 + other.3) - place.1.max(other.1);
                    if w > 0.0 && h > 0.0 {
                        area += w * h;
                    }
                }
            }
        }
        area
    }
}

/// How many places, nearest first, are tried for a name before it goes
/// where it covers least: enough to reach about 15 lines from its point
/// in every direction, few enough that a crowded plot of hundreds of names
/// is quick to draw.
const LABEL_TRIES: usize = 2000;

/// Names beside points of a frame, inside the frame. A name goes to the
/// right of its point, or to the left, at the point's height when that
/// place is free; otherwise at the free place nearest the point, moved a
/// line at a time up or down and a step at a time further right or left
/// (the nearest [`LABEL_TRIES`] places in the frame); where none is free,
/// at the place of those it overlaps least. A name moved from its point has a thin line to it. Names are
/// placed in order of their priority and keep clear of one another and of
/// `points` (centre and radius), the points drawn.
pub fn point_labels_avoiding(
    figure: &mut Figure,
    frame: &Frame,
    labels: &[PointLabel],
    points: &[(f64, f64, f64)],
    size: f64,
) {
    point_labels_clear_of(figure, frame, labels, points, &[], size);
}

/// As [`point_labels_avoiding`], the names keeping clear of `areas` too
/// (left, top, width and height), such as a legend within the frame.
pub fn point_labels_clear_of(
    figure: &mut Figure,
    frame: &Frame,
    labels: &[PointLabel],
    points: &[(f64, f64, f64)],
    areas: &[(f64, f64, f64, f64)],
    size: f64,
) {
    let line = size * 1.2;
    let step = 2.0 * line;
    let mut taken = Taken::new(frame, 4.0 * line);
    for &(x, y, r) in points {
        taken.add((x - r, y - r, 2.0 * r, 2.0 * r));
    }
    for &area in areas {
        taken.add(area);
    }
    // The moves tried, nearest first: (steps sideways, lines up or down);
    // to the right before the left, and up before down, when as near.
    let across = (frame.width() / step).ceil().max(0.0) as i64;
    let down = (frame.height() / line).ceil().max(0.0) as i64;
    let mut moves: Vec<(i64, i64, bool)> = Vec::new();
    for sideways in 0..=across {
        for lines in -down..=down {
            for right in [true, false] {
                moves.push((sideways, lines, right));
            }
        }
    }
    let distance = |&(sideways, lines, _): &(i64, i64, bool)| {
        (sideways as f64 * step).hypot(lines as f64 * line)
    };
    moves.sort_by(|a, b| {
        distance(a)
            .total_cmp(&distance(b))
            .then(b.2.cmp(&a.2))
            .then(a.1.cmp(&b.1))
    });

    let mut order: Vec<usize> = (0..labels.len()).collect();
    order.sort_by(|&a, &b| labels[a].priority.total_cmp(&labels[b].priority));
    let mut leaders: Vec<Leader> = Vec::new();
    let mut texts: Vec<(f64, f64, &PointLabel)> = Vec::new();
    let lowest = (frame.bottom - line).max(frame.top);
    for index in order {
        let label = &labels[index];
        let width = text::width(&label.text, size);
        let reach = label.radius + 2.0;
        let level = label.y - line / 2.0;
        // A name wider than the frame starts at its left edge.
        let too_wide = width > frame.width();
        let mut best: Option<(f64, Place, bool)> = None;
        let mut tries = 0;
        for &(sideways, lines, right) in &moves {
            let x0 = if too_wide {
                frame.left
            } else if right {
                label.x + reach + sideways as f64 * step
            } else {
                label.x - reach - width - sideways as f64 * step
            };
            let y0 = level + lines as f64 * line;
            let inside = too_wide || (x0 >= frame.left && x0 + width <= frame.right);
            if !inside || y0 < frame.top || y0 > lowest {
                continue;
            }
            tries += 1;
            if tries > LABEL_TRIES {
                break;
            }
            let place = (x0, y0, width, line);
            let covered = taken.covered(place);
            let beside = sideways == 0 && lines == 0 && !too_wide;
            if best.is_none_or(|(least, _, _)| covered < least) {
                best = Some((covered, place, beside));
            }
            if covered == 0.0 {
                break;
            }
        }
        // Not even the point's own height is in the frame (a frame lower
        // than a line): the top of the frame.
        let (place, beside) = match best {
            Some((_, place, beside)) => (place, beside),
            None => {
                let x0 = (label.x + reach).min(frame.right - width).max(frame.left);
                ((x0, level.clamp(frame.top, lowest), width, line), false)
            }
        };
        taken.add(place);
        let (x0, y0, _, _) = place;
        if !beside {
            // From the point's edge to the nearest point of the name.
            let end = (
                label.x.clamp(x0 - 1.0, x0 + width + 1.0),
                label.y.clamp(y0, y0 + line),
            );
            let (dx, dy) = (end.0 - label.x, end.1 - label.y);
            let length = dx.hypot(dy);
            if length > label.radius + 1.0 {
                let start = (
                    label.x + dx / length * label.radius,
                    label.y + dy / length * label.radius,
                );
                leaders.push((start, end, label.color));
            }
        }
        texts.push((x0, y0 + line / 2.0, label));
    }
    for (start, end, color) in leaders {
        figure.line(&[start, end], Stroke::solid(color.with_opacity(0.6), 0.5));
    }
    for (x0, middle, label) in texts {
        figure.text(
            x0,
            middle,
            label.text.clone(),
            TextStyle::new(size)
                .align(HAlign::Left, VAlign::Middle)
                .color(label.color),
        );
    }
}

/// Where a legend goes: outside the plot (above, below, left or right of
/// it; the figure grows to hold it) or in it (in a corner or at the middle
/// of a side of the frame, or wherever it covers the least).
///
/// The extended error bar plot's choices of earlier versions, the corners
/// of the figure, are read as the nearest of these: its upper and lower
/// centre as above and below the plot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LegendPosition {
    None,
    /// Wherever in the plot the legend covers the least of what is drawn;
    /// above the plot when every place in it would cover something.
    Best,
    UpperRight,
    CentreRight,
    LowerRight,
    UpperLeft,
    CentreLeft,
    LowerLeft,
    /// Above the plot, centred, in as few rows as fit its width; the
    /// figure grows to hold it.
    #[serde(alias = "UpperCenter")]
    Above,
    /// Below the plot, as [`LegendPosition::Above`].
    #[serde(alias = "LowerCenter")]
    Below,
    /// Left of the plot, in a column from the top of the plot; the figure
    /// grows to hold it.
    Left,
    /// Right of the plot, as [`LegendPosition::Left`].
    Right,
}

impl LegendPosition {
    /// Every choice: outside the plot, then in it (STAMP v2's places, in
    /// its order), then none.
    pub const ALL: [LegendPosition; 12] = [
        LegendPosition::Above,
        LegendPosition::Below,
        LegendPosition::Left,
        LegendPosition::Right,
        LegendPosition::Best,
        LegendPosition::UpperRight,
        LegendPosition::CentreRight,
        LegendPosition::LowerRight,
        LegendPosition::UpperLeft,
        LegendPosition::CentreLeft,
        LegendPosition::LowerLeft,
        LegendPosition::None,
    ];

    /// Whether the legend goes outside the plot: above, below, left or
    /// right of it.
    pub fn is_outside(self) -> bool {
        matches!(
            self,
            LegendPosition::Above
                | LegendPosition::Below
                | LegendPosition::Left
                | LegendPosition::Right
        )
    }

    /// Whether the legend goes in the plot (in one place, or the best).
    pub fn is_inside(self) -> bool {
        !self.is_outside() && self != LegendPosition::None
    }

    /// The fixed places, in the order "best" prefers them when they are
    /// equally clear.
    const PLACES: [LegendPosition; 6] = [
        LegendPosition::UpperRight,
        LegendPosition::UpperLeft,
        LegendPosition::LowerLeft,
        LegendPosition::LowerRight,
        LegendPosition::CentreRight,
        LegendPosition::CentreLeft,
    ];

    pub fn name(self) -> &'static str {
        match self {
            LegendPosition::None => "None",
            LegendPosition::Best => "Best place in plot",
            LegendPosition::UpperRight => "Upper right in plot",
            LegendPosition::CentreRight => "Centre right in plot",
            LegendPosition::LowerRight => "Lower right in plot",
            LegendPosition::UpperLeft => "Upper left in plot",
            LegendPosition::CentreLeft => "Centre left in plot",
            LegendPosition::LowerLeft => "Lower left in plot",
            LegendPosition::Above => "Above plot",
            LegendPosition::Below => "Below plot",
            LegendPosition::Left => "Left of plot",
            LegendPosition::Right => "Right of plot",
        }
    }

    /// Top-left corner of a legend of the given size at this place.
    pub(crate) fn origin(self, frame: &Frame, width: f64, height: f64) -> (f64, f64) {
        let margin = 8.0;
        let x = match self {
            LegendPosition::UpperLeft | LegendPosition::CentreLeft | LegendPosition::LowerLeft => {
                frame.left + margin
            }
            _ => frame.right - margin - width,
        };
        let y = match self {
            LegendPosition::UpperLeft | LegendPosition::UpperRight => frame.top + margin,
            LegendPosition::CentreLeft | LegendPosition::CentreRight => {
                (frame.top + frame.bottom - height) / 2.0
            }
            _ => frame.bottom - margin - height,
        };
        (x, y)
    }
}

/// True if the segment from `a` to `b` touches the box.
fn segment_meets_box(
    a: (f64, f64),
    b: (f64, f64),
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
) -> bool {
    // Liang-Barsky clipping: the part of the segment inside the box, if any.
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (p, q) in [
        (-dx, a.0 - left),
        (dx, right - a.0),
        (-dy, a.1 - top),
        (dy, bottom - a.1),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
        } else if p < 0.0 {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    t0 <= t1
}

/// The part of the segment from `a` to `b` that lies within a frame, if
/// any does.
pub fn clip_segment(a: (f64, f64), b: (f64, f64), frame: &Frame) -> Option<[(f64, f64); 2]> {
    if ![a.0, a.1, b.0, b.1].iter().all(|v| v.is_finite()) {
        return None;
    }
    // Liang-Barsky clipping.
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (p, q) in [
        (-dx, a.0 - frame.left),
        (dx, frame.right - a.0),
        (-dy, a.1 - frame.top),
        (dy, frame.bottom - a.1),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else if p < 0.0 {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    (t0 < t1).then_some([
        (a.0 + t0 * dx, a.1 + t0 * dy),
        (a.0 + t1 * dx, a.1 + t1 * dy),
    ])
}

/// The box (left, top, right, bottom) a piece of text takes: from the top
/// of its tallest letters to the bottom of its descenders, turned with the
/// text about its anchor.
pub(crate) fn text_box(x: f64, y: f64, content: &str, style: &TextStyle) -> (f64, f64, f64, f64) {
    let width = text::width(content, style.size);
    let (ascent, descent) = (text::ascent(style.size), text::descent(style.size));
    let left = match style.h_align {
        HAlign::Left => 0.0,
        HAlign::Center => -width / 2.0,
        HAlign::Right => -width,
    };
    let baseline = style.baseline_offset();
    let corners = [
        (left, baseline - ascent),
        (left + width, baseline - ascent),
        (left, baseline + descent),
        (left + width, baseline + descent),
    ];
    // Counter-clockwise on the page, whose y axis points down.
    let (sin, cos) = style.rotation.to_radians().sin_cos();
    let turned = corners.map(|(dx, dy)| (x + dx * cos + dy * sin, y - dx * sin + dy * cos));
    let fold = |pick: fn(&(f64, f64)) -> f64, start: f64, f: fn(f64, f64) -> f64| {
        turned.iter().map(pick).fold(start, f)
    };
    (
        fold(|p| p.0, f64::INFINITY, f64::min),
        fold(|p| p.1, f64::INFINITY, f64::min),
        fold(|p| p.0, f64::NEG_INFINITY, f64::max),
        fold(|p| p.1, f64::NEG_INFINITY, f64::max),
    )
}

/// How much of what is already drawn a box would cover: the number of
/// shapes it touches, text by the box its letters take. Shapes that fill
/// the frame, such as its background, are ignored.
fn clutter(figure: &Figure, frame: &Frame, x: f64, y: f64, width: f64, height: f64) -> usize {
    use crate::figure::Shape;
    let (left, top, right, bottom) = (x, y, x + width, y + height);
    let overlaps = |l: f64, t: f64, r: f64, b: f64| l < right && r > left && t < bottom && b > top;
    let fills_frame = |l: f64, t: f64, r: f64, b: f64| {
        (r - l) >= 0.9 * frame.width() && (b - t) >= 0.9 * frame.height()
    };
    figure
        .shapes
        .iter()
        .filter(|shape| match shape {
            // Grid lines are behind everything, and may be covered.
            Shape::Line { stroke, .. } if stroke.color == GRID_COLOR => false,
            Shape::Line { points, .. } => points
                .windows(2)
                .any(|pair| segment_meets_box(pair[0], pair[1], left, top, right, bottom)),
            Shape::Rect {
                x,
                y,
                width,
                height,
                ..
            } => {
                let (l, t, r, b) = (*x, *y, x + width, y + height);
                overlaps(l, t, r, b) && !fills_frame(l, t, r, b)
            }
            Shape::Circle { cx, cy, radius, .. } => {
                overlaps(cx - radius, cy - radius, cx + radius, cy + radius)
            }
            Shape::Polygon { points, .. } => {
                let fold = |pick: fn(&(f64, f64)) -> f64, start: f64, f: fn(f64, f64) -> f64| {
                    points.iter().map(pick).fold(start, f)
                };
                let (l, r) = (
                    fold(|p| p.0, f64::INFINITY, f64::min),
                    fold(|p| p.0, f64::NEG_INFINITY, f64::max),
                );
                let (t, b) = (
                    fold(|p| p.1, f64::INFINITY, f64::min),
                    fold(|p| p.1, f64::NEG_INFINITY, f64::max),
                );
                overlaps(l, t, r, b) && !fills_frame(l, t, r, b)
            }
            Shape::Area { rings, .. } => rings
                .iter()
                .flatten()
                .any(|&(x, y)| x > left && x < right && y > top && y < bottom),
            Shape::Text { x, y, text, style } => {
                let (l, t, r, b) = text_box(*x, *y, text, style);
                overlaps(l, t, r, b)
            }
        })
        .count()
}

/// Shapes of scatter-plot markers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    Circle,
    Square,
    TriangleUp,
    TriangleDown,
    Diamond,
    Hexagon,
    Star,
    Cross,
    Plus,
    Pentagon,
    TriangleLeft,
    TriangleRight,
}

impl Marker {
    /// Every shape, in the order they are given to categories: those of
    /// [`Marker::for_group`] first. All are filled, so that a marker's
    /// color can be read from any of them.
    pub const ALL: [Marker; 12] = [
        Marker::Circle,
        Marker::Square,
        Marker::TriangleUp,
        Marker::Diamond,
        Marker::Hexagon,
        Marker::TriangleDown,
        Marker::Star,
        Marker::Cross,
        Marker::Plus,
        Marker::TriangleLeft,
        Marker::TriangleRight,
        Marker::Pentagon,
    ];

    /// The number of shapes groups take in turn: every shape but the
    /// pentagon, which is hard to tell from the hexagon at the size of a
    /// marker. Eleven has no factor in common with the number of colors of
    /// the palettes of the groups (20, 18, 12, 9 and 8), so that a color
    /// and a shape come together again only after every pair of them has
    /// been used; the exception is Pastel, whose eleven colors meet the
    /// same shapes again from the twelfth group.
    pub const FOR_GROUPS: usize = 11;

    /// A distinct marker for each group, from the first again after the
    /// eleventh.
    pub fn for_group(index: usize) -> Marker {
        Marker::ALL[index % Marker::FOR_GROUPS]
    }
}

/// Draw a marker of the given area (in square points) with a black edge.
pub fn marker(figure: &mut Figure, kind: Marker, x: f64, y: f64, area: f64, fill: Color) {
    marker_styled(
        figure,
        kind,
        x,
        y,
        area,
        Some(fill),
        Stroke::solid(Color::BLACK, 0.75),
    );
}

/// Draw a marker of the given area (in square points), filled or hollow,
/// with an edge.
pub fn marker_styled(
    figure: &mut Figure,
    kind: Marker,
    x: f64,
    y: f64,
    area: f64,
    fill: Option<Color>,
    edge: Stroke,
) {
    let edge = Some(edge);
    let r = area.max(0.0).sqrt() / 2.0;
    let polygon = |figure: &mut Figure, points: Vec<(f64, f64)>| {
        figure.shapes.push(crate::figure::Shape::Polygon {
            points,
            fill,
            stroke: edge,
        });
    };
    // Points around the centre at radii `radii` in turn, starting straight
    // up, `count` in all.
    let around = |count: usize, radii: &[f64], turn: f64| -> Vec<(f64, f64)> {
        (0..count)
            .map(|i| {
                let angle = turn + std::f64::consts::TAU * i as f64 / count as f64;
                let radius = radii[i % radii.len()];
                (x + radius * angle.sin(), y - radius * angle.cos())
            })
            .collect()
    };
    match kind {
        Marker::Circle => figure.circle(x, y, r, fill, edge),
        Marker::Square => figure.rect(x - r, y - r, 2.0 * r, 2.0 * r, fill, edge),
        Marker::TriangleUp => polygon(figure, vec![(x, y - r), (x + r, y + r), (x - r, y + r)]),
        Marker::TriangleDown => polygon(figure, vec![(x, y + r), (x + r, y - r), (x - r, y - r)]),
        Marker::TriangleLeft => polygon(figure, vec![(x - r, y), (x + r, y - r), (x + r, y + r)]),
        Marker::TriangleRight => polygon(figure, vec![(x + r, y), (x - r, y + r), (x - r, y - r)]),
        Marker::Diamond => polygon(
            figure,
            vec![
                (x, y - 1.3 * r),
                (x + 0.8 * r, y),
                (x, y + 1.3 * r),
                (x - 0.8 * r, y),
            ],
        ),
        Marker::Hexagon => {
            let points = (0..6)
                .map(|i| {
                    let angle =
                        std::f64::consts::FRAC_PI_3 * i as f64 + std::f64::consts::FRAC_PI_6;
                    (x + 1.1 * r * angle.cos(), y + 1.1 * r * angle.sin())
                })
                .collect();
            polygon(figure, points);
        }
        Marker::Star => polygon(figure, around(10, &[1.35 * r, 0.55 * r], 0.0)),
        Marker::Pentagon => polygon(figure, around(5, &[1.15 * r], 0.0)),
        Marker::Plus | Marker::Cross => {
            // A thick plus sign, turned by 45 degrees for the cross.
            let (a, b) = (1.25 * r, 0.42 * r);
            let arms = [
                (b, a),
                (b, b),
                (a, b),
                (a, -b),
                (b, -b),
                (b, -a),
                (-b, -a),
                (-b, -b),
                (-a, -b),
                (-a, b),
                (-b, b),
                (-b, a),
            ];
            let turn: f64 = if kind == Marker::Cross {
                std::f64::consts::FRAC_PI_4
            } else {
                0.0
            };
            let (sin, cos) = turn.sin_cos();
            let points = arms
                .iter()
                .map(|&(dx, dy)| (x + dx * cos - dy * sin, y + dx * sin + dy * cos))
                .collect();
            polygon(figure, points);
        }
    }
}

/// Width of the mark of a legend's entry (a color swatch, or the room a
/// marker is drawn in), in points. Legends are kept compact, so that a
/// figure of the size a journal prints (3.5 or 7 inches wide) has room for
/// its plot.
pub const LEGEND_MARK: f64 = 10.0;
/// Space between the mark of a legend's entry and its name.
pub const LEGEND_MARK_GAP: f64 = 3.0;
/// Space between the columns of a legend laid out in rows.
pub const LEGEND_COLUMN_GAP: f64 = 10.0;
/// Space between a legend outside the plot and the nearest thing drawn,
/// and between that legend and the edge of the figure.
pub const LEGEND_OUTSIDE_GAP: f64 = 4.0;

/// Height of a line of a legend: its text and a little space.
pub fn legend_line() -> f64 {
    fonts().legend + 2.0
}

/// Width of a swatch, the space between it and its name, and the height
/// of a line of a legend of color swatches.
fn swatch_legend_metrics() -> (f64, f64, f64) {
    (LEGEND_MARK, LEGEND_MARK_GAP, legend_line())
}

/// The left, top, right and bottom of everything drawn so far, kept
/// within the figure; the whole figure if nothing is drawn.
pub(crate) fn drawn_bounds(figure: &Figure) -> (f64, f64, f64, f64) {
    match content_bounds(figure) {
        Some((left, top, right, bottom)) => (
            left.clamp(0.0, figure.width),
            top.clamp(0.0, figure.height),
            right.clamp(0.0, figure.width),
            bottom.clamp(0.0, figure.height),
        ),
        None => (0.0, 0.0, figure.width, figure.height),
    }
}

/// The left, top, right and bottom of everything a figure draws, text
/// included, wherever it lies; None if it draws nothing.
pub fn content_bounds(figure: &Figure) -> Option<(f64, f64, f64, f64)> {
    // Text is measured in the figure's own font, whichever is in force.
    let fonts = Fonts {
        family: figure.font,
        ..fonts()
    };
    with_fonts(fonts, || bounds_in_font(figure))
}

/// [`content_bounds`], with text measured in the font in force.
fn bounds_in_font(figure: &Figure) -> Option<(f64, f64, f64, f64)> {
    use crate::figure::Shape;
    let mut bounds = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    let mut add = |l: f64, t: f64, r: f64, b: f64| {
        if l.is_finite() && t.is_finite() && r.is_finite() && b.is_finite() {
            bounds = (
                bounds.0.min(l),
                bounds.1.min(t),
                bounds.2.max(r),
                bounds.3.max(b),
            );
        }
    };
    for shape in &figure.shapes {
        match shape {
            Shape::Line { points, .. } | Shape::Polygon { points, .. } => {
                for &(x, y) in points {
                    add(x, y, x, y);
                }
            }
            Shape::Rect {
                x,
                y,
                width,
                height,
                ..
            } => add(*x, *y, x + width, y + height),
            Shape::Circle { cx, cy, radius, .. } => {
                add(cx - radius, cy - radius, cx + radius, cy + radius)
            }
            Shape::Area { rings, .. } => {
                for &(x, y) in rings.iter().flatten() {
                    add(x, y, x, y);
                }
            }
            Shape::Text { x, y, text, style } => {
                let (l, t, r, b) = text_box(*x, *y, text, style);
                add(l, t, r, b);
            }
        }
    }
    if bounds.0 > bounds.2 || bounds.1 > bounds.3 {
        return None;
    }
    Some(bounds)
}

/// Width and height of the legend [`legend`] draws for `entries`.
pub fn swatch_legend_size(entries: &[(String, Color)]) -> (f64, f64) {
    let (swatch_w, pad, line) = swatch_legend_metrics();
    let widest = entries
        .iter()
        .map(|(name, _)| text::width(name, fonts().legend))
        .fold(0.0, f64::max);
    (swatch_w + pad + widest, line * entries.len() as f64)
}

/// The place within `frame` that a legend `width` by `height` covers the
/// least of what has been drawn so far, the first of those equally clear,
/// and how many shapes it covers there.
pub(crate) fn clearest_place(
    figure: &Figure,
    frame: &Frame,
    width: f64,
    height: f64,
) -> (LegendPosition, usize) {
    LegendPosition::PLACES
        .into_iter()
        .map(|place| {
            let (x, y) = place.origin(frame, width, height);
            (place, clutter(figure, frame, x, y, width, height))
        })
        .min_by_key(|&(_, covered)| covered)
        .unwrap_or((LegendPosition::UpperRight, 0))
}

/// Where a legend of color swatches asked to be at `position` goes: "Best"
/// becomes the place within `frame` that covers the least of what has been
/// drawn so far, or [`LegendPosition::Above`] the plot when every place
/// within it would cover something. Other positions are returned as they
/// are.
pub fn legend_place(
    figure: &Figure,
    frame: &Frame,
    entries: &[(String, Color)],
    position: LegendPosition,
) -> LegendPosition {
    if position != LegendPosition::Best || entries.is_empty() {
        return position;
    }
    let (width, height) = swatch_legend_size(entries);
    match clearest_place(figure, frame, width, height) {
        (place, 0) => place,
        _ => LegendPosition::Above,
    }
}

/// Top-left corner of a legend of color swatches at `position` in
/// `frame`; `None` if there is no legend to draw. "Best" is the place that
/// covers the least of what has been drawn so far, even when that covers
/// something: callers that can put the legend outside the plot ask
/// [`legend_place`] first.
pub fn swatch_legend_origin(
    figure: &Figure,
    frame: &Frame,
    entries: &[(String, Color)],
    position: LegendPosition,
) -> Option<(f64, f64)> {
    if position == LegendPosition::None || position.is_outside() || entries.is_empty() {
        return None;
    }
    let (width, height) = swatch_legend_size(entries);
    let place = match position {
        LegendPosition::Best => clearest_place(figure, frame, width, height).0,
        fixed => fixed,
    };
    Some(place.origin(frame, width, height))
}

/// A vertical list of color swatches with names, its top-left corner at
/// (`x`, `y`).
pub fn swatch_legend_at(figure: &mut Figure, entries: &[(String, Color)], x: f64, y: f64) {
    keyed_legend_at(figure, entries, None, x, y);
}

/// A vertical list of markers with names, its top-left corner at (`x`,
/// `y`): each entry's marker is `markers[i]` in its color, of about
/// `area` square points (kept to the height of a line). It takes the room
/// of [`swatch_legend_at`]'s legend of the same entries.
pub fn marker_legend_at(
    figure: &mut Figure,
    entries: &[(String, Color)],
    markers: &[Marker],
    area: f64,
    x: f64,
    y: f64,
) {
    keyed_legend_at(figure, entries, Some((markers, area)), x, y);
}

/// The legend of [`swatch_legend_at`], or with markers instead of swatches.
fn keyed_legend_at(
    figure: &mut Figure,
    entries: &[(String, Color)],
    markers: Option<(&[Marker], f64)>,
    x: f64,
    y: f64,
) {
    let (swatch_w, pad, line) = swatch_legend_metrics();
    let swatch_h = 6.0;
    for (i, (name, color)) in entries.iter().enumerate() {
        let centre = y + line * (i as f64 + 0.5);
        match markers {
            Some((markers, area)) => marker(
                figure,
                markers.get(i).copied().unwrap_or(Marker::Circle),
                x + swatch_w / 2.0,
                centre,
                area.clamp(16.0, 64.0),
                *color,
            ),
            None => figure.rect(
                x,
                centre - swatch_h / 2.0,
                swatch_w,
                swatch_h,
                Some(*color),
                Some(Stroke::solid(Color::BLACK, 1.0)),
            ),
        }
        figure.text(
            x + swatch_w + pad,
            centre,
            name.clone(),
            legend_style().align(HAlign::Left, VAlign::Middle),
        );
        figure.legend_region(
            x,
            centre - line / 2.0,
            swatch_w + pad + text::width(name, fonts().legend),
            line,
            name,
        );
    }
}

/// A vertical list of color swatches with names, in a corner of a frame,
/// or above or below it ("Best" goes above when every corner and side
/// would cover something; see [`legend_place`]).
pub fn legend(
    figure: &mut Figure,
    frame: &Frame,
    entries: &[(String, Color)],
    position: LegendPosition,
) {
    let position = legend_place(figure, frame, entries, position);
    if position.is_outside() {
        outside_legend(figure, frame, entries, None, position);
    } else if let Some((x, y)) = swatch_legend_origin(figure, frame, entries, position) {
        swatch_legend_at(figure, entries, x, y);
    }
}

/// A vertical list of markers with names (see [`marker_legend_at`]), in a
/// corner of a frame.
pub fn marker_legend(
    figure: &mut Figure,
    frame: &Frame,
    entries: &[(String, Color)],
    markers: &[Marker],
    area: f64,
    position: LegendPosition,
) {
    let position = legend_place(figure, frame, entries, position);
    if position.is_outside() {
        outside_legend(figure, frame, entries, Some((markers, area)), position);
    } else if let Some((x, y)) = swatch_legend_origin(figure, frame, entries, position) {
        marker_legend_at(figure, entries, markers, area, x, y);
    }
}

/// The number of rows and columns, the width of each column and the whole
/// width of a legend of entries `widths` wide laid out row by row in as
/// few rows as keep it within `available` (one column if none do).
pub fn legend_grid(widths: &[f64], gap: f64, available: f64) -> (usize, usize, Vec<f64>, f64) {
    let n = widths.len().max(1);
    let mut chosen = None;
    for rows in 1..=n {
        let columns = n.div_ceil(rows);
        let column_widths: Vec<f64> = (0..columns)
            .map(|c| {
                (0..rows)
                    .filter_map(|r| widths.get(r * columns + c))
                    .fold(0.0, |a: f64, &b| a.max(b))
            })
            .collect();
        let total = column_widths.iter().sum::<f64>() + gap * (columns - 1) as f64;
        if total <= available || columns == 1 {
            chosen = Some((rows, columns, column_widths, total));
            break;
        }
    }
    chosen.unwrap_or((n, 1, vec![0.0], 0.0))
}

/// A legend outside the plot in `frame`. Above or below the plot it is
/// centred on the plot, in as few rows as keep it within the figure's
/// width (so it may be wider than the plot, never than the figure); left
/// or right of the plot it is a column. The figure grows to hold it where
/// it has no room (see [`outside_block`]), so the legend must be the last
/// thing drawn.
pub fn outside_legend(
    figure: &mut Figure,
    frame: &Frame,
    entries: &[(String, Color)],
    markers: Option<(&[Marker], f64)>,
    position: LegendPosition,
) {
    if entries.is_empty() || !position.is_outside() {
        return;
    }
    if matches!(position, LegendPosition::Left | LegendPosition::Right) {
        let (width, height) = swatch_legend_size(entries);
        let (x, y) = outside_block(figure, frame, width, height, position);
        keyed_legend_at(figure, entries, markers, x, y);
        return;
    }
    let (swatch_w, pad, line) = swatch_legend_metrics();
    let widths: Vec<f64> = entries
        .iter()
        .map(|(name, _)| swatch_w + pad + text::width(name, fonts().legend))
        .collect();
    let (rows, columns, column_widths, total) = legend_grid(
        &widths,
        LEGEND_COLUMN_GAP,
        figure.width - 2.0 * LEGEND_OUTSIDE_GAP,
    );
    let (left, top) = outside_block(figure, frame, total, rows as f64 * line, position);
    for (i, entry) in entries.iter().enumerate() {
        let (row, column) = (i / columns, i % columns);
        let x =
            left + column_widths[..column].iter().sum::<f64>() + LEGEND_COLUMN_GAP * column as f64;
        let y = top + line * row as f64;
        let marker = markers.map(|(markers, area)| (markers.get(i..i + 1).unwrap_or(&[]), area));
        keyed_legend_at(figure, std::slice::from_ref(entry), marker, x, y);
    }
}

/// Make room outside the plot in `frame` for a legend `width` by `height`
/// at `position` (above, below, left or right of the plot) and return its
/// top-left corner. The legend goes [`LEGEND_OUTSIDE_GAP`] from the
/// nearest thing drawn on that side (a title, the names of an axis), not
/// from the figure's edge, so the margin the plot leaves is not added to
/// the space between them. Above and below the plot it is centred on the
/// frame; beside the plot it starts level with the frame's top. The
/// figure grows only by what the legend needs beyond the room there is:
/// above and left of the plot, everything drawn so far moves down or
/// right by that much. So the legend must be the last thing drawn.
pub fn outside_block(
    figure: &mut Figure,
    frame: &Frame,
    width: f64,
    height: f64,
    position: LegendPosition,
) -> (f64, f64) {
    let gap = LEGEND_OUTSIDE_GAP;
    let (left, top, right, bottom) = drawn_bounds(figure);
    let centred = ((frame.left + frame.right - width) / 2.0)
        .min(figure.width - gap - width)
        .max(gap);
    let level = frame.top.max(gap);
    match position {
        LegendPosition::Above => {
            let shift = (gap + height + gap - top).max(0.0);
            figure.translate(0.0, shift);
            figure.height += shift;
            (centred, top + shift - gap - height)
        }
        LegendPosition::Left => {
            let shift = (gap + width + gap - left).max(0.0);
            figure.translate(shift, 0.0);
            figure.width += shift;
            figure.height = figure.height.max(level + height + gap);
            (left + shift - gap - width, level)
        }
        LegendPosition::Right => {
            let x = right + gap;
            figure.width = figure.width.max(x + width + gap);
            figure.height = figure.height.max(level + height + gap);
            (x, level)
        }
        _ => {
            let y = bottom + gap;
            figure.height = figure.height.max(y + height + gap);
            (centred, y)
        }
    }
}

/// Where a legend block `width` by `height` asked to be at `position` in
/// the plot in `frame` goes: "Best" becomes the place in the frame that
/// covers the least of what has been drawn so far, or `fallback` (outside
/// the plot) when every place would cover something. Other positions are
/// returned as they are.
pub fn block_place(
    figure: &Figure,
    frame: &Frame,
    (width, height): (f64, f64),
    position: LegendPosition,
    fallback: LegendPosition,
) -> LegendPosition {
    if position != LegendPosition::Best {
        return position;
    }
    match clearest_place(figure, frame, width, height) {
        (place, 0) => place,
        _ => fallback,
    }
}

/// A white box with a thin grey edge behind a legend at (`x`, `y`),
/// `width` by `height`, so that it can be read over what it covers.
pub fn legend_backdrop(figure: &mut Figure, x: f64, y: f64, width: f64, height: f64) {
    let pad = 4.0;
    figure.rect(
        x - pad,
        y - pad,
        width + 2.0 * pad,
        height + 2.0 * pad,
        Some(Color::WHITE),
        Some(Stroke::solid(Color::grey(0.75), 0.5)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::Shape;

    #[test]
    fn room_for_names_is_set_by_whichever_name_reaches_furthest() {
        assert_eq!(name_reach(40.0, 0.0), 20.0);
        assert_eq!(name_reach(40.0, 90.0), 0.0);
        assert!((name_reach(40.0, 60.0) - 20.0).abs() < 1e-12);
        // Ticks 10 apart from 50; the second name reaches 70 to the left.
        let names = [(50.0, 30.0, 1.0), (60.0, 70.0, 1.0), (70.0, 5.0, 1.0)];
        assert_eq!(room_for_names(20.0, names), 30.0);
        assert_eq!(room_for_names(0.0, [(50.0, 30.0, 1.0)]), 0.0);
        // A tick that moves half as far as the room needs twice the room.
        assert_eq!(room_for_names(20.0, [(60.0, 70.0, 0.5)]), 60.0);
    }

    /// A name written: its text, left, top, right and bottom.
    type Written = (String, f64, f64, f64, f64);

    /// The names written by `point_labels`, and the number of lines drawn
    /// to them.
    fn written_labels(figure: &Figure, size: f64) -> (Vec<Written>, usize) {
        let line = size * 1.2;
        let mut names = Vec::new();
        let mut leaders = 0;
        for shape in &figure.shapes {
            match shape {
                crate::figure::Shape::Text { x, y, text: t, .. } => {
                    let width = text::width(t, size);
                    names.push((t.clone(), *x, y - line / 2.0, x + width, y + line / 2.0));
                }
                crate::figure::Shape::Line { .. } => leaders += 1,
                _ => {}
            }
        }
        (names, leaders)
    }

    fn label(x: f64, y: f64, name: &str, priority: f64) -> PointLabel {
        PointLabel {
            x,
            y,
            radius: 3.0,
            text: name.to_string(),
            color: POINT_LABEL_COLOR,
            priority,
        }
    }

    /// Names of points crowded in a corner of the plot stay inside it,
    /// clear of one another, with lines to the names that had to move; a
    /// lone name sits beside its point with no line (volcano plot names
    /// went below the x-axis, over each other, 2026-12-05).
    #[test]
    fn point_labels_stay_inside_the_frame_and_apart() {
        let frame = Frame {
            left: 50.0,
            top: 20.0,
            right: 350.0,
            bottom: 320.0,
        };
        let size = 8.0;
        // Twenty points at the bottom-left corner, one far from the others.
        let mut labels: Vec<PointLabel> = (0..20)
            .map(|i| {
                label(
                    55.0 + i as f64,
                    318.0 - i as f64 * 0.5,
                    &format!("Feature {i}"),
                    i as f64,
                )
            })
            .collect();
        labels.push(label(250.0, 100.0, "Alone", 100.0));
        let mut figure = Figure::new(400.0, 340.0);
        point_labels(&mut figure, &frame, &labels, size);
        let (names, leaders) = written_labels(&figure, size);
        assert_eq!(names.len(), 21);
        for (name, left, top, right, bottom) in &names {
            assert!(
                *left >= frame.left - 1e-9 && *right <= frame.right + 1e-9,
                "{name}"
            );
            assert!(
                *top >= frame.top - 1e-9 && *bottom <= frame.bottom + 1e-9,
                "{name}: {top}..{bottom}"
            );
        }
        for (i, a) in names.iter().enumerate() {
            for b in &names[i + 1..] {
                let apart = a.3 <= b.1 + 1e-9
                    || b.3 <= a.1 + 1e-9
                    || a.4 <= b.2 + 1e-9
                    || b.4 <= a.2 + 1e-9;
                assert!(apart, "{} overlaps {}", a.0, b.0);
            }
        }
        // The first placed is beside its point; most of the others moved
        // and are joined to theirs.
        let first = names.iter().find(|n| n.0 == "Feature 0").unwrap();
        assert!((first.1 - 60.0).abs() < 1e-9, "{first:?}");
        assert!(leaders >= 15, "{leaders} lines");
        let alone = names.iter().find(|n| n.0 == "Alone").unwrap();
        assert!((alone.1 - 255.0).abs() < 1e-9 && ((alone.2 + alone.4) / 2.0 - 100.0).abs() < 1e-9);

        // A name keeps off a point that is not named: one where "Alone"
        // went moves it to the other side.
        let mut figure = Figure::new(400.0, 340.0);
        let alone = [label(250.0, 100.0, "Alone", 0.0)];
        point_labels_avoiding(
            &mut figure,
            &frame,
            &alone,
            &[(250.0, 100.0, 3.0), (270.0, 100.0, 3.0)],
            size,
        );
        let (names, leaders) = written_labels(&figure, size);
        let (_, left, top, right, bottom) = &names[0];
        assert!(
            *right < 267.0 || *left > 273.0 || *bottom < 97.0 || *top > 103.0,
            "{names:?}"
        );
        // To the left of its point, beside it, so with no line.
        assert!((right - 245.0).abs() < 1e-9, "{names:?}");
        assert_eq!(leaders, 0);

        // With no room left the names still stay inside the plot.
        let tiny = Frame {
            left: 50.0,
            top: 20.0,
            right: 120.0,
            bottom: 40.0,
        };
        let mut figure = Figure::new(400.0, 340.0);
        point_labels(&mut figure, &tiny, &labels[..5], size);
        let (names, _) = written_labels(&figure, size);
        assert_eq!(names.len(), 5);
        for (name, left, top, _, bottom) in &names {
            assert!(*left >= tiny.left - 1e-9, "{name}");
            assert!(
                *top >= tiny.top - 1e-9 && *bottom <= tiny.bottom + 1e-9,
                "{name}"
            );
        }
    }

    #[test]
    fn a_segment_with_an_end_that_is_not_a_number_is_not_drawn() {
        let frame = Frame {
            left: 0.0,
            top: 0.0,
            right: 10.0,
            bottom: 10.0,
        };
        assert_eq!(
            clip_segment((-5.0, 5.0), (15.0, 5.0), &frame),
            Some([(0.0, 5.0), (10.0, 5.0)])
        );
        assert_eq!(clip_segment((f64::NAN, 5.0), (5.0, 5.0), &frame), None);
        assert_eq!(clip_segment((1.0, 1.0), (f64::INFINITY, 1.0), &frame), None);
    }

    #[test]
    fn grid_lines_one_way_or_both() {
        let frame = Frame {
            left: 50.0,
            top: 10.0,
            right: 150.0,
            bottom: 110.0,
        };
        let ticks = vec![(60.0, "1".to_string()), (140.0, "2".to_string())];
        let lines = |horizontal: bool, vertical: bool| {
            with_grids(horizontal, vertical, || {
                let mut figure = Figure::new(200.0, 200.0);
                x_axis(
                    &mut figure,
                    &frame,
                    &ticks,
                    None,
                    LabelRotation::Horizontal,
                    AXES_COLOR,
                );
                y_axis(&mut figure, &frame, &ticks, None, AXES_COLOR);
                figure
                    .shapes
                    .iter()
                    .filter_map(|s| match s {
                        crate::figure::Shape::Line { points, stroke }
                            if stroke.color == GRID_COLOR =>
                        {
                            Some(points[0].0 == points[1].0)
                        }
                        _ => None,
                    })
                    .collect::<Vec<bool>>()
            })
        };
        // `true` for an upright line.
        assert!(lines(false, false).is_empty());
        assert!(!lines(false, true).is_empty() && lines(false, true).iter().all(|&up| up));
        assert!(!lines(true, false).is_empty() && lines(true, false).iter().all(|&up| !up));
        assert_eq!(
            lines(true, true).len(),
            lines(true, false).len() + lines(false, true).len()
        );
    }

    #[test]
    fn frame_scales() {
        let frame = Frame {
            left: 10.0,
            top: 20.0,
            right: 110.0,
            bottom: 220.0,
        };
        assert_eq!((frame.width(), frame.height()), (100.0, 200.0));
        assert_eq!(frame.x_scale(0.0, 1.0).map(0.5), 60.0);
        assert_eq!(frame.y_scale(0.0, 1.0).map(1.0), 20.0);
    }

    #[test]
    fn axes_report_the_space_they_use() {
        let frame = Frame {
            left: 50.0,
            top: 10.0,
            right: 150.0,
            bottom: 110.0,
        };
        let mut figure = Figure::new(200.0, 200.0);
        let ticks = vec![(60.0, "a".to_string()), (140.0, "long label".to_string())];
        let plain = x_axis(
            &mut figure,
            &frame,
            &ticks,
            None,
            LabelRotation::Horizontal,
            AXES_COLOR,
        );
        let labelled = x_axis(
            &mut figure,
            &frame,
            &ticks,
            Some("x"),
            LabelRotation::Horizontal,
            AXES_COLOR,
        );
        let upright = x_axis(
            &mut figure,
            &frame,
            &ticks,
            None,
            LabelRotation::Vertical,
            AXES_COLOR,
        );
        assert!(plain > frame.bottom && labelled > plain && upright > plain);

        let left = y_axis(
            &mut figure,
            &frame,
            &[(50.0, "0.5".to_string())],
            Some("y"),
            AXES_COLOR,
        );
        assert!(left < frame.left - 15.0);
        let ticks = Ticks::covering(0.0, 1.0);
        assert!((frame.left - left - y_axis_width(&ticks, true)).abs() < 3.0);
    }

    /// The white space at the left, top, right and bottom of a figure.
    fn white_space(figure: &Figure) -> [f64; 4] {
        let (left, top, right, bottom) = content_bounds(figure).unwrap();
        [left, top, figure.width - right, figure.height - bottom]
    }

    /// A plot whose size is set keeps it, and what it draws grows into the
    /// white space beyond the margin: it is built a second time with that
    /// much more room.
    #[test]
    fn a_fitted_plot_keeps_its_set_size_and_the_margin() {
        let builds = std::cell::Cell::new(0);
        // A plot that leaves 30 points at the left, 40 at the right, 20
        // above and 50 below, whatever its size.
        let figure = fitting(|| {
            fitted(|| {
                builds.set(builds.get() + 1);
                let mut figure = Figure::with_size_inches(4.0, 3.0);
                let (width, height) = (figure.width - 70.0, figure.height - 70.0);
                figure.rect(30.0, 20.0, width, height, Some(Color::BLACK), None);
                figure.region(30.0, 20.0, width, height, "all", String::new());
                figure
            })
        });
        assert_eq!(builds.get(), 2);
        assert_eq!((figure.width, figure.height), (288.0, 216.0));
        for space in white_space(&figure) {
            assert!((space - FIGURE_MARGIN).abs() < 1e-9, "{space}");
        }
        // What can be pointed at moved with what is drawn.
        let region = &figure.regions[0];
        assert!((region.x - FIGURE_MARGIN).abs() < 1e-9 && (region.y - FIGURE_MARGIN).abs() < 1e-9);
        assert!((region.width - (288.0 - 2.0 * FIGURE_MARGIN)).abs() < 1e-9);
        // Outside `fitted` a set size is the size asked for.
        assert_eq!(set_width(4.0), 288.0);
        assert_eq!(set_height(3.0), 216.0);
    }

    /// Text drawn past the edge of a figure is brought inside: the plot is
    /// given less room, not more.
    #[test]
    fn a_fitted_plot_makes_room_for_what_overflowed() {
        let figure = fitting(|| {
            fitted(|| {
                let mut figure = Figure::with_size_inches(4.0, 3.0);
                let (width, height) = (figure.width, figure.height);
                figure.rect(-12.0, 10.0, width, height - 20.0, Some(Color::BLACK), None);
                figure
            })
        });
        assert_eq!((figure.width, figure.height), (288.0, 216.0));
        for space in white_space(&figure) {
            assert!((space - FIGURE_MARGIN).abs() < 1e-9, "{space}");
        }
    }

    /// A square that the height decides, in a figure made by `figure`
    /// (6 by 3 inches); how many times it was built.
    fn square(figure: impl Fn() -> Figure) -> (Figure, usize) {
        let builds = std::cell::Cell::new(0);
        let figure = fitting(|| {
            fitted(|| {
                builds.set(builds.get() + 1);
                let mut figure = figure();
                let side = figure.height - 40.0;
                let left = (figure.width - side) / 2.0;
                figure.rect(left, 20.0, side, side, Some(Color::BLACK), None);
                figure
            })
        });
        (figure, builds.get())
    }

    /// A plot whose shape is fixed (a square that the height decides) does
    /// not grow when its figure is made wider. Held to both its width and
    /// its height ([`SizedBy::Smaller`]), its figure is cut to it,
    /// narrower than asked, after no more than three builds.
    #[test]
    fn a_fitted_plot_of_fixed_shape_is_cut_to_what_it_draws() {
        let (figure, builds) = square(|| SizedBy::Smaller.figure(6.0, 3.0));
        assert!(builds <= 3, "{builds}");
        // As tall as asked; as wide as the square and its margins.
        assert_eq!(figure.height, 216.0);
        assert!(
            (figure.width - figure.height).abs() < 1e-9,
            "{}",
            figure.width
        );
        for space in white_space(&figure) {
            assert!((space - FIGURE_MARGIN).abs() < 1e-9, "{space}");
        }
        assert_eq!(figure.set_size, (Some(432.0), Some(216.0)));
    }

    /// Any other plot is the size set, even where it cannot take up the
    /// room: what it draws is in the middle, with the margin above and
    /// below and more at the sides.
    #[test]
    fn a_fitted_plot_is_the_size_set_even_where_it_cannot_fill_it() {
        let (figure, builds) = square(|| Figure::with_size_inches(6.0, 3.0));
        assert!(builds <= 3, "{builds}");
        assert_eq!((figure.width, figure.height), (432.0, 216.0));
        let [left, top, right, bottom] = white_space(&figure);
        assert!((top - FIGURE_MARGIN).abs() < 1e-9 && (bottom - FIGURE_MARGIN).abs() < 1e-9);
        assert!(
            (left - right).abs() < 1e-9 && left > 100.0,
            "{left} {right}"
        );
    }

    /// A plot of fixed shape sized by its width alone, or its height
    /// alone, is held to that one: the other is whatever the plot comes
    /// to, and is not recorded as set.
    #[test]
    fn a_plot_sized_by_one_length_is_as_large_the_other_way_as_it_comes() {
        // A square as wide as the figure less 40 points, with 30 above.
        let by = |sized_by: SizedBy| {
            fitting(|| {
                fitted(|| {
                    let mut figure = sized_by.figure(4.0, 2.0);
                    let (across, down) = (figure.width - 40.0, figure.height - 60.0);
                    let side = sized_by.side(across, down);
                    let spare = sized_by.spare(across, down, 72.0);
                    if !room(spare.0, spare.1) {
                        return Figure::message("The figure is too small for this plot");
                    }
                    sized_by.close(&mut figure, across, down, side);
                    figure.rect(20.0, 30.0, side, side, Some(Color::BLACK), None);
                    figure
                })
            })
        };
        let side = |figure: &Figure| match &figure.shapes[0] {
            Shape::Rect { width, .. } => *width,
            _ => panic!("a square"),
        };
        // By both: the height limits it.
        let both = by(SizedBy::Smaller);
        assert_eq!(both.height, 144.0);
        assert!(both.width < 288.0 - 100.0, "{}", both.width);
        // By its width: 4 inches wide, and as high as that makes it.
        let wide = by(SizedBy::Width);
        assert_eq!(wide.width, 288.0);
        assert_eq!(wide.set_size, (Some(288.0), None));
        assert!((side(&wide) - (288.0 - 2.0 * FIGURE_MARGIN)).abs() < 1e-9);
        assert!((wide.height - 288.0).abs() < 1e-9, "{}", wide.height);
        // By its height: 2 inches high, and as wide as that makes it.
        let high = by(SizedBy::Height);
        assert_eq!(high.height, 144.0);
        assert_eq!(high.set_size, (None, Some(144.0)));
        assert!((high.width - 144.0).abs() < 1e-9, "{}", high.width);
        for figure in [&both, &wide, &high] {
            for space in white_space(figure) {
                assert!((space - FIGURE_MARGIN).abs() < 1e-9, "{space}");
            }
        }
        // Too small by the length that decides, and only that one is named.
        let small = fitting(|| {
            fitted(|| {
                let figure = SizedBy::Width.figure(1.0, 9.0);
                let spare = SizedBy::Width.spare(figure.width - 40.0, figure.height - 60.0, 72.0);
                assert!(!room(spare.0, spare.1) || figure.width >= 112.0);
                if !room(spare.0, spare.1) {
                    return Figure::message("The figure is too small for this plot");
                }
                let mut figure = figure;
                figure.rect(20.0, 30.0, 72.0, 72.0, Some(Color::BLACK), None);
                figure
            })
        });
        assert!(lines(&small)[1].starts_with("It needs a width of at least "));
        assert!(!lines(&small)[1].contains("height"));
    }

    /// A size that follows what is drawn (so many rows of a set height) is
    /// only cut: the plot is built once. A message is left as it is, and a
    /// plot built inside another's fitting is built once.
    #[test]
    fn a_fitted_plot_sized_by_its_content_is_built_once() {
        let builds = std::cell::Cell::new(0);
        let rows = || {
            builds.set(builds.get() + 1);
            let mut figure = Figure::new(300.0, 500.0);
            figure.rect(25.0, 30.0, 250.0, 400.0, Some(Color::BLACK), None);
            figure
        };
        let figure = fitting(|| fitted(rows));
        assert_eq!(builds.get(), 1);
        assert_eq!(
            (figure.width, figure.height),
            (250.0 + 2.0 * FIGURE_MARGIN, 400.0 + 2.0 * FIGURE_MARGIN)
        );

        let message = fitting(|| fitted(|| Figure::message("Nothing to plot")));
        assert_eq!(message, Figure::message("Nothing to plot"));

        builds.set(0);
        let nested = fitting(|| fitted(|| fitted(rows)));
        assert_eq!(builds.get(), 1);
        assert_eq!(nested, figure);

        // `cut_to_margin` keeps a size that the cut comes within a point
        // of, with what is drawn in the middle.
        let mut close = Figure::new(300.0, 500.0);
        close.rect(8.0, 7.0, 285.0, 486.0, Some(Color::BLACK), None);
        cut_to_margin(&mut close, (Some(300.0), None));
        assert_eq!(close.width, 300.0);
        assert_eq!(close.height, 486.0 + 2.0 * FIGURE_MARGIN);
        let [left, top, right, _] = white_space(&close);
        assert!((left - 7.5).abs() < 1e-9 && (right - 7.5).abs() < 1e-9);
        assert!((top - FIGURE_MARGIN).abs() < 1e-9);
    }

    /// The text of a figure, line by line.
    fn lines(figure: &Figure) -> Vec<String> {
        figure
            .shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    /// A plot `width` by `height` inches that draws a legend 62 points
    /// wide outside the figure it laid out, to the right, making the
    /// figure that much wider, and that needs its data area to be at
    /// least an inch each way (it leaves 100 points across and 50 down
    /// for its labels).
    fn with_legend_outside(width: f64, height: f64) -> Figure {
        fitted(|| {
            let mut figure = Figure::with_size_inches(width, height);
            let (across, down) = (figure.width, figure.height);
            if !room(across - 100.0 - 72.0, down - 50.0 - 72.0) {
                return Figure::message("The figure is too small for this plot");
            }
            figure.rect(
                10.0,
                10.0,
                across - 20.0,
                down - 20.0,
                Some(Color::BLACK),
                None,
            );
            figure.rect(across + 5.0, 10.0, 62.0, 30.0, Some(Color::BLACK), None);
            figure.width = across + 72.0;
            figure
        })
    }

    /// What a plot draws outside the figure it laid out (a legend beside
    /// it) does not make the figure larger than its settings say: the
    /// plot is given that much less room. The figure records the size it
    /// was held to.
    #[test]
    fn a_fitted_plot_is_held_to_its_set_size() {
        let figure = fitting(|| with_legend_outside(4.0, 3.0));
        assert_eq!((figure.width, figure.height), (288.0, 216.0));
        assert_eq!(figure.set_size, (Some(288.0), Some(216.0)));
        for space in white_space(&figure) {
            assert!((space - FIGURE_MARGIN).abs() < 1e-9, "{space}");
        }
        // The plot gave up the room of the legend and of the space before
        // it: 77 points.
        let Shape::Rect { width, .. } = &figure.shapes[0] else {
            panic!("the plot is drawn first");
        };
        assert!(
            (width - (288.0 - 2.0 * FIGURE_MARGIN - 77.0)).abs() < 1e-9,
            "{width}"
        );
        // A size that follows what is drawn is not recorded as set.
        let free = fitting(|| {
            fitted(|| {
                let mut figure = Figure::new(300.0, 200.0);
                figure.rect(10.0, 10.0, 280.0, 180.0, Some(Color::BLACK), None);
                figure
            })
        });
        assert_eq!(free.set_size, (None, None));
    }

    /// A plot that cannot be drawn in the size set is replaced by a
    /// message naming the least width and height it can be drawn in, to
    /// the next twentieth of an inch: set to that size it is drawn, a
    /// twentieth less and it is not.
    #[test]
    fn a_plot_that_does_not_fit_names_the_size_it_needs() {
        // Across, the data area needs 72 points beside 100 for labels;
        // drawn so, the plot and its legend are 229 points wide, and the
        // margins add 14.4: 243.4 points, 3.381 inches.
        let narrow = fitting(|| with_legend_outside(2.0, 3.0));
        assert_eq!(
            lines(&narrow),
            [
                "The plot does not fit in the figure size set.",
                "It needs a width of at least 3.40 in."
            ]
        );
        assert_eq!(narrow.set_size, (None, None));
        let enough = fitting(|| with_legend_outside(3.4, 3.0));
        assert!(lines(&enough).is_empty());
        assert!((enough.width - 3.4 * 72.0).abs() < 1e-9 && enough.height == 216.0);
        let less = fitting(|| with_legend_outside(3.35, 3.0));
        assert_eq!(lines(&less), lines(&narrow));

        // Down, 72 points beside 50, less the 20 of white space the plot
        // leaves and with the margins: 116.4 points, 1.617 inches.
        let short = fitting(|| with_legend_outside(4.0, 1.0));
        assert_eq!(lines(&short)[1], "It needs a height of at least 1.65 in.");
        assert!(lines(&fitting(|| with_legend_outside(4.0, 1.65))).is_empty());
        assert!(!lines(&fitting(|| with_legend_outside(4.0, 1.6))).is_empty());

        let both = fitting(|| with_legend_outside(2.0, 1.0));
        assert_eq!(
            lines(&both)[1],
            "It needs a width of at least 3.40 in and a height of at least 1.65 in."
        );
        assert!(lines(&fitting(|| with_legend_outside(3.4, 1.65))).is_empty());

        // What is too large however little room the plot is given (a
        // title wider than the figure) is needed in full.
        let titled = |width: f64| {
            fitting(|| {
                fitted(|| {
                    let mut figure = Figure::with_size_inches(width, 3.0);
                    let (across, down) = (figure.width, figure.height);
                    if !room(across - 100.0, down - 100.0) {
                        return Figure::message("The figure is too small for this plot");
                    }
                    figure.rect(
                        10.0,
                        30.0,
                        across - 20.0,
                        down - 40.0,
                        Some(Color::BLACK),
                        None,
                    );
                    figure.rect(10.0, 10.0, 300.0, 10.0, Some(Color::BLACK), None);
                    figure
                })
            })
        };
        // 300 points and the margins: 314.4 points, 4.367 inches.
        assert_eq!(
            lines(&titled(3.0))[1],
            "It needs a width of at least 4.40 in."
        );
        assert!(lines(&titled(4.4)).is_empty());

        // A message for another reason is left as it is.
        let other = fitting(|| {
            fitted(|| {
                let _ = Figure::with_size_inches(2.0, 2.0);
                Figure::message("Nothing to plot")
            })
        });
        assert_eq!(lines(&other), ["Nothing to plot"]);
    }

    /// A plot whose layout jumps as its room changes (a note that wraps)
    /// can pass the set size from one build to the next without meeting
    /// it: it is drawn a little smaller in a figure of the size set, not
    /// turned away.
    #[test]
    fn a_plot_whose_layout_jumps_is_drawn_a_little_smaller() {
        let builds = std::cell::Cell::new(0);
        let figure = fitting(|| {
            fitted(|| {
                builds.set(builds.get() + 1);
                let mut figure = Figure::with_size_inches(4.0, 3.0);
                let (across, down) = (figure.width, figure.height);
                figure.rect(
                    10.0,
                    10.0,
                    across - 20.0,
                    down - 20.0,
                    Some(Color::BLACK),
                    None,
                );
                // From 290 points of room, something 20 points past the edge.
                if across >= 290.0 {
                    figure.rect(across, 10.0, 10.0, 10.0, Some(Color::BLACK), None);
                }
                figure
            })
        });
        assert!(builds.get() <= 6, "{}", builds.get());
        assert!(lines(&figure).is_empty());
        // The size set, the plot in the middle of the few points it could
        // not take.
        assert_eq!((figure.width, figure.height), (288.0, 216.0));
        let [left, _, right, _] = white_space(&figure);
        assert!((left - right).abs() < 1e-9 && left > FIGURE_MARGIN && left < 12.0);
    }

    /// Every plot of this crate goes through `fitted`: with the fitting
    /// on, each leaves the margin.
    #[test]
    fn the_plots_of_this_crate_are_fitted() {
        let figure = fitting(|| {
            crate::histogram::p_value_histogram(
                &[0.01, 0.2, 0.5, 0.9],
                &crate::histogram::PValueOptions::default(),
            )
        });
        for space in white_space(&figure) {
            assert!((space - FIGURE_MARGIN).abs() <= 0.5, "{space}");
        }
        let defaults = crate::histogram::PValueOptions::default();
        assert_eq!(figure.width, defaults.width * 72.0);
        assert_eq!(figure.height, defaults.height * 72.0);
    }

    /// Settings saved when the palette was spelt the British way are
    /// still read, and written back in the spelling of today.
    #[test]
    fn a_palette_saved_under_its_old_spelling_is_read() {
        let old = "\"ColourBlindSafe\"";
        let groups: GroupPalette = serde_json::from_str(old).unwrap();
        assert_eq!(groups, GroupPalette::ColorBlindSafe);
        let features: crate::composition::Palette = serde_json::from_str(old).unwrap();
        assert_eq!(features, crate::composition::Palette::ColorBlindSafe);
        assert_eq!(
            serde_json::to_string(&groups).unwrap(),
            "\"ColorBlindSafe\""
        );
    }

    #[test]
    fn markers_and_colors() {
        let mut figure = Figure::new(50.0, 50.0);
        for i in 0..7 {
            marker(
                &mut figure,
                Marker::for_group(i),
                25.0,
                25.0,
                30.0,
                group_color(i),
            );
        }
        assert_eq!(figure.shapes.len(), 7);
        // Eleven shapes in turn: the six of STAMP v2's first, and never
        // the pentagon.
        assert_eq!(Marker::for_group(5), Marker::TriangleDown);
        assert_eq!(Marker::for_group(6), Marker::Star);
        assert_eq!(Marker::for_group(10), Marker::TriangleRight);
        assert_eq!(Marker::for_group(11), Marker::Circle);
        assert!((0..40).all(|i| Marker::for_group(i) != Marker::Pentagon));
        // A color and a shape come together again only after every pair.
        for colors in [8, 9, 12, 18, 20] {
            assert!((1..colors * Marker::FOR_GROUPS)
                .all(|i| i % colors != 0 || i % Marker::FOR_GROUPS != 0));
        }
        assert_eq!(group_color(0), Color::rgb(128, 177, 211));
        // Twenty colors, the first ten STAMP v2's, then again from the
        // start.
        assert_eq!(group_color(9), Color::rgb(204, 235, 197));
        assert_eq!(group_color(10), Color::rgb(31, 119, 180));
        assert_eq!(group_color(20), group_color(0));
        assert_eq!(group_color(99), group_color(19));
        let mut distinct = GROUP_COLORS.to_vec();
        distinct.sort_by_key(|c| (c.r, c.g, c.b));
        distinct.dedup();
        assert_eq!(distinct.len(), 20);
        assert!(GROUP_COLORS.iter().all(|&c| c != Color::BLACK));
        assert_eq!(repeated_colors_note(20), None);
        assert!(repeated_colors_note(21).unwrap().contains("21 groups"));
        // Every shape draws one shape.
        let mut figure = Figure::new(50.0, 50.0);
        for kind in Marker::ALL {
            marker_styled(
                &mut figure,
                kind,
                25.0,
                25.0,
                30.0,
                None,
                Stroke::solid(Color::BLACK, 1.0),
            );
        }
        assert_eq!(figure.shapes.len(), Marker::ALL.len());
    }

    /// Positions saved by earlier versions are read: the extended error
    /// bar plot's upper and lower centre (of the figure) as above and below
    /// the plot, the composition bar plot's and map's sides as they were.
    #[test]
    fn earlier_legend_positions_are_read() {
        let read = |name: &str| -> LegendPosition {
            serde_json::from_str(&format!("\"{name}\"")).unwrap()
        };
        assert_eq!(read("UpperCenter"), LegendPosition::Above);
        assert_eq!(read("LowerCenter"), LegendPosition::Below);
        assert_eq!(read("UpperLeft"), LegendPosition::UpperLeft);
        for side in ["Left", "Right", "Above", "Below", "None"] {
            assert_eq!(read(side).name().split(' ').next(), Some(side));
        }
        assert_eq!(
            serde_json::to_string(&LegendPosition::Right).unwrap(),
            "\"Right\""
        );
    }

    /// A legend outside the plot goes next to what is drawn, in the
    /// margin the plot left, and the figure grows only when there is no
    /// room; above and below, its rows may be as wide as the figure.
    #[test]
    fn outside_legends_are_close_to_the_plot_and_use_the_figures_width() {
        // What is drawn (the plot with its names) and, narrower, the plot.
        let (left, top, right, bottom) = (60.0, 40.0, 240.0, 160.0);
        let frame = Frame {
            left: 100.0,
            top,
            right: 200.0,
            bottom,
        };
        let entries: Vec<(String, Color)> = ["Alpha", "Beta", "Gamma", "Delta"]
            .iter()
            .enumerate()
            .map(|(i, name)| (name.to_string(), group_color(i)))
            .collect();
        let bounds = |figure: &Figure| {
            let fold =
                |pick: fn(&crate::figure::Region) -> f64, start: f64, f: fn(f64, f64) -> f64| {
                    figure.legend.iter().map(pick).fold(start, f)
                };
            (
                fold(|r| r.x, f64::INFINITY, f64::min),
                fold(|r| r.y, f64::INFINITY, f64::min),
                fold(|r| r.x + r.width, 0.0, f64::max),
                fold(|r| r.y + r.height, 0.0, f64::max),
            )
        };
        let gap = LEGEND_OUTSIDE_GAP;
        for position in [
            LegendPosition::Above,
            LegendPosition::Below,
            LegendPosition::Left,
            LegendPosition::Right,
        ] {
            let mut figure = Figure::new(300.0, 200.0);
            figure.rect(left, top, right - left, bottom - top, None, None);
            outside_legend(&mut figure, &frame, &entries, None, position);
            assert_eq!(
                (figure.width, figure.height),
                (300.0, 200.0),
                "{position:?}"
            );
            let (l, t, r, b) = bounds(&figure);
            let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
            match position {
                LegendPosition::Above => assert!(close(b, top - gap), "{b}"),
                LegendPosition::Below => assert!(close(t, bottom + gap), "{t}"),
                LegendPosition::Left => assert!(close(r, left - gap), "{r}"),
                _ => assert!(close(l, right + gap), "{l}"),
            }
            if matches!(position, LegendPosition::Above | LegendPosition::Below) {
                // One row, wider than the plot and centred on it.
                assert!(close(b - t, legend_line()), "{position:?}");
                assert!(r - l > frame.width() && l >= gap && r <= 300.0 - gap);
                assert!(close((l + r) / 2.0, 150.0), "{position:?}");
            }
        }
        // With no margin, the figure grows by the legend and the space
        // on either side of it.
        let mut figure = Figure::new(300.0, 200.0);
        figure.rect(0.0, 0.0, 300.0, 200.0, None, None);
        outside_legend(&mut figure, &frame, &entries, None, LegendPosition::Below);
        assert!((figure.height - (200.0 + gap + legend_line() + gap)).abs() < 1e-9);
        // In a figure too narrow for one row, as few rows as fit.
        let mut figure = Figure::new(120.0, 200.0);
        outside_legend(&mut figure, &frame, &entries, None, LegendPosition::Below);
        let (l, t, r, b) = bounds(&figure);
        assert!(l >= 0.0 && r <= 120.0);
        assert!((b - t - 2.0 * legend_line()).abs() < 1e-9);
    }

    #[test]
    fn legend_fits_in_its_corner() {
        let frame = Frame {
            left: 0.0,
            top: 0.0,
            right: 200.0,
            bottom: 100.0,
        };
        let entries = vec![
            ("Lean".to_string(), group_color(0)),
            ("Obese".to_string(), group_color(1)),
        ];
        for position in LegendPosition::ALL {
            let mut figure = Figure::new(200.0, 100.0);
            legend(&mut figure, &frame, &entries, position);
            if position == LegendPosition::None {
                continue;
            }
            assert_eq!(figure.shapes.len(), 4, "{}", position.name());
            for shape in &figure.shapes {
                if let crate::figure::Shape::Rect {
                    x,
                    y,
                    width,
                    height,
                    ..
                } = shape
                {
                    assert!(
                        *x >= 0.0
                            && x + width <= figure.width
                            && *y >= 0.0
                            && y + height <= figure.height
                    );
                }
            }
            let rects: Vec<(f64, f64)> = figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    crate::figure::Shape::Rect { x, y, .. } => Some((*x, *y)),
                    _ => None,
                })
                .collect();
            match position {
                // Above or below, the figure grows to hold the legend,
                // which is centred on the frame in one row here.
                LegendPosition::Above | LegendPosition::Below => {
                    assert!(figure.height > 100.0, "{}", position.name());
                    assert_eq!(figure.width, 200.0);
                    assert_eq!(rects[0].1, rects[1].1, "one row");
                    assert!(rects[0].0 > 40.0, "centred");
                }
                // Beside the plot, it grows wider; the legend is a column
                // from the top of the frame, clear of what was drawn.
                LegendPosition::Left | LegendPosition::Right => {
                    assert!(figure.width > 200.0, "{}", position.name());
                    assert_eq!(figure.height, 100.0);
                    assert_eq!(rects[0].0, rects[1].0, "one column");
                    assert!(rects[0].1 < rects[1].1 && rects[0].1 < 20.0);
                    if position == LegendPosition::Right {
                        assert!(rects[0].0 >= 200.0);
                    } else {
                        assert!(rects[0].0 < 20.0);
                    }
                }
                _ => {
                    assert_eq!((figure.width, figure.height), (200.0, 100.0));
                    let x = rects[0].0;
                    assert!(x > frame.left && x < frame.right, "{}", position.name());
                }
            }
        }
        let mut figure = Figure::new(200.0, 100.0);
        legend(&mut figure, &frame, &entries, LegendPosition::None);
        assert!(figure.shapes.is_empty());
        // Above the plot, what was drawn moves down beneath the legend.
        let mut figure = Figure::new(200.0, 100.0);
        figure.rect(10.0, 10.0, 5.0, 5.0, None, None);
        figure.region(10.0, 10.0, 5.0, 5.0, "x", String::new());
        legend(&mut figure, &frame, &entries, LegendPosition::Above);
        let crate::figure::Shape::Rect { y, .. } = figure.shapes[0] else {
            panic!("a rectangle");
        };
        let grown = figure.height - 100.0;
        assert_eq!(y, 10.0 + grown);
        assert_eq!(figure.regions[0].y, 10.0 + grown);
    }

    /// Where the first swatch of a legend was drawn.
    fn swatch(figure: &Figure, from: usize) -> (f64, f64) {
        match &figure.shapes[from] {
            crate::figure::Shape::Rect { x, y, .. } => (*x, *y),
            other => panic!("not a swatch: {other:?}"),
        }
    }

    #[test]
    fn best_legend_avoids_what_is_drawn() {
        let frame = Frame {
            left: 0.0,
            top: 0.0,
            right: 200.0,
            bottom: 100.0,
        };
        let entries = vec![("Lean".to_string(), group_color(0))];
        let fill = Some(Color::BLACK);

        // An empty frame: the upper right, as in matplotlib.
        let mut figure = Figure::new(200.0, 100.0);
        figure.rect(0.0, 0.0, 200.0, 100.0, Some(Color::WHITE), None);
        legend(&mut figure, &frame, &entries, LegendPosition::Best);
        let (x, y) = swatch(&figure, 1);
        assert!(x > 100.0 && y < 50.0, "({x}, {y})");

        // Bars in the upper right and upper left: the lower left.
        let mut figure = Figure::new(200.0, 100.0);
        figure.rect(150.0, 0.0, 50.0, 40.0, fill, None);
        figure.rect(0.0, 0.0, 50.0, 40.0, fill, None);
        legend(&mut figure, &frame, &entries, LegendPosition::Best);
        let (x, y) = swatch(&figure, 2);
        assert!(x < 100.0 && y > 50.0, "({x}, {y})");

        // A line through three corners and points in the fourth: a side.
        let mut figure = Figure::new(200.0, 100.0);
        figure.shapes.push(crate::figure::Shape::Line {
            points: vec![(20.0, 95.0), (20.0, 12.0), (190.0, 12.0)],
            stroke: Stroke::solid(Color::BLACK, 1.0),
        });
        figure.circle(180.0, 85.0, 3.0, fill, None);
        legend(&mut figure, &frame, &entries, LegendPosition::Best);
        let (x, y) = swatch(&figure, 2);
        assert!(x > 100.0 && (30.0..70.0).contains(&y), "({x}, {y})");
    }

    #[test]
    fn best_legend_avoids_text() {
        let frame = Frame {
            left: 0.0,
            top: 0.0,
            right: 200.0,
            bottom: 100.0,
        };
        let entries = vec![("Lean".to_string(), group_color(0))];
        // A name in the upper right: the legend goes to the upper left.
        let mut figure = Figure::new(200.0, 100.0);
        figure.text(
            190.0,
            12.0,
            "Bacteroidetes",
            TextStyle::new(9.0).align(HAlign::Right, VAlign::Middle),
        );
        legend(&mut figure, &frame, &entries, LegendPosition::Best);
        let (x, y) = swatch(&figure, 1);
        assert!(x < 100.0 && y < 50.0, "({x}, {y})");
        // A name turned upright counts by the room it takes when turned:
        // it reads upwards to its end at the anchor, so it hangs below it
        // (as the names beneath an axis).
        let upright = TextStyle::new(9.0)
            .align(HAlign::Right, VAlign::Middle)
            .rotated(90.0);
        let (l, t, r, b) = text_box(180.0, 5.0, "Bacteroidetes", &upright);
        assert!(
            r - l < 12.0 && b - t > 40.0 && (t - 5.0).abs() < 1e-9,
            "{l} {t} {r} {b}"
        );
        // Names hanging down the right and left sides from the top: the
        // lower left.
        let mut figure = Figure::new(200.0, 100.0);
        figure.text(185.0, 5.0, "Bacteroidetes", upright);
        figure.text(15.0, 5.0, "Bacteroidetes", upright);
        legend(&mut figure, &frame, &entries, LegendPosition::Best);
        let (x, y) = swatch(&figure, 2);
        assert!(x < 100.0 && y > 70.0, "({x}, {y})");
    }

    #[test]
    fn best_legend_goes_above_when_every_place_within_covers_something() {
        let frame = Frame {
            left: 0.0,
            top: 0.0,
            right: 200.0,
            bottom: 100.0,
        };
        let entries = vec![("Lean".to_string(), group_color(0))];
        // Points all over the plot.
        let mut figure = Figure::new(200.0, 100.0);
        for i in 0..20 {
            for j in 0..10 {
                figure.circle(
                    5.0 + 10.0 * i as f64,
                    5.0 + 10.0 * j as f64,
                    2.0,
                    Some(Color::BLACK),
                    None,
                );
            }
        }
        assert_eq!(
            legend_place(&figure, &frame, &entries, LegendPosition::Best),
            LegendPosition::Above
        );
        let drawn = figure.shapes.len();
        legend(&mut figure, &frame, &entries, LegendPosition::Best);
        // The figure grew to hold the legend above what was drawn.
        assert!(figure.height > 100.0);
        let (_, y) = swatch(&figure, drawn);
        let grown = figure.height - 100.0;
        assert!(y < grown, "{y} {grown}");
        // A place chosen by the user is kept, covered or not.
        assert_eq!(
            legend_place(&figure, &frame, &entries, LegendPosition::UpperLeft),
            LegendPosition::UpperLeft
        );
        // With a clear corner, Best stays within the plot.
        let mut figure = Figure::new(200.0, 100.0);
        figure.circle(100.0, 50.0, 2.0, Some(Color::BLACK), None);
        assert_eq!(
            legend_place(&figure, &frame, &entries, LegendPosition::Best),
            LegendPosition::UpperRight
        );
    }

    /// The size of each piece of text drawn with that content.
    fn size_of(figure: &Figure, wanted: &str) -> f64 {
        figure
            .shapes
            .iter()
            .find_map(|s| match s {
                crate::figure::Shape::Text { text, style, .. } if text == wanted => {
                    Some(style.size)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("no text {wanted}"))
    }

    fn axes_and_legend(figure: &mut Figure) {
        let frame = Frame {
            left: 60.0,
            top: 10.0,
            right: 300.0,
            bottom: 200.0,
        };
        let ticks = [(100.0, "1.5".to_string())];
        x_axis(
            figure,
            &frame,
            &ticks,
            Some("x label"),
            LabelRotation::Horizontal,
            AXES_COLOR,
        );
        y_axis(
            figure,
            &frame,
            &[(50.0, "7".to_string())],
            Some("y label"),
            AXES_COLOR,
        );
        legend(
            figure,
            &frame,
            &[("entry".to_string(), Color::BLACK)],
            LegendPosition::UpperRight,
        );
    }

    #[test]
    fn shared_text_is_sized_by_the_fonts_in_force() {
        // The defaults: ticks 8, axis labels and legends 9.
        let mut figure = Figure::new(320.0, 240.0);
        axes_and_legend(&mut figure);
        assert_eq!(size_of(&figure, "1.5"), 8.0);
        assert_eq!(size_of(&figure, "7"), 8.0);
        assert_eq!(size_of(&figure, "x label"), 9.0);
        assert_eq!(size_of(&figure, "y label"), 9.0);
        assert_eq!(size_of(&figure, "entry"), 9.0);

        let chosen = Fonts {
            tick: 11.0,
            axis_label: 14.0,
            legend: 6.5,
            ..Fonts::default()
        };
        let (mut figure, mut plain) = (Figure::new(320.0, 240.0), Figure::new(320.0, 240.0));
        let width = with_fonts(chosen, || {
            axes_and_legend(&mut figure);
            y_axis_width(&Ticks::covering(0.0, 100.0), true)
        });
        assert_eq!(size_of(&figure, "1.5"), 11.0);
        assert_eq!(size_of(&figure, "x label"), 14.0);
        assert_eq!(size_of(&figure, "y label"), 14.0);
        assert_eq!(size_of(&figure, "entry"), 6.5);
        // Larger text takes more room, and the sizes are restored after.
        assert!(width > y_axis_width(&Ticks::covering(0.0, 100.0), true));
        assert_eq!(fonts(), Fonts::default());
        axes_and_legend(&mut plain);
        assert_eq!(size_of(&plain, "1.5"), 8.0);
        assert!(x_axis_room() >= 0.4 * INCH);
        assert!(with_fonts(chosen, x_axis_room) > x_axis_room());
    }

    #[test]
    fn group_names_can_carry_their_sizes() {
        assert_eq!(group_label("Greenland", None, Some(7)), "Greenland (7)");
        assert_eq!(group_label("Greenland", None, None), "Greenland");
        // The size follows the shortened name, and is never cut off.
        assert_eq!(group_label("Greenland", Some(4), Some(7)), "Gree... (7)");
        assert_eq!(group_label("Greenland", Some(4), None), "Gree...");

        // An entry of a legend names its group with or without the size.
        let groups = ["Greenland", "Core (2)"];
        let is_group = |name: &str| groups.contains(&name);
        assert_eq!(group_of_label("Greenland", is_group), Some("Greenland"));
        assert_eq!(group_of_label("Greenland (7)", is_group), Some("Greenland"));
        // A group whose own name ends like a size.
        assert_eq!(group_of_label("Core (2)", is_group), Some("Core (2)"));
        assert_eq!(group_of_label("Core (2) (5)", is_group), Some("Core (2)"));
        for other in ["Iceland (7)", "Greenland (many)", "Greenland ()", "Core"] {
            assert_eq!(group_of_label(other, is_group), None, "{other}");
        }
    }
}
