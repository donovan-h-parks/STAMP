//! Text helpers that reproduce how the Python implementation read files.

use std::borrow::Cow;

/// Decode file contents. Invalid UTF-8 is replaced rather than rejected, and
/// a leading byte-order mark is dropped.
pub fn decode(bytes: &[u8]) -> Cow<'_, str> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    String::from_utf8_lossy(bytes)
}

/// True if a file's contents start like a gzip-compressed file.
pub fn is_gzip(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x1f, 0x8b])
}

/// A file's contents, decompressed if they are gzip-compressed (told by
/// their first bytes, not by the file's name), otherwise as they are.
/// Several gzip members one after another (as `cat a.gz b.gz` makes) are
/// read as one file.
pub fn decompress(bytes: &[u8]) -> Result<Cow<'_, [u8]>, String> {
    use std::io::Read;
    if !is_gzip(bytes) {
        return Ok(bytes.into());
    }
    let mut buffer = Vec::new();
    flate2::read::MultiGzDecoder::new(bytes)
        .read_to_end(&mut buffer)
        .map_err(|e| {
            format!(
                "it is gzip-compressed but could not be decompressed ({e}); it may be incomplete"
            )
        })?;
    Ok(buffer.into())
}

/// Up to `limit` bytes from the start of a file's contents, decompressed if
/// they are gzip-compressed. `bytes` may be only the start of a compressed
/// file (as read to tell a file's format): whatever can be decompressed
/// from it is returned.
pub fn decompressed_start(bytes: &[u8], limit: usize) -> Vec<u8> {
    use std::io::Read;
    if !is_gzip(bytes) {
        return bytes[..bytes.len().min(limit)].to_vec();
    }
    let mut decoder = flate2::read::MultiGzDecoder::new(bytes).take(limit as u64);
    let mut out = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match decoder.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => out.extend_from_slice(&chunk[..n]),
        }
    }
    out
}

/// Split text into lines, accepting `\n`, `\r\n` and `\r` line endings.
/// A final line terminator does not produce an empty last line.
pub fn lines(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => {
                out.push(&text[start..i]);
                start = i + 1;
            }
            b'\r' => {
                out.push(&text[start..i]);
                if bytes.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    if start < bytes.len() {
        out.push(&text[start..]);
    }
    out
}

/// Remove leading and trailing ASCII whitespace (Python's `str.strip()`).
pub fn strip(s: &str) -> &str {
    // Byte by byte: these are all one-byte characters, so the cut falls
    // between characters, and no character need be decoded.
    let space = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\x0b' | b'\x0c');
    let bytes = s.as_bytes();
    let Some(start) = bytes.iter().position(|b| !space(b)) else {
        return "";
    };
    let end = bytes
        .iter()
        .rposition(|b| !space(b))
        .map_or(start, |e| e + 1);
    &s[start..end]
}

/// Split a line on tabs and strip every cell.
pub fn cells(line: &str) -> Vec<&str> {
    line.split('\t').map(strip).collect()
}

/// Parse a floating-point number the way Python's `float()` does for the
/// values that occur in profile files.
pub fn parse_float(s: &str) -> Option<f64> {
    let s = strip(s);
    // Most values in a profile are whole counts, most of them 0: up to 15
    // digits they are read directly, as exactly as the general parser
    // reads them (every whole number below 2^53 is a float exactly).
    let bytes = s.as_bytes();
    if !bytes.is_empty() && bytes.len() <= 15 && bytes.iter().all(u8::is_ascii_digit) {
        let whole = bytes
            .iter()
            .fold(0u64, |n, &digit| n * 10 + u64::from(digit - b'0'));
        return Some(whole as f64);
    }
    if s.is_empty() || s.contains('_') {
        return None;
    }
    s.parse::<f64>().ok()
}

/// A hierarchy name as written to a STAMP profile. A name that reads as a
/// number (an OTU or sequence id such as `4479944`) would be taken for the
/// first sample column when it comes first, so it gets the prefix `ID`, as
/// BIOM observation ids do.
pub fn spf_name(name: &str) -> Cow<'_, str> {
    if is_number(name) {
        Cow::Owned(format!("ID{name}"))
    } else {
        Cow::Borrowed(name)
    }
}

/// Check that the text of a STAMP profile reads back with `levels`
/// hierarchy columns: the first number of its first data row must be in
/// the column after them.
pub fn check_spf_levels(spf: &str, levels: usize) -> crate::Result<()> {
    let found = lines(spf)
        .get(1)
        .and_then(|row| row.split('\t').position(is_number));
    match found {
        Some(column) if column != levels => Err(crate::StampError::new(format!(
            "The profile made from the files would read back with {column} hierarchy \
             level(s) instead of {levels}: a name in its first row reads as a number."
        ))),
        _ => Ok(()),
    }
}

