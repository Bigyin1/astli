//! A SystemVerilog formatter, in the style of lowRISC's Verilog style guide.
//!
//! [`format()`] takes a [`SyntaxTree`] from `astli-parse` and returns the file
//! laid out again:
//!
//! ```
//! use astli_fmt::{Options, format};
//! use astli_parse::SyntaxTree;
//!
//! let source = r"module top(input logic clk,output logic [7:0] q);
//! logic [7:0] count;  // counter
//! wire   enable;
//! assign q=count;
//! endmodule
//! ";
//! let tree = SyntaxTree::parse("top.sv", source.to_string());
//!
//! assert_eq!(
//!     format(&tree, &Options::default()).unwrap(),
//!     r"module top (
//!   input  logic       clk ,
//!   output logic [7:0] q
//! );
//!   logic [7:0] count  ; // counter
//!   wire        enable ;
//!   assign q = count;
//! endmodule
//! ",
//! );
//! ```
//!
//! [`Options`] sets the width, the indentation, how far a column may pad
//! to line up. By default the
//! formatter uses 100 columns, two spaces per level and a base padding
//! limit of 12 spaces. Signal and ANSI port declarations allow twice that
//! limit. In comment regions, the name column reserves room for packed
//! dimensions separately. A `// >` heading adds one indentation level.
//! The file attribute `(* astli_fmt_regions *)` also enables headings
//! inferred from indentation under ordinary comments. The rules are in
//! [`docs/formatter.md`](https://github.com/fischeti/astli/blob/main/docs/formatter.md).
//!
//! # One file, as written
//!
//! The formatter reads one file on its own. It follows no `` `include `` and
//! looks up no definition from outside the file, so the output depends on
//! the file's bytes alone. Directives and macro calls are laid out where they
//! stand, and every branch of an `` `ifdef `` is formatted.
//!
//! # What is left alone
//!
//! A construct the grammar or the rules do not cover yet is written as it was
//! read, its lines moved together to where it now stands. [`unformatted`]
//! lists those nodes, the outermost of each, in order:
//!
//! ```
//! use astli_fmt::{Options, format, unformatted};
//! use astli_parse::SyntaxTree;
//!
//! let source = "module top;\nnettype   real wire_t with resolver;\nendmodule\n";
//! let tree = SyntaxTree::parse("top.sv", source.to_string());
//!
//! assert_eq!(format(&tree, &Options::default()).unwrap(), "module top;\n  nettype   real wire_t with resolver;\nendmodule\n");
//! let [left] = unformatted(&tree).try_into().unwrap();
//! assert_eq!(left.text().to_string().trim(), "nettype   real wire_t with resolver;");
//! ```
//!
//! So is an item, statement or member carrying the attribute
//! `(* astli_fmt_skip *)`, such as a table aligned by hand. That is asked
//! for, so [`unformatted`] leaves it out.
//!
//! ```
//! # use astli_fmt::{Options, format, unformatted};
//! # use astli_parse::SyntaxTree;
//! let source = "module top;\n(* astli_fmt_skip *)\nlogic   [7:0]   q;\nendmodule\n";
//! let tree = SyntaxTree::parse("top.sv", source.to_string());
//!
//! assert_eq!(format(&tree, &Options::default()).unwrap(), "module top;\n  (* astli_fmt_skip *)\n  logic   [7:0]   q;\nendmodule\n");
//! assert!(unformatted(&tree).is_empty());
//! ```
//!
//! # Refusals
//!
//! Before returning, [`format()`] checks that the output preprocesses to the
//! same tokens as the input, under every set of definitions at once. If not,
//! it returns a [`Refusal`] instead of the text: the tokens other than
//! whitespace changed, a directive's line took in or lost a token, or a
//! `` `define `` was rewritten. Each is a bug in the formatter, caught before
//! it reaches a file. [`Refusal::offset`] is where in the input the output
//! first departs, which is what a report of it needs.
//!
//! ```
//! # use astli_parse::SyntaxTree;
//! # let tree = SyntaxTree::parse("top.sv", String::new());
//! match astli_fmt::format(&tree, &astli_fmt::Options::default()) {
//!     Ok(text) => { /* write it back */ }
//!     Err(refusal) => eprintln!("top.sv: {refusal} at byte {}", refusal.offset),
//! }
//! ```
//!
//! A file with a syntax error still formats: what the parser could not take
//! apart is left as it was. Check the tree's `diagnostics()` first if a tool
//! should not touch such a file.

