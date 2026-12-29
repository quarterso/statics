//! Row 164: `statics lug FILE.lug`, a lug under an axial and a transverse load, and the pin. Worked a second way by a small Python script:
//!   Lug: W 40 mm, D 10 mm, e 20 mm, t 6 mm, Ftu 300 MPa, Fbru 500 MPa, Fsu 180 MPa, Kt 0.9, Ksh 0.8, Ktr 0.5.
//!   Net tension 0.9 · 300 · 30 · 6 = 48 600 N. Bearing 500 · 10 · 6 = 30 000 N. Shear-out 0.8 · 2 · 180 · 6 · (20 - 5) = 25 920 N, the smallest.
//!   Transverse 0.5 · 300 · 10 · 6 = 9 000 N.
//!   Loads 10 kN axial, 2 kN transverse, FS 1.5, fitting factor 1.15: factor 1.725, design 17 250 N and 3 450 N.
//!     Ra = 17250 / 25920 = 0.665509, Rtr = 3450 / 9000 = 0.383333, Ra^1.6 + Rtr^1.6 = 0.736887, margin = 0.736887^(-0.625) - 1 = +0.210248.
//!   Axial alone (2 kN taken off): Ra^1.6 only, margin = 25920 / 17250 - 1 = +0.502609; net tension +1.817391, bearing +0.739130.
//!   Transverse alone, FS 1, fitting factor 1: 9000 / 2000 - 1 = +3.5.
//!   Axial 25.92 kN alone, factors 1: Ra = 1, margin 0 and PASS; 25.93 kN fails.
//!   Pin, 10 mm, resultant sqrt(17250² + 3450²) = 17 591.617 N: two planes tau = 111.99171 MPa (margin against 600 MPa +4.357539, one plane
//!     223.98343 MPa, +1.678770); bending with an arm of 5 mm: 895.93371 MPa against 1000 MPa, +0.116154; with 8 mm: 1433.49394 MPa, -0.302404.
//!   Pin of 8 mm: bearing 500 · 8 · 6 = 24 000 N takes over from shear-out.
//!   The simple conservative set (0.6, 0.6, 0.4): net tension 32 400, shear-out 19 440, transverse 7 200 N.

use std::process::Command;

mod common;
use common::TempDir;

fn lug(extra: &str, loads: &str) -> String {
    format!("Statics lug 1\ntitle = invented lug\nwidth = 40 mm\nhole diameter = 10 mm\nedge distance = 20 mm\nthickness = 6 mm\ntensile strength = 300 MPa\nbearing strength = 500 MPa\nshear strength = 180 MPa\nefficiency net tension = 0.9\nefficiency shear-out = 0.8\nefficiency transverse = 0.5\n{loads}{extra}end of the lug\n")
}

const LOADS: &str = "axial load = 10 kN\ntransverse load = 2 kN\nfactor of safety = 1.5\nfitting factor = 1.15\n";

fn pin(arm: &str, planes: &str, d: &str) -> String {
    format!("pin diameter = {d}\npin shear strength = 600 MPa\npin shear planes = {planes}\npin bending strength = 1000 MPa\npin moment arm = {arm}\n")
}

fn run(t: &TempDir, text: &str, more: &[&str]) -> (i32, String, String) {
    let f = t.write("l.lug", text);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("lug").arg(&f).args(more).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn json(t: &TempDir, text: &str) -> (i32, serde_json::Value) {
    let (c, out, err) = run(t, text, &["--json"]);
    (c, serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}")))
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1e-300), "{a} is not {b}");
}

fn f(v: &serde_json::Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"))
}

#[test]
fn axial_and_transverse_load_are_combined_with_the_exponent_1_6() {
    let t = TempDir::new("lug-comb");
    let (c, j) = json(&t, &lug("", LOADS));
    assert_eq!(c, 0, "{j}");
    near(f(&j["design_axial_n"]), 17_250.);
    near(f(&j["design_transverse_n"]), 3_450.);
    near(f(&j["modes"][0]["capacity_n"]), 48_600.);
    near(f(&j["modes"][1]["capacity_n"]), 30_000.);
    near(f(&j["modes"][2]["capacity_n"]), 25_920.);
    assert_eq!(j["critical_mode"], "shear-out");
    near(f(&j["transverse_capacity_n"]), 9_000.);
    near(f(&j["ra"]), 0.665_509_259_259_259_3);
    near(f(&j["rtr"]), 0.383_333_333_333_333_3);
    near(f(&j["interaction"]), 0.736_887_225_283_864_3);
    near(f(&j["margin"]), 0.210_247_955_716_897_47);
    let (c, text, _) = run(&t, &lug("", LOADS), &[]);
    assert!(c == 0 && text.contains("PASS, margin of the lug 0.2102") && text.contains("Axial capacity 25.92 kN (by shear-out)"), "{text}");
}

