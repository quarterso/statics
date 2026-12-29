//! Row 160: `statics plate FILE.plate`, buckling of a flat plate in compression, shear or both.
//! Worked a second way by a small Python script (k by a plain loop over m, no formula for the best m):
//!   Aluminium-like invented plate, E 70 GPa, nu 0.33, t 2 mm: pi² E / (12 (1 - nu²)) = 64 608 565 076.5 Pa.
//!   300 x 100 mm, four simply supported edges: m = 3, k = 4 (m = 1: 11.11, m = 2: 4.694), sigma_cr = 4 · 64 608 565 076.5 · (0.02)² = 103.373704 MPa.
//!     Shear: k = 5.34 + 4 (1/3)² = 5.784444, tau_cr = 149.489862 MPa.
//!   150 x 100 mm: m = 2, k = 4.340278, sigma_cr = 112.167648 MPa; shear k = 7.117778, tau_cr = 183.947764 MPa.
//!   100 x 300 mm (the loaded edge is the long one): m = 1, k = 11.111111, sigma_cr = 31.905464 MPa; shear on the shorter side 100 mm: tau_cr = 149.489862.
//!   100 x 100 mm: k = 4, sigma_cr = 103.373704 MPa; shear k = 9.34, tau_cr = 241.377599 MPa.
//!   300 x 100, 50 MPa compression: Rc = 0.483682, load factor 2.067474, margin +1.067474.
//!   Shear 30 MPa alone: Rs = 0.200683, interaction 0.040273, load factor 4.982995, margin +3.982995.
//!   60 MPa and 20 MPa together: Rc = 0.580418, Rs = 0.133788, Rc + Rs² = 0.598318, load factor 1.639956, margin +0.639956.

use std::process::Command;

mod common;
use common::TempDir;

fn plate(a: &str, b: &str, loads: &str) -> String {
    format!("Statics plate 1\ntitle = invented panel\nlength = {a}\nwidth = {b}\nthickness = 2 mm\nE = 70 GPa\nnu = 0.33\nedges = simply supported\n{loads}elastic limit = 500 MPa\nelastic limit kind = proportional\nend of the plate\n")
}

