//! Row 187: rainflow counting of a load or strain history from a CSV: `statics rainflow HISTORY.csv`.
//! The rule is the three-point rule of ASTM E1049 (not opened; Wikipedia's page on the rainflow algorithm was opened for how
//! the residue is counted: half cycles). The counts are worked by hand below.
//!
//! History -2, 1, -3, 5, -1, 3, -4, 4, -2: every point is a peak or a valley. Stack by stack:
//!   [-2 1 -3]  X = 4 >= Y = 3, Y holds the start: half cycle of range 3 (mean -0.5), drop -2.     [1 -3]
//!   [1 -3 5]   X = 8 >= Y = 4, Y holds the start: half cycle of range 4 (mean -1), drop 1.         [-3 5]
//!   [-3 5 -1]  X = 6 < Y = 8.   [-3 5 -1 3]  X = 4 < Y = 6.
//!   [.. -1 3 -4]  X = 7 >= Y = 4, Y is inside: a full cycle of range 4 (mean 1), drop -1 and 3.   [-3 5 -4]
//!   [-3 5 -4]  X = 9 >= Y = 8, Y holds the start: half cycle of range 8 (mean 1), drop -3.        [5 -4]
//!   [5 -4 4]   X = 8 < Y = 9.   [5 -4 4 -2]  X = 6 < Y = 8.
//!   Residue 5, -4, 4, -2: ranges 9, 8, 6. As half cycles: 0.5 each.
//! Ranges: 3 -> 0.5, 4 -> 1.5, 6 -> 0.5, 8 -> 1.0, 9 -> 0.5; in all 4.0 (eight rises and falls make four cycles).
//! With the residue as full cycles: 3 -> 0.5, 4 -> 1.5, 6 -> 1, 8 -> 1.5, 9 -> 1; in all 5.5.

use std::process::Command;

mod common;
use common::TempDir;

const HISTORY: &str = "load\n-2\n1\n-3\n5\n-1\n3\n-4\n4\n-2\nend of the history\n";