#[test]
fn one_load_alone_reduces_to_capacity_over_load_less_one() {
    let t = TempDir::new("lug-alone");
    let (_, j) = json(&t, &lug("", &LOADS.replace("transverse load = 2 kN", "transverse load = 0 kN")));
    near(f(&j["margin"]), 0.502_608_695_652_173_9);
    near(f(&j["modes"][0]["margin_axial_only"]), 1.817_391_304_347_826);
    near(f(&j["modes"][1]["margin_axial_only"]), 0.739_130_434_782_608_7);
    near(f(&j["modes"][2]["margin_axial_only"]), 0.502_608_695_652_173_9);
    let (_, j) = json(&t, &lug("", "axial load = 0 kN\ntransverse load = 2 kN\nfactor of safety = 1\nfitting factor = 1\n"));
    near(f(&j["margin"]), 3.5);
    assert!(j["modes"][0]["margin_axial_only"].is_null(), "{j}");
}

#[test]
fn exactly_at_the_capacity_passes_and_just_past_it_fails() {
    let t = TempDir::new("lug-edge");
    let at = |kn: &str| json(&t, &lug("", &format!("axial load = {kn} kN\ntransverse load = 0 kN\nfactor of safety = 1\nfitting factor = 1\n")));
    let (c, j) = at("25.92");
    assert_eq!(c, 0, "{j}");
    assert!(f(&j["margin"]).abs() < 1e-9, "{j}");
    let (c, j) = at("25.93");
    assert_eq!(c, 3, "{j}");
    assert!(f(&j["margin"]) < 0.);
    // Transverse at 9 kN is the same: 1 at the limit.
    let (c, _) = json(&t, &lug("", "axial load = 0 kN\ntransverse load = 9 kN\nfactor of safety = 1\nfitting factor = 1\n"));
    assert_eq!(c, 0);
    let (c, _) = json(&t, &lug("", "axial load = 0 kN\ntransverse load = 9.001 kN\nfactor of safety = 1\nfitting factor = 1\n"));
    assert_eq!(c, 3);
}

#[test]
fn the_pin_is_held_in_shear_and_bending_and_a_failed_pin_fails_the_lug() {
    let t = TempDir::new("lug-pin");
    let (c, j) = json(&t, &lug(&pin("5 mm", "2", "10 mm"), LOADS));
    assert_eq!(c, 0, "{j}");
    near(f(&j["pin"]["resultant_n"]), 17_591.617_321_895_108);
    near(f(&j["pin"]["shear_stress_pa"]), 111_991_714.150_424_63);
    near(f(&j["pin"]["shear_margin"]), 4.357_539_212_178_628);
    near(f(&j["pin"]["bending_stress_pa"]), 895_933_713.203_397);
    near(f(&j["pin"]["bending_margin"]), 0.116_154_002_537_214_08);
    let (c, j) = json(&t, &lug(&pin("8 mm", "2", "10 mm"), LOADS));
    assert_eq!(c, 3, "{j}");
    near(f(&j["pin"]["bending_margin"]), -0.302_403_748_414_214_2);
    assert!(f(&j["margin"]) > 0., "the lug itself holds: {j}");
    let (c, text, _) = run(&t, &lug(&pin("8 mm", "2", "10 mm"), LOADS), &[]);
    assert!(c == 3 && text.contains("FAIL, margin of the lug 0.2102, of the pin 4.358 in shear and -0.3024 in bending"), "{text}");
    let (_, j) = json(&t, &lug(&pin("5 mm", "1", "10 mm"), LOADS));
    near(f(&j["pin"]["shear_stress_pa"]), 223_983_428.300_849_26);
    near(f(&j["pin"]["shear_margin"]), 1.678_769_606_089_313_8);
    // A smaller pin has less bearing area: 24 kN takes over from the shear-out 25.92 kN.
    let (_, j) = json(&t, &lug(&pin("5 mm", "2", "8 mm"), LOADS));
    near(f(&j["axial_capacity_n"]), 24_000.);
    assert_eq!(j["critical_mode"], "bearing");
}