mod align;
mod comments;
mod doc;
mod rules;
mod transparency;
mod verbatim;

pub use transparency::{Reason, Refusal};

use astli_parse::SyntaxTree;
use astli_syntax::{
    SyntaxKind::{ENVELOPE, WHITESPACE},
    SyntaxNode,
};

use crate::doc::{Layout, print};

/// What a project may set about the layout [`format()`] writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// The columns a line may take.
    pub width: usize,
    /// The spaces of one level of indentation.
    pub indent: usize,
    /// Base padding limit per column. Signal and ANSI port declarations
    /// allow twice this much, except for a default's `=`. Inside comment
    /// regions, packed ranges do not count towards name padding. Trailing comments
    /// and named connections are exempt. Zero disables optional padding in
    /// the columns subject to this limit.
    pub max_pad: usize,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            width: 100,
            indent: 2,
            max_pad: 12,
        }
    }
}

/// `options`, with the line ending of the first line break between tokens
/// in `tree`.
///
/// Not the first line's ending: a newline inside a token is the token's own,
/// and the first line may end in one the formatter moves.
fn layout(tree: &SyntaxTree, options: &Options) -> Layout {
    let first = (tree.root().descendants_with_tokens())
        .filter_map(|it| it.into_token())
        .find(|token| token.kind() == WHITESPACE && token.text().contains('\n'));
    let crlf = first.is_some_and(|token| {
        let text = token.text();
        text[..text.find('\n').unwrap_or(0)].ends_with('\r')
    });
    Layout {
        width: options.width,
        indent: options.indent,
        max_pad: options.max_pad,
        newline: if crlf { "\r\n" } else { "\n" },
    }
}

/// Formats the file `tree` was parsed from, or refuses if the result would
/// preprocess differently.
///
/// A construct no rule lays out yet is written as it was read, its lines
/// moved together to where it now stands. The line ending is the one the
/// file's first line break between tokens has.
///
/// A file with an encrypted envelope is written as it is: ciphertext has no
/// layout to improve, and a line of it moved may no longer decrypt.
pub fn format(tree: &SyntaxTree, options: &Options) -> Result<String, Refusal> {
    if encrypted(tree.root()) {
        return Ok(tree.source().to_string());
    }
    let (doc, _) = rules::write(tree.root(), tree.source(), tree.source().contains("//"));
    let formatted = print(&doc, layout(tree, options));
    transparency::check(tree.source(), &formatted)?;
    Ok(formatted)
}

/// Whether the tree at `root` holds an encrypted envelope.
fn encrypted(root: &SyntaxNode) -> bool {
    (root.descendants_with_tokens()).any(|element| element.kind() == ENVELOPE)
}

/// The nodes [`format()`] writes as they were read, because no rule lays them
/// out: the outermost of them, in order.
pub fn unformatted(tree: &SyntaxTree) -> Vec<SyntaxNode> {
    rules::write(tree.root(), tree.source(), false).1
}

