# Astli formatter

This distribution packages the SystemVerilog formatter from the
[Astli fork](https://github.com/Bigyin1/astli) as a standalone command. It uses
the same formatter as `astli fmt` from [Astli](https://github.com/fischeti/astli).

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
creates an `astli.toml` in the current directory with nested comment regions
enabled. If the file already exists, add this setting to its `[fmt]` table.

```toml
[fmt]
comment-regions = true
```

The fork's `release/astli-fmt` branch carries the packaging. Merge the updated
`feat/fmt-comment-regions` branch into it to pick up formatter and upstream
changes. The Cargo package version is also the PyPI version. The release
workflow pairs a tag such as `fmt-v0_1_0` with version `0.1.0` and uses the
`PYPI_API_TOKEN` GitHub secret for publication.
