//! STAMP plots.
//!
//! Each plot builds a backend-neutral [`Figure`]: positioned shapes and text,
//! plus the data item each mark belongs to. A figure has two renderers:
//!
//! * the GUI draws it with egui's painter (in `stamp-gui`), which keeps plots
//!   sharp on screen and leaves room for interaction such as hover, selection
//!   and zoom;
//! * this crate exports it as SVG and PDF, each written directly from the
//!   figure, and as PNG drawn from the SVG (with resvg).
//!
//! Both renderers share the bundled fonts ([`text::PlotFont`], with Droid
//! Sans Fallback for the characters they lack) and one text-measurement
//! routine, so that on-screen layout and exported layout match on every
//! platform.
//!
//! This crate must stay free of egui and of filesystem access.

pub mod ancom_plot;
pub mod axes;
pub mod axis;
pub mod co_occurrence_plot;
pub mod community_plots;
pub mod composition;
pub mod correlation_plot;
pub mod custom;
pub mod dendrogram_plot;
pub mod distance_heatmap;
pub mod export;
pub mod extended_error_bar;
pub mod feature_plots;
pub mod figure;
pub mod geo;
pub mod group_heatmap;
pub mod heatmap;
pub mod histogram;
pub mod map_plot;
pub mod merge;
pub mod multi_box;
pub mod ordination_plot;
pub mod ordination_style;
pub mod p_values;
pub mod pdf;
pub mod post_hoc;
pub mod prevalence_plot;
pub mod rank_abundance;
pub mod rarefaction;
pub mod sample_plots;
pub mod scatter;
pub mod shared_features;
pub mod svg;
pub mod text;
pub mod volcano;

pub use figure::{Color, Figure, HAlign, Region, Shape, Stroke, TextStyle, VAlign};

/// Order for sorting by magnitude, largest first: finite values by their
/// absolute value, descending, then infinities and NaN (an effect that
/// could not be measured, such as the logarithm of a zero ratio), which
/// would otherwise come before them all.
pub(crate) fn larger_magnitude_first(a: f64, b: f64) -> std::cmp::Ordering {
    match (a.is_finite(), b.is_finite()) {
        (true, true) => b.abs().total_cmp(&a.abs()),
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        (false, false) => std::cmp::Ordering::Equal,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn non_finite_magnitudes_come_last() {
        let mut values = [
            0.5,
            f64::NAN,
            -3.0,
            f64::INFINITY,
            2.0,
            f64::NEG_INFINITY,
            -f64::NAN,
        ];
        values.sort_by(|a, b| super::larger_magnitude_first(*a, *b));
        assert_eq!(values[..3], [-3.0, 2.0, 0.5]);
        assert!(values[3..].iter().all(|v| !v.is_finite()));
    }
}
