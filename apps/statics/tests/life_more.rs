//! Row 188, the mean stress rules of Gerber and Morrow: `statics life CURVE.sn --table BLOCKS.csv --mean gerber|morrow ...`.
//! The curve is that of tests/life.rs: Basquin S_a = 6000 · N^-0.5 MPa, so N = (6000 / S)². One block: amplitude 50 MPa, mean 100 MPa, 1000 cycles.
//! Worked a second way with a small python script (not the code under test):
//!   Gerber, S_u = 600 MPa: S_eq = 50 / (1 - (100/600)²) = 51.42857, N = 13 611.11, D = 1000 / 13 611.11 = 0.0734694.
//!   Morrow, S_f = 900 MPa: S_eq = 50 / (1 - 100/900) = 56.25, N = 11 377.78, D = 0.0878906.
//! Scatter 3: Gerber 3·D = 0.22041, margin 1/0.22041 - 1 = 3.5370. A mean of 0 or below is not helped by either rule.

use std::process::Command;

mod common;
use common::TempDir;

const CURVE: &str = "Statics S-N curve 1\ntitle = hand curve\nunit = MPa\nultimate = 600 MPa\nfracture = 900 MPa\nbasquin: 6000 | -0.5 | 100 | 10000000\nend of the S-N curve\n";
const BLOCKS: &str = "amplitude,mean,count\n50,100,1000\nend of the blocks\n";

fn run(t: &TempDir, args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("life").args(args).current_dir(&t.0).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn json(t: &TempDir, args: &[&str]) -> (i32, serde_json::Value) {
    let mut a = args.to_vec();
    a.push("--json");
    let (c, o, e) = run(t, &a);
    (c, serde_json::from_str(&o).unwrap_or_else(|x| panic!("{x}: {o}{e}")))
}

fn near(a: f64, b: f64) { assert!((a - b).abs() <= 1e-9 * b.abs().max(1e-12), "{a} is not {b}") }

fn base<'a>(rule: &'a str) -> Vec<&'a str> { vec!["c.sn", "--table", "b.csv", "--mean", rule, "--scatter", "3", "--unit", "MPa"] }

#[test]
fn gerber_and_morrow_work_the_mean_stress_by_hand_and_are_named() {
    let t = TempDir::new("life-gm");
    t.write("c.sn", CURVE);
    t.write("b.csv", BLOCKS);
    let (c, g) = json(&t, &base("gerber"));
    assert_eq!(c, 0, "{g}");
    near(g["damage_per_block"].as_f64().unwrap(), 0.0734693877551);
    near(g["margin"].as_f64().unwrap(), 1. / (0.0734693877551 * 3.) - 1.);
    assert_eq!(g["mean_rule"], "Gerber");
    let (c, m) = json(&t, &base("morrow"));
    assert_eq!(c, 0, "{m}");
    near(m["damage_per_block"].as_f64().unwrap(), 0.087890625);
    assert_eq!(m["mean_rule"], "Morrow");
    let (_, text, _) = run(&t, &base("morrow"));
    assert!(text.contains("Mean stress rule: Morrow") && text.contains("PASS"), "{text}");
}

#[test]
fn gerber_and_morrow_fail_at_a_scatter_that_is_too_high_with_exit_3() {
    let t = TempDir::new("life-gm-fail");
    t.write("c.sn", CURVE);
    t.write("b.csv", BLOCKS);
    // Morrow: D = 0.0878906, scatter 12 gives 1.0547, FAIL, margin 1/1.0547 - 1 = -0.0519.
    let (c, m) = json(&t, &["c.sn", "--table", "b.csv", "--mean", "morrow", "--scatter", "12", "--unit", "MPa"]);
    assert_eq!(c, 3, "{m}");
    near(m["margin"].as_f64().unwrap(), 1. / (0.087890625 * 12.) - 1.);
    // Exactly at the limit passes, just past it fails: amplitude 50, mean 0, D = 1000 · 2500 / 36e6 = 1 / 14.4.
    t.write("z.csv", "amplitude,mean,count\n50,0,1000\nend of the blocks\n");
    let (c, e) = json(&t, &["c.sn", "--table", "z.csv", "--mean", "morrow", "--scatter", "14.4", "--unit", "MPa"]);
    assert_eq!(c, 0, "{e}");
    let (c, e) = json(&t, &["c.sn", "--table", "z.csv", "--mean", "gerber", "--scatter", "14.41", "--unit", "MPa"]);
    assert_eq!(c, 3, "{e}");
}