/// The comment regions that formatting would
/// indent, in source order. Each byte range starts at the heading's `//`
/// and ends at the next boundary in the original source.
pub fn comment_regions(tree: &SyntaxTree) -> Vec<std::ops::Range<usize>> {
    if encrypted(tree.root()) {
        return Vec::new();
    }
    rules::comment_regions(tree.root(), tree.source()).ranges()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn format_str(source: &str) -> String {
        format(
            &SyntaxTree::parse("test.sv", source.to_owned()),
            &Options::default(),
        )
        .unwrap()
    }

    /// Not a case under `tests/data`, whose snapshots are read with their line
    /// endings normalised.
    #[test]
    fn an_encrypted_file_is_written_as_it_is() {
        let source = "module ip (\n    input logic a\n);\n\
                      `pragma protect begin_protected\n\
                      `pragma protect data_block\n\
                      Qm9ndXMgY2lwaGVydGV4dA+//aB8Zm1n2Qk=\n\
                      `pragma protect end_protected\n\
                      endmodule\n";
        assert_eq!(format_str(source), source);
    }

    #[test]
    fn a_crlf_file_stays_crlf() {
        let source = "  module m;  \r\n  `define A \\\r\n    1\r\n  endmodule\r\n\r\n\r\n";
        let formatted = "module m;\r\n  `define A \\\r\n    1\r\nendmodule\r\n";
        assert_eq!(format_str(source), formatted);
        assert_eq!(format_str(formatted), formatted);
    }

    /// A newline inside a comment is the comment's, whichever line ending
    /// the file has.
    #[test]
    fn a_crlf_file_keeps_a_comment_with_bare_newlines() {
        let source = "module m;\r\n  /* a\n     b */\r\n  logic x;\r\nendmodule\r\n";
        assert_eq!(format_str(source), source);
    }

    #[test]
    fn a_file_of_whitespace_formats_to_nothing() {
        assert_eq!(format_str(" \n\n"), "");
    }

    fn format_with(source: &str, options: Options) -> String {
        let formatted = format(&SyntaxTree::parse("test.sv", source.to_owned()), &options);
        let again = format(
            &SyntaxTree::parse("test.sv", formatted.clone().unwrap()),
            &options,
        );
        assert_eq!(again, formatted, "not idempotent");
        formatted.unwrap()
    }

    /// A continuation is indented by two levels, whatever a level is.
    #[test]
    fn indent_sets_a_level_and_a_continuation_takes_two() {
        let source = "module m;\nalways_comb begin\nx = 1;\nend\n\
                      assign y = fffffffffffffffffffffffff(aaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbb);\n\
                      endmodule\n";
        let options = Options {
            width: 60,
            indent: 4,
            ..Options::default()
        };
        let formatted = "module m;\n    always_comb begin\n        x = 1;\n    end\n    \
                         assign y = fffffffffffffffffffffffff(\n            \
                         aaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbb\n    );\nendmodule\n";
        assert_eq!(format_with(source, options), formatted);
    }

    #[test]
    fn indentation_is_opted_in_once_for_the_whole_file() {
        let source = "package p;
  // Types
    typedef int value_t;
endpackage
(* keep, astli_fmt_regions *)
module m;
  // Inputs
    logic ready;
endmodule
module n;
  // Outputs
    logic valid;
  // > Explicit
  logic active;
endmodule
";
        for (attr, expected) in [
            (
                "astli_fmt_regions",
                vec!["// Types", "// Inputs", "// Outputs", "// > Explicit"],
            ),
            ("astli_fmt_regions_extra", vec!["// > Explicit"]),
        ] {
            let input = source.replace("astli_fmt_regions", attr);
            let formatted = format_with(&input, Options::default());
            for text in [input, formatted] {
                let tree = SyntaxTree::parse("test.sv", text.clone());
                let headings: Vec<_> = comment_regions(&tree)
                    .into_iter()
                    .map(|range| text[range].lines().next().unwrap())
                    .collect();
                assert_eq!(headings, expected);
            }
        }
    }

    #[test]
    fn additional_breaks_follow_the_first_leading_operator() {
        let source = "module m;
assign y=first_value + second_value
 - third_value + fourth_value;
endmodule";
        for max_pad in [0, 12] {
            let result = format_with(
                source,
                Options {
                    width: 32,
                    max_pad,
                    ..Options::default()
                },
            );
            let rows: Vec<_> = result.lines().map(str::trim).collect();
            assert_eq!(
                &rows[2..5],
                ["+ second_value", "- third_value", "+ fourth_value;"]
            );
        }
    }

    #[test]
    fn long_declarations_pack_under_the_first_name() {
        let source = "module m;
logic [7:0] first_value, second_value, third_value, fourth_value, fifth_value;
endmodule";
        let result = format_with(
            source,
            Options {
                width: 48,
                ..Options::default()
            },
        );
        assert!(result.contains("first_value, second_value,\n              third_value, fourth_value,\n              fifth_value"));
        assert!(result.lines().all(|line| line.len() <= 48));
    }

    #[test]
    fn wrapped_names_and_their_terminator_share_the_width_budget() {
        let source = "module m;
logic [31:0] counter;
logic x,
      y,
      z;
endmodule";
        let result = format_with(
            source,
            Options {
                width: 24,
                ..Options::default()
            },
        );
        assert!(result.lines().all(|line| line.len() <= 24), "{result}");
        assert!(result.contains("x,\n               y,\n               z;"));
    }

    #[test]
    fn a_long_comment_on_a_wrapped_name_does_not_split_the_table() {
        let source = "module m;
  logic [31:0] counter;
  logic a,
        b; // long trailing comment past the margin
           // continued on the next line
  logic c;
endmodule";
        let result = format_with(
            source,
            Options {
                width: 32,
                ..Options::default()
            },
        );
        assert!(result.contains("logic        a,\n               b; // long"));
        assert!(result.contains("\n                  // continued"));
        assert!(result.contains("logic        c"));
    }

    #[test]
    fn comments_inside_expressions_do_not_repack_the_enclosing_list() {
        for expr in [
            "b & c & // valid\nd",
            "b & c /* mask */\n& d",
            "b & c & // valid\n\nd",
            "b & c\n// mask\n& d",
            "b ? c : // fallback\nd",
        ] {
            let source = format!(
                "module m;\nassign y = {{a, {expr}, e}};\nassign z = f(a, {expr}, e);\nendmodule"
            );
            let result = format_with(&source, Options::default());
            assert!(result.contains("{a,\n"), "{result}");
            assert!(result.contains("f(a,\n"), "{result}");
        }
    }

    #[test]
    fn wrapped_ternaries_stay_separate_in_calls_and_concatenations() {
        let source = "module m;
localparam int PageSize = max_size(256 * StrbWidth > 4096 ? 4096 : 256 * StrbWidth, StrbWidth);
assign y = {sign, rounded[10] ? {5'd1, 10'd0} : {5'd0, rounded[9:0]}};
endmodule";
        for width in [44, 48, 56, 64, 80] {
            format_with(
                source,
                Options {
                    width,
                    ..Options::default()
                },
            );
        }
    }

    #[test]
    fn comment_regions_use_the_configured_indent_and_count_towards_width() {
        let source = concat!(
            "(* astli_fmt_regions *)\r\nmodule m;\r\n",
            "  // Outer\r\n",
            "\t// Inner\r\n",
            "\t\tlogic y = f(aaaaaaaaaaaaa, bbbbbbbbbbbbb);\r\n",
            "endmodule",
        );
        let formatted = concat!(
            "(* astli_fmt_regions *)\r\nmodule m;\r\n",
            "    // Outer\r\n",
            "        // Inner\r\n",
            "            logic y = f(aaaaaaaaaaaaa,\r\n",
            "                        bbbbbbbbbbbbb);\r\n",
            "endmodule\r\n",
        );
        let options = Options {
            indent: 4,
            width: 48,
            ..Options::default()
        };
        assert_eq!(format_with(source, options), formatted);
    }

    #[test]
    fn narrow_tables_keep_region_indentation_and_leading_commas() {
        let source = "(* astli_fmt_regions *)
module m;
  // Flags
    logic [15:0] flag;
    logic [0:11] value;
  // Counters
    logic [W-1:0] ctrl;
    logic [5:0] valid;
  child i (
     .i(in)
    ,.out(long_output)
    ,.unused_o()
  );
endmodule
";
        let options = Options {
            width: 28,
            indent: 4,
            ..Options::default()
        };
        let result = format_with(source, options);
        assert!(result.lines().all(|line| line.len() <= options.width));
        assert!(result.contains("        logic [ 0:11] value;"));
        assert!(result.contains("        logic [  5:0] valid;"));
        assert!(result.contains("         .i (in)\n        ,.out (long_output)"));
    }

    #[test]
    fn binary_breaks_survive_zero_padding_and_crlf() {
        let source = "module m;\r\nassign y=a |\r\nbddd |\r\nc;\r\nendmodule\r\n";
        let layout = |max_pad| {
            format_with(
                source,
                Options {
                    max_pad,
                    ..Options::default()
                },
            )
        };
        assert!(layout(3).contains("a    |\r\n             bddd |\r\n             c;"));
        for pad in [0, 2] {
            assert!(layout(pad).contains("a |\r\n             bddd |\r\n             c;"));
        }
    }

    #[test]
    fn wrapped_expressions_stay_separate_in_calls_and_concatenations() {
        let source = "module m;
assign y=f(a,first_value | longer_value | c);
assign z={a,first_value | longer_value | c};
endmodule";
        for width in [24, 32, 44] {
            let result = format_with(
                source,
                Options {
                    width,
                    ..Options::default()
                },
            );
            assert!(result.lines().all(|line| line.len() <= width), "{result}");
            assert_eq!(result.matches("first_value  |\n").count(), 2);
            assert_eq!(result.matches("longer_value |\n").count(), 2);
        }
    }

    #[test]
    fn inline_if_chains_budget_the_header_and_operator_separately() {
        let source = "module m; always_comb begin
if (a) x=some_long_value;
else if (valid && ready) word=0;
end endmodule";
        let layout = |width, max_pad| {
            format_with(
                source,
                Options {
                    width,
                    max_pad,
                    ..Options::default()
                },
            )
        };
        assert!(layout(100, 12).contains("if (a)                   x    = some_long_value;"));
        assert!(layout(100, 1).contains("if (a)                   x = some_long_value;"));
        assert!(layout(100, 0).contains("if (a) x = some_long_value;"));
        assert!(layout(40, 12).contains("if (a) x = some_long_value;"));
    }

    #[test]
    fn indented_if_chains_share_a_column_for_every_assignment_operator() {
        for op in [
            "=", "<=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", "<<<=", ">>>=",
        ] {
            let source = format!(
                "module m; always_comb begin
if (a)
  x {op} d;
else if (b) begin
  wider = e;
end else
  y |= f;
end endmodule"
            );
            let layout = |max_pad| {
                format_with(
                    &source,
                    Options {
                        max_pad,
                        ..Options::default()
                    },
                )
            };
            let aligned = layout(4);
            assert!(aligned.contains(&format!("x     {op} d;")), "{aligned}");
            assert!(aligned.contains("y     |= f;"), "{aligned}");
            for pad in [0, 3] {
                let split = layout(pad);
                assert!(split.contains(&format!("x {op} d;")), "{split}");
            }
        }
    }

    #[test]
    fn port_comma_padding_respects_width_and_max_pad() {
        let source = "module m(input logic a, output logic valid_o, inout wire pad_io); endmodule";
        let format = |width, max_pad| {
            format_with(
                source,
                Options {
                    width,
                    max_pad,
                    ..Options::default()
                },
            )
        };
        assert_eq!(
            format(100, 0),
            "module m (\n  input logic a,\n  output logic valid_o,\n  inout wire pad_io\n);\nendmodule\n"
        );
        assert!(format(100, 2).contains("  input  logic a ,\n  output logic valid_o ,"));
        let narrow = format(23, 12);
        assert!(narrow.lines().all(|line| line.len() <= 23));
        assert!(narrow.contains("  input  logic a,\n  output logic valid_o,"));
    }

    #[test]
    fn grouped_names_reserve_packed_ranges_but_still_respect_width_and_zero_padding() {
        let source = "module m (
  // > Channel
input logic valid,
input logic [N-1:0][Words-1:0] data,
input logic last
);
  // > Signals
logic a;
logic [N-1:0][Words-1:0] b;
unusually_long_type_t c;
endmodule
";
        let layout = |width, max_pad| {
            format_with(
                source,
                Options {
                    width,
                    max_pad,
                    ..Options::default()
                },
            )
        };
        let wide = layout(100, 2);
        assert!(wide.contains("input logic                    valid ,"));
        assert!(wide.contains("logic                    a ;"));
        assert!(wide.contains("unusually_long_type_t c;"));
        // The vector just fits. Moving "valid" to its column would need 41.
        let narrow = layout(40, 2);
        assert!(narrow.lines().all(|line| line.len() <= 40));
        assert!(narrow.contains("    input logic valid ,"));
        assert!(narrow.contains("    input logic [N-1:0][Words-1:0] data,"));
        let off = layout(100, 0);
        assert!(off.contains("    input logic valid,"));
        assert!(off.contains("    logic a;"));
    }

    #[test]
    fn grouped_ranges_yield_to_names_on_narrow_lines() {
        let source = "module m;
  // > Storage
request_status_t [1:0] state;
logic [DEPTH-1:0] enabled;
endmodule
";
        let layout = |width, max_pad| {
            format_with(
                source,
                Options {
                    width,
                    max_pad,
                    ..Options::default()
                },
            )
        };
        assert!(layout(48, 12).contains("logic            [DEPTH-1:0] enabled ;"));
        let narrow = layout(40, 12);
        assert!(narrow.contains("request_status_t [1:0] state   ;"));
        assert!(narrow.contains("logic [DEPTH-1:0]      enabled ;"));
        assert!(layout(48, 0).contains("logic [DEPTH-1:0] enabled;"));
    }

    #[test]
    fn signal_columns_allow_twice_max_pad() {
        let source = "module m;\nlogic a;\nlogic [31:0] b;\nlogic [3:0] c;\nendmodule\n";
        let pad = |max_pad| {
            let options = Options {
                max_pad,
                ..Options::default()
            };
            format_with(source, options)
        };
        assert_eq!(
            pad(0),
            "module m;\n  logic a;\n  logic [31:0] b;\n  logic [3:0] c;\nendmodule\n"
        );
        assert_eq!(
            pad(3),
            "module m;\n  logic a;\n  logic [31:0] b ;\n  logic [ 3:0] c ;\nendmodule\n"
        );
        assert_eq!(
            pad(4),
            "module m;\n  logic        a ;\n  logic [31:0] b ;\n  logic [ 3:0] c ;\nendmodule\n"
        );
        assert_eq!(pad(usize::MAX), pad(4));
    }

    #[test]
    fn doubled_padding_stops_at_the_limit_and_leaves_assignments_alone() {
        let source = "module m(input logic a, input logic abcdef, output logic y);
logic a;
logic abcdef;
assign a=0;
assign abcdef=1;
endmodule
";
        let pad = |max_pad| {
            format_with(
                source,
                Options {
                    max_pad,
                    ..Options::default()
                },
            )
        };
        // The extra five columns and the space before punctuation need six.
        let wide = pad(3);
        assert!(wide.contains("input  logic a      ,\n  input  logic abcdef ,"));
        assert!(wide.contains("logic a      ;\n  logic abcdef ;"));
        assert!(wide.contains("assign a = 0;\n  assign abcdef = 1;"));
        let narrow = pad(2);
        assert!(narrow.contains("input  logic a ,\n  input  logic abcdef ,"));
        assert!(narrow.contains("logic a;\n  logic abcdef;"));
    }
}
