//! File access: opening and saving files.
//!
//! The interface asks for something with [`Platform::request`] and later
//! receives the outcome from [`Platform::poll`]. Requests are answered at
//! once with the system's file dialogs; outcomes go through the queue so
//! that tests (and the assistant) can deliver them with [`Platform::push`].
//! PNG images of plots are drawn with resvg.

use std::sync::mpsc::{channel, Receiver, Sender};

use eframe::egui;
use stamp_core::import::profiler::{self, ProfilerFormat};
use stamp_plot::export::{export, Format};
use stamp_plot::Figure;

/// A file chosen by the user.
pub struct OpenedFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

impl OpenedFile {
    /// A file as read, decompressed if it is gzip-compressed, so that every
    /// file can be given compressed or not.
    pub fn new(name: String, bytes: Vec<u8>) -> Result<Self, String> {
        let bytes = match stamp_core::text::decompress(&bytes) {
            Ok(std::borrow::Cow::Owned(decompressed)) => decompressed,
            Ok(std::borrow::Cow::Borrowed(_)) => bytes,
            Err(error) => return Err(format!("Could not read {name}: {error}.")),
        };
        Ok(Self { name, bytes })
    }

    pub fn text(&self) -> String {
        stamp_core::text::decode(&self.bytes).into_owned()
    }

    /// True if the file is named as a mothur taxonomy file
    /// (`*.taxonomy`, or `*.taxonomy.gz`).
    pub fn is_mothur_taxonomy(&self) -> bool {
        let name = self.name.to_lowercase();
        let name = name.strip_suffix(".gz").unwrap_or(&name);
        name.ends_with(".taxonomy")
    }
}

/// The files of a directory that may be profiles written by profilers
/// (SingleM, mOTUs, MetaPhlAn, Kraken, HUMAnN, ...).
pub struct ProfileDirectory {
    /// The directory's name, without its parent directories.
    pub name: String,
    /// Files that start like a profiler's output, in order of name.
    pub files: Vec<OpenedFile>,
    /// Names of the other files, which are not read in full.
    pub skipped: Vec<String>,
}

/// How much of a file is read to tell whether it is a profiler's output.
const DETECTION_BYTES: usize = 65536;

/// True if a file starting with these bytes (compressed or not) is a
/// profiler's output.
fn starts_like_profile(start: &[u8]) -> bool {
    let start = stamp_core::text::decompressed_start(start, DETECTION_BYTES);
    ProfilerFormat::detect(&String::from_utf8_lossy(&start)).is_some()
}

/// A further file that a profile needs before it can be created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auxiliary {
    MothurGroups,
    MothurNames,
}

/// Something the interface wants done with files.
pub enum Request {
    OpenProfile,
    /// Choose a directory of profiles written by a profiler.
    OpenProfileDirectory,
    OpenMetadata,
    /// Choose a STAMP session file.
    OpenSession,
    /// Ask for a further file of a profile that is being opened.
    OpenAuxiliary(Auxiliary),
    /// Save data under a suggested name.
    Save {
        name: String,
        bytes: Vec<u8>,
    },
    /// Save a figure as a PNG image of the given resolution.
    SavePng {
        figure: Box<Figure>,
        dpi: f64,
    },
    /// Draw a figure at the given resolution, for the clipboard.
    PlotImage {
        figure: Box<Figure>,
        dpi: f64,
    },
}

/// The outcome of a request.
pub enum Event {
    /// Files chosen with Load profile file: one, or several profiles of one
    /// profiler.
    Profile(Vec<OpenedFile>),
    /// The profiles in a directory chosen with Load profile directory.
    ProfileDirectory(ProfileDirectory),
    Metadata(OpenedFile),
    /// A session file chosen with Load session.
    Session(OpenedFile),
    Auxiliary(Auxiliary, OpenedFile),
    /// An image of a figure, for the clipboard.
    PlotImage(egui::ColorImage),
    Failed(String),
}

/// Resolution of saved PNG images unless another is chosen.
pub const DEFAULT_DPI: f64 = 300.0;

/// Encode a figure in the format implied by a file name. `dpi` sets the
/// resolution of a PNG image.
pub fn encode_plot(figure: &Figure, file_name: &str, dpi: f64) -> Result<Vec<u8>, String> {
    let format = Format::from_file_name(file_name)
        .ok_or("Use a file name ending in .png, .svg or .pdf to choose the image format.")?;
    export(figure, format, dpi).map_err(|e| e.to_string())
}

/// The application's connection to the file system.
pub struct Platform {
    sender: Sender<Event>,
    receiver: Receiver<Event>,
}

impl Default for Platform {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Platform { sender, receiver }
    }
}

