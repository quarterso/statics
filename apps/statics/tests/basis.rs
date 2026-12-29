//! Row 175: `statics basis COUPONS.csv`, B-basis and A-basis values from coupon tests. Worked a second way by a small Python script that has no
//! numpy and no scipy: the noncentral t distribution function as the integral of Phi(t s - delta) over the chi density (20 000 panels, `math.erfc`
//! for Phi, `math.lgamma`), its quantile by bisection, the Student quantile by integrating the density, the F tail by integrating its density.
//!   Well-known tolerance factors (95 percent confidence): n = 10: kB 2.3546401 (table 2.355), kA 3.9811178 (3.981); n = 30: kB 1.7773288 (1.777),
//!   kA 3.0639011 (3.064); n = 3: kB 6.1552811, kA 10.5527301; n = 5: kB 3.4066333, kA 5.7410845; n = 20: kB 1.9259910, kA 3.2951569.
//!   Normal data, 20 coupons in 4 batches of 5 (the normal quantiles at (i - 0.5) / 20 times 20, plus 500, to 0.1): mean 500.0, s 19.8856732;
//!   B = 500 - 1.9259910 · 19.8856732 = 461.7003729, A = 500 - 3.2951569 · 19.8856732 = 434.4735859. Anderson-Darling A*² 0.0462117, largest
//!   normed residual 1.9712684 against the critical 2.7082456 (n = 20; n = 10: 2.2900, n = 30: 2.9085, as in the usual tables). Batch means
//!   493.4, 498.0, 502.0, 506.6: F = 0.3604177, p = 0.7823926.
//!   Skewed data (400 - 50 ln(1 - (i - 0.5)/20), 20 coupons): A*² = 0.9535202, above 0.752: not normal.
//!   One coupon moved to 589.5 (4.5 s above the mean): largest normed residual 3.2205664, above 2.7082456; A*² 0.6349 stays under 0.752.
//!   Batches shifted by -60, 0, +30, +70 with the scatter cut to a fifth: F = 891.6, p = 5.2e-18.

use std::process::Command;

mod common;
use common::TempDir;

const ROWS: [(&str, f64); 20] = [
    ("B4", 493.6), ("B3", 477.0), ("B4", 515.1), ("B3", 501.3), ("B1", 460.8), ("B4", 539.2), ("B1", 484.9), ("B2", 509.1), ("B2", 498.7), ("B1", 518.7),
    ("B2", 471.2), ("B1", 506.4), ("B3", 490.9), ("B3", 528.8), ("B4", 481.3), ("B4", 503.8), ("B1", 496.2), ("B2", 523.0), ("B2", 488.0), ("B3", 512.0),
];
const SKEW: [f64; 20] = [423.5, 406.7, 474.6, 437.2, 401.3, 584.4, 412.7, 456.2, 432.2, 487.1, 403.9, 449.0, 419.7, 529.5, 409.6, 442.8, 427.7, 504.0, 416.1, 464.5];
const SHIFTED: [f64; 20] = [568.7, 525.4, 573.0, 530.3, 432.2, 577.8, 437.0, 501.8, 499.7, 443.7, 494.2, 441.3, 528.2, 535.8, 566.3, 570.8, 439.2, 504.6, 497.6, 532.4];

fn csv(head: &str, rows: &[(String, String)]) -> String {
    let mut s = format!("{head}\n");
    for (b, v) in rows {
        s += &format!("{b},{v}\n");
    }
    s + "end of the coupons\n"
}

fn rows_of(values: &[f64]) -> Vec<(String, String)> {
    ROWS.iter().zip(values).map(|(r, v)| (r.0.to_string(), format!("{v}"))).collect()
}

fn normal() -> String {
    csv("batch,strength (MPa)", &ROWS.iter().map(|r| (r.0.to_string(), format!("{}", r.1))).collect::<Vec<_>>())
}

fn run(t: &TempDir, text: &str, more: &[&str]) -> (i32, String, String) {
    let f = t.write("c.csv", text);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("basis").arg(&f).args(more).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn json(t: &TempDir, text: &str, more: &[&str]) -> (i32, serde_json::Value) {
    let mut a = more.to_vec();
    a.push("--json");
    let (c, out, err) = run(t, text, &a);
    (c, serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}")))
}

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol * b.abs().max(1e-300), "{a} is not {b}");
}

