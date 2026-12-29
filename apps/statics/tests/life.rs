//! Row 188: fatigue life under a spectrum: `statics life CURVE.sn HISTORY.csv|--table BLOCKS.csv --mean RULE --scatter J --unit U`.
//! The sources of the rules (Basquin, Goodman, Smith-Watson-Topper, Miner) are textbook forms; no standard was opened.
//!
//! Curve: Basquin S_a = 6000 · N^-0.5 MPa, valid for 100 to 10 000 000 cycles, so N = (6000 / S)².
//! History (the one of tests/rainflow.rs) times 10 MPa per unit: it repeats, so it goes 5 -1 3 -4 4 -2 1 -3 5: whole cycles of range 40 (-1 to 3),
//! 30 (-2 to 1), 70 (4 to -3) and 90 (5 to -4), one of each. (Counted once from end to end it is 151 / 155 of that damage.)
//! With the mean rule none: amplitudes 15, 20, 35, 45 and 1/N = S² / 36e6, so D = (225 + 400 + 1225 + 2025) / 36e6 = 3875 / 36e6 = 107.6389e-6.
//!   Life = 1/D = 9290.3 blocks. Scatter 3, one block wanted: D has to be at most 1/3, margin = 1/(D·3) - 1 = 3095.8. Four thousand blocks
//!   wanted: D·3·4000 = 1.29167, FAIL, margin = 1/1.29167 - 1 = -0.2258.
//! Blocks table (amplitude 50 MPa, mean 100 MPa, 1000 cycles), curve ultimate 600 MPa:
//!   Goodman: S_eq = 50 / (1 - 100/600) = 60, N = (6000/60)² = 10 000, D = 0.1.
//!   SWT: S_max = 150, S_eq = sqrt(150·50) = 86.603, N = 36e6 / 7500 = 4800, D = 1000/4800 = 0.20833.
//! Points curve (1000 | 400) and (100000 | 100): the straight line in log-log gives 200 MPa at 10 000 cycles (10^-0.30103 = 0.5).

use std::process::Command;

mod common;
use common::TempDir;

const BASQUIN: &str = "Statics S-N curve 1\ntitle = hand curve\nunit = MPa\nultimate = 600 MPa\nbasquin: 6000 | -0.5 | 100 | 10000000\nend of the S-N curve\n";
const HISTORY: &str = "load\n-2\n1\n-3\n5\n-1\n3\n-4\n4\n-2\nend of the history\n";

struct Run { code: i32, out: String, err: String }

fn run(t: &TempDir, args: &[&str]) -> Run {
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("life").args(args).current_dir(&t.0).output().unwrap();
    Run { code: o.status.code().unwrap(), out: String::from_utf8_lossy(&o.stdout).into_owned(), err: String::from_utf8_lossy(&o.stderr).into_owned() }
}

fn json(t: &TempDir, args: &[&str]) -> (i32, serde_json::Value) {
    let r = run(t, &cat(args, &["--json"]));
    (r.code, serde_json::from_str(&r.out).unwrap_or_else(|e| panic!("{e}: {}{}", r.out, r.err)))
}

