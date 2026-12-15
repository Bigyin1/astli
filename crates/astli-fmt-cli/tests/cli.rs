use std::fs;
use std::process::Command;

use astli_package::MANIFEST;
use astli_testing::Fixture;

fn driver(fixture: &Fixture) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_astli-fmt"));
    command.current_dir(fixture.path());
    command
}

#[test]
fn style_prints_rules_and_a_config_without_reading_the_manifest() {
    let fixture = Fixture::new("standalone-fmt-style");
    fixture.file(MANIFEST, "invalid TOML");
    let output = driver(&fixture).arg("--style").output().unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    for rule in [
        "lowRISC",
        "Named connections align",
        "Leading commas",
        "Trailing port commas",
        "2 × max-pad",
        ",.awvalid_i",
        "Each packed dimension",
        "Inline assignments in an `if` / `else if` chain",
        "(* astli_fmt_skip *)",
        "## Expressions",
        "// > Heading",
        "Nested comment regions are always enabled",
    ] {
        assert!(text.contains(rule), "style omits {rule:?}");
    }
    assert!(!text.contains("## Design"));
    assert!(!text.contains("comment-regions"));
}

#[test]
fn init_creates_a_config_that_formats_comment_regions() {
    let fixture = Fixture::new("standalone-fmt-init");
    let output = driver(&fixture).arg("--init").output().unwrap();
    assert!(output.status.success());
    let config = fs::read_to_string(fixture.path().join(MANIFEST)).unwrap();
    assert!(config.starts_with("[fmt]\n"));
    assert!(!config.contains("comment-regions"));

    let file = fixture.file(
        "top.sv",
        "module top;\n// > Signals\nlogic ready;\nendmodule\n",
    );
    let output = driver(&fixture).arg("top.sv").output().unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    assert_eq!(
        fs::read_to_string(file).unwrap(),
        "module top;\n  // > Signals\n    logic ready;\nendmodule\n"
    );
}

#[test]
fn init_preserves_an_existing_manifest() {
    let fixture = Fixture::new("standalone-fmt-preserve-manifest");
    let existing = "[package]\nname = \"example\"\n";
    let path = fixture.file(MANIFEST, existing);
    let output = driver(&fixture).arg("--init").output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8(output.stderr).unwrap().contains(MANIFEST));
    assert_eq!(fs::read_to_string(path).unwrap(), existing);
}

#[test]
fn style_and_init_are_exclusive() {
    let fixture = Fixture::new("standalone-fmt-exclusive-options");
    for args in [
        ["--init", "--style"],
        ["--init", "top.sv"],
        ["--style", "--check"],
    ] {
        let output = driver(&fixture).args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "arguments {args:?}");
    }
    assert!(!fixture.path().join(MANIFEST).exists());
}
