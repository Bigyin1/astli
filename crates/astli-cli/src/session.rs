//! Opening a file in a preprocessor session configured by the build.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use astli_parse::SyntaxTree;
use astli_preproc::{Build, Expanded, Session};
use astli_text::{Diagnostic, Reader, SourceId};

use crate::cmd::{self, Outcome, Sink};
use crate::error::{Error, Result};
use crate::run::Run;

/// A file open in a session, with the diagnostics its expansions reported.
pub struct Opened<'r> {
    pub session: Session<'r>,
    pub file: SourceId,
    unit_files: Vec<SourceId>,
    diagnostics: Vec<Diagnostic>,
}

/// The text of the source file at `path`, as `reader` holds it.
pub fn read(path: &Path, reader: &dyn Reader) -> Result<String> {
    reader.read(path).map_err(|err| Error::io(path, err))
}

/// The source file at `path`, read through `reader` and parsed.
pub fn tree(path: &Path, reader: &dyn Reader) -> Result<SyntaxTree> {
    Ok(SyntaxTree::parse(path, read(path, reader)?))
}

/// Opens `path` within a new session configured by `build`, reading it and
/// what it includes through `reader`.
pub fn open<'r>(path: &Path, build: &Build, reader: &'r dyn Reader) -> Result<Opened<'r>> {
    Ok(opened(path, read(path, reader)?, build, reader))
}

/// Opens `path`, already read as `text`, within a new session configured
/// by `build`, which reads what it includes through `reader`.
pub fn opened<'r>(path: &Path, text: String, build: &Build, reader: &'r dyn Reader) -> Opened<'r> {
    let mut session = Session::reading(reader).building(build.clone());
    let file = session.add(path, text);
    Opened {
        session,
        file,
        unit_files: Vec::new(),
        diagnostics: Vec::new(),
    }
}

/// Opens the ordered sources of a compilation unit within one session.
pub fn unit<'r>(
    paths: &[impl AsRef<Path>],
    build: &Build,
    reader: &'r dyn Reader,
) -> Result<Opened<'r>> {
    let mut session = Session::reading(reader).building(build.clone());
    let files = paths
        .iter()
        .map(|path| {
            let path = path.as_ref();
            Ok(session.add(path, read(path, reader)?))
        })
        .collect::<Result<Vec<_>>>()?;
    let file = *files
        .first()
        .ok_or_else(|| Error::failed("no input files"))?;
    Ok(Opened {
        session,
        file,
        unit_files: files,
        diagnostics: Vec::new(),
    })
}

/// Opens each listed file separately, or opens the whole list as one unit.
pub(crate) fn each<T: Send>(
    out: &mut impl Write,
    paths: &[PathBuf],
    build: &Build,
    run: &Run,
    heading: Option<&str>,
    single_unit: bool,
    work: impl Fn(&mut Sink, Opened<'_>, Duration) -> Result<T> + Sync,
) -> Result<Outcome<T>> {
    let inputs = if single_unit { &paths[..1] } else { paths };
    cmd::each(out, inputs, run, heading, |sink, path| {
        let started = Instant::now();
        let opened = if single_unit {
            unit(paths, build, run.reader())?
        } else {
            open(path, build, run.reader())?
        };
        work(sink, opened, started.elapsed())
    })
}

impl Opened<'_> {
    /// The bytes in the original sources of the unit.
    pub fn bytes(&self) -> usize {
        let bytes = |file| self.session.source(file).len();
        if self.unit_files.is_empty() {
            bytes(self.file)
        } else {
            self.unit_files.iter().copied().map(bytes).sum()
        }
    }

    /// Fully expands macros and file inclusions in the open unit.
    pub fn expand(&mut self) -> Expanded {
        let mut expanded = if self.unit_files.is_empty() {
            self.session.expand(self.file)
        } else {
            self.session.expand_unit(&self.unit_files)
        };
        self.diagnostics.append(&mut expanded.diagnostics);
        expanded
    }

    /// Returns all diagnostics collected during preprocessing so far.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }
}