fn cat<'a>(a: &[&'a str], b: &[&'a str]) -> Vec<&'a str> {
    let mut v = a.to_vec();
    v.extend_from_slice(b);
    v
}

fn near(a: f64, b: f64) { assert!((a - b).abs() <= 1e-9 * b.abs().max(1e-12), "{a} is not {b}") }

#[test]
fn the_worked_spectrum_gives_the_damage_and_the_life_by_hand_and_passes_with_its_margin() {
    let t = TempDir::new("life-hand");
    t.write("c.sn", BASQUIN);
    t.write("h.csv", HISTORY);
    let (code, j) = json(&t, &["c.sn", "h.csv", "--mean", "none", "--scatter", "3", "--factor", "10"]);
    let d = 3875. / 36e6;
    assert_eq!(code, 0, "{j}");
    near(j["damage_per_block"].as_f64().unwrap(), d);
    assert!((d - 107.6389e-6).abs() < 1e-9);
    near(j["life_in_blocks"].as_f64().unwrap(), 1. / d);
    near(j["margin"].as_f64().unwrap(), 1. / (d * 3.) - 1.);
    assert_eq!(j["result"], "pass");
    let r = run(&t, &["c.sn", "h.csv", "--mean", "none", "--scatter", "3", "--factor", "10"]);
    assert!(r.code == 0 && r.out.contains("PASS, margin 3096") && r.out.contains("Life = 9290 blocks") && r.out.contains("Mean stress rule: none"), "{}", r.out);
}

#[test]
fn more_blocks_than_the_life_allows_fails_with_its_margin_and_exit_3() {
    let t = TempDir::new("life-fail");
    t.write("c.sn", BASQUIN);
    t.write("h.csv", HISTORY);
    let (code, j) = json(&t, &["c.sn", "h.csv", "--mean", "none", "--scatter", "3", "--factor", "10", "--blocks", "4000"]);
    let d = 3875. / 36e6;
    assert_eq!(code, 3, "{j}");
    assert_eq!(j["result"], "fail");
    assert!((j["margin"].as_f64().unwrap() - (1. / (d * 3. * 4000.) - 1.)).abs() < 1e-6, "{j}");
    let r = run(&t, &["c.sn", "h.csv", "--mean", "none", "--scatter", "3", "--factor", "10", "--blocks", "4000"]);
    assert!(r.out.contains("FAIL, margin -0.22"), "{}", r.out);
}

#[test]
fn the_history_in_mpa_and_a_factor_of_ten_say_the_same() {
    let t = TempDir::new("life-unit");
    t.write("c.sn", BASQUIN);
    // The values of the worked history, 10 times larger, in MPa.
    t.write("h.csv", "load\n-20\n10\n-30\n50\n-10\n30\n-40\n40\n-20\nend of the history\n");
    let (c1, a) = json(&t, &["c.sn", "h.csv", "--mean", "none", "--scatter", "3", "--unit", "MPa"]);
    t.write("h2.csv", HISTORY);
    let (c2, b) = json(&t, &["c.sn", "h2.csv", "--mean", "none", "--scatter", "3", "--factor", "10"]);
    assert_eq!((c1, c2), (0, 0));
    assert_eq!(a["damage_per_block"], b["damage_per_block"]);
}

#[test]
fn goodman_and_swt_work_the_mean_stress_by_hand_and_the_rule_is_named_in_the_answer() {
    let t = TempDir::new("life-mean");
    t.write("c.sn", BASQUIN);
    t.write("b.csv", "amplitude,mean,count\n50,100,1000\nend of the blocks\n");
    let (_, g) = json(&t, &["c.sn", "--table", "b.csv", "--mean", "goodman", "--scatter", "3", "--unit", "MPa"]);
    near(g["damage_per_block"].as_f64().unwrap(), 0.1);
    near(g["margin"].as_f64().unwrap(), 1. / 0.3 - 1.);
    assert_eq!(g["mean_rule"], "Goodman");
    let (_, s) = json(&t, &["c.sn", "--table", "b.csv", "--mean", "swt", "--scatter", "3", "--unit", "MPa"]);
    near(s["damage_per_block"].as_f64().unwrap(), 1000. / 4800.);
    assert_eq!(s["mean_rule"], "Smith-Watson-Topper");
    let (_, n) = json(&t, &["c.sn", "--table", "b.csv", "--mean", "none", "--scatter", "3", "--unit", "MPa"]);
    near(n["damage_per_block"].as_f64().unwrap(), 1000. / 14400.);
    // SWT at scatter 5: D·5 = 1.0417, FAIL.
    let (code, f) = json(&t, &["c.sn", "--table", "b.csv", "--mean", "swt", "--scatter", "5", "--unit", "MPa"]);
    assert_eq!(code, 3, "{f}");
    near(f["margin"].as_f64().unwrap(), 1. / (1000. / 4800. * 5.) - 1.);
}

#[test]
fn the_rule_the_scatter_and_the_stress_unit_are_never_assumed() {
    let t = TempDir::new("life-never");
    t.write("c.sn", BASQUIN);
    t.write("nu.sn", &BASQUIN.replace("ultimate = 600 MPa\n", ""));
    t.write("b.csv", "amplitude,mean,count\n50,100,1000\nend of the blocks\n");
    for (args, word) in [
        (vec!["c.sn", "--table", "b.csv", "--scatter", "3", "--unit", "MPa"], "mean stress rule is not named"),
        (vec!["c.sn", "--table", "b.csv", "--mean", "swt", "--unit", "MPa"], "scatter factor"),
        (vec!["c.sn", "--table", "b.csv", "--mean", "swt", "--scatter", "3"], "no stress unit"),
        (vec!["c.sn", "--table", "b.csv", "--mean", "swt", "--scatter", "0.5", "--unit", "MPa"], "1 or more"),
        (vec!["c.sn", "--table", "b.csv", "--mean", "swt", "--scatter", "3", "--unit", "mm"], "not a unit of stress"),
        (vec!["c.sn", "--table", "b.csv", "--mean", "swt", "--scatter", "3", "--unit", "MPa", "--factor", "2"], "both given"),
        (vec!["nu.sn", "--table", "b.csv", "--mean", "goodman", "--scatter", "3", "--unit", "MPa"], "needs the ultimate strength"),
    ] {
        let r = run(&t, &args);
        assert!(r.code == 2 && r.err.contains(word), "{args:?}: {} {}", r.code, r.err);
    }
    // Without Goodman the missing ultimate strength does not matter.
    let r = run(&t, &["nu.sn", "--table", "b.csv", "--mean", "swt", "--scatter", "3", "--unit", "MPa"]);
    assert_eq!(r.code, 0, "{}", r.out);
}

#[test]
fn a_cycle_outside_the_curve_is_said_and_not_extrapolated_into_a_pass() {
    let t = TempDir::new("life-outside");
    t.write("c.sn", BASQUIN);
    // 700 MPa is above the curve (N would be 73.5, below 100). 1 MPa is below it (N = 3.6e7, above 1e7).
    t.write("hi.csv", "amplitude,mean,count\n50,0,10\n700,0,1\nend of the blocks\n");
    t.write("lo.csv", "amplitude,mean,count\n50,0,10\n1,0,1000\nend of the blocks\n");
    let a = ["--mean", "none", "--scatter", "1", "--unit", "MPa"];
    let (c, j) = json(&t, &cat(&["c.sn", "--table", "hi.csv"], &a));
    assert_eq!(c, 5, "{j}");
    assert!(j["not_checked"][0].as_str().unwrap().contains("outside the curve"), "{j}");
    let (c, j) = json(&t, &cat(&["c.sn", "--table", "lo.csv"], &a));
    assert_eq!(c, 5, "{j}");
    assert!(j["not_checked"][0].as_str().unwrap().contains("below the lowest point"), "{j}");
    // The curve says that there is no damage below its end: now it passes.
    t.write("c2.sn", &BASQUIN.replace("end of the S-N curve", "below = no damage\nend of the S-N curve"));
    let (c, j) = json(&t, &cat(&["c2.sn", "--table", "lo.csv"], &a));
    assert_eq!(c, 0, "{j}");
    // A failure that the known damage shows stands, even with a cycle outside the curve: 100000 cycles of 50 MPa, N = 14 400.
    t.write("fail.csv", "amplitude,mean,count\n50,0,100000\n700,0,1\nend of the blocks\n");
    let (c, j) = json(&t, &cat(&["c.sn", "--table", "fail.csv"], &a));
    assert_eq!(c, 3, "{j}");
    // The top of the curve exactly: 600 MPa is N = 100 and holds.
    t.write("top.csv", "amplitude,mean,count\n600,0,50\nend of the blocks\n");
    let (c, j) = json(&t, &cat(&["c.sn", "--table", "top.csv"], &a));
    assert_eq!(c, 0, "{j}");
    near(j["damage_per_block"].as_f64().unwrap(), 0.5);
}

#[test]
fn a_curve_of_points_joins_them_in_log_log_and_does_not_go_past_its_ends() {
    let t = TempDir::new("life-points");
    t.write("p.sn", "Statics S-N curve 1\nunit = MPa\npoint: 1000 | 400\npoint: 100000 | 100\nend of the S-N curve\n");
    t.write("m.csv", "amplitude,mean,count\n200,0,5000\nend of the blocks\n");
    let a = ["--mean", "none", "--scatter", "1", "--unit", "MPa"];
    let (c, j) = json(&t, &cat(&["p.sn", "--table", "m.csv"], &a));
    assert_eq!(c, 0, "{j}");
    near(j["damage_per_block"].as_f64().unwrap(), 0.5);
    near(j["margin"].as_f64().unwrap(), 1.);
    for (amp, word) in [("401", "above the curve"), ("99", "below the lowest point")] {
        t.write("o.csv", &format!("amplitude,mean,count\n{amp},0,1\nend of the blocks\n"));
        let (c, j) = json(&t, &cat(&["p.sn", "--table", "o.csv"], &a));
        assert_eq!(c, 5, "{amp}: {j}");
        assert!(j["not_checked"][0].as_str().unwrap().contains(word), "{j}");
    }
}

#[test]
fn a_file_that_is_cut_blank_or_wrong_is_refused_and_a_history_that_is_too_small_is_not_checked() {
    let t = TempDir::new("life-bad");
    let a = ["--mean", "none", "--scatter", "1", "--factor", "1"];
    let go = |t: &TempDir, curve: &str, hist: &str| { t.write("c.sn", curve); t.write("h.csv", hist); run(t, &cat(&["c.sn", "h.csv"], &a)) };
    let st = |x: &str| x.to_string();
    for (curve, hist, word) in [
        (st(BASQUIN.trim_end_matches("end of the S-N curve\n")), st(HISTORY), "may be cut"),
        (st(BASQUIN), st(&HISTORY.replace("end of the history", "end of history")), "line 11: write the closing line as \"end of the history\""),
        (st(BASQUIN), st("load\n1\n\n3\nend of the history\n"), "blank"),
        (st(BASQUIN), st("load\n1\n2,5\n3\nend of the history\n"), "not a number"),
        (st(""), st(HISTORY), "empty"),
        (st("Statics section 1\nend of the section\n"), st(HISTORY), "not an S-N curve file"),
        (BASQUIN.replace("-0.5", "0.5"), st(HISTORY), "b has to be below 0"),
        (BASQUIN.replace("unit = MPa", "unit = mm"), st(HISTORY), "not a unit of stress"),
        (BASQUIN.replace("unit = MPa\n", ""), st(HISTORY), "unit = MPa"),
        (BASQUIN.replace("basquin:", "point: 100 | 600\npoint: 1000 | 300\nbasquin:"), st(HISTORY), "points and a Basquin"),
        (BASQUIN.replace("6000 |", " |"), st(HISTORY), "blank"),
        (BASQUIN.replace("6000 |", "abc |"), st(HISTORY), "not a number"),
    ] {
        let r = go(&t, &curve, &hist);
        assert!(r.code == 2 && r.err.contains(word), "{word}: {} {} {}", r.code, r.out, r.err);
    }
    let r = go(&t, "Statics S-N curve 1\nunit = MPa\npoint: 100 | 400\npoint: 1000 | 400\nend of the S-N curve\n", HISTORY);
    assert!(r.code == 2 && r.err.contains("stress has to fall"), "{}", r.err);
    // Two points are one half cycle: not judged. A history with the same value again and again has no cycle.
    let r = go(&t, BASQUIN, "load\n1\n3\nend of the history\n");
    assert!(r.code == 5 && r.out.contains("Fewer than 3 points"), "{}", r.out);
    let r = go(&t, BASQUIN, "load\n5\n5\n5\nend of the history\n");
    assert!(r.code == 5 && r.out.contains("no cycle"), "{}", r.out);
}

/// The curve and the machine of a planted case: a curve typed as its table stands in a report, 20 samples a second, a ripple of
/// 80 ± 40 MPa that does no damage.
const TABLE: &str = "Statics S-N curve 1\ntitle = welded detail\nunit = MPa\nultimate = 600\nbelow = no damage\n1000 | 400\n1000000 | 150\nend of the S-N curve\n";

fn ripple(row: impl Fn(usize, f64) -> Option<String>) -> String {
    (0..1200).filter_map(|i| row(i, 80. + (400. * (i as f64 * 0.314159).sin()).round() / 10.)).fold("time,stress\n".to_string(), |a, l| a + &l + "\n") + "end of the history\n"
}

/// A point can be written without its word. One spike from 40 to 460 MPa in a block: amplitude 210, mean 250, Goodman 210 / (1 - 250 / 600) = 360 MPa and
/// N = 1000 · (400 / 360)^(3 / log10(400 / 150)) = 2100. Three times a thousand blocks are over it.
#[test]
fn a_point_of_the_curve_can_stand_as_in_a_table() {
    let t = TempDir::new("life-table-points");
    t.write("c.sn", TABLE);
    t.write("w.sn", &TABLE.replace("1000 | 400", "point = 1000 | 400").replace("1000000 | 150", "point: 1000000 | 150"));
    let ripple: String = (0..1500).map(|i| if i == 700 { "40\n460\n" } else { "40\n120\n" }).collect();
    t.write("h.csv", &format!("stress\n{ripple}end of the history\n"));
    let a = ["--mean", "goodman", "--scatter", "3", "--unit", "MPa", "--blocks", "1000"];
    let (code, bare) = json(&t, &cat(&["c.sn", "h.csv"], &a));
    let (_, word) = json(&t, &cat(&["w.sn", "h.csv"], &a));
    assert_eq!(code, 3, "{bare}");
    assert_eq!(bare["damage_per_block"], word["damage_per_block"]);
    assert!((bare["damage_per_block"].as_f64().unwrap() * 2100. - 1.).abs() < 0.01, "{bare}");
    t.write("bad.sn", &TABLE.replace("1000 | 400", "1000 400"));
    let r = run(&t, &cat(&["bad.sn", "h.csv"], &a));
    assert!(r.code == 2 && r.err.contains("such as: point = 1000 | 400"), "{}", r.err);
}

/// Blank values, rows that are not there and a channel that stuck: each hides what the part carried, and the ripple that is
/// left does no damage. The same history when it is whole passes.
#[test]
fn a_history_with_something_missing_is_not_checked() {
    let t = TempDir::new("life-missing");
    t.write("c.sn", TABLE);
    let a = ["--column", "stress", "--mean", "goodman", "--scatter", "3", "--unit", "MPa", "--blocks", "100"];
    let at = |i: usize, v: f64| format!("{:.2},{v:.1}", i as f64 * 0.05);
    let go = |h: String| { t.write("h.csv", &h); run(&t, &cat(&["c.sn", "h.csv"], &a)) };
    let r = go(ripple(|i, v| Some(at(i, v))));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    for (what, h, says) in [
        ("blank", ripple(|i, v| Some(if (600..660).contains(&i) { format!("{:.2},", i as f64 * 0.05) } else { at(i, v) })), "60 values of the history are blank, the first in line 602"),
        ("rows gone", ripple(|i, v| (!(600..660).contains(&i)).then(|| at(i, v))), "There is no sample from 29.95 to 33"),
        ("stuck", ripple(|i, v| Some(at(i, if i > 300 { 83.7 } else { v }))), "899 of 1200 points in a row have the same value, 83.7"),
        ("rows gone, by the clock", ripple(|i, v| (!(600..660).contains(&i)).then(|| format!("14:{:02}:{:02}.{:02},{v:.1}", i / 1200, i / 20 % 60, i % 20 * 5))), "There is no sample from"),
        ("a time that is blank", ripple(|i, v| Some(if i == 600 { format!(",{v:.1}") } else { at(i, v) })), "The time in line 602 is blank"),
    ] {
        let r = go(h);
        assert!(r.code == 5 && r.out.contains(says) && !r.out.contains("PASS"), "{what}: {} {}{}", r.code, r.out, r.err);
    }
    // A load that goes in steps has long runs, and none of them is out of the usual.
    let steps: String = (0..400).map(|i| if (i / 100) % 2 == 0 { "40\n" } else { "120\n" }).collect();
    t.write("s.csv", &format!("stress\n{steps}end of the history\n"));
    let r = run(&t, &cat(&["c.sn", "s.csv"], &a));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

#[test]
fn a_large_history_is_counted_and_summed() {
    let t = TempDir::new("life-large");
    t.write("c.sn", BASQUIN);
    let mut h = String::from("load\n");
    for k in 0..300_000 { h += if k % 2 == 0 { "-10\n" } else { "10\n" } }
    h += "end of the history\n";
    t.write("h.csv", &h);
    // The history repeats, so its 300 000 swings of range 20 are 150 000 cycles of amplitude 10, N = (6000 / 10)^2 = 360 000 each: D = 0.41667.
    let (c, j) = json(&t, &["c.sn", "h.csv", "--mean", "none", "--scatter", "1", "--factor", "1"]);
    near(j["damage_per_block"].as_f64().unwrap(), 150_000. / 360_000.);
    assert_eq!(c, 0, "{j}");
}

/// Found in review: a history that ends far from where it began was counted once from end to end, though the life is in blocks. 0, 100, -100 comes again and
/// again as whole cycles of range 200: amplitude 100, N = (6000 / 100)^2 = 3600. From end to end it was half of 100 and half of 200: 0.5 / 14400 + 0.5 / 3600.
#[test]
fn a_history_that_repeats_closes_from_its_end_to_its_beginning() {
    let t = TempDir::new("life-repeat");
    t.write("c.sn", BASQUIN);
    for h in ["0\n100\n-100", "100\n-100\n0", "-100\n0\n100"] {
        t.write("h.csv", &format!("load\n{h}\nend of the history\n"));
        let (_, j) = json(&t, &["c.sn", "h.csv", "--mean", "none", "--scatter", "1", "--unit", "MPa"]);
        near(j["damage_per_block"].as_f64().unwrap(), 1. / 3600.);
    }
}

/// A peak over the ultimate strength breaks the part, whatever the curve says of the amplitude: 200 + 450 = 650 over 600.
#[test]
fn a_peak_over_the_ultimate_strength_is_never_a_pass_and_a_comma_is_not_guessed() {
    let t = TempDir::new("life-peak");
    t.write("c.sn", BASQUIN);
    for rule in ["none", "swt", "goodman"] {
        t.write("b.csv", "amplitude,mean,count\n200,450,1\nend of the blocks\n");
        let r = run(&t, &["c.sn", "--table", "b.csv", "--mean", rule, "--scatter", "1", "--unit", "MPa"]);
        assert!(r.code == 5 && r.out.contains("over the ultimate strength"), "{rule}: {}", r.out);
    }
    // 1,000 cycles were read as one cycle.
    t.write("b.csv", "amplitude;mean;count\n50;0;1,000\nend of the blocks\n");
    let r = run(&t, &["c.sn", "--table", "b.csv", "--mean", "none", "--scatter", "1", "--unit", "MPa"]);
    assert!(r.code == 2 && r.err.contains("not a number"), "{}{}", r.out, r.err);
    t.write("k.sn", &BASQUIN.replace("6000 |", "6,000 |"));
    assert_eq!(run(&t, &["k.sn", "--table", "b.csv", "--mean", "none", "--scatter", "1", "--unit", "MPa"]).code, 2);
    // A mean in tension with the rule none is said.
    t.write("b.csv", "amplitude,mean,count\n50,100,10\nend of the blocks\n");
    let r = run(&t, &["c.sn", "--table", "b.csv", "--mean", "none", "--scatter", "1", "--unit", "MPa"]);
    assert!(r.code == 0 && r.out.contains("does not count it"), "{}", r.out);
}

/// Swells of 100 samples round 80 MPa, 20 samples a second, twelve times six of them with these amplitudes. The largest goes from 20 to 140 MPa.
const SWELLS: [f64; 6] = [20., 25., 30., 35., 38., 60.];

/// A gauge that ends at 120 MPa cuts the twelve swells of 60 MPa, where the sine is over 40 / 60. That is from 41.8 to 138.2 degrees, so from sample 11.6 to 38.4 of
/// the swell: 27 samples from sample 12 on. The first of them is the sixth swell, which begins at sample 500, so sample 512 at 25.60 s, in line 514 behind the heading.
fn swells(of: impl Fn(f64) -> f64) -> String {
    let row = |i: usize| format!("{:.2},{:.1}\n", i as f64 * 0.05, of(80. + SWELLS[i / 100 % 6] * (i as f64 % 100. / 100. * std::f64::consts::TAU).sin()));
    "time,stress\n".to_string() + &(0..7200).map(row).collect::<String>() + "end of the history\n"
}

/// A record whose highest or lowest value is cut flat is no PASS: the peaks that decide the life are not in it. The same record when it is whole passes.
#[test]
fn a_record_that_is_cut_at_the_end_of_its_range_is_not_checked() {
    let t = TempDir::new("life-cut");
    t.write("c.sn", TABLE);
    let a = ["c.sn", "h.csv", "--column", "stress", "--mean", "goodman", "--scatter", "3", "--unit", "MPa", "--blocks", "1000"];
    // Whole: the largest cycle has an amplitude of 60 and a mean of 80 MPa, with Goodman 60 / (1 - 80 / 600) = 69.2 MPa, under the 150 of the curve.
    t.write("h.csv", &swells(|v| v));
    let r = run(&t, &a);
    assert!(r.code == 0 && r.out.contains("PASS, no cycle does damage by this curve") && r.out.contains("the curve sets no limit to the life"), "{}{}", r.out, r.err);
    // Cut at the top, and the same upside down.
    t.write("h.csv", &swells(|v| v.min(120.)));
    let r = run(&t, &a);
    assert!(r.code == 5 && !r.out.contains("PASS") && r.out.contains("Life: cannot be determined"), "{}{}", r.out, r.err);
    assert!(r.out.contains("Not checked: The highest value, 120, is held flat 12 times, the first time from line 514 on, at time 25.60."), "{}", r.out);
    assert!(r.out.contains("Record the load again with a larger range."), "{}", r.out);
    t.write("h.csv", &swells(|v| -v.min(120.)));
    let r = run(&t, &a);
    assert!(r.code == 5 && r.out.contains("The lowest value, -120, is held flat 12 times, the first time from line 514 on"), "{}{}", r.out, r.err);
    let (code, j) = json(&t, &a);
    assert!(code == 5 && j["result"] == "not checked" && j["not_checked"][0].as_str().unwrap().contains("held flat 12 times"), "{j}");
}

/// What is counted is a floor. The twelve swells go from 120, where they are cut, to 20 MPa: an amplitude of 50, N = (6000 / 50)^2 = 14 400. Twelve of them, three
/// times a thousand blocks: 12 / 14 400 * 3000 = 2.5, over 1 without the other swells.
#[test]
fn a_fail_stands_on_a_record_that_is_cut() {
    let t = TempDir::new("life-cut-fail");
    t.write("c.sn", BASQUIN);
    t.write("h.csv", &swells(|v| v.min(120.)));
    let r = run(&t, &["c.sn", "h.csv", "--column", "stress", "--mean", "none", "--scatter", "3", "--unit", "MPa", "--blocks", "1000"]);
    assert!(r.code == 3 && r.out.contains("FAIL, margin -") && r.out.contains("the damage that is counted is already too much") && r.out.contains("held flat 12 times"), "{} {}{}", r.code, r.out, r.err);
}

/// A flat top alone is no sign. A program that holds its load, a slow record in whole numbers, one hold in a whole record and a square wave are all judged.
#[test]
fn a_load_that_is_held_on_purpose_is_still_judged() {
    let t = TempDir::new("life-held");
    t.write("c.sn", TABLE);
    // Twelve times: 40 to 120 MPa in ten or twenty samples, held for 60, back, held for 60.
    let program = |n: usize, up: &dyn Fn(f64) -> f64| -> String {
        (0..12).flat_map(|_| (0..2 * n + 120).map(move |i| if i < n { i as f64 / n as f64 } else if i < n + 60 { 1. } else if i < 2 * n + 60 { 1. - (i - n - 60) as f64 / n as f64 } else { 0. })).map(|x| format!("{:.1}\n", 40. + 80. * up(x))).collect()
    };
    let slow: String = (0..12_000).map(|i| format!("{:.0}\n", 80. + 40. * (i as f64 / 4000. * std::f64::consts::TAU).sin())).collect();
    let once: String = (0..600).map(|i| format!("{:.1}\n", (80. + SWELLS[i / 100] * (i as f64 % 100. / 100. * std::f64::consts::TAU).sin()).min(120.))).collect();
    let square: String = (0..1200).map(|i| if i / 30 % 2 == 0 { "40\n" } else { "120\n" }).collect();
    for (what, h) in [("straight ramps and holds", program(10, &|x| x)), ("smooth ramps and holds", program(20, &|x| (1. - (std::f64::consts::PI * x).cos()) / 2.)), ("a slow record in whole numbers", slow), ("one hold", once), ("a square wave", square)] {
        t.write("h.csv", &format!("stress\n{h}end of the history\n"));
        let r = run(&t, &["c.sn", "h.csv", "--mean", "goodman", "--scatter", "3", "--unit", "MPa"]);
        assert!(r.code == 0 && !r.out.contains("held flat"), "{what}: {} {}{}", r.code, r.out, r.err);
    }
}

/// A program that goes up in steps: 20, 40, 60, 80, 100 and 119.7 MPa, each held for 20 samples, back at 0 for 20 samples between them, and two samples on each way.
/// 119.7 is held three times. The values nearest to each other near the top are 79.8, which is two thirds of 119.7, and 80. So the step of the file is 0.2, and every hold
/// falls away by more than 8 of them. The other five levels are held in the same way, so none of them is a peak that shows a cut: the record is judged. The largest cycle
/// goes from 0 to 119.7, with Goodman 59.85 / (1 - 59.85 / 600) = 66.5 MPa, under the 150 of the curve.
#[test]
fn a_program_that_holds_many_levels_is_still_judged() {
    let t = TempDir::new("life-steps");
    t.write("c.sn", TABLE);
    let one = |level: f64| (0..44).map(move |i| level * match i { 0..=19 => 0., 20 | 43 => 1. / 3., 21 | 42 => 2. / 3., _ => 1. });
    let steps: String = (0..3).flat_map(|_| [20., 40., 60., 80., 100., 119.7]).flat_map(one).chain([0.]).map(|x| format!("{x:.1}\n")).collect();
    t.write("h.csv", &format!("stress\n{steps}end of the history\n"));
    let r = run(&t, &["c.sn", "h.csv", "--mean", "goodman", "--scatter", "3", "--unit", "MPa"]);
    assert!(r.code == 0 && !r.out.contains("held flat"), "{} {}{}", r.code, r.out, r.err);
}

/// A part without a load rests at 0, and that is no end of a range. It is said beside the result, as a channel that cannot go below 0 looks the same. The lower
/// half of each of the 72 swells is 0. The last one runs to the end of the file, so 71 are held between two swells.
#[test]
fn a_part_that_rests_at_zero_is_judged_and_it_is_said() {
    let t = TempDir::new("life-rest");
    t.write("c.sn", TABLE);
    t.write("h.csv", &swells(|v| (v - 80.).max(0.)));
    let r = run(&t, &["c.sn", "h.csv", "--column", "stress", "--mean", "goodman", "--scatter", "3", "--unit", "MPa"]);
    assert!(r.code == 0 && r.out.contains("Look at this: The lowest value, 0, is held flat 71 times"), "{} {}{}", r.code, r.out, r.err);
}

/// The CSV of a logger has no closing line. It is counted, and nothing passes on it until a person closes the file or states that it is whole.
/// The damage by hand is the one at the top: 3875 / 36e6.
#[test]
fn a_history_without_its_closing_line_is_counted_and_not_checked_and_the_answer_says_what_to_do() {
    let t = TempDir::new("life-open");
    t.write("c.sn", BASQUIN);
    let plain = HISTORY.trim_end_matches("end of the history\n");
    t.write("h.csv", plain);
    let a = ["c.sn", "h.csv", "--mean", "none", "--scatter", "3", "--factor", "10"];
    let r = run(&t, &a);
    let says = "Not checked: The history has no closing line, so it cannot be determined whether the file was cut off. If the file is whole, add the line \"end of the history\" at its end, or use --whole.\n";
    assert!(r.code == 5 && r.err.is_empty() && r.out.contains(says) && !r.out.contains("PASS"), "{} {}{}", r.code, r.out, r.err);
    let (code, j) = json(&t, &a);
    assert_eq!((code, &j["result"], &j["stated_whole"]), (5, &"not checked".into(), &false.into()), "{j}");
    near(j["damage_per_block"].as_f64().unwrap(), 3875. / 36e6);
    // A person states that the file is whole: the same answer as with the line, and it says so.
    let (code, j) = json(&t, &cat(&a, &["--whole"]));
    assert_eq!((code, &j["result"], &j["stated_whole"]), (0, &"pass".into(), &true.into()), "{j}");
    let r = run(&t, &cat(&a, &["--whole"]));
    assert!(r.code == 0 && r.out.contains("PASS, margin 3096") && r.out.contains("stated to be whole with --whole"), "{}{}", r.out, r.err);
    t.write("h.csv", HISTORY);
    let r = run(&t, &a);
    assert!(r.code == 0 && r.out.contains("PASS, margin 3096") && !r.out.contains("--whole"), "{}{}", r.out, r.err);
    // The closing line as a spreadsheet saves it, with the separator of an empty cell.
    t.write("h.csv", &format!("time,load\n{}end of the history,\n", plain.lines().skip(1).enumerate().map(|(i, v)| format!("{i},{v}\n")).collect::<String>()));
    assert_eq!(run(&t, &a).code, 0);
    // Too much damage is too much, whatever comes after it.
    t.write("h.csv", plain);
    let r = run(&t, &cat(&a, &["--blocks", "4000"]));
    assert!(r.code == 3 && r.out.contains("FAIL") && r.out.contains(says), "{} {}", r.code, r.out);
    // The last number has no line end: it may be the beginning of a longer one. The value -20 was cut to -2.
    t.write("h.csv", &(plain.trim_end().to_string()));
    let r = run(&t, &a);
    assert!(r.code == 5 && r.out.contains("Line 10 has no line end and was not counted.") && r.out.contains("8 points"), "{}{}", r.out, r.err);
    assert!(run(&t, &cat(&a, &["--whole"])).out.contains("9 points"));
    // A flag for the history says nothing about a table of blocks.
    t.write("b.csv", "amplitude,mean,count\n50,100,1000\nend of the blocks\n");
    let r = run(&t, &["c.sn", "--table", "b.csv", "--mean", "none", "--scatter", "3", "--unit", "MPa", "--whole"]);
    assert!(r.code == 2 && r.err.starts_with("refused: --whole is for a history file"), "{}{}", r.out, r.err);
    // The first line of the refusal of a curve says what to do.
    t.write("c.sn", BASQUIN.trim_end_matches("end of the S-N curve\n"));
    let r = run(&t, &a);
    assert!(r.code == 2 && r.err.starts_with("refused: c.sn: add the line \"end of the S-N curve\" at the end of the curve file."), "{}", r.err);
}

/// The help shows both files, and the command takes them as they are. The guide shows the same.
#[test]
fn the_help_shows_both_files_and_they_are_taken() {
    let t = TempDir::new("life-help");
    let guide = include_str!("../../../docs/guide/statics.md").replace('\r', "") + &include_str!("../../../docs/guide/commands-statics.md").replace('\r', "");
    for h in ["--help", "-h"] {
        let r = run(&t, &[h]);
        assert!(r.code == 0 && r.err.is_empty() && r.out.starts_with("usage: statics life CURVE.sn"), "{}{}", r.out, r.err);
        let part = |from: &str, to: &str| { let a = r.out.find(from).unwrap(); r.out[a..a + r.out[a..].find(to).unwrap() + to.len()].to_string() };
        let (curve, history) = (part("Statics S-N curve 1\n", "\nend of the S-N curve\n"), part("time (s),load\n", "\nend of the history\n"));
        assert!(guide.contains(&curve) && guide.contains(&history), "{curve}{history}");
        t.write("curve.sn", &curve);
        t.write("history.csv", &history);
        let line = r.out.lines().find(|l| l.starts_with("statics life curve.sn")).unwrap();
        assert!(guide.contains(line), "{line}");
        // The largest cycle goes from 5 to -3: amplitude 240 and mean 60 MPa, by Goodman 240 / (1 - 60 / 600) = 266.7 MPa, and
        // N = 1000 · (400 / 266.7)^(3 / log10(400 / 150)) = 17 400. The others are under the curve.
        let (code, j) = json(&t, &line.split(' ').skip(2).collect::<Vec<_>>());
        assert_eq!((code, &j["result"]), (0, &"pass".into()), "{j}");
        assert!((j["life_in_blocks"].as_f64().unwrap() / 17_400. - 1.).abs() < 0.01, "{j}");
    }
}

/// 200 samples of 40 + 80·sin in MPa, one every 0.1 s, as a logger writes them. `skip` leaves a stretch out. Nothing of it does damage by the curve TABLE.
fn logged(head: &str, skip: std::ops::Range<usize>) -> String {
    let rows: String = (0..200).filter(|i| !skip.contains(i)).map(|i| format!("{:.1},{:.2}\n", i as f64 / 10., 40. + 80. * (i as f64 * 0.7).sin())).collect();
    format!("{head}\n{rows}end of the history\n")
}

const JUDGE: [&str; 8] = ["c.sn", "h.csv", "--mean", "goodman", "--scatter", "3", "--unit", "MPa"];

/// A logger writes the unit into the heading. The column is found by its name without it, and one that fits two columns is refused with both.
#[test]
fn a_heading_with_a_unit_is_found_by_its_name_or_as_it_stands() {
    let t = TempDir::new("life-heading");
    t.write("c.sn", TABLE);
    t.write("h.csv", &logged("Time (s),Stress (MPa)", 0..0));
    for more in [&[][..], &["--column", "stress"], &["--column", "Stress (MPa)"], &["--column", "2"]] {
        let r = run(&t, &cat(&JUDGE, more));
        assert!(r.code == 0 && r.out.contains("200 points"), "{more:?}: {} {}{}", r.code, r.out, r.err);
    }
    let r = run(&t, &cat(&JUDGE, &["--column", "strain"]));
    assert!(r.code == 2 && r.err.contains("no column is called \"strain\". The columns are: Time (s), Stress (MPa)."), "{}", r.err);
    t.write("h.csv", "Stress (MPa),Stress (ksi)\n1,2\n3,4\n1,2\nend of the history\n");
    for more in [&[][..], &["--column", "stress"]] {
        let r = run(&t, &cat(&JUDGE, more));
        assert!(r.code == 2 && r.err.contains("\"Stress (MPa)\" and \"Stress (ksi)\" can all be meant"), "{more:?}: {}{}", r.out, r.err);
    }
}

/// 120 ksi are 827 MPa. Read as 120 MPa they passed.
#[test]
fn a_history_in_another_unit_than_the_one_that_was_typed_is_refused() {
    let t = TempDir::new("life-other-unit");
    t.write("c.sn", TABLE);
    for (head, own) in [("Stress (ksi)", "ksi"), ("Stress [ksi]", "ksi"), ("Stress_ksi", "ksi"), ("Load (kN)", "kN")] {
        t.write("h.csv", &logged(&format!("Time (s),{head}"), 0..0));
        let r = run(&t, &cat(&JUDGE, &["--column", "2"]));
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains(&format!("the heading \"{head}\" gives the values in {own}, and --unit says MPa")), "{head}: {} {}{}", r.code, r.out, r.err);
    }
    // The same unit under another name, and brackets without a unit of stress.
    for head in ["Stress (N/mm2)", "Stress_MPa", "Stress (gauge 1)", "Stress (A)"] {
        t.write("h.csv", &logged(&format!("Time (s),{head}"), 0..0));
        let r = run(&t, &cat(&JUDGE, &["--column", "2"]));
        assert_eq!(r.code, 0, "{head}: {}{}", r.out, r.err);
    }
    t.write("h.csv", &logged("Time (s),Stress (ksi)", 0..0));
    let r = run(&t, &["c.sn", "h.csv", "--mean", "goodman", "--scatter", "3", "--unit", "ksi"]);
    assert!(r.code != 0 && r.code != 2, "{} {}{}", r.code, r.out, r.err);
}

/// Six seconds are missing from the middle. Whatever the logger calls its clock, a peak may be missing too.
#[test]
fn a_hole_is_seen_whatever_the_logger_calls_its_clock() {
    let t = TempDir::new("life-clock");
    t.write("c.sn", TABLE);
    for clock in ["Time (s)", "Elapsed (s)", "Elapsed Time", "t (s)", "t", "Date/Time", "DateTime", "date_time"] {
        t.write("h.csv", &logged(&format!("{clock},load"), 60..120));
        let r = run(&t, &JUDGE);
        assert!(r.code == 5 && r.out.contains("There is no sample from 5.9 to 12"), "{clock}: {} {}{}", r.code, r.out, r.err);
        t.write("h.csv", &logged(&format!("{clock},load"), 0..0));
        let r = run(&t, &JUDGE);
        assert_eq!(r.code, 0, "{clock}: {}{}", r.out, r.err);
    }
}

/// "0;240,5" is 0 and 240.5. Cut at the comma, the second column was the digits behind it: 5 MPa and not 240.5, and it passed.
#[test]
fn a_decimal_comma_is_never_cut_into_two_columns() {
    let t = TempDir::new("life-comma");
    t.write("c.sn", TABLE);
    let rows: String = (0..40).map(|i| format!("{i};{},{}\n", if i % 2 == 0 { 390 } else { -390 }, i % 7)).collect();
    for head in ["", "Zeit;Last\n"] {
        t.write("h.csv", &format!("{head}{rows}end of the history\n"));
        let r = run(&t, &cat(&JUDGE, &["--column", "2"]));
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains("\"390,0\" is not a number (a decimal comma?"), "{head}: {} {}{}", r.code, r.out, r.err);
    }
}