fn run(t: &TempDir, text: &str, more: &[&str]) -> (Option<i32>, String, String) {
    let f = t.write("h.csv", text);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("rainflow").arg(&f).args(more).output().unwrap();
    (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn json(t: &TempDir, text: &str, more: &[&str]) -> serde_json::Value {
    let (_, out, err) = run(t, text, &[&["--json"], more].concat());
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}"))
}

fn by_range(j: &serde_json::Value, range: f64) -> f64 {
    j["cycles"].as_array().unwrap().iter().filter(|c| c["range"].as_f64().unwrap() == range).map(|c| c["count"].as_f64().unwrap()).sum()
}

#[test]
fn the_worked_history_gives_the_counts_by_hand_with_the_residue_as_half_cycles() {
    let t = TempDir::new("rf-half");
    let j = json(&t, HISTORY, &[]);
    for (r, n) in [(3., 0.5), (4., 1.5), (6., 0.5), (8., 1.), (9., 0.5)] { assert_eq!(by_range(&j, r), n, "range {r}: {j}") }
    assert_eq!(j["cycles_total"], 4.0);
    assert_eq!(j["points"], 9);
    assert_eq!(j["largest_range"], 9.0);
    assert_eq!(j["residue"], "half");
    assert!(j["residue_treatment"].as_str().unwrap().contains("half cycles"));
    // The full cycle of range 4 has the mean 1, and the half cycle of the same range the mean -1.
    let c = j["cycles"].as_array().unwrap();
    assert!(c.iter().any(|x| x["range"] == 4.0 && x["mean"] == 1.0 && x["count"] == 1.0));
    assert!(c.iter().any(|x| x["range"] == 4.0 && x["mean"] == -1.0 && x["count"] == 0.5));
    let (code, text, _) = run(&t, HISTORY, &[]);
    assert!(code == Some(0) && text.contains("Residue counted as half cycles") && text.contains("4 cycles in all"), "{text}");
}

#[test]
fn the_residue_as_full_cycles_is_named_and_counts_one_each() {
    let t = TempDir::new("rf-full");
    let j = json(&t, HISTORY, &["--residue", "full"]);
    for (r, n) in [(3., 0.5), (4., 1.5), (6., 1.), (8., 1.5), (9., 1.)] { assert_eq!(by_range(&j, r), n, "range {r}") }
    assert_eq!(j["cycles_total"], 5.5);
    assert!(j["residue_treatment"].as_str().unwrap().contains("full cycles"));
    let (_, text, _) = run(&t, HISTORY, &["--residue", "full"]);
    assert!(text.contains("Residue counted as full cycles"), "{text}");
    assert_eq!(run(&t, HISTORY, &["--residue", "most"]).0, Some(2));
    assert_eq!(run(&t, HISTORY, &["--residue"]).0, Some(2));
}

#[test]
fn plateaus_repeats_and_one_value() {
    let t = TempDir::new("rf-small");
    // 0, 5, 5, 0: the two fives are one peak. [0 5 0]: X = 5 >= Y = 5, holds the start: half of range 5; residue 5 -> 0: half. One cycle.
    let j = json(&t, "0\n5\n5\n0\nend of the history\n", &[]);
    assert_eq!((by_range(&j, 5.), j["cycles_total"].as_f64().unwrap(), j["reversals"].as_u64().unwrap()), (1., 1., 3));
    // 0, 10, 0, 10, 0: three halves and one residue half: two cycles of 10, four rises and falls.
    let j = json(&t, "0\n10\n0\n10\n0\nend of the history\n", &[]);
    assert_eq!((by_range(&j, 10.), j["cycles_total"].as_f64().unwrap()), (2., 2.));
    // Only rising: one half cycle, and it is said as such.
    let j = json(&t, "0\n1\n2\n3\nend of the history\n", &[]);
    assert_eq!((by_range(&j, 3.), j["cycles_total"].as_f64().unwrap()), (0.5, 0.5));
    // One value and a constant history have no cycle: not checked, exit 5, never "0 cycles, fine".
    for h in ["5\nend of the history\n", "3\n3\n3\nend of the history\n"] {
        let (code, text, _) = run(&t, h, &[]);
        assert!(code == Some(5) && text.contains("Not checked") && text.contains("no cycle to count"), "{code:?} {text}");
    }
}

#[test]
fn a_blank_or_a_nan_is_said_with_its_line_and_nothing_is_skipped() {
    let t = TempDir::new("rf-gap");
    for (what, h, says) in [
        ("blank line", "load\n1\n\n3\nend of the history\n", "line 3: the value is blank"),
        ("blank cell", "time,load\n0,1\n1,\n2,3\nend of the history\n", "line 3: the value is blank"),
        ("nan", "load\n1\nNaN\n3\nend of the history\n", "line 3: \"NaN\" is not a number"),
        ("inf", "1\ninf\n3\nend of the history\n", "line 2: \"inf\" is not a number"),
        ("word", "1\nabc\n3\nend of the history\n", "line 2: \"abc\" is not a number"),
    ] {
        let (code, out, err) = run(&t, h, &[]);
        assert!(code == Some(2) && out.is_empty() && err.contains(says) && err.contains("Nothing was skipped"), "{what}: {code:?} {err}");
    }
    // Many: the count is told and the first five are named.
    let many = format!("load\n{}end of the history\n", "\n".repeat(7).replace('\n', "1\n\n"));
    let (_, _, err) = run(&t, &many, &[]);
    assert!(err.contains("7 values") && err.contains("and more"), "{err}");
}

/// Twenty samples a second without those from 5 to 7 s: the count of what is left is shown, and it is no whole count.
#[test]
fn a_history_with_samples_missing_in_its_time_is_not_checked() {
    let t = TempDir::new("rf-hole");
    let rows = |hole: bool| (0..400).filter(|i| !hole || !(101..140).contains(i)).fold("time (s),load\n".to_string(), |a, i| a + &format!("{:.2},{}\n", f64::from(i) * 0.05, i % 4)) + "end of the history\n";
    assert_eq!(run(&t, &rows(false), &[]).0, Some(0));
    let (code, out, _) = run(&t, &rows(true), &[]);
    assert!(code == Some(5) && out.contains("Not checked: There is no sample from 5 to 7") && out.contains("cycles in all"), "{code:?} {out}");
    // A few corners at uneven times are no recording.
    assert_eq!(run(&t, "time,load\n0,0\n2,5\n2.5,1\n3,8\n10,0\nend of the history\n", &[]).0, Some(0));
}

#[test]
fn columns_headers_and_the_end_line() {
    let t = TempDir::new("rf-cols");
    let two = "time,load\n0,1\n1,5\n2,0\nend of the history\n";
    let j = json(&t, two, &[]);
    assert_eq!((j["points"].as_u64().unwrap(), j["largest_range"].as_f64().unwrap()), (3, 5.));
    // Two columns and no name that is known: say which, never the first by chance.
    let (code, _, err) = run(&t, "a,b\n1,2\n3,4\nend of the history\n", &[]);
    assert!(code == Some(2) && err.contains("--column"), "{err}");
    let j = json(&t, "a;b\n1;2\n3;9\nend of the history\n", &["--column", "b"]);
    assert_eq!(j["largest_range"], 7.0);
    let j = json(&t, "a\tb\n1\t2\n3\t9\nend of the history\n", &["--column", "1"]);
    assert_eq!(j["largest_range"], 2.0);
    assert_eq!(run(&t, "a,b\n1,2\nend of the history\n", &["--column", "c"]).0, Some(2));
    assert_eq!(run(&t, "a,b\n1,2\nend of the history\n", &["--column", "3"]).0, Some(2));
    // Empty and header only are refused, with the closing line and without it.
    for h in ["load\n", "load", "", "load\nend of the history\n", "\n\n"] {
        let (code, out, err) = run(&t, h, &[]);
        assert!(code == Some(2) && out.is_empty() && err.starts_with("refused: "), "{h:?}: {err}");
    }
    assert_eq!(run(&t, "1\n2\nend of the history\n", &["--bad"]).0, Some(2));
}

#[test]
fn a_cut_history_is_never_counted_as_a_whole_one() {
    let t = TempDir::new("rf-every-cut");
    for cut in 0..HISTORY.len() {
        let r = statics::rainflow::parse(&HISTORY[..cut], None);
        assert_eq!(r.is_ok(), cut >= HISTORY.len() - 1, "cut at {cut}: {:?}", r.err());
        // The command counts what is there, and ends with 5 or refuses.
        let (code, out, err) = run(&t, &HISTORY[..cut], &[]);
        assert_eq!(code == Some(0), cut >= HISTORY.len() - 1, "cut at {cut}: {out}{err}");
        assert!(matches!(code, Some(0 | 2 | 5)), "cut at {cut}: {code:?} {out}{err}");
    }
}

/// The CSV of a logger: nine values, four cycles, and no closing line.
#[test]
fn a_history_without_its_closing_line_is_counted_and_not_checked() {
    let t = TempDir::new("rf-open");
    let plain = HISTORY.trim_end_matches("end of the history\n");
    let (code, out, err) = run(&t, plain, &[]);
    assert!(code == Some(5) && err.is_empty() && out.contains("4 cycles in all") && out.contains("The first line, \"load\", was read as the heading"), "{code:?} {out}{err}");
    assert!(out.contains("Not checked: The history has no closing line, so it cannot be determined whether the file was cut off. If the file is whole, add the line \"end of the history\" at its end, or use --whole."), "{out}");
    let (code, out, _) = run(&t, plain, &["--whole"]);
    assert!(code == Some(0) && out.contains("4 cycles in all") && out.contains("stated to be whole with --whole"), "{code:?} {out}");
    let j = json(&t, plain, &["--whole"]);
    assert_eq!((&j["stated_whole"], &j["exit"], &j["not_checked"]), (&serde_json::json!(true), &serde_json::json!(0), &serde_json::Value::Null));
    // "end of history" is a closing line with a slip, and no bad number.
    let (code, _, err) = run(&t, &format!("{plain}end of history\n"), &[]);
    assert!(code == Some(2) && err.contains("line 11: write the closing line as \"end of the history\""), "{err}");
    let (code, out, _) = run(&t, "", &["--help"]);
    assert!(code == Some(0) && out.starts_with("usage: statics rainflow") && out.contains("\nend of the history\n") && out.contains("--whole"), "{out}");
}

#[test]
fn a_long_history_is_counted_and_huge_values_are_numbers() {
    let t = TempDir::new("rf-long");
    // 10 000 turns of 0, 10: 20 000 points, 19 998 rises and falls after the first: 10 000 - 1 full cycles of 10 and the rest half.
    let h = format!("load\n{}end of the history\n", "0\n10\n".repeat(10_000));
    let j = json(&t, &h, &[]);
    // 20 000 points make 19 999 intervals, so 9 999.5 cycles.
    assert_eq!((j["cycles_total"].as_f64().unwrap(), j["points"].as_u64().unwrap()), (9999.5, 20_000));
    let j = json(&t, "-1e300\n1e300\n-1e300\nend of the history\n", &[]);
    assert!(j["largest_range"].as_f64().unwrap().is_infinite() || j["largest_range"].is_null() || j["largest_range"].as_f64().unwrap() >= 2e300);
}

#[test]
fn a_bad_first_value_and_a_decimal_comma_are_not_swallowed() {
    let t = TempDir::new("rf-first");
    for (what, h, more, says) in [
        ("a first value with a slip", "12O\n1\n3\nend of the history\n", &[][..], "line 1: \"12O\" is not a number"),
        ("a dash for a value", "-\n1\n3\nend of the history\n", &[], "line 1: \"-\" is not a number"),
        ("a decimal comma", "time,load\n0,1,5\n1,2,5\nend of the history\n", &[], "line 2: 3 cells where the first line has 2"),
        ("a bad cell beside a number", "0,abc\n1,5\n2,3\nend of the history\n", &["--column", "2"], "line 1: \"abc\" is not a number"),
        ("too large", "-1e308\n1.7e308\n0\nend of the history\n", &[], "too large"),
    ] {
        let (code, out, err) = run(&t, h, more);
        assert!(code == Some(2) && out.is_empty() && err.contains(says), "{what}: {code:?} {out}{err}");
    }
    // What was read as a heading is said.
    assert!(run(&t, HISTORY, &[]).1.contains("The first line, \"load\", was read as the heading"));
    assert!(!run(&t, "0\n5\n0\nend of the history\n", &[]).1.contains("heading"));
}

/// Swells of 100 samples round 80, twelve times six of them with these amplitudes, and a gauge that ends at 120. The sine of the swells of 60 is over 40 / 60 from sample
/// 11.6 to 38.4, so the first cut one, which begins at sample 500, is flat from sample 512 on, in line 514 behind the heading. The largest range that is left is 120 to 20.
#[test]
fn a_record_that_is_cut_at_the_end_of_its_range_is_counted_and_not_checked() {
    let t = TempDir::new("rf-cut");
    let rows = |top: f64| -> String { (0..7200).map(|i| format!("{:.1}\n", (80. + [20., 25., 30., 35., 38., 60.][i / 100 % 6] * (i as f64 % 100. / 100. * std::f64::consts::TAU).sin()).min(top))).collect() };
    let j = json(&t, &format!("load\n{}end of the history\n", rows(120.)), &[]);
    assert_eq!((&j["exit"], &j["largest_range"]), (&serde_json::json!(5), &serde_json::json!(100.0)), "{}", j["not_checked"]);
    assert!(j["not_checked"].as_str().unwrap().starts_with("The highest value, 120, is held flat 12 times, the first time from line 514 on."), "{}", j["not_checked"]);
    let (code, out, _) = run(&t, &format!("load\n{}end of the history\n", rows(120.)), &[]);
    assert!(code == Some(5) && out.contains("largest range 100") && out.contains("Not checked: The highest value"), "{out}");
    // The whole record goes from 20 to 140.
    let j = json(&t, &format!("load\n{}end of the history\n", rows(200.)), &[]);
    assert_eq!((&j["exit"], &j["largest_range"], &j["not_checked"]), (&serde_json::json!(0), &serde_json::json!(120.0), &serde_json::Value::Null));
}