#[test]
fn the_simple_set_is_named_as_such_and_a_short_edge_is_not_checked() {
    let t = TempDir::new("lug-simple");
    let simple = lug("", LOADS).replace("efficiency net tension = 0.9\nefficiency shear-out = 0.8\nefficiency transverse = 0.5\n", "efficiency = simple conservative set\n");
    let (c, j) = json(&t, &simple.replace("transverse load = 2 kN", "transverse load = 0 kN"));
    assert_eq!(c, 0, "{j}");
    near(f(&j["axial_capacity_n"]), 19_440.);
    near(f(&j["transverse_capacity_n"]), 7_200.);
    near(f(&j["margin"]), 19_440. / 17_250. - 1.);
    assert_eq!(j["efficiency"]["simple_conservative_set"], true);
    let (_, text, _) = run(&t, &simple, &[]);
    assert!(text.contains("simple conservative set of Statics") && text.contains("not from a chart or a book"), "{text}");
    // An edge distance under the hole diameter: the typed bearing strength does not belong to it.
    let short = lug("", LOADS).replace("edge distance = 20 mm", "edge distance = 8 mm").replace("axial load = 10 kN", "axial load = 1 kN");
    let (c, j) = json(&t, &short);
    assert_eq!(c, 5, "{j}");
    assert_eq!(j["result"], "not checked");
    // But a lug that fails still fails: 0.8 · 2 · 180 · 6 · 3 = 5 184 N.
    let (c, j) = json(&t, &lug("", LOADS).replace("edge distance = 20 mm", "edge distance = 8 mm"));
    assert_eq!(c, 3, "{j}");
    near(f(&j["axial_capacity_n"]), 5_184.);
}

#[test]
fn bad_input_is_refused_with_its_line_and_never_dropped() {
    let t = TempDir::new("lug-bad");
    let good = lug(&pin("5 mm", "2", "10 mm"), LOADS);
    assert_eq!(run(&t, &good, &[]).0, 0);
    let cases: Vec<(String, &str)> = vec![
        (String::new(), "empty"),
        (good.replace("Statics lug 1", "Statics crack 1"), "not a lug file"),
        (good.replace("end of the lug\n", ""), "may be cut"),
        (good.replace("width = 40 mm\n", ""), "\"width\" is missing"),
        (good.replace("width = 40 mm", "width = 40"), "has no unit"),
        (good.replace("width = 40 mm", "width = 10 mm"), "no net section"),
        (good.replace("edge distance = 20 mm", "edge distance = 5 mm"), "break through"),
        (good.replace("thickness = 6 mm", "thickness = 0 mm"), "more than 0"),
        (good.replace("thickness = 6 mm", "thickness = 6,5 mm"), "comma"),
        (good.replace("tensile strength = 300 MPa", "tensile strength = nan MPa"), "number"),
        (good.replace("tensile strength = 300 MPa", "tensile strength = 300 kN"), "pressure"),
        (good.replace("efficiency shear-out = 0.8\n", ""), "efficiencies are missing"),
        (good.replace("efficiency net tension = 0.9", "efficiency net tension = 1.2"), "at most 1"),
        (good.replace("efficiency net tension = 0.9", "efficiency net tension = 0"), "above 0"),
        (good.replace("efficiency net tension = 0.9", "efficiency = simple conservative set\nefficiency net tension = 0.9"), "Which one counts"),
        (good.replace("efficiency net tension = 0.9", "efficiency = strong\nefficiency net tension = 0.9"), "not known"),
        (good.replace("axial load = 10 kN", "axial load = -10 kN"), "negative"),
        (good.replace("axial load = 10 kN\ntransverse load = 2 kN", "axial load = 0 kN\ntransverse load = 0 kN"), "nothing to check"),
        (good.replace("transverse load = 2 kN\n", ""), "\"transverse load\" is missing"),
        (good.replace("factor of safety = 1.5\n", ""), "\"factor of safety\" is missing"),
        (good.replace("fitting factor = 1.15", "fitting factor = 0.9"), "under 1"),
        (good.replace("fitting factor = 1.15\n", ""), "\"fitting factor\" is missing"),
        (good.replace("pin diameter = 10 mm", "pin diameter = 12 mm"), "thicker than the hole"),
        (good.replace("pin shear strength = 600 MPa\n", ""), "\"pin shear strength\" is missing"),
        (good.replace("pin shear planes = 2", "pin shear planes = 3"), "1 or 2"),
        (good.replace("pin moment arm = 5 mm\n", ""), "\"pin moment arm\" is missing"),
        (good.replace("pin diameter = 10 mm\n", ""), "not known"),
        (good.replace("axial load = 10 kN", "axial load = 10 kN\naxial load = 11 kN"), "twice"),
        (good.replace("title =", "colour = red\ntitle ="), "not known"),
    ];
    for (text, why) in cases {
        let (c, out, err) = run(&t, &text, &[]);
        assert!(c == 2 && out.is_empty() && err.starts_with("refused:") && err.contains(why), "{why}: exit {c}, {err}");
    }
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(["lug", "/nonexistent/x.lug"]).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
}

/// QA 23 December: a factor of safety of 0.5 would double what is allowed. Lug, rotor and adhesive joint refuse it.
#[test]
fn a_factor_of_safety_under_1_is_refused() {
    let t = lug("", "axial load = 0 kN\ntransverse load = 2 kN\nfactor of safety = 0.5\nfitting factor = 1\n");
    let e = statics::lug::parse(&t).map(|_| ()).unwrap_err();
    assert!(e.contains("A factor is 1 or more"), "{e}");
}