/// Cycles that the curve does not reach. By hand, curve 1000 | 80 and 1000000 | 35 ksi, ultimate 100 ksi, below = no damage:
///   five cycles of 36 ksi: log-log slope ln(80/35) / ln(1000) = 0.119674, N = 1e6 · (35/36)^(1/0.119674) = 790257, D = 5 / N = 6.327e-6;
///   3000 cycles of 90 ksi: above the 80 ksi that lasts 1000 cycles, so they alone do more than 3000 / 1000 = 3. The life is under a third of a
///   block, and 1 / 6.327e-6 = 158 051 blocks is the life of a part without them.
const KSI: &str = "Statics S-N curve 1\ntitle = steel\nunit = ksi\nultimate = 100 ksi\npoint = 1000 | 80\npoint = 1000000 | 35\nbelow = no damage\nend of the S-N curve\n";
const KSI_ARGS: [&str; 8] = ["--mean", "goodman", "--scatter", "1", "--unit", "ksi", "--blocks", "100"];

fn d_of_five() -> f64 {
    5. / (1e6 * (35f64 / 36.).powf(1000f64.ln() / (80f64 / 35.).ln()))
}

#[test]
fn no_life_is_printed_when_cycles_above_the_curve_were_left_out() {
    let t = TempDir::new("life-above");
    t.write("c.sn", KSI);
    t.write("ov.csv", &format!("stress\n{}{}end of the history\n", "-36\n36\n".repeat(5), "-90\n90\n".repeat(3000)));
    let args = cat(&["c.sn", "ov.csv"], &KSI_ARGS);
    let (code, j) = json(&t, &args);
    assert_eq!(code, 5, "{}", j["result"]);
    assert!(j["life_in_blocks"].is_null() && j["margin"].is_null(), "{} {}", j["life_in_blocks"], j["margin"]);
    assert!((j["damage_per_block"].as_f64().unwrap() - d_of_five()).abs() < 1e-12 && j["damage_is_a_floor"] == true, "{}", j["damage_per_block"]);
    // One line with the number of the cycles and their stress, and not one for each half cycle.
    let out = j["cycles_outside_the_curve"].as_array().unwrap();
    assert_eq!(out.len(), 1);
    near(out[0]["count"].as_f64().unwrap(), 3000.);
    near(out[0]["amplitude"].as_f64().unwrap(), 90.);
    let r = run(&t, &args);
    let left: Vec<&str> = r.out.lines().filter(|l| l.starts_with("Not checked: ")).collect();
    assert!(left.len() == 1 && left[0].contains("3000 cycles") && left[0].contains("90 ksi"), "{left:?}");
    assert!(!r.out.contains("Life = ") && r.out.contains("Life: cannot be determined") && r.out.contains("D = at least 6.327e-6"), "{}", &r.out[..r.out.len().min(900)]);
}

