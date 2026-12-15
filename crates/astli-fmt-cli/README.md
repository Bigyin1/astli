# Astli formatter

This distribution packages the SystemVerilog formatter from the
[Astli fork](https://github.com/Bigyin1/astli) as a standalone command. It shares the formatter used by `astli fmt` in this fork.

```sh
pip install astli-fmt
astli-fmt --style
astli-fmt --init
astli-fmt rtl/top.sv
astli-fmt --check rtl/top.sv
```

The package requires Python 3.10 or later. A `manylinux2014` wheel is provided
for CentOS 7 on x86-64.

`--style` prints the formatting rules and a configuration example. `--init`
creates an optional `astli.toml` in the current directory. Explicit `// >`
headings work in every file. For existing groups indented under ordinary
`//` comments, put `(* astli_fmt_regions *)` before the first module.

**Upgrading from 0.2.0 or earlier** — remove `comment-regions` from
`[fmt]`. The formatter rejects the old key with either boolean value.
Run `astli-fmt --diff` to review changes to declarations and connections.

```toml
[fmt]
width = 100
indent = 2
max-pad = 12
exclude = []
```

The fork's `release/astli-fmt` branch carries the packaging. Merge the updated
`feat/fmt-comment-regions` branch into it to pick up formatter and upstream
changes. The Cargo package version is also the PyPI version. The release
workflow pairs a tag such as `fmt-v0_1_0` with version `0.1.0` and uses the
`PYPI_API_TOKEN` GitHub secret for publication.