fn run(t: &TempDir, text: &str, more: &[&str]) -> (i32, String, String) {
    let f = t.write("p.plate", text);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("plate").arg(&f).args(more).output().unwrap();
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
fn the_coefficient_of_four_simply_supported_edges_is_the_smallest_over_the_half_waves() {
    let t = TempDir::new("plate-k");
    for (a, b, k, m, sc, ks, tc) in [
        ("300 mm", "100 mm", 4.0, 3, 103_373_704.122_433_69, 5.784_444_444_444_444_5, 149_489_862.128_163_84),
        ("150 mm", "100 mm", 4.340_277_777_777_779, 2, 112_167_647.702_293_53, 7.117_777_777_777_778, 183_947_763.502_308_43),
        ("100 mm", "300 mm", 11.111_111_111_111_109, 1, 31_905_464.235_319_037, 5.784_444_444_444_444_5, 149_489_862.128_163_84),
        ("100 mm", "100 mm", 4.0, 1, 103_373_704.122_433_69, 9.34, 241_377_599.125_882_7),
    ] {
        let (c, j) = json(&t, &plate(a, b, "compression = 10 MPa\nshear = 10 MPa\n"));
        assert_eq!(c, 0, "{a} {b}: {j}");
        near(f(&j["k_compression"]), k);
        assert_eq!(j["half_waves"], m, "{a} {b}");
        near(f(&j["sigma_cr_pa"]), sc);
        near(f(&j["k_shear"]), ks);
        near(f(&j["tau_cr_pa"]), tc);
    }
    // A very long plate: k goes to 4 and m to a / b.
    let (_, j) = json(&t, &plate("2000 mm", "100 mm", "compression = 10 MPa\n"));
    near(f(&j["k_compression"]), 4.0);
    assert_eq!(j["half_waves"], 20);
}

#[test]
fn compression_shear_and_both_give_the_interaction_and_the_load_factor_less_one() {
    let t = TempDir::new("plate-inter");
    let (c, j) = json(&t, &plate("300 mm", "100 mm", "compression = 50 MPa\n"));
    assert_eq!(c, 0, "{j}");
    near(f(&j["rc"]), 0.483_682_000_412_61);
    near(f(&j["margin"]), 1.067_474_082_448_674);
    assert!(j["tau_cr_pa"].is_null() && j["rs"].as_f64() == Some(0.), "{j}");
    let (c, j) = json(&t, &plate("300 mm", "100 mm", "shear = 30 MPa\n"));
    assert_eq!(c, 0, "{j}");
    near(f(&j["rs"]), 0.200_682_504_973_345_67);
    near(f(&j["interaction"]), 0.040_273_467_802_376_37);
    near(f(&j["margin"]), 3.982_995_404_272_128_5);
    let (c, j) = json(&t, &plate("300 mm", "100 mm", "compression = 60 MPa\nshear = 20 MPa\n"));
    assert_eq!(c, 0, "{j}");
    near(f(&j["interaction"]), 0.598_317_719_518_418_4);
    near(f(&j["margin"]), 0.639_955_900_407_309_7);
    let (c, text, _) = run(&t, &plate("300 mm", "100 mm", "compression = 60 MPa\nshear = 20 MPa\n"), &[]);
    assert!(c == 0 && text.contains("k = 4 (worked out for four simply supported edges, the smallest over the half waves (m = 3))") && text.contains("PASS, margin 0.64"), "{text}");
}

#[test]
fn exactly_at_the_critical_load_passes_and_just_past_it_fails() {
    let t = TempDir::new("plate-edge");
    let (_, j) = json(&t, &plate("300 mm", "100 mm", "compression = 10 MPa\n"));
    let sc = f(&j["sigma_cr_pa"]);
    let at = |x: f64| json(&t, &plate("300 mm", "100 mm", &format!("compression = {x:e} Pa\n")));
    let (c, j) = at(sc);
    assert_eq!(c, 0, "{j}");
    assert!(f(&j["margin"]).abs() < 1e-9 && f(&j["interaction"]) <= 1. + 1e-12, "{j}");
    let (c, j) = at(sc * (1. + 1e-6));
    assert_eq!(c, 3, "{j}");
    assert!(f(&j["margin"]) < 0., "{j}");
    let (c, _) = at(sc * (1. - 1e-6));
    assert_eq!(c, 0);
    // Shear squared: the interaction is 1 at Rs = 1 whatever the compression is not.
    let (_, j) = json(&t, &plate("300 mm", "100 mm", "shear = 10 MPa\n"));
    let tc = f(&j["tau_cr_pa"]);
    let (c, j) = json(&t, &plate("300 mm", "100 mm", &format!("shear = {:e} Pa\n", tc * (1. + 1e-6))));
    assert_eq!(c, 3, "{j}");
    // Half of each fails: 0.5 + 0.25 is fine, 0.9 + 0.2 is not.
    let loads = |rc: f64, rs: f64| format!("compression = {:e} Pa\nshear = {:e} Pa\n", sc * rc, tc * rs);
    assert_eq!(json(&t, &plate("300 mm", "100 mm", &loads(0.5, 0.5))).0, 0);
    let (c, j) = json(&t, &plate("300 mm", "100 mm", &loads(0.9, 0.45)));
    assert_eq!(c, 3, "{j}");
    near(f(&j["interaction"]), 0.9 + 0.45 * 0.45);
}

#[test]
fn a_stress_above_the_elastic_limit_is_not_checked_unless_it_fails_already() {
    let t = TempDir::new("plate-plastic");
    let low = |loads: &str| plate("300 mm", "100 mm", loads).replace("elastic limit = 500 MPa", "elastic limit = 100 MPa");
    // sigma_cr 103.4 MPa is above the 100 MPa, and at 50 MPa the plate is elastic: it holds, with the margin to the 100 MPa.
    let (c, j) = json(&t, &low("compression = 50 MPa\n"));
    assert_eq!(c, 0, "{j}");
    near(f(&j["margin"]), 1.);
    // 102 MPa is under sigma_cr and over the limit: the elastic answer is no proof.
    let (c, j) = json(&t, &low("compression = 102 MPa\n"));
    assert_eq!(c, 5, "{j}");
    assert_eq!(j["result"], "not checked");
    assert_eq!(j["above_elastic_limit"], true);
    let (c, text, _) = run(&t, &low("compression = 102 MPa\n"), &[]);
    assert!(c == 5 && text.contains("above the proportional limit"), "{text}");
    // Failing already in the elastic range stands: the plastic plate buckles no later.
    let (c, j) = json(&t, &low("compression = 120 MPa\n"));
    assert_eq!(c, 3, "{j}");
    // Shear is held to the limit as sqrt(3) tau: 149 · 1.732 = 258.08 MPa.
    let (c, _) = json(&t, &plate("300 mm", "100 mm", "shear = 149 MPa\n").replace("500 MPa", "258 MPa"));
    assert_eq!(c, 5);
    let (c, _) = json(&t, &plate("300 mm", "100 mm", "shear = 149 MPa\n").replace("500 MPa", "259 MPa"));
    assert_eq!(c, 0);
    // A thick plate is outside thin-plate theory.
    let (c, j) = json(&t, &plate("300 mm", "15 mm", "compression = 5 MPa\n"));
    assert_eq!(c, 5, "{j}");
    assert!(j["not_checked"][0].as_str().unwrap().contains("under 10"), "{j}");
}

#[test]
fn other_edges_need_a_typed_coefficient_or_they_are_not_checked() {
    let t = TempDir::new("plate-other");
    let other = |extra: &str, loads: &str| plate("300 mm", "100 mm", loads).replace("edges = simply supported", &format!("edges = other\n{extra}"));
    // Typed k of 6.97 for the compression: sigma_cr = 6.97 · 64 608 565 076.5 · 4e-4 = 180.1 MPa.
    let (c, j) = json(&t, &other("k compression = 6.97", "compression = 90 MPa\n"));
    assert_eq!(c, 0, "{j}");
    near(f(&j["sigma_cr_pa"]), 6.97 * 64_608_565_076.521_06 * 4e-4);
    assert_eq!(j["k_compression_source"], "typed");
    // No k: Not checked, with the reason.
    let (c, j) = json(&t, &other("", "compression = 90 MPa\n"));
    assert_eq!(c, 5, "{j}");
    assert!(j["not_checked"][0].as_str().unwrap().contains("no \"k compression\" was typed"), "{j}");
    // One coefficient known and the other not: a load that fails by itself still fails, anything else is not judged.
    let (c, j) = json(&t, &other("k compression = 6.97", "compression = 200 MPa\nshear = 10 MPa\n"));
    assert_eq!(c, 3, "{j}");
    let (c, j) = json(&t, &other("k compression = 6.97", "compression = 90 MPa\nshear = 10 MPa\n"));
    assert_eq!(c, 5, "{j}");
    // Typed shear coefficient on the shorter side.
    let (c, j) = json(&t, &other("k shear = 8.98", "shear = 100 MPa\n"));
    assert_eq!(c, 0, "{j}");
    near(f(&j["tau_cr_pa"]), 8.98 * 64_608_565_076.521_06 * 4e-4);
}

#[test]
fn bad_input_is_refused_with_its_line_and_never_dropped() {
    let t = TempDir::new("plate-bad");
    let good = plate("300 mm", "100 mm", "compression = 60 MPa\nshear = 20 MPa\n");
    assert_eq!(run(&t, &good, &[]).0, 0);
    let cases: Vec<(String, &str)> = vec![
        (String::new(), "empty"),
        (good.replace("Statics plate 1", "Statics lug 1"), "not a plate file"),
        (good.replace("end of the plate\n", ""), "may be cut"),
        (good.replace("length = 300 mm\n", ""), "\"length\" is missing"),
        (good.replace("length = 300 mm", "length = 300"), "has no unit"),
        (good.replace("length = 300 mm", "length = 0 mm"), "more than 0"),
        (good.replace("length = 300 mm", "length = 3,5 mm"), "comma"),
        (good.replace("E = 70 GPa", "E = inf GPa"), "number"),
        (good.replace("E = 70 GPa", "E = 70 mm"), "pressure"),
        (good.replace("nu = 0.33", "nu = 0.6"), "between 0 and 0.5"),
        (good.replace("edges = simply supported", "edges = clamped"), "not known"),
        (good.replace("edges = simply supported\n", ""), "\"edges\" is missing"),
        (good.replace("edges = simply supported", "edges = simply supported\nk compression = 4"), "where it is worked out"),
        (good.replace("compression = 60 MPa\nshear = 20 MPa\n", ""), "no load"),
        (good.replace("compression = 60 MPa\nshear = 20 MPa\n", "compression = 0 MPa\nshear = 0 MPa\n"), "no load"),
        (good.replace("compression = 60 MPa", "compression = -60 MPa"), "negative"),
        (good.replace("shear = 20 MPa", "shear = 20 MPa\nshear = 20 MPa"), "twice"),
        (good.replace("elastic limit = 500 MPa\n", ""), "\"elastic limit\" is missing"),
        (good.replace("title =", "colour = red\ntitle ="), "not known"),
    ];
    for (text, why) in cases {
        let (c, out, err) = run(&t, &text, &[]);
        assert!(c == 2 && out.is_empty() && err.starts_with("refused:") && err.contains(why), "{why}: exit {c}, {err}");
    }
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(["plate", "/nonexistent/x.plate"]).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
}
