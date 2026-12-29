//! Row 210: disc burst margin from the average hoop stress and the strength: `statics disc FILE.disc`.
//! Worked by hand (force balance of half a disc; no book opened). Steel disc, rho 7800 kg/m3, outer radius 0.2 m, thickness 20 mm, 10 000 rpm:
//!   w = 10000 · 2pi / 60 = 1047.198 rad/s, w² = 1 096 623.
//!   Solid, uniform: sigma_avg = rho · w² · R² / 3 = 7800 · 1 096 623 · 0.04 / 3 = 114.05 MPa.
//!   Strength 900 MPa, utilisation 0.85: allowed average 765 MPa; burst speed = 10000 · sqrt(765 / 114.05) = 25 899 rpm.
//!   Overspeed 12 000 rpm: average = 114.05 · 1.44 = 164.23 MPa; MS = 765 / 164.23 - 1 = +3.658, PASS.
//!   Taper, 20 mm at the centre to 10 mm at the rim: t = 0.02 - 0.05 r, ∫t dr = 0.003, ∫r²t dr = 3.3333e-5: average = rho · w² · 0.011111 = 95.04 MPa.
//!   Bore of 20 mm radius, 20 mm thick: ∫r²t / ∫t = (R² + R·a + a²) / 3 = 0.0148: average = 7800 · 1 096 623 · 0.0148 = 126.59 MPa.
//!   Rim load 50 kN/m at speed: + P · r_o / ∫t dr = 50000 · 0.2 / 0.004 = 2.5 MPa, and it grows with w² like the rest.

use std::process::Command;

mod common;
use common::TempDir;

const SOLID: &str = "Statics disc 1\ntitle = test disc\nunit = mm\ndensity = 7800 kg/m3\nbore = solid\nspeed = 10000 rpm\noverspeed = 12000 rpm\nstrength = 900 MPa\nutilisation = 0.85\nprofile: 0 | 20\nprofile: 200 | 20\nend of the disc\n";

