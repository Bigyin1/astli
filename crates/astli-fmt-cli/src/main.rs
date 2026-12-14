use std::process::ExitCode;

use astli_cli::{Fmt, RunArgs, run_formatter};
use usage_rs::Cli;

/// Format SystemVerilog source files in place (use `-` to format stdin to stdout).
#[derive(Cli)]
#[usage(bin = "astli-fmt", long_version, unknown_flags = "error")]
struct AstliFmt {
    #[usage(flatten)]
    command: Fmt,
    #[usage(flatten)]
    run: RunArgs,
}

fn main() -> ExitCode {
    let AstliFmt { command, run } = AstliFmt::parse();
    run_formatter(command, run)
}
