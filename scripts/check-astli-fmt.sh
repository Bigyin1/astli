#!/usr/bin/env bash
set -euo pipefail

repo=$(cd -- "$(dirname -- "$0")/.." && pwd)
fixture="$repo/crates/astli-fmt/tests/data/regions/marked-axi-apb-ports"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
cd "$work"

case "${1##*/}" in
    astli-fmt | astli-fmt.exe)
        "$@" --style > style.md
        grep -Fq 'lowRISC' style.md
        grep -Fq '// > Heading' style.md
        "$@" --init
        grep -Fqx 'comment-regions = true' astli.toml
        ;;
    *)
        printf '[fmt]\ncomment-regions = true\n' > astli.toml
        ;;
esac

"$@" - < "$fixture.sv" > stdin.sv
diff -u "$fixture.out" stdin.sv
"$@" --check stdin.sv

cp "$fixture.sv" top.sv
if "$@" --check top.sv; then
    echo 'Expected --check to reject unformatted input' >&2
    exit 1
fi
cmp "$fixture.sv" top.sv
if "$@" --diff top.sv > top.diff; then
    echo 'Expected --diff to report formatting changes' >&2
    exit 1
fi
test -s top.diff
cmp "$fixture.sv" top.sv
"$@" top.sv
diff -u "$fixture.out" top.sv