#[test]
fn a_history_wholly_above_the_curve_has_no_damage_of_zero() {
    let t = TempDir::new("life-all-above");
    t.write("c.sn", KSI);
    t.write("b.csv", "amplitude,mean,count\n90,0,3000\nend of the blocks\n");
    let args = cat(&["c.sn", "--table", "b.csv"], &KSI_ARGS);
    let r = run(&t, &args);
    assert!(r.code == 5 && !r.out.contains("D = 0\n") && r.out.contains("Life: cannot be determined"), "{}", r.out);
    let (_, j) = json(&t, &args);
    assert!(j["life_in_blocks"].is_null() && j["damage_is_a_floor"] == true, "{j}");
}

/// Below the lowest point without the word of the person, or a history that may be cut off: the count is a floor there too.
#[test]
fn a_life_is_printed_only_when_every_cycle_was_counted_or_left_out_by_the_choice_of_the_person() {
    let t = TempDir::new("life-below");
    t.write("b.csv", "amplitude,mean,count\n36,0,5\n20,0,1000\nend of the blocks\n");
    let args = cat(&["c.sn", "--table", "b.csv"], &KSI_ARGS);
    t.write("c.sn", &KSI.replace("below = no damage\n", ""));
    let r = run(&t, &args);
    assert!(r.code == 5 && !r.out.contains("Life = ") && r.out.contains("1000 cycles are below"), "{}", r.out);
    assert!(json(&t, &args).1["life_in_blocks"].is_null());
    // With "below = no damage" it is a result: D · 1 · 100 = 6.3e-4.
    t.write("c.sn", KSI);
    let (code, j) = json(&t, &args);
    assert_eq!(code, 0, "{j}");
    assert!((j["life_in_blocks"].as_f64().unwrap() * d_of_five() - 1.).abs() < 1e-9 && j["damage_is_a_floor"] == false, "{j}");
    let r = run(&t, &args);
    assert!(r.out.contains("Life = ") && !r.out.contains("at least"), "{}", r.out);
    // A history without its closing line.
    t.write("h.csv", "stress\n-36\n36\n-36\n36\n");
    let args = cat(&["c.sn", "h.csv"], &KSI_ARGS);
    let r = run(&t, &args);
    assert!(r.code == 5 && !r.out.contains("Life = "), "{}", r.out);
    assert!(json(&t, &args).1["life_in_blocks"].is_null());
}

