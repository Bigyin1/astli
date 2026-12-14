use std::fs::File;
use std::io::{self, ErrorKind, Write};
use std::process::ExitCode;

use astli_cli::{Fmt, RunArgs, run_formatter};
use astli_fmt::Options;
use astli_package::MANIFEST;
use usage_rs::Cli;

// In a source distribution, maturin copies the guide into the crate and
// updates the Cargo readme path to point to that copy.
const GUIDE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/",
    env!("CARGO_PKG_README")
));

/// Format SystemVerilog source files in place (use `-` to format stdin to stdout).
#[derive(Cli)]
#[usage(bin = "astli-fmt", long_version, unknown_flags = "error")]
struct AstliFmt {
    /// Print the formatting rules, including nested comment regions
    #[usage(long, exclusive)]
    style: bool,
    /// Create an astli.toml with formatter settings in the current directory
    #[usage(long, exclusive)]
    init: bool,
    #[usage(flatten)]
    command: Fmt,
    #[usage(flatten)]
    run: RunArgs,
}

fn main() -> ExitCode {
    let AstliFmt {
        style,
        init,
        command,
        run,
    } = AstliFmt::parse();
    let result = if style {
        print_style(&mut io::stdout().lock())
    } else if init {
        init_config().and_then(|()| writeln!(io::stdout().lock(), "Created {MANIFEST}"))
    } else {
        return run_formatter(command, run);
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) if err.kind() == ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("astli-fmt: {err}");
            ExitCode::FAILURE
        }
    }
}

fn config_template() -> String {
    let Options {
        width,
        indent,
        max_pad,
        ..
    } = Options::default();
    format!(
        "[fmt]\nwidth = {width}\nindent = {indent}\nmax-pad = {max_pad}\ncomment-regions = true\nexclude = []\n"
    )
}

fn init_config() -> io::Result<()> {
    File::create_new(MANIFEST)
        .and_then(|mut file| file.write_all(config_template().as_bytes()))
        .map_err(|err| io::Error::new(err.kind(), format!("{MANIFEST}: {err}")))
}

fn print_style(out: &mut impl Write) -> io::Result<()> {
    let (_, style) = GUIDE.split_once("\n## Style\n").unwrap_or(("", GUIDE));
    let (style, _) = style.split_once("\n## Design\n").unwrap_or((style, ""));
    writeln!(out, "# Astli formatter style\n{}", style.trim_end())?;
    writeln!(
        out,
        "\n## Configuration\n\n\
         `astli-fmt --init` creates this template in the current directory.\n\
         Without a setting in `astli.toml`, `comment-regions` defaults to false.\n\n\
         ```toml\n{}```",
        config_template()
    )
}
