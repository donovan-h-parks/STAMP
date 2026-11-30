//! STAMP session files (`.stm`): the data and the state of the window in
//! one file, so that a session can be saved and picked up again exactly as
//! it was.
//!
//! A session file is gzip-compressed JSON holding the profile (as the text
//! of a STAMP profile file), the metadata (as the text of a metadata file)
//! and the state of the window. Results are not stored: the analyses run
//! again when the session is loaded, and give the same values, since
//! everything they depend on (the data, the settings, the seed of the
//! random numbers) is in the file.

use std::io::Write;

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use stamp_core::{Metadata, ProfileTree};

/// The extension of a session file.
pub const EXTENSION: &str = "stm";

/// What a session file says it is.
pub const FORMAT: &str = "STAMP session";

/// The version of the layout of the file. A file of a later version is
/// refused.
///
/// 1: STAMP 3.0.0.
pub const VERSION: u32 = 1;

/// The contents of a session file; `state` is the state of the window.
#[derive(Debug, Serialize, Deserialize)]
pub struct SessionFile<S> {
    pub format: String,
    pub version: u32,
    /// The version of STAMP that wrote the file.
    pub stamp_version: String,
    pub profile_name: String,
    /// The profile, as the text of a STAMP profile file.
    pub profile: String,
    pub metadata_name: String,
    /// The metadata, as the text of a metadata file, if any was loaded.
    pub metadata: Option<String>,
    pub state: S,
}

impl<S> SessionFile<S> {
    pub fn new(
        profile: (&str, &ProfileTree),
        metadata: Option<(&str, &Metadata)>,
        state: S,
    ) -> SessionFile<S> {
        SessionFile {
            format: FORMAT.to_string(),
            version: VERSION,
            stamp_version: stamp_core::VERSION.to_string(),
            profile_name: profile.0.to_string(),
            profile: profile_text(profile.1),
            metadata_name: metadata.map(|m| m.0.to_string()).unwrap_or_default(),
            metadata: metadata.map(|m| metadata_text(m.1)),
            state,
        }
    }
}

/// The bytes of a session file.
pub fn encode<S: Serialize>(file: &SessionFile<S>) -> Result<Vec<u8>, String> {
    let failed = |e: &dyn std::fmt::Display| format!("The session could not be saved: {e}");
    let json = serde_json::to_vec(file).map_err(|e| failed(&e))?;
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(&json).map_err(|e| failed(&e))?;
    encoder.finish().map_err(|e| failed(&e))
}

/// Read a session file, compressed or already decompressed.
pub fn decode<S: DeserializeOwned>(bytes: &[u8]) -> Result<SessionFile<S>, String> {
    let not_a_session = || "This is not a STAMP session file.".to_string();
    let bytes = stamp_core::text::decompress(bytes).map_err(|_| not_a_session())?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| not_a_session())?;
    if value.get("format").and_then(|f| f.as_str()) != Some(FORMAT) {
        return Err(not_a_session());
    }
    let version = value.get("version").and_then(|v| v.as_u64()).unwrap_or(0);
    let written_by = value
        .get("stamp_version")
        .and_then(|v| v.as_str())
        .unwrap_or("another version")
        .to_string();
    if version > u64::from(VERSION) {
        return Err(format!(
            "This session was saved by a newer STAMP ({written_by}) and cannot be read by \
             this one ({}).",
            stamp_core::VERSION
        ));
    }
    serde_json::from_value(value).map_err(|e| {
        format!(
            "This session, saved by STAMP {written_by}, cannot be read by this version ({}): {e}.",
            stamp_core::VERSION
        )
    })
}

/// A number as written in a profile: whole numbers without a decimal
/// point, others with every digit, so that reading it gives the same
/// number.
fn number(value: f64) -> String {
    format!("{value}")
}

