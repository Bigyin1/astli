//! `astli parse` subcommand.
//!
//! Parses SystemVerilog files into syntax trees, raw or expanded, validates
//! that each tree's text is what it was parsed from, and reports performance
//! statistics (load/lex time, the expansion if one ran, and parse time).

use std::io::Write;
use std::time::{Duration, Instant};

use astli_parse::{parse, parse_expanded};
use astli_preproc::{Build, MacroTable};
use usage_rs::{Args, RunWith};

use crate::cli::{BuildArgs, Sources};
use crate::cmd::{self, Ctx};
use crate::error::{Error, Result};
use crate::render::{count, duration, plural, tree};
use crate::session;
use crate::sources;

/// Parse SystemVerilog source files and print concrete syntax trees (internal debug command)
#[derive(Args)]
pub struct Parse {
    #[usage(flatten)]
    pub sources: Sources,
    #[usage(flatten)]
    pub build: BuildArgs,
    /// Fully expand macros, inline includes, and evaluate conditional compilation branches before parsing
    #[usage(long)]
    pub expand: bool,
}

/// Per-file parsing statistics and performance metrics.
pub struct Stats {
    bytes: usize,
    tokens: usize,
    nodes: usize,
    leaves: usize,
    load: Duration,
    /// Duration of the expansion, which raw mode runs only to seed macro arities from a build.
    expand: Duration,
    parse: Duration,
}

impl RunWith<Ctx<'_>> for Parse {
    type Output = Result;

    fn run_with(self, ctx: Ctx<'_>) -> Result {
        let Ctx { out, run } = ctx;
        if self.build.single_unit && !self.expand {
            return Err(Error::failed("--single-unit requires --expand for parse"));
        }
        let resolved = sources::resolve(run, &self.sources, &self.build)?;
        let build = resolved.build();

        let quiet = run.args.quiet;
        let expand = self.expand;
        let started = Instant::now();
        let outcome = session::each(
            out,
            &resolved.files,
            &build,
            run,
            (!run.args.quiet).then_some(""),
            self.build.single_unit,
            |sink, opened, load| one(sink, opened, &build, expand, quiet, load),
        )?;
        let wall = started.elapsed();

        if !outcome.values.is_empty() {
            if !quiet {
                writeln!(out)?;
            }
            let files = if self.build.single_unit {
                plural(resolved.files.len(), "file")
            } else {
                outcome.files()
            };
            summary(out, &files, &outcome.values, wall)?;
        }

        outcome.finish()
    }
}

/// Prints aggregated performance and throughput statistics across all processed files.
fn summary(out: &mut dyn Write, read: &str, files: &[Stats], wall: Duration) -> Result {
    let sum = |of: fn(&Stats) -> usize| files.iter().map(of).sum::<usize>();
    let took = |of: fn(&Stats) -> Duration| files.iter().map(of).sum::<Duration>();

    let tokens = sum(|file| file.tokens);
    let load = took(|file| file.load);
    let parsing = took(|file| file.parse);
    let rate = |over: Duration| tokens as f64 / over.as_secs_f64() / 1e6;

    writeln!(
        out,
        "{read}, {} bytes, {tokens} tokens, {} nodes, {} leaves, round-trips: true",
        sum(|file| file.bytes),
        sum(|file| file.nodes),
        sum(|file| file.leaves),
    )?;

    // Report the expansion only if one ran.
    let expand = took(|file| file.expand);
    let expanding = match expand.is_zero() {
        true => String::new(),
        false => format!("expand {}, ", duration(expand)),
    };
    writeln!(
        out,
        "load {}, {expanding}parse {}, {} wall ({:.1} Mtok/s parsing, {:.1} overall)",
        duration(load),
        duration(parsing),
        duration(wall),
        rate(parsing),
        rate(wall),
    )?;
    Ok(())
}

fn one(
    sink: &mut cmd::Sink,
    mut opened: session::Opened<'_>,
    build: &Build,
    expand: bool,
    quiet: bool,
    load: Duration,
) -> Result<Stats> {
    // Expanded mode parses the expansion. Raw mode runs one only to learn macro
    // arities from the build, when there is a build to learn from.
    let expanding = Instant::now();
    let expanded = (expand || !build.is_empty()).then(|| opened.expand());
    let expand_took = match expanded {
        Some(_) => expanding.elapsed(),
        None => Duration::ZERO,
    };

    let started = Instant::now();
    let (parsed, tokens, text) = match expanded {
        Some(expanded) if expand => {
            let parsed = parse_expanded(&opened.session, &expanded.tokens);
            let text = astli_preproc::render(opened.session.origins(), &expanded.tokens);
            (parsed, expanded.tokens.len(), text)
        }
        expanded => {
            let seed = expanded.map_or_else(MacroTable::new, |expanded| expanded.macros);
            let parsed = parse(&opened.session, opened.file, seed);
            let tokens = opened.session.tokens(opened.file).len();
            (
                parsed,
                tokens,
                opened.session.source(opened.file).to_string(),
            )
        }
    };
    let parsing = started.elapsed();
    let root = &parsed.root;

    if !quiet {
        tree(sink.out, root, 0)?;
    }

    // Collect diagnostics from the expansion and the parser, and say what the
    // parser kept as written.
    let origins = opened.session.origins();
    sink.report.render(origins, opened.diagnostics())?;
    let mut found = parsed.diagnostics.clone();
    found.extend(parsed.unparsed());
    sink.report.render(origins, &found)?;

    // A raw tree's text is the file's, an expanded tree's the expansion's.
    if root.text() != text.as_str() {
        return Err(Error::failed("the tree's text is not the input"));
    }

    let (nodes, leaves) = count(root);
    Ok(Stats {
        bytes: opened.bytes(),
        tokens,
        nodes,
        leaves,
        load,
        expand: expand_took,
        parse: parsing,
    })
}
