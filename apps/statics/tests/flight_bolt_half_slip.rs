//! `statics flight-bolt`: a slip check that was half typed is not left out of a pass.

mod common;
use common::TempDir;
use std::process::Command;

fn run(change: (&str, &str)) -> (i32, String) {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/rows/deck.flightbolt");
    let mut text = std::fs::read_to_string(path).expect("the sample");
    assert!(text.contains(change.0), "the sample has no \"{}\"", change.0);
    text = text.replace(change.0, change.1);
    let t = TempDir::new(&format!("half-slip-{}", CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let f = t.write("deck.flightbolt", &text);
    let out = Command::new(env!("CARGO_BIN_EXE_statics")).arg("flight-bolt").arg(f).output().expect("statics runs");
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    println!("{said}");
    (out.status.code().unwrap_or(-1), said)
}

#[test]
fn a_slip_check_needs_both_the_friction_and_its_factor_or_says_not_checked() {
    for change in [("slip factor = 1\n", ""), ("friction coefficient = 0.1\n", "")] {
        let (_, said) = run(change);
        assert!(said.contains("[Not checked] joint slip"), "{change:?}: {said}");
    }
    // Neither typed: friction is not counted on, and the answer says so without a check.
    let (_, said) = run(("friction coefficient = 0.1\nslip factor = 1\n", ""));
    assert!(!said.contains("] joint slip") && said.contains("Slip is not in this calculation"), "{said}");
}