/// True if the string is a number, optionally prefixed by `<`, `>`, `<=` or
/// `>=`. Used to find the first sample column of a profile.
pub fn is_number(s: &str) -> bool {
    let mut s = s;
    if let Some(rest) = s.strip_prefix(['<', '>']) {
        s = rest;
    }
    if let Some(rest) = s.strip_prefix('=') {
        s = rest;
    }
    parse_float(s).is_some()
}

/// Format a count the way Python's `str(float)` does for whole numbers
/// (`3.0`), using the shortest exact form otherwise.
pub fn format_float(value: f64) -> String {
    format!("{value:?}")
}

#[cfg(test)]
mod tests {
    /// Whole numbers read directly are the numbers the general parser
    /// reads, to the bit.
    #[test]
    fn whole_numbers_read_as_the_parser_reads_them() {
        for text in [
            "0",
            "7",
            "007",
            "1234567",
            "999999999999999",
            "9999999999999999",
            "123456789012345678901",
            " 42\t",
            "1.5",
            "1e3",
            "-0",
            "-12",
            "+5",
        ] {
            let expected = strip(text).parse::<f64>().ok();
            assert_eq!(
                parse_float(text).map(f64::to_bits),
                expected.map(f64::to_bits),
                "{text}"
            );
        }
        assert_eq!(parse_float(""), None);
        assert_eq!(parse_float("1_000"), None);
        assert_eq!(parse_float("１２"), None); // full-width digits
    }

    #[test]
    fn strip_removes_ascii_whitespace_only() {
        assert_eq!(strip("  a b\t\r\n"), "a b");
        assert_eq!(strip("\x0b\x0cé\u{a0}"), "é\u{a0}"); // not a no-break space
        assert_eq!(strip(" \t "), "");
        assert_eq!(strip(""), "");
        assert_eq!(strip("x"), "x");
    }

    use super::*;

    #[test]
    fn numeric_names_get_a_prefix_and_levels_are_checked() {
        assert_eq!(spf_name("4479944"), "ID4479944");
        assert_eq!(spf_name("<5"), "ID<5");
        assert_eq!(spf_name("K00001"), "K00001");
        assert!(check_spf_levels("a\tb\tS1\nx\ty\t3\n", 2).is_ok());
        let error = check_spf_levels("a\tb\tS1\nx\t7\t3\n", 2).unwrap_err();
        assert!(error.0.contains("1 hierarchy"), "{error}");
    }

    #[test]
    fn splits_all_line_endings() {
        assert_eq!(lines("a\nb\r\nc\rd"), ["a", "b", "c", "d"]);
        assert_eq!(lines("a\n\nb\n"), ["a", "", "b"]);
        assert_eq!(lines("a\r\n\r\n"), ["a", ""]);
        assert!(lines("").is_empty());
    }

    #[test]
    fn recognises_numbers() {
        for s in ["5", "5.0", "-1e3", ".5", "<5", ">=0.1", "inf", "nan", " 7 "] {
            assert!(is_number(s), "{s}");
        }
        for s in ["", "k__Bacteria", "5a", "<", "1_000", "COG0001"] {
            assert!(!is_number(s), "{s}");
        }
    }

    #[test]
    fn formats_like_python() {
        assert_eq!(format_float(3.0), "3.0");
        assert_eq!(format_float(0.5), "0.5");
    }

    fn gzip(bytes: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(bytes).unwrap();
        encoder.finish().unwrap()
    }

    #[test]
    fn gzip_files_are_decompressed() {
        let text = "sample\tcoverage\ttaxonomy\nA\t1\tRoot; d__Bacteria\n".repeat(2000);
        let compressed = gzip(text.as_bytes());
        assert!(is_gzip(&compressed));
        assert_eq!(decompress(&compressed).unwrap(), text.as_bytes());
        // Plain files are given back as they are, without a copy.
        assert!(matches!(decompress(text.as_bytes()), Ok(Cow::Borrowed(_))));
        // Two members one after the other, as `cat a.gz b.gz` writes.
        let mut two = gzip(b"a\n");
        two.extend(gzip(b"b\n"));
        assert_eq!(decompress(&two).unwrap(), b"a\nb\n".as_slice());
        // A file cut short is an error, not a shorter file.
        let cut = &compressed[..compressed.len() / 2];
        assert!(decompress(cut)
            .unwrap_err()
            .contains("could not be decompressed"));
    }

    #[test]
    fn the_start_of_a_compressed_file_is_decompressed() {
        let text = "line of a profile\n".repeat(20_000);
        let compressed = gzip(text.as_bytes());
        assert_eq!(
            decompressed_start(&compressed, 100),
            &text.as_bytes()[..100]
        );
        // Only the start of the compressed file: what it holds is returned.
        let start = decompressed_start(&compressed[..compressed.len() / 2], usize::MAX);
        assert!(!start.is_empty() && text.as_bytes().starts_with(&start));
        assert_eq!(decompressed_start(b"plain text", 5), b"plain".as_slice());
    }

    #[test]
    fn decodes_and_drops_bom() {
        assert_eq!(decode(b"\xEF\xBB\xBFabc"), "abc");
    }
}
