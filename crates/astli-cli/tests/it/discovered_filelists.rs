//! Discover sources in the pinned PULP benchmark designs without taking an
//! input filelist. The generated list must also read back as a design.
//!
//! `scripts/fetch-corpus.sh --eda-benchmarks` supplies the RTL. To update the
//! snapshots, run `UPDATE_EXPECT=1 cargo test -p astli-cli --test it corpus_discovered`.

use std::fs;
use std::path::Path;
use std::process::Output;

use astli_testing::corpus;
use expect_test::expect_file;

use crate::support::{Fixture, driver, stderr, stdout};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

#[test]
fn corpus_discovered_ibex_filelists_follow_the_selected_top() {
    let Some(fixture) = project("ibex", &["minimal", "full"]) else {
        return;
    };
    fixture.file(
        "astli.toml",
        r#"[package]
name = "ibex"
sources = ["main/rtl"]
include-dirs = ["main/rtl"]

[dependencies]
lowrisc_ip = { path = "main/vendor/lowrisc_ip" }

[features]
minimal = { sources = ["variants/minimal/*.sv"] }
full = { sources = ["variants/full/*.sv"] }

[top.ibex_minimal_synth]
features = ["minimal"]

[top.ibex_full_synth]
features = ["full"]
"#,
    );
    fixture.file(
        "main/vendor/lowrisc_ip/astli.toml",
        r#"[package]
name = "lowrisc_ip"
sources = ["ip/prim/rtl", "ip/prim_generic/rtl"]
include-dirs = ["dv/sv/dv_utils", "ip/prim/rtl", "ip/prim_generic/rtl"]
"#,
    );

    let minimal = discover(&fixture, "ibex_minimal_synth", &[]);
    let full = discover(&fixture, "ibex_full_synth", &[]);
    for output in [&minimal, &full] {
        assert!(output.status.success(), "{}", stderr(output));
        assert!(stderr(output).is_empty(), "{}", stderr(output));
    }

    let minimal_list = stdout(&minimal);
    let expected = portable(&fixture, &minimal_list);
    expect_file![Path::new(ROOT).join("scripts/eda-benchmarks/ibex.files")].assert_eq(&expected);
    // Both variants use the common RTL and vendor primitives. Only their
    // wrappers differ, and each directory contains its own ibex_synth.sv.
    let full_expected = expected
        .replace(
            "variants/minimal/ibex_synth.sv",
            "variants/full/ibex_synth.sv",
        )
        .replace(
            "variants/minimal/ibex_minimal_synth.sv",
            "variants/full/ibex_full_synth.sv",
        );
    assert_eq!(portable(&fixture, &stdout(&full)), full_expected);
    check_generated(&fixture, "ibex_minimal_synth", &minimal_list);

    let ambiguous = discover(&fixture, "ibex_minimal_synth", &["--features", "full"]);
    assert!(!ambiguous.status.success());
    assert!(stdout(&ambiguous).is_empty());
    let said = stderr(&ambiguous);
    assert!(
        said.contains("error[declared-twice]: `ibex_synth`"),
        "{said}"
    );
}

#[test]
fn corpus_discovered_cv32e40p_filelist_reads_back_as_a_design() {
    let Some(fixture) = project("cv32e40p", &[]) else {
        return;
    };
    fixture.file(
        "astli.toml",
        r#"[package]
name = "cv32e40p"
sources = ["main/rtl", "main/bhv"]
include-dirs = ["main/rtl/include"]
"#,
    );

    let output = discover(&fixture, "cv32e40p_core", &[]);
    assert!(output.status.success(), "{}", stderr(&output));
    let list = stdout(&output);
    // The pinned benchmark omits cv32e40p_pmp. Discovery sees the
    // instantiation, but elaboration with the default parameters skips it.
    let printed = portable(&fixture, &format!("{list}{}", stderr(&output)));
    expect_file![Path::new(ROOT).join("scripts/eda-benchmarks/cv32e40p.files")].assert_eq(&printed);
    check_generated(&fixture, "cv32e40p_core", &list);
}

fn project(design: &str, variants: &[&str]) -> Option<Fixture> {
    let benchmarks = Path::new(ROOT).join("eda-benchmarks");
    if !benchmarks.join("targets.mk").is_file() {
        eprintln!("skipping: run scripts/fetch-corpus.sh --eda-benchmarks");
        return None;
    }
    let source = benchmarks.join(design);
    let fixture = Fixture::new(&format!("discover-{design}"));
    let rtl = corpus::listed(&source.join("main"), &["sv", "svh", "v", "vh"]);
    assert!(!rtl.is_empty(), "no RTL for {design}");
    let wrappers = variants.iter().flat_map(|variant| {
        fs::read_dir(source.join("variants").join(variant))
            .expect("benchmark variant")
            .map(|entry| entry.expect("variant entry").path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "sv"))
    });
    for path in rtl.into_iter().chain(wrappers) {
        let relative = path.strip_prefix(&source).expect("path within the design");
        let text =
            fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
        fixture.file(relative.to_str().expect("UTF-8 benchmark path"), &text);
    }
    Some(fixture)
}

fn discover(fixture: &Fixture, top: &str, extra: &[&str]) -> Output {
    // Same build defines as the pinned synthesis benchmarks.
    let args = [
        "--offline",
        "--color",
        "never",
        "--diag",
        "short",
        "files",
        "--top",
        top,
        "-DSYNTHESIS",
        "-DTARGET_FLIST",
        "-DTARGET_SYNTHESIS",
        "-DTARGET_TECH_CELLS_GENERIC_EXCLUDE_TC_SRAM",
    ];
    driver(fixture).args(args.into_iter().chain(extra.iter().copied()))
}

fn check_generated(fixture: &Fixture, top: &str, list: &str) {
    fixture.file("discovered.f", list);
    let output = driver(fixture).args([
        "--offline",
        "--diag",
        "short",
        "check",
        "--top",
        top,
        "-f",
        "discovered.f",
    ]);
    assert!(output.status.success(), "{top}: {}", stderr(&output));
}

fn portable(fixture: &Fixture, text: &str) -> String {
    let root = fixture
        .path()
        .canonicalize()
        .expect("absolute fixture path");
    text.replace(&format!("{}/", root.display()), "")
}