/// STAMP profiles, BIOM tables, mothur taxonomy files, and the outputs of
/// SingleM, Sandpiper (JSON), mOTUs, MetaPhlAn, Kraken, Bracken, HUMAnN and PICRUSt2.
const PROFILE_EXTENSIONS: [&str; 15] = [
    "spf", "tsv", "txt", "biom", "gz", "taxonomy", "json", "motus", "relab", "report", "kreport",
    "k2report", "kreport2", "bracken", "mpa",
];
const METADATA_EXTENSIONS: [&str; 4] = ["tsv", "txt", "csv", "gz"];

impl Platform {
    /// Outcomes that have arrived since the last call.
    pub fn poll(&self) -> Vec<Event> {
        self.receiver.try_iter().collect()
    }

    /// Deliver an outcome directly, as if a request had produced it.
    pub fn push(&self, event: Event) {
        let _ = self.sender.send(event);
    }

    /// Ask for something to be done. The outcome, if there is one, arrives
    /// through [`Platform::poll`]; `ctx` is asked to repaint when it does.
    pub fn request(&self, request: Request, ctx: &egui::Context) {
        deliver(perform(request), &self.sender, ctx);
    }
}

/// Carry out a request, asking with the system's file dialogs.
fn perform(request: Request) -> Result<Option<Event>, String> {
    match request {
        Request::OpenProfile => {
            // Several files can be chosen: profilers usually write one file
            // per sample.
            let files = open_filtered("Load profile file", &profile_filters(), true)?;
            Ok((!files.is_empty()).then_some(Event::Profile(files)))
        }
        Request::OpenProfileDirectory => {
            Ok(open_directory("Load profile directory")?.map(Event::ProfileDirectory))
        }
        Request::OpenMetadata => Ok(open("Load metadata", &METADATA_EXTENSIONS, false)?
            .pop()
            .map(Event::Metadata)),
        Request::OpenSession => {
            let extensions = vec![crate::session_file::EXTENSION.to_string()];
            let filters = [(SESSION_FILTER.to_string(), extensions)];
            Ok(open_filtered("Load session", &filters, false)?
                .pop()
                .map(Event::Session))
        }
        Request::OpenAuxiliary(which) => {
            let (title, extensions): (&str, &[&str]) = match which {
                Auxiliary::MothurGroups => ("mothur groups file", &["groups", "gz"]),
                Auxiliary::MothurNames => ("mothur names file", &["names", "gz"]),
            };
            Ok(open(title, extensions, false)?
                .pop()
                .map(|file| Event::Auxiliary(which, file)))
        }
        Request::Save { name, bytes } => save(&name, bytes).map(|_| None),
        Request::SavePng { figure, dpi } => {
            let bytes = encode_png(&figure, dpi)?;
            save("plot.png", bytes).map(|_| None)
        }
        Request::PlotImage { figure, dpi } => Ok(Some(Event::PlotImage(image(&figure, dpi)?))),
    }
}

fn deliver(outcome: Result<Option<Event>, String>, sender: &Sender<Event>, ctx: &egui::Context) {
    let event = match outcome {
        Ok(Some(event)) => event,
        Ok(None) => return,
        Err(message) => Event::Failed(message),
    };
    let _ = sender.send(event);
    ctx.request_repaint();
}

fn read(path: &std::path::Path) -> Result<OpenedFile, String> {
    let bytes =
        std::fs::read(path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    OpenedFile::new(name, bytes)
}

/// What a session file is called in the dialogs that load and save one.
pub const SESSION_FILTER: &str = "STAMP session file (*.stm)";

/// The kinds of profile that Load profile file opens, each with the
/// extensions its files usually have (the kind is told from a file's
/// contents, so any of them opens under any choice).
const PROFILE_KINDS: [(&str, &[&str]); 12] = [
    ("STAMP profile", &["spf", "spf.gz"]),
    ("BIOM table", &["biom", "biom.gz"]),
    ("mothur taxonomy", &["taxonomy", "taxonomy.gz"]),
    ("SingleM profile", &["tsv", "tsv.gz", "txt"]),
    ("Sandpiper profile", &["json", "json.gz"]),
    ("mOTUs profile", &["motus", "relab", "tsv", "txt"]),
    ("MetaPhlAn profile", &["txt", "tsv", "tsv.gz"]),
    (
        "Kraken report",
        &["kreport", "k2report", "kreport2", "report", "mpa", "txt"],
    ),
    ("Bracken table", &["bracken", "kreport", "txt"]),
    ("HUMAnN table", &["tsv", "tsv.gz"]),
    ("PICRUSt2 table", &["tsv", "tsv.gz"]),
    ("IMG/M function table", &["tsv", "txt"]),
];

/// A choice of the "files of type" list of a file dialog: its name, and
/// the extensions of the files it shows.
pub type FileFilter = (String, Vec<String>);

/// The choices of the Load profile file dialog: every kind of profile
/// together, which is what the dialog opens with, then each kind on its
/// own, named with its extensions ("BIOM table (*.biom, *.biom.gz)").
/// [`open_filtered`] adds "All files" after them.
pub fn profile_filters() -> Vec<FileFilter> {
    let all = PROFILE_EXTENSIONS.iter().map(|e| e.to_string()).collect();
    let mut filters = vec![("All profile files".to_string(), all)];
    for (kind, extensions) in PROFILE_KINDS {
        let patterns: Vec<String> = extensions.iter().map(|e| format!("*.{e}")).collect();
        filters.push((
            format!("{kind} ({})", patterns.join(", ")),
            extensions.iter().map(|e| e.to_string()).collect(),
        ));
    }
    filters
}

/// The extensions as the system's dialog takes them. A Mac's knows only
/// the last part of an extension: "gz" for "spf.gz".
fn dialog_extensions(extensions: &[String]) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    for extension in extensions {
        let extension = match extension.rsplit_once('.') {
            Some((_, last)) if cfg!(target_os = "macos") => last.to_string(),
            _ => extension.clone(),
        };
        if !result.contains(&extension) {
            result.push(extension);
        }
    }
    result
}