/// 1e9 cycles of 36 ksi are D = 1265, too much already. The five above the curve can only add to it, so the life is a most.
#[test]
fn a_fail_with_cycles_left_out_stays_a_fail_and_gives_the_most_that_the_life_can_be() {
    let t = TempDir::new("life-fail-above");
    t.write("c.sn", KSI);
    t.write("b.csv", "amplitude,mean,count\n36,0,1000000000\n90,0,5\nend of the blocks\n");
    let args = cat(&["c.sn", "--table", "b.csv"], &KSI_ARGS);
    let (code, j) = json(&t, &args);
    assert!(code == 3 && j["result"] == "fail" && j["life_in_blocks"].is_null(), "{j}");
    assert!((j["life_in_blocks_at_most"].as_f64().unwrap() * d_of_five() * 2e8 - 1.).abs() < 1e-9, "{j}");
    let r = run(&t, &args);
    assert!(r.out.contains("FAIL, margin -") && r.out.contains("Life: at most ") && !r.out.contains("Life = "), "{}", r.out);
}

/// The margin of a floor is the most that it can be, and the line of the FAIL says so. The numbers are those of the test above.
#[test]
fn a_fail_with_cycles_left_out_calls_its_margin_the_most() {
    let t = TempDir::new("life-fail-most");
    t.write("c.sn", KSI);
    t.write("b.csv", "amplitude,mean,count\n36,0,1000000000\n90,0,5\nend of the blocks\n");
    let r = run(&t, &cat(&["c.sn", "--table", "b.csv"], &KSI_ARGS));
    let fail = r.out.lines().find(|l| l.starts_with("FAIL")).unwrap_or_else(|| panic!("{}", r.out));
    assert!(fail.contains("margin at most") && fail.contains("already too much"), "{fail}");
    // With every cycle counted it is the margin.
    t.write("b.csv", "amplitude,mean,count\n36,0,1000000000\nend of the blocks\n");
    let r = run(&t, &cat(&["c.sn", "--table", "b.csv"], &KSI_ARGS));
    assert!(r.code == 3 && r.out.contains("FAIL, margin -") && !r.out.contains("at most:"), "{}", r.out);
}

