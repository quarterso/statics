//! What a person who runs Statics for the first time meets on the command line, and in the words of a BOM compare.

use std::process::Command;

use statics::bom::{compare, Options};

fn statics(args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(args).output().expect("runs");
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into())
}

#[test]
fn first_no_words_and_help_show_how_to_use_it() {
    for args in [&[][..], &["help"], &["--help"], &["-h"]] {
        let (code, out, err) = statics(args);
        assert_eq!(code, 0, "{args:?}: {err}");
        assert!(out.starts_with("Statics by Quarter") && out.contains("usage:") && out.contains("statics check SHEET.check"), "{args:?}: {out}");
        // Commands that do not exist were listed, by their names inside the program.
        assert!(!out.contains("statics.") && !out.contains("FEA") && !out.contains("Checkpoint"), "{args:?}: {out}");
    }
    let (code, out, err) = statics(&["nonsense"]);
    assert!(code == 2 && out.is_empty() && err.contains("usage:"), "{code} {out} {err}");
}

#[test]
fn first_a_bom_compare_names_the_files_and_not_a_and_b() {
    let two = |a: &str, b: &str| compare("old.csv", a, "new.csv", b, Options { sum_duplicates: true });
    let good = "Part Number,Rev\nP1,A\n";
    let why = two("", good).report.error.expect("an empty file is refused").message;
    assert!(why.contains("old.csv") && !why.contains("file a"), "{why}");
    let why = two(good, "Colour\nred\n").report.error.expect("no part number").message;
    assert!(why.contains("new.csv") && !why.contains("file b"), "{why}");
    let why = two("Part Number\nP1\n", "Designator\nR1\n").report.error.expect("keyed in two ways").message;
    assert!(why.starts_with("old.csv is keyed by part number") && why.contains("new.csv by designator"), "{why}");

    let r = two("Part Number,Rev\nP1,A\n,B\nP2,A,extra\n", "Part Number,Rev,Value\nP1,A,1\nP1,A,1\n");
    let all = r.not_checked.join("\n") + "\n" + &r.warnings.iter().map(|w| w.message.clone()).collect::<Vec<_>>().join("\n");
    for says in ["value (only in new.csv)", "1 line(s) in old.csv with no part number", "1 line(s) in old.csv with more fields", "P1 appears more than once in new.csv"] {
        assert!(all.contains(says), "no {says:?} in {all}");
    }
    // Two files of one name are told apart by their age.
    let same = compare("v1/bom.csv", "", "v2/bom.csv", good, Options::default()).report.error.unwrap().message;
    assert!(same.contains("the older BOM"), "{same}");
}
