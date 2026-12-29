//! Row 211: `statics rotor FILE.rotor`, hoop and radial stress in a flat rotating disc or ring of constant thickness. Worked a second way by a
//! small Python script (the classical formulas written out again, and for the solid disc the average of the hoop stress by 100 000 slices,
//! which has to be rho w² R² / 3 and was: 114.04876 MPa; the same sum as `statics disc`).
//!   Steel-like, rho 7800 kg/m3, nu 0.3, 10 000 rpm (w = 1047.1976 rad/s, rho w² = 8 553 657 147.6 Pa/m²), outer radius 200 mm.
//!   Solid: centre sigma_r = sigma_t = (3.3/8) rho w² R² = 141.135343 MPa; at 100 mm sigma_r = 105.851507, sigma_t = 120.820407 MPa;
//!     rim sigma_t = 59.875600 MPa, sigma_r = 0. Margin against 900 / 1.5 = 600 MPa: 600 / 141.135343 - 1 = +3.251238.
//!   Ring with a bore of 20 mm: bore sigma_t = 282.869442 MPa (twice the solid centre, nearly), sigma_r = 0; at 100 mm sigma_r = 101.617447,
//!     sigma_t = 127.877174 MPa; rim sigma_t = 62.698307 MPa. Margin 600 / 282.869442 - 1 = +1.121120.
//!   A tiny bore (1 micrometre) gives 282.27 MPa: just under twice the solid centre, as the theory says.

use std::process::Command;

mod common;
use common::TempDir;

fn rotor(bore: &str, extra: &str) -> String {
    format!("Statics rotor 1\ntitle = invented test disc\ndensity = 7800 kg/m3\nnu = 0.3\nbore = {bore}\nouter radius = 200 mm\nthickness = 20 mm\nspeed = 10000 rpm\nstrength = 900 MPa\nfactor of safety = 1.5\n{extra}end of the rotor\n")
}

