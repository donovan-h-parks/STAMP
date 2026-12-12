//! Core of STAMP: profiles, metadata, file parsers, statistical tests,
//! multiple-test corrections and filtering.
//!
//! Rules for this crate, which keep it easy to test and let the GUI and the
//! command line share it:
//!
//! * no filesystem access: parsers take bytes or strings, never paths;
//! * no threads of its own: the long analyses split their work among the
//!   threads of the current `rayon` pool, which the caller chooses (see
//!   [`stats::parallel`]), and give the same results with any number;
//! * no UI or plotting types.
//!
//! Results are checked against the reference outputs in `tests/golden`,
//! generated from the original Python implementation (see `tests/golden/README.md`).

// Reference values in tests are copied verbatim from their sources.
#![cfg_attr(test, allow(clippy::excessive_precision))]

pub mod counts;
pub mod error;
pub mod import;
pub mod metadata;
pub mod profile;
pub mod profile_tree;
pub mod selection;
pub mod stats;
pub mod text;

pub use counts::Counts;
pub use error::{Result, StampError};
pub use metadata::{Groups, Metadata, Pairing};
pub use profile::{
    is_unclassified_feature, CorrelationProfile, Feature, GroupProfile, MultiGroupProfile, Profile,
    SampleProfile, SecondGroup, Unclassified, ALL_OTHER_SAMPLES, POOLED_UNCLASSIFIED,
};
pub use profile_tree::{ProfileTree, ENTIRE_SAMPLE};
pub use selection::{Comparison, Condition, SampleSelection};

/// Version of the STAMP port.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