fn open(title: &str, extensions: &[&str], several: bool) -> Result<Vec<OpenedFile>, String> {
    let extensions = extensions.iter().map(|e| e.to_string()).collect();
    open_filtered(title, &[(title.to_string(), extensions)], several)
}

/// Ask for a file, or several, with a list of the types to choose from,
/// the first chosen to begin with; "All files" ends the list.
fn open_filtered(
    title: &str,
    filters: &[FileFilter],
    several: bool,
) -> Result<Vec<OpenedFile>, String> {
    let mut dialog = rfd::FileDialog::new().set_title(title);
    for (name, extensions) in filters {
        dialog = dialog.add_filter(name, &dialog_extensions(extensions));
    }
    let dialog = dialog.add_filter("All files", &["*"]);
    let paths = if several {
        dialog.pick_files().unwrap_or_default()
    } else {
        dialog.pick_file().into_iter().collect()
    };
    paths.iter().map(|p| read(p)).collect()
}

fn open_directory(title: &str) -> Result<Option<ProfileDirectory>, String> {
    match rfd::FileDialog::new().set_title(title).pick_folder() {
        Some(path) => read_directory(&path).map(Some),
        None => Ok(None),
    }
}

/// The files directly in a directory (not in its subdirectories) that
/// may be profilers' outputs. Only the start of other files
/// is read, so that large files beside the profiles, such as reads,
/// cost little. Hidden files are left out.
pub fn read_directory(path: &std::path::Path) -> Result<ProfileDirectory, String> {
    use std::io::Read;
    let failed = |e: std::io::Error| format!("Could not read {}: {e}", path.display());
    let mut entries: Vec<(String, std::path::PathBuf)> = std::fs::read_dir(path)
        .map_err(failed)?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            // Follows links, unlike the entry's own file type.
            let is_file = std::fs::metadata(&path).is_ok_and(|m| m.is_file());
            (is_file && profiler::is_candidate(&name)).then_some((name, path))
        })
        .collect();
    entries.sort();
    let mut directory = ProfileDirectory {
        name: path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        ),
        files: Vec::new(),
        skipped: Vec::new(),
    };
    for (name, path) in entries {
        let mut start = Vec::new();
        let opened = std::fs::File::open(&path)
            .and_then(|file| file.take(DETECTION_BYTES as u64).read_to_end(&mut start));
        if opened.is_ok() && starts_like_profile(&start) {
            directory.files.push(read(&path)?);
        } else {
            directory.skipped.push(name);
        }
    }
    Ok(directory)
}

/// Ask where to save, and save. Returns the chosen file name, or `None`
/// if the user cancelled.
fn save(default_name: &str, bytes: Vec<u8>) -> Result<Option<String>, String> {
    let extension = default_name.rsplit_once('.').map_or("", |(_, e)| e);
    // A session is named as what it is; other files by their extension.
    let (title, filter) = if extension == crate::session_file::EXTENSION {
        ("Save session", SESSION_FILTER)
    } else {
        ("Save", extension)
    };
    let Some(path) = rfd::FileDialog::new()
        .set_title(title)
        .set_file_name(default_name)
        .add_filter(filter, &[extension])
        .save_file()
    else {
        return Ok(None);
    };
    write_replacing(&path, &bytes)
        .map_err(|e| format!("Could not write {}: {e}", path.display()))?;
    Ok(path.file_name().map(|n| n.to_string_lossy().into_owned()))
}