fn run(t: &TempDir, text: &str, more: &[&str]) -> (i32, String, String) {
    let f = t.write("d.disc", text);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("disc").arg(&f).args(more).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn json(t: &TempDir, text: &str) -> (i32, serde_json::Value) {
    let (c, out, err) = run(t, text, &["--json"]);
    (c, serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}")))
}

fn near(a: f64, b: f64) { assert!((a - b).abs() <= 1e-9 * b.abs().max(1e-12), "{a} is not {b}") }

const W2: f64 = 1_096_622.711_2;

#[test]
fn a_solid_uniform_disc_gives_the_average_stress_the_burst_speed_and_the_margin_by_hand() {
    let t = TempDir::new("disc-solid");
    let (code, j) = json(&t, SOLID);
    assert_eq!(code, 0, "{j}");
    let w = 10000. * std::f64::consts::TAU / 60.;
    let avg = 7800. * w * w * 0.04 / 3.;
    assert!((avg / 1e6 - 114.05).abs() < 0.01, "{avg}");
    near(j["average_hoop_stress_at_speed_pa"].as_f64().unwrap(), avg);
    near(j["average_hoop_stress_at_overspeed_pa"].as_f64().unwrap(), avg * 1.44);
    near(j["burst_speed_rpm"].as_f64().unwrap(), 10000. * (765e6 / avg).sqrt());
    assert!((j["burst_speed_rpm"].as_f64().unwrap() - 25899.).abs() < 5., "{j}");
    near(j["margin"].as_f64().unwrap(), 765e6 / (avg * 1.44) - 1.);
    assert!((j["margin"].as_f64().unwrap() - 3.658).abs() < 0.002);
    let _ = W2;
    // The margin is also the square of the speed ratio less one.
    let ratio = j["burst_over_overspeed"].as_f64().unwrap();
    near(j["margin"].as_f64().unwrap(), ratio * ratio - 1.);
    let (code, text, _) = run(&t, SOLID, &[]);
    assert!(code == 0 && text.contains("PASS, margin at the overspeed 3.658") && text.contains("burst speed 25899 rpm"), "{text}");
}

#[test]
fn a_disc_that_bursts_below_the_overspeed_fails_with_its_margin() {
    let t = TempDir::new("disc-fail");
    let (code, j) = json(&t, &SOLID.replace("900 MPa", "150 MPa"));
    let avg = 7800. * (10000. * std::f64::consts::TAU / 60f64).powi(2) * 0.04 / 3.;
    assert_eq!(code, 3, "{j}");
    assert_eq!(j["result"], "fail");
    near(j["margin"].as_f64().unwrap(), 127.5e6 / (avg * 1.44) - 1.);
    assert!(j["margin"].as_f64().unwrap() < 0.);
    let (code, text, _) = run(&t, &SOLID.replace("900 MPa", "150 MPa"), &[]);
    assert!(code == 3 && text.contains("FAIL, margin at the overspeed -0.2"), "{text}");
}

#[test]
fn a_tapered_disc_a_bore_and_a_rim_load_use_their_own_integrals() {
    let t = TempDir::new("disc-shapes");
    let k = (10000. * std::f64::consts::TAU / 60f64).powi(2) * 7800.;
    let (_, taper) = json(&t, &SOLID.replace("profile: 200 | 20", "profile: 200 | 10"));
    near(taper["average_hoop_stress_at_speed_pa"].as_f64().unwrap(), k * (1e-4 / 3.) / 0.003);
    assert!((taper["average_hoop_stress_at_speed_pa"].as_f64().unwrap() / 1e6 - 95.04).abs() < 0.01);
    let bore = SOLID.replace("bore = solid", "bore = 20 mm").replace("profile: 0 | 20", "profile: 20 | 20");
    let (c, b) = json(&t, &bore);
    assert_eq!(c, 0, "{b}");
    near(b["average_hoop_stress_at_speed_pa"].as_f64().unwrap(), k * 0.0148);
    assert!(b["notes"].as_array().unwrap().iter().any(|n| n.as_str().unwrap().contains("has a bore")), "{b}");
    let (_, r) = json(&t, &SOLID.replace("profile: 0 | 20", "rim load = 50 kN/m\nprofile: 0 | 20"));
    near(r["average_hoop_stress_at_speed_pa"].as_f64().unwrap(), k * 0.04 / 3. + 2.5e6);
    near(r["average_hoop_stress_at_overspeed_pa"].as_f64().unwrap(), (k * 0.04 / 3. + 2.5e6) * 1.44);
    // The same disc in inches and in cells with their own unit is the same disc.
    let inch = SOLID.replace("unit = mm", "unit = in").replace("profile: 0 | 20", "profile: 0 | 20 mm").replace("profile: 200 | 20", "profile: 200 mm | 20 mm");
    let (_, i) = json(&t, &inch);
    assert_eq!(i["average_hoop_stress_at_speed_pa"], json(&t, SOLID).1["average_hoop_stress_at_speed_pa"]);
}

#[test]
fn the_utilisation_factor_the_strength_the_unit_and_the_bore_are_never_assumed() {
    let t = TempDir::new("disc-never");
    for (text, word) in [
        (SOLID.replace("utilisation = 0.85\n", ""), "\"utilisation\" is missing"),
        (SOLID.replace("strength = 900 MPa\n", ""), "\"strength\" is missing"),
        (SOLID.replace("density = 7800 kg/m3\n", ""), "\"density\" is missing"),
        (SOLID.replace("bore = solid\n", ""), "\"bore\" is missing"),
        (SOLID.replace("unit = mm\n", ""), "\"unit\" is missing"),
        (SOLID.replace("overspeed = 12000 rpm\n", ""), "\"overspeed\" is missing"),
        (SOLID.replace("utilisation = 0.85", "utilisation = 1.2"), "at most 1"),
        (SOLID.replace("utilisation = 0.85", "utilisation = 0"), "more than 0"),
        (SOLID.replace("utilisation = 0.85", "utilisation ="), "utilisation"),
        (SOLID.replace("overspeed = 12000 rpm", "overspeed = 9000 rpm"), "below the operating speed"),
        (SOLID.replace("900 MPa", "900 mm"), "strength"),
        (SOLID.replace("bore = solid", "bore = 20 mm"), "have to be the same"),
        (SOLID.replace("profile: 0 | 20", "profile: 10 | 20"), "not at 0"),
        (SOLID.replace("profile: 200 | 20", "profile: 0 | 20"), "rise from row to row"),
        (SOLID.replace("profile: 200 | 20", "profile: 200 | 0"), "thickness has to be more than 0"),
        (SOLID.replace("profile: 200 | 20", "profile: 200 |"), "blank"),
        (SOLID.replace("profile: 200 | 20\n", ""), "at least two rows"),
        (SOLID.replace("density = 7800 kg/m3", "density = 7800 kg/m3\ndensity = 7800 kg/m3"), "twice"),
        (SOLID.replace("speed = 10000 rpm", "colour = red"), "not known"),
        (SOLID.trim_end_matches("end of the disc\n").to_string(), "may be cut"),
        (String::new(), "empty"),
        ("Statics section 1\nend of the section\n".to_string(), "not a disc file"),
    ] {
        let (code, _, err) = run(&t, &text, &[]);
        assert!(code == 2 && err.contains(word), "{word}: {code} {err}");
    }
}

#[test]
fn a_large_profile_and_huge_values_are_worked_or_refused_without_a_panic() {
    let t = TempDir::new("disc-large");
    let mut text = SOLID.replace("profile: 0 | 20\nprofile: 200 | 20\n", "");
    let mut rows = String::new();
    for k in 0..=100_000 { rows += &format!("profile: {} | 20\n", k as f64 * 0.002) }
    text = text.replace("end of the disc", &(rows + "end of the disc"));
    let (code, j) = json(&t, &text);
    assert_eq!(code, 0, "{}", &j.to_string()[..200.min(j.to_string().len())]);
    near(j["average_hoop_stress_at_speed_pa"].as_f64().unwrap(), 7800. * (10000. * std::f64::consts::TAU / 60f64).powi(2) * 0.04 / 3.);
    let (code, _, err) = run(&t, &SOLID.replace("7800 kg/m3", "1e300 kg/m3"), &[]);
    assert!(code == 2 || code == 3 || code == 0, "{err}");
    assert!(!err.contains("panicked"), "{err}");
}
