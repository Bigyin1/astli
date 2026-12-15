---
description: "astli fmt is a fast SystemVerilog and Verilog formatter that lays out code in the lowRISC style, with a check mode for CI."
---

# Formatting

`astli fmt` lays out SystemVerilog in the [lowRISC style guide](https://github.com/lowRISC/style-guides/blob/master/VerilogCodingStyle.md).

```sh
astli fmt rtl/*.sv          # Format specified files in place
astli fmt                   # Format all files in the current package
astli fmt --check -f src.f  # Fail if any file would change, as in CI
astli fmt --diff top.sv     # Print what would change as a diff
astli fmt -                 # Format standard input and write to standard output
```

With no file named, it formats every file of the package, each feature's and `dev`'s included, and the headers below the `include-dirs` of the package and of each feature, even where `sources` does not name them.

Each file is formatted [as written](design.md), on its own: includes aren't followed and macros aren't expanded, so the output depends on the file alone.

Before writing a file, `astli fmt` checks that the output preprocesses as the input does, under any set of definitions: the same tokens and comments, the same lines in every directive, and every `` `define `` body as it was. Output that fails the check is a bug in the formatter, and the file is left as it was, with an error that says where.

## Configuration

Project-wide formatting rules can be specified in the `[fmt]` table of your `astli.toml`:

```toml
[fmt]
width = 100   # Maximum line length in columns (default: 100)
indent = 2    # Spaces per indentation level (default: 2)
max-pad = 12  # Base alignment limit in spaces. Signals and ANSI ports allow twice this.
exclude = ["hw/vendor", "hw/legacy/**/*.sv"]  # Files to leave as they are (default: none)
```

A comment at the end of a line doesn't count towards `width`, so code that fits stays on one line and its comment runs past the margin.

`astli fmt` reads the nearest `astli.toml` above the file, over the workspace root's in a [workspace](workspaces.md#one-style), or the one `--config <path>` names. The layout has no command-line flags, so every machine, editor and CI job formats the same way.

### Comment regions

Explicit `// >` headings are always active. Remove the old `comment-regions` key
from existing configurations before formatting.

Write a standalone `// > Heading` in
a module or interface. It groups ports or parameters in the header, or
port, signal, or parameter declarations in the body. This includes ports
declared with `input`, `output`, or `inout` below a non-ANSI header.
In a package, group parameters, variables or `typedef` declarations.
Functions and tasks end the group.
Put a space or tab after `>` and give the heading a name. Indent the
headings to set their nesting. Astli gives each level the configured
`indent` step.

=== "Input"

    ```systemverilog
    module bridge (
    // > Clocks
    input logic clk_i,

    // > AXI
      // > AW
    input logic awvalid_i,
    input logic awready_i,

    output logic irq_o
    );
    endmodule
    ```

=== "Formatted Output"

    ```systemverilog
    module bridge (
      // > Clocks
        input logic clk_i ,

      // > AXI
        // > AW
          input logic awvalid_i ,
          input logic awready_i ,

      output logic irq_o
    );
    endmodule
    ```

A heading at the same or shallower indentation ends the previous region
at that level. In this example, the blank line puts `irq_o` outside both
AXI regions. A change of declaration kind, a preprocessor branch
boundary, or the end of the port list or body also ends a region.
Place a heading before the declaration it groups, after the separating
comma in a list. When a preprocessor branch opens with a leading comma,
put the comma on its own line before the heading.
Explanatory comments immediately above the first declaration stay inside
its region.

To infer groups from existing indentation, put `(* astli_fmt_regions *)`
before the first module or on a package or interface that opens the file.
This opts in the entire file. Astli never inserts the attribute.

```systemverilog
(* astli_fmt_regions *)
module example;
  // Storage
    logic valid;
    logic ready;
endmodule
```

In an opted-in file, a standalone `//` heading preserves an existing fold when its siblings
already start deeper than the heading. In the body, a group can contain
declarations, standalone macro calls with or without a trailing `;`,
continuous `assign` statements, and procedural blocks such as `always_ff`.
Input tabs count as eight-column tab stops, and the formatted
result uses `indent` spaces per level.
In a port list, every port must state its own direction (`input`, `output`,
`inout`, or `ref`). In a parameter list, every entry must state
`parameter` or `localparam`. Use `// >` for lists with omitted directions
or keywords. The first nonblank sibling at or left of an ordinary heading,
or the enclosing construct's boundary, ends its fold.
An ordinary heading whose fold would include a skipped item
uses the usual layout.

Named instance ports and parameters accept the same headings. Sibling
groups share columns across blank lines. Each parent has its own set of
columns. A standalone comma after an `` `ifdef `` stays on its own line.
The first inter-line comma sharing a line with an entry determines the
style for each list. In a comma-first list, place the heading above the comma.

```systemverilog
bridge u_bridge (
   .clk_i (clk)
  // AXI
    // AW
      ,.awvalid_i (valid  )
      ,.awaddr_i  (address)
    // W
      ,.wdata_i   (data   )
  ,.irq_o (irq)
);
```

Astli's language server supplies folding ranges for these sections.
VS Code's built-in indentation folding
also recognizes the formatted sections with `editor.foldingStrategy`
set to `"indentation"`.

### Excluding files from formatting

`exclude` lists globs, relative to `astli.toml`, of files to leave as they are:

```toml
[fmt]
exclude = ["hw/vendor", "hw/legacy/**/*.sv"]
```

A directory excludes everything under it. An excluded file is left alone even when it is named on the command line, so a pre-commit hook that passes the staged files agrees with `astli fmt --check` in CI. Standard input (`astli fmt -`) is always formatted.

`exclude` also lets an existing project adopt `astli fmt` a directory at a time: exclude what isn't formatted yet, turn on `astli fmt --check` in CI, and shorten the list as you go.

`max-pad` sets the base limit per column, 12 spaces by default. Signal declarations
and ANSI ports in module and interface headers allow `2 × max-pad` (24 spaces
by default) for types, packed bounds, names, commas and semicolons. Numeric
and symbolic bounds can share a column. In comment regions, the name column
reserves room for packed ranges separately, so a scalar can align with a
wide multidimensional bus. Base type differences still count towards the
limit and the padded code must fit `width`. Assignment operators and the `=` of
a default value keep the base limit. Set `max-pad = 0` to disable optional
padding in these columns.

## Vertical column alignment

Consecutive declarations and statements of one kind are aligned in columns:

| Element | Alignment Anchor |
| :--- | :--- |
| Signal declarations | Name, first `[` within a signal group, packed bounds per dimension, and semicolon for declarations without an initializer |
| Port lists | Direction (`input`/`output`/`inout`), data type, port name, a default's `=`, and trailing commas in ANSI module and interface headers |
| Parameter lists | Parameter keyword, data type, parameter name, and `=` operator |
| Assignments (`assign`, `<=`, `=`) | Assignment operator |
| Named instantiations (`.name(...)`) | Opening `(` and single-line closing `)` |
| Trailing comments | Comment marker `//` |

```systemverilog
logic        valid_q ;
logic [7:0]  data_q  ;
int unsigned count   ;

assign ready_o = ~full;
assign data_o  = data_q; // registered output
```

### Grouping and breaking alignment runs

Sibling port groups share a name column. Each group aligns its own
trailing commas after any unpacked dimensions or default values, leaving
at least one space before the comma when the padding and width limits
allow. A comma that opens a conditional branch stays in that branch.

Outside sibling regions, a blank line ends an alignment run.

=== "Input"

    ```systemverilog
    assign a = x;
    assign data_q = y;

    assign counter = z;
    ```

=== "Formatted Output"

    ```systemverilog
    assign a      = x;
    assign data_q = y;

    assign counter = z;
    ```

A comment on a line of its own doesn't end the run:

```systemverilog
logic        a       ;
logic [7:0]  data_q  ;
// Status counter
int unsigned counter ;
```

A change from declarations to `assign` statements or padding beyond the column's limit starts a new run. Consecutive procedural assignments share a column for the first character of any assignment operator, including `=`, `<=`, `+=`, `|=` and `>>>=`. This also applies across compatible branches of neighboring `if` statements.

In an `if` / `else if` chain, indented assignments can share that column with `begin` blocks containing only assignments.

```systemverilog
if (clear_i)
  total      = 0;
else if (add_i) begin
  total      += delta;
  flags[idx] |= mask;
end else
  x          >>>= 1;
```

An inline assignment or a call ends the indented run. Consecutive inline assignments also line up their left-hand sides. A final `else` can join the run.

```systemverilog
if (~rst_n)                       req_aval_ptr <= '0;
else if (core_req & core_req_ack) req_aval_ptr <= req_aval_ptr + 1'b1;
```

The gap after the condition can exceed `max-pad` as long as each line fits within `width`. The operator column still respects `max-pad`. Set `max-pad = 0` to disable both. A multiline branch, a separate comment line or a different kind of statement breaks the run.

## Multiline binary expressions

The formatter keeps line breaks around binary operators and just inside expression parentheses. Operators at the ends of lines align within their chain. Nested chains have their own columns.

```systemverilog
if (a    |
    bddd |
    c
) begin
  result = base       +
           adjustment -
           bias;
end
```

Rows that exceed `width` can break further. If the first break in a chain puts an operator at the start of a line, additional breaks do the same. Otherwise the operator ends the line. Set `max-pad = 0` to keep the breaks without adding alignment spaces. Expressions inside square brackets keep their compact formatting.

## Disabling formatting (`(* astli_fmt_skip *)`)

To keep a hand-laid table or diagram as written, attach `(* astli_fmt_skip *)` to the item, statement or module:

```systemverilog
(* astli_fmt_skip *)
assign out = sel ? a
                 : b;
```

For a hand-aligned condition, put the attribute before the entire `if`. Spaces alone do not mark a table.

```systemverilog
(* astli_fmt_skip *)
if ((          awvalid & awready) |
    (force_i & wvalid  & wready )) begin
  ptr <= ptr + 1;
end
```

The whole statement, including its branches, keeps its layout. Only its indentation follows the code around it. Other tools ignore an attribute they don't know.

## Pre-commit integration

The [pre-commit](https://pre-commit.com) hook runs `astli fmt` on the files a commit stages:

```yaml
repos:
  - repo: https://github.com/fischeti/astli-pre-commit
    rev: v0.7.0
    hooks:
      - id: astli-fmt
```

It formats `.sv`, `.svh`, `.v` and `.vh` files. To format SystemVerilog alone, add `types_or: [system-verilog]` to the hook.