fn f(v: &serde_json::Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"))
}

fn why(j: &serde_json::Value) -> String {
    j["not_checked"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect::<Vec<_>>().join(" | ")
}

#[test]
fn the_tolerance_factors_match_the_well_known_tables() {
    let t = TempDir::new("basis-k");
    for (n, kb, ka, tb, ta) in [
        (10, 2.354_640_131_829_103_5, 3.981_117_845_273_143_1, 2.355, 3.981),
        (30, 1.777_328_797_833_498_4, 3.063_901_126_238_173, 1.777, 3.064),
        (3, 6.155_281_103_331_228_7, 10.552_730_123_707_098, 6.155, 10.553),
        (5, 3.406_633_262_800_972_3, 5.741_084_517_227_597_5, 3.407, 5.741),
        (20, 1.925_990_972_262_214, 3.295_156_936_170_872, 1.926, 3.295),
    ] {
        let rows: Vec<(String, String)> = (0..n).map(|i| (format!("B{}", i % 3 + 1), format!("{}", 100 + i))).collect();
        let (_, j) = json(&t, &csv("batch,x (MPa)", &rows), &["--min-coupons", "3", "--min-batches", "1"]);
        near(f(&j["k_b"]), kb, 1e-6);
        near(f(&j["k_a"]), ka, 1e-6);
        assert!((f(&j["k_b"]) - tb).abs() < 6e-4 && (f(&j["k_a"]) - ta).abs() < 6e-4, "table value n = {n}: {j}");
    }
}

#[test]
fn normal_data_gives_the_b_and_a_basis_and_every_test_by_hand() {
    let t = TempDir::new("basis-normal");
    let (c, j) = json(&t, &normal(), &[]);
    assert_eq!(c, 0, "{j}");
    assert_eq!(j["unit"], "MPa");
    near(f(&j["mean"]), 500., 1e-12);
    near(f(&j["sd"]), 19.885_673_234_768_8, 1e-10);
    near(f(&j["b_basis"]), 461.700_372_872_478_97, 1e-7);
    near(f(&j["a_basis"]), 434.473_585_910_024_1, 1e-7);
    near(f(&j["normality"]["anderson_darling_modified"]), 0.046_211_681_039_386_83, 1e-7);
    assert_eq!(j["normality"]["normal"], true);
    near(f(&j["outlier"]["max_normed_residual"]), 1.971_268_437_191_324_7, 1e-9);
    near(f(&j["outlier"]["critical"]), 2.708_245_644_512_767, 1e-4);
    assert_eq!(j["outlier"]["outlier"], false);
    near(f(&j["batch_anova"]["f"]), 0.360_417_708_664_880_8, 1e-9);
    near(f(&j["batch_anova"]["p"]), 0.782_392_633_062_178_2, 1e-6);
    let b: Vec<f64> = j["batches"].as_array().unwrap().iter().map(|x| f(&x["mean"])).collect();
    for (got, want) in b.iter().zip([493.4, 498.0, 502.0, 506.6]) {
        near(*got, want, 1e-12);
    }
    let (c, text, _) = run(&t, &normal(), &[]);
    assert!(c == 0 && text.contains("B-basis value 461.7 MPa, A-basis value 434.5 MPa") && text.contains("kB = 1.926, kA = 3.295") && text.contains("they belong together"), "{text}");
    // The critical value of the outlier test at other sizes, against the usual tables.
    for (n, want) in [(10, 2.29), (30, 2.9085)] {
        let rows: Vec<(String, String)> = (0..n).map(|i| (format!("B{}", i % 3 + 1), format!("{}", 100 + i))).collect();
        let (_, j) = json(&t, &csv("batch,x (MPa)", &rows), &["--min-coupons", "3", "--min-batches", "1"]);
        near(f(&j["outlier"]["critical"]), want, 3e-4);
    }
}

#[test]
fn a_required_value_is_held_exactly_and_just_past_it_fails() {
    let t = TempDir::new("basis-require");
    // The value that the program gave is the limit: it holds exactly, and a hair more does not.
    let (_, base) = json(&t, &normal(), &[]);
    let b = f(&base["b_basis"]);
    let (c, j) = json(&t, &normal(), &["--require-b", &format!("{b:.17e}"), "--require-a", "434.47"]);
    assert_eq!(c, 0, "{j}");
    assert!(f(&j["requirements"][0]["margin"]).abs() < 1e-12, "{j}");
    let (c, j) = json(&t, &normal(), &["--require-b", &format!("{:.17e}", b * (1. + 1e-9))]);
    assert_eq!(c, 3, "{j}");
    let (c, j) = json(&t, &normal(), &["--require-b", "461.71"]);
    assert_eq!(c, 3, "{j}");
    assert_eq!(j["requirements"][0]["result"], "FAIL");
    let (c, j) = json(&t, &normal(), &["--require-a", "434.48"]);
    assert_eq!(c, 3, "{j}");
    let (c, text, _) = run(&t, &normal(), &["--require-b", "461.71"]);
    assert!(c == 3 && text.contains("B-basis against the required 461.71 MPa: FAIL, margin -"), "{text}");
}

#[test]
fn too_few_coupons_or_batches_make_the_basis_not_checked() {
    let t = TempDir::new("basis-few");
    let twelve: Vec<(String, String)> = ROWS.iter().take(12).map(|r| (r.0.to_string(), format!("{}", r.1))).collect();
    let (c, j) = json(&t, &csv("batch,strength (MPa)", &twelve), &["--require-b", "400"]);
    assert_eq!(c, 5, "{j}");
    assert!(why(&j).contains("there are 12 coupons and 18 are asked for"), "{j}");
    assert!(j["b_basis"].is_null() && j["a_basis"].is_null(), "{j}");
    assert_eq!(j["requirements"][0]["result"], "Not checked");
    let (c, j) = json(&t, &csv("batch,strength (MPa)", &twelve), &["--min-coupons", "12"]);
    assert!(!why(&j).contains("too few"), "{j} (exit {c})");
    let two = normal().replace("B3", "B1").replace("B4", "B2");
    let (c, j) = json(&t, &two, &[]);
    assert_eq!(c, 5, "{j}");
    assert!(why(&j).contains("2 batches and 3 are asked for"), "{j}");
    let (c, j) = json(&t, &two, &["--min-batches", "2"]);
    assert!(!why(&j).contains("batches and"), "{j} (exit {c})");
    // "b1" is batch B1 and no third one.
    let (c, j) = json(&t, &two.replacen("B1", "b1", 2), &[]);
    assert_eq!(c, 5, "{j}");
    assert!(why(&j).contains("2 batches and 3 are asked for"), "{j}");
    // Every value the same: no scatter to speak of.
    let same: Vec<(String, String)> = (0..20).map(|i| (format!("B{}", i % 4 + 1), "100".to_string())).collect();
    let (c, j) = json(&t, &csv("batch,strength (MPa)", &same), &[]);
    assert_eq!(c, 5, "{j}");
    assert!(why(&j).contains("standard deviation is 0"), "{j}");
}

#[test]
fn data_that_is_not_normal_has_an_outlier_or_batches_that_differ_is_not_checked() {
    let t = TempDir::new("basis-fail");
    let (c, j) = json(&t, &csv("batch,strength (MPa)", &rows_of(&SKEW)), &[]);
    assert_eq!(c, 5, "{j}");
    near(f(&j["normality"]["anderson_darling_modified"]), 0.953_520_239_554_441_2, 1e-7);
    assert_eq!(j["normality"]["normal"], false);
    assert!(why(&j).contains("the values are not normal"), "{j}");
    assert!(j["b_basis"].is_null(), "{j}");
    // One coupon moved up: the outlier is named by its line and is not dropped.
    let mut moved = ROWS.iter().map(|r| r.1).collect::<Vec<_>>();
    moved[5] = 589.5;
    let (c, j) = json(&t, &csv("batch,strength (MPa)", &rows_of(&moved)), &[]);
    assert_eq!(c, 5, "{j}");
    near(f(&j["outlier"]["max_normed_residual"]), 3.220_566_418_845_967, 1e-6);
    assert_eq!(j["outlier"]["line"], 7);
    assert_eq!(j["normality"]["normal"], true);
    assert!(why(&j).contains("line 7 is an outlier") && why(&j).contains("not removed"), "{j}");
    // Batches of different means do not pool.
    let (c, j) = json(&t, &csv("batch,strength (MPa)", &rows_of(&SHIFTED)), &[]);
    assert_eq!(c, 5, "{j}");
    assert!(f(&j["batch_anova"]["p"]) < 1e-12 && f(&j["batch_anova"]["f"]) > 800., "{j}");
    assert!(why(&j).contains("the batches differ"), "{j}");
    let (_, text, _) = run(&t, &csv("batch,strength (MPa)", &rows_of(&SHIFTED)), &[]);
    assert!(text.contains("Batches (analysis of variance): F = 891.6") && text.contains("they differ") && text.contains("B-basis and A-basis values: Not checked"), "{text}");
}

#[test]
fn bad_input_is_refused_with_its_line_and_never_dropped() {
    let t = TempDir::new("basis-bad");
    let good = normal();
    assert_eq!(run(&t, &good, &[]).0, 0);
    let cases: Vec<(String, Vec<&str>, &str)> = vec![
        (String::new(), vec![], "empty"),
        (good.replace("end of the coupons\n", ""), vec![], "may be cut"),
        (good.replace("batch,strength (MPa)", "batch,strength"), vec![], "unit of the values is missing"),
        (good.replace("batch,strength (MPa)", "batch,strength"), vec!["--unit", "furlong"], "not a unit"),
        (good.clone(), vec!["--unit", "MPa"], "Which one counts"),
        (good.replace("batch,strength (MPa)", "batch,strength (mm/s)"), vec![], "does not go with its column"),
        (good.replace("batch,strength (MPa)", "batch,strength (MPa),colour"), vec![], "\"colour\" is not known"),
        (good.replace("batch,strength (MPa)", "strength (MPa)"), vec![], "cells where the heading has"),
        (good.replace("batch,strength (MPa)", "lot,lot"), vec![], "there twice"),
        (good.replace("batch,strength (MPa)", "batch,speed (MPa)"), vec![], "not known"),
        (good.replace("batch,", "bunch,"), vec![], "not known"),
        (good.replacen("B4,493.6", ",493.6", 1), vec![], "batch is blank"),
        (good.replacen("B4,493.6", "B4,", 1), vec![], "value is blank"),
        (good.replacen("493.6", "-493.6", 1), vec![], "not more than 0"),
        (good.replacen("493.6", "0", 1), vec![], "not more than 0"),
        (good.replacen("493.6", "nan", 1), vec![], "line 2"),
        (good.replacen("493.6", "abc", 1), vec![], "line 2"),
        (good.replacen("493.6", "493.6 MPa", 1), vec![], "not in the cell"),
        (good.replacen("493.6", "\"493,6\"", 1), vec![], "comma"),
        ("batch,strength (MPa)\nend of the coupons\n".to_string(), vec![], "no coupon"),
        (good.clone(), vec!["--min-coupons", "2"], "3 or more"),
        (good.clone(), vec!["--min-batches", "0"], "whole number from 1"),
        (good.clone(), vec!["--min-batches", "2.5"], "whole number from 1"),
        (good.clone(), vec!["--require-b", "-5"], "more than 0"),
        (good.clone(), vec!["--require-a", "lots"], "not a number"),
        (good.clone(), vec!["--min-coupons"], "needs a value"),
        (good.clone(), vec!["--min-coupons", "5", "--min-coupons", "6"], "twice"),
        (good.clone(), vec!["--speed", "1"], "not known"),
    ];
    for (text, more, why) in cases {
        let (c, out, err) = run(&t, &text, &more);
        assert!(c == 2 && out.is_empty() && err.starts_with("refused:") && err.contains(why), "{why}: exit {c}, {err}");
    }
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(["basis", "/nonexistent/x.csv"]).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(["basis"]).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    // A unit given with --unit instead of the heading.
    let f = t.write("u.csv", &good.replace("batch,strength (MPa)", "batch,strength"));
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("basis").arg(&f).args(["--unit", "MPa", "--json"]).output().unwrap();
    assert_eq!(o.status.code(), Some(0));
}