/// The profile as the text of a STAMP profile file: a heading for each
/// level of the hierarchy and each sample, then a row for each feature.
pub fn profile_text(tree: &ProfileTree) -> String {
    let mut text = String::new();
    let headings = tree.hierarchy_headings().iter().map(String::as_str);
    let samples = tree.sample_names().iter().map(String::as_str);
    text.push_str(&headings.chain(samples).collect::<Vec<_>>().join("\t"));
    text.push('\n');
    for (names, counts) in tree.rows() {
        text.push_str(&names.join("\t"));
        for count in counts {
            text.push('\t');
            text.push_str(&number(*count));
        }
        text.push('\n');
    }
    text
}

/// The metadata as the text of a metadata file: the samples of the
/// profile, each with its value of every field.
pub fn metadata_text(metadata: &Metadata) -> String {
    let mut text = String::from("Sample Id");
    for field in metadata.fields() {
        text.push('\t');
        text.push_str(field);
    }
    text.push('\n');
    for sample in metadata.samples() {
        text.push_str(sample);
        for field in metadata.fields() {
            text.push('\t');
            text.push_str(metadata.value(sample, field).unwrap_or(""));
        }
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROFILE: &str = "Phylum\tGenus\tS1\tS2\tS3\n\
        Firmicutes\tBacillus\t10\t0\t2.5\n\
        Firmicutes\tunclassified\t1\t4\t0\n\
        Bacteroidetes\tBacteroides\t7\t0.1\t123456789\n";
    const METADATA: &str = "Sample\tSite\tpH\nS1\tgut\t7.1\nS2\t\t6\nS3\tskin\tunknown\n";

    #[test]
    fn a_profile_and_metadata_come_back_as_they_were() {
        let tree = ProfileTree::read(PROFILE).unwrap();
        let again = ProfileTree::read(&profile_text(&tree)).unwrap();
        assert_eq!(again.hierarchy_headings(), tree.hierarchy_headings());
        assert_eq!(again.sample_names(), tree.sample_names());
        let rows = |t: &ProfileTree| -> Vec<(Vec<String>, Vec<f64>)> {
            t.rows()
                .map(|(names, counts)| {
                    (
                        names.iter().map(|n| n.to_string()).collect(),
                        counts.to_vec(),
                    )
                })
                .collect()
        };
        assert_eq!(rows(&again), rows(&tree));

        let (metadata, _) = Metadata::read(METADATA, &tree).unwrap();
        let (back, warnings) = Metadata::read(&metadata_text(&metadata), &tree).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(back.fields(), metadata.fields());
        assert_eq!(back.samples(), metadata.samples());
        for sample in metadata.samples() {
            for field in metadata.fields() {
                assert_eq!(back.value(sample, field), metadata.value(sample, field));
            }
        }
    }

    #[test]
    fn a_session_file_is_recognised_and_its_version_checked() {
        let tree = ProfileTree::read(PROFILE).unwrap();
        let file = SessionFile::new(("p.spf", &tree), None, vec![1, 2, 3]);
        let bytes = encode(&file).unwrap();
        assert_eq!(&bytes[..2], &[0x1f, 0x8b], "compressed");
        let back: SessionFile<Vec<i32>> = decode(&bytes).unwrap();
        assert_eq!(back.state, [1, 2, 3]);
        assert_eq!(back.profile_name, "p.spf");
        assert_eq!(back.metadata, None);

        let refused = |bytes: &[u8]| decode::<Vec<i32>>(bytes).unwrap_err();
        assert_eq!(
            refused(b"Phylum\tS1\n"),
            "This is not a STAMP session file."
        );
        assert_eq!(refused(b"{\"a\": 1}"), "This is not a STAMP session file.");
        let newer = format!(
            "{{\"format\": \"{FORMAT}\", \"version\": {}, \"stamp_version\": \"9.0.0\"}}",
            VERSION + 1
        );
        assert!(refused(newer.as_bytes()).contains("newer STAMP (9.0.0)"));
        // A state this version cannot read.
        let other: Result<SessionFile<String>, String> = decode(&bytes);
        assert!(other
            .unwrap_err()
            .contains("cannot be read by this version"));
    }
}