/// Write `bytes` to `path` through a temporary file beside it, renamed over
/// it once complete, so that a write that fails (a full disk, a folder that
/// cannot be written to) leaves an existing file as it was; writing in
/// place emptied it first.
pub fn write_replacing(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temporary = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let written =
        std::fs::write(&temporary, bytes).and_then(|()| std::fs::rename(&temporary, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

/// A PNG image of a figure, drawn with resvg.
fn encode_png(figure: &Figure, dpi: f64) -> Result<Vec<u8>, String> {
    encode_plot(figure, "plot.png", dpi)
}

/// An image of a figure, drawn with resvg.
fn image(figure: &Figure, dpi: f64) -> Result<egui::ColorImage, String> {
    let bytes = encode_png(figure, dpi)?;
    let failed = |_| "The plot could not be turned into an image.".to_string();
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .map_err(failed)?;
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).map_err(failed)?;
    let size = [info.width as usize, info.height as usize];
    match (info.color_type, info.bit_depth) {
        (png::ColorType::Rgba, png::BitDepth::Eight) => Ok(
            egui::ColorImage::from_rgba_unmultiplied(size, &buffer[..info.buffer_size()]),
        ),
        (png::ColorType::Rgb, png::BitDepth::Eight) => Ok(egui::ColorImage::from_rgb(
            size,
            &buffer[..info.buffer_size()],
        )),
        _ => Err("The plot could not be turned into an image.".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Load profile file dialog lists every kind of profile together,
    /// then each kind with its extensions.
    #[test]
    fn the_profile_dialog_lists_each_kind_of_file() {
        let filters = profile_filters();
        assert_eq!(filters[0].0, "All profile files");
        assert_eq!(filters[1].0, "STAMP profile (*.spf, *.spf.gz)");
        assert_eq!(filters[2].0, "BIOM table (*.biom, *.biom.gz)");
        assert_eq!(filters.len(), 1 + PROFILE_KINDS.len());
        // No kind is listed twice, and none is without extensions.
        for (index, (name, extensions)) in filters.iter().enumerate() {
            assert!(!extensions.is_empty(), "{name}");
            assert!(filters[index + 1..].iter().all(|(other, _)| other != name));
        }
        // Whatever a kind shows, the first choice shows too (a compressed
        // file by its last extension).
        let all = &filters[0].1;
        for (name, extensions) in &filters[1..] {
            for extension in extensions {
                let last = extension.rsplit('.').next().unwrap();
                assert!(
                    all.iter().any(|e| e == extension || e == last),
                    "{name}: {extension}"
                );
            }
        }
        assert!(SESSION_FILTER.contains(&format!("*.{}", crate::session_file::EXTENSION)));
        let given = ["spf".to_string(), "spf.gz".to_string()];
        let taken = dialog_extensions(&given);
        if cfg!(target_os = "macos") {
            assert_eq!(taken, ["spf", "gz"]);
        } else {
            assert_eq!(taken, given);
        }
    }

    /// A save replaces the file whole, and leaves no temporary file.
    #[test]
    fn saving_replaces_a_file_whole() {
        let folder = std::env::temp_dir().join(format!("stamp-save-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("session.stm");
        std::fs::write(&path, b"old contents, longer than the new").unwrap();
        write_replacing(&path, b"new").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        // A write that cannot be made leaves the file as it was.
        let missing = folder.join("no such folder").join("session.stm");
        assert!(write_replacing(&missing, b"lost").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn plot_format_follows_the_file_name() {
        let figure = Figure::message("test");
        assert!(encode_plot(&figure, "a.svg", DEFAULT_DPI)
            .unwrap()
            .starts_with(b"<svg"));
        assert!(encode_plot(&figure, "a.png", DEFAULT_DPI)
            .unwrap()
            .starts_with(b"\x89PNG"));
        assert!(encode_plot(&figure, "a.pdf", DEFAULT_DPI)
            .unwrap()
            .starts_with(b"%PDF"));
        assert!(encode_plot(&figure, "a.eps", DEFAULT_DPI)
            .unwrap_err()
            .contains(".png, .svg or .pdf"));
    }

    #[test]
    fn events_are_queued_until_polled() {
        let platform = Platform::default();
        assert!(platform.poll().is_empty());
        platform.push(Event::Failed("first".to_string()));
        platform.push(Event::Failed("second".to_string()));
        let events = platform.poll();
        assert_eq!(events.len(), 2);
        assert!(matches!(&events[0], Event::Failed(m) if m == "first"));
        assert!(platform.poll().is_empty());
    }
}