#[test]
fn a_rule_without_its_strength_is_refused_and_nothing_is_assumed() {
    let t = TempDir::new("life-gm-need");
    t.write("b.csv", BLOCKS);
    t.write("nf.sn", &CURVE.replace("fracture = 900 MPa\n", ""));
    t.write("nu.sn", &CURVE.replace("ultimate = 600 MPa\n", ""));
    let (c, _, e) = run(&t, &["nf.sn", "--table", "b.csv", "--mean", "morrow", "--scatter", "3", "--unit", "MPa"]);
    assert!(c == 2 && e.contains("true fracture strength"), "{c} {e}");
    let (c, _, e) = run(&t, &["nu.sn", "--table", "b.csv", "--mean", "gerber", "--scatter", "3", "--unit", "MPa"]);
    assert!(c == 2 && e.contains("needs the ultimate strength"), "{c} {e}");
    let (c, _, e) = run(&t, &["nu.sn", "--table", "b.csv", "--mean", "bogus", "--scatter", "3", "--unit", "MPa"]);
    assert!(c == 2 && e.contains("goodman, gerber, morrow, swt or none"), "{c} {e}");
    // A bad or doubled fracture line.
    t.write("bad.sn", &CURVE.replace("fracture = 900 MPa", "fracture = abc"));
    let (c, _, _) = run(&t, &["bad.sn", "--table", "b.csv", "--mean", "morrow", "--scatter", "3", "--unit", "MPa"]);
    assert_eq!(c, 2);
    t.write("twice.sn", &CURVE.replace("fracture = 900 MPa", "fracture = 900 MPa\nfracture = 800 MPa"));
    let (c, _, e) = run(&t, &["twice.sn", "--table", "b.csv", "--mean", "morrow", "--scatter", "3", "--unit", "MPa"]);
    assert!(c == 2 && e.contains("twice"), "{c} {e}");
    t.write("zero.sn", &CURVE.replace("fracture = 900 MPa", "fracture = 0 MPa"));
    let (c, _, _) = run(&t, &["zero.sn", "--table", "b.csv", "--mean", "morrow", "--scatter", "3", "--unit", "MPa"]);
    assert_eq!(c, 2);
}

#[test]
fn a_mean_at_or_over_the_strength_of_the_rule_is_not_checked() {
    let t = TempDir::new("life-gm-beyond");
    t.write("c.sn", &CURVE.replace("ultimate = 600 MPa", "ultimate = 2000 MPa"));
    // Mean 900 MPa equals the fracture strength: Morrow has no equivalent amplitude, not a pass.
    t.write("b.csv", "amplitude,mean,count\n10,900,5\nend of the blocks\n");
    let (c, m) = json(&t, &["c.sn", "--table", "b.csv", "--mean", "morrow", "--scatter", "3", "--unit", "MPa"]);
    assert_eq!(c, 5, "{m}");
    assert_eq!(m["result"], "not checked");
    // A compressive mean is not helped by either rule: S_eq = S_a.
    t.write("b2.csv", "amplitude,mean,count\n50,-100,1000\nend of the blocks\n");
    for rule in ["gerber", "morrow"] {
        let (_, j) = json(&t, &["c.sn", "--table", "b2.csv", "--mean", rule, "--scatter", "3", "--unit", "MPa"]);
        near(j["damage_per_block"].as_f64().unwrap(), 1000. / 14400.);
    }
}