fn run(t: &TempDir, text: &str, more: &[&str]) -> (i32, String, String) {
    let f = t.write("r.rotor", text);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("rotor").arg(&f).args(more).output().unwrap();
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
fn a_solid_disc_is_largest_at_the_centre_and_has_no_radial_stress_at_the_rim() {
    let t = TempDir::new("rotor-solid");
    let (c, j) = json(&t, &rotor("solid", "at radius = 100 mm\nat radius = 0 mm\n"));
    assert_eq!(c, 0, "{j}");
    near(f(&j["largest_hoop_stress_pa"]), 141_135_342.935_577_84);
    near(f(&j["largest_radial_stress_pa"]), 141_135_342.935_577_84);
    assert_eq!(j["largest_at_radius_m"].as_f64(), Some(0.));
    near(f(&j["points"][0]["radial_stress_pa"]), 105_851_507.201_683_39);
    near(f(&j["points"][0]["hoop_stress_pa"]), 120_820_407.210_002_23);
    near(f(&j["points"][1]["hoop_stress_pa"]), 141_135_342.935_577_84);
    near(f(&j["rim_hoop_stress_pa"]), 59_875_600.033_275_43);
    assert!(f(&j["rim_radial_stress_pa"]).abs() < 1e-3, "{j}");
    near(f(&j["allowed_stress_pa"]), 600e6);
    near(f(&j["margin"]), 3.251_238_474_503_603_6);
    near(f(&j["speed_rpm"]), 10_000.);
    let (c, text, _) = run(&t, &rotor("solid", ""), &[]);
    assert!(c == 0 && text.contains("PASS, margin 3.251") && text.contains("At the centre (0 mm): hoop stress 141.1 MPa"), "{text}");
}

#[test]
fn a_ring_is_largest_at_the_bore_and_the_bore_stress_is_nearly_twice_the_solid_centre() {
    let t = TempDir::new("rotor-ring");
    let (c, j) = json(&t, &rotor("20 mm", "at radius = 100 mm\n"));
    assert_eq!(c, 0, "{j}");
    near(f(&j["largest_hoop_stress_pa"]), 282_869_441.871_488_45);
    assert!(f(&j["largest_radial_stress_pa"]).abs() < 1.0, "the bore is free: {j}");
    near(f(&j["points"][0]["radial_stress_pa"]), 101_617_446.913_611_05);
    near(f(&j["points"][0]["hoop_stress_pa"]), 127_877_174.356_781_13);
    near(f(&j["rim_hoop_stress_pa"]), 62_698_306.891_986_89);
    near(f(&j["margin"]), 1.121_119_892_026_330_8);
    assert_eq!(j["solid"], false);
    // The bore tends to the solid centre times two as it shrinks.
    let (_, j) = json(&t, &rotor("0.001 mm", ""));
    near(f(&j["largest_hoop_stress_pa"]), 282_270_685.872_652_6);
    assert!((f(&j["largest_hoop_stress_pa"]) / 141_135_342.935_577_84 - 2.).abs() < 0.01, "{j}");
}

#[test]
fn exactly_at_the_allowed_stress_passes_and_just_past_it_fails() {
    let t = TempDir::new("rotor-edge");
    // 141.13534293557784 MPa · 1.5 = 211.70301440336675 MPa is the strength that makes the margin 0.
    let at = |mpa: &str| json(&t, &rotor("solid", "").replace("strength = 900 MPa", &format!("strength = {mpa} MPa")));
    let (c, j) = at("211.70301440336675");
    assert_eq!(c, 0, "{j}");
    assert!(f(&j["margin"]).abs() < 1e-9, "{j}");
    let (c, j) = at("211.7");
    assert_eq!(c, 3, "{j}");
    assert!(f(&j["margin"]) < 0. && f(&j["margin"]) > -1e-4, "{j}");
    let (c, _) = at("211.71");
    assert_eq!(c, 0);
}

#[test]
fn a_thickness_that_varies_or_a_thick_disc_is_not_checked_but_a_failure_still_fails() {
    let t = TempDir::new("rotor-vary");
    let (c, j) = json(&t, &rotor("solid", "thickness at rim = 10 mm\n"));
    assert_eq!(c, 5, "{j}");
    assert_eq!(j["result"], "not checked");
    assert!(j["not_checked"][0].as_str().unwrap().contains("varying thickness is not worked out"), "{j}");
    let (c, j) = json(&t, &rotor("solid", "thickness at rim = 20 mm\n"));
    assert_eq!(c, 0, "{j}");
    let (c, j) = json(&t, &rotor("solid", "").replace("thickness = 20 mm", "thickness = 60 mm"));
    assert_eq!(c, 5, "{j}");
    assert!(j["not_checked"][0].as_str().unwrap().contains("not a thin disc"), "{j}");
    let (c, j) = json(&t, &rotor("solid", "thickness at rim = 10 mm\n").replace("900 MPa", "100 MPa"));
    assert_eq!(c, 3, "{j}");
    let (c, text, _) = run(&t, &rotor("solid", "thickness at rim = 10 mm\n"), &[]);
    assert!(c == 5 && text.contains("Not checked: the thickness at the rim (10 mm) differs from the thickness (20 mm)"), "{text}");
}

#[test]
fn bad_input_is_refused_with_its_line_and_never_dropped() {
    let t = TempDir::new("rotor-bad");
    let good = rotor("20 mm", "at radius = 100 mm\n");
    assert_eq!(run(&t, &good, &[]).0, 0);
    let cases: Vec<(String, &str)> = vec![
        (String::new(), "empty"),
        (good.replace("Statics rotor 1", "Statics disc 1"), "not a rotor file"),
        (good.replace("end of the rotor\n", ""), "may be cut"),
        (good.replace("density = 7800 kg/m3\n", ""), "\"density\" is missing"),
        (good.replace("density = 7800 kg/m3", "density = 7800"), "has no unit"),
        (good.replace("density = 7800 kg/m3", "density = 7800 MPa"), "density"),
        (good.replace("density = 7800 kg/m3", "density = 0 kg/m3"), "more than 0"),
        (good.replace("density = 7800 kg/m3", "density = 7800,5 kg/m3"), "comma"),
        (good.replace("nu = 0.3", "nu = 0.7"), "between 0 and 0.5"),
        (good.replace("nu = 0.3\n", ""), "\"nu\" is missing"),
        (good.replace("bore = 20 mm\n", ""), "\"bore\" is missing"),
        (good.replace("bore = 20 mm", "bore = 250 mm"), "not under the outer radius"),
        (good.replace("bore = 20 mm", "bore = -1 mm"), "more than 0"),
        (good.replace("speed = 10000 rpm", "speed = 10000"), "has no unit"),
        (good.replace("speed = 10000 rpm", "speed = nan rpm"), "number"),
        (good.replace("speed = 10000 rpm", "speed = 0 rpm"), "more than 0"),
        (good.replace("strength = 900 MPa", "strength = 900 N"), "pressure"),
        (good.replace("factor of safety = 1.5\n", ""), "\"factor of safety\" is missing"),
        (good.replace("at radius = 100 mm", "at radius = 10 mm"), "not between the bore"),
        (good.replace("at radius = 100 mm", "at radius = 250 mm"), "not between the bore"),
        (good.replace("at radius = 100 mm", "at radius = 100 mm\nspeed = 5000 rpm"), "twice"),
        (good.replace("title =", "colour = red\ntitle ="), "not known"),
    ];
    for (text, why) in cases {
        let (c, out, err) = run(&t, &text, &[]);
        assert!(c == 2 && out.is_empty() && err.starts_with("refused:") && err.contains(why), "{why}: exit {c}, {err}");
    }
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(["rotor", "/nonexistent/x.rotor"]).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
}