/// The file of a logger without its closing line. All of its five cycles were counted, and one that is missing can only shorten the life: at most
/// 1 / D = 158 051 blocks. That is said, and it is no result.
#[test]
fn a_history_that_may_be_cut_gives_the_most_that_the_life_can_be() {
    let t = TempDir::new("life-open-end");
    t.write("c.sn", KSI);
    t.write("h.csv", &format!("stress\n{}", "-36\n36\n".repeat(5)));
    let args = cat(&["c.sn", "h.csv"], &KSI_ARGS);
    let (code, j) = json(&t, &args);
    assert!(code == 5 && j["life_in_blocks"].is_null() && j["margin"].is_null(), "{j}");
    assert!((j["life_in_blocks_at_most"].as_f64().unwrap() * d_of_five() - 1.).abs() < 1e-9 && !j["margin_at_most"].is_null(), "{j}");
    let r = run(&t, &args);
    assert!(r.code == 5 && r.out.contains("Life: at most ") && !r.out.contains("Life = ") && !r.out.contains("PASS"), "{}", r.out);
    // With a cycle above the curve that was left out, 1 / D is the life of another part, and no bound that helps.
    t.write("h.csv", &format!("stress\n{}{}", "-36\n36\n".repeat(5), "-90\n90\n".repeat(3)));
    let (code, j) = json(&t, &args);
    assert!(code == 5 && j["life_in_blocks_at_most"].is_null(), "{j}");
}
