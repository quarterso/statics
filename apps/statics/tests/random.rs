//! Row 206: random vibration response, Miles' equation and the three-sigma stress: `statics random SPECTRUM.csv --fn --q --stress-per-g --allowable`.
//! Worked by hand (Miles' equation, no outside source opened):
//!   Flat 0.04 g²/Hz from 20 to 2000 Hz, fn 100 Hz, Q 10:  grms = sqrt(pi/2 · 100 · 10 · 0.04) = sqrt(62.832) = 7.9266 g.
//!   Three sigma at 2 MPa per g: 3 · 7.9266 · 2 = 47.560 MPa. Allowable 60 MPa: MS = 60 / 47.560 - 1 = +0.2616, PASS. Allowable 40: -0.1590, FAIL.
//!   Table (100 Hz, 0.01) and (1000 Hz, 0.1): slope 1 in log-log, ASD = f / 10000, so 0.02 at 200 Hz. fn 200, Q 20: band 200/1.025 to 205 Hz,
//!   the ASD changes by 1.025² = 1.0506 (5 %): flat by the rule of 10 %. grms = sqrt(pi/2 · 200 · 20 · 0.02) = 11.210 g, 3σ at 2 MPa/g = 67.26 MPa.
//!   Highest ASD of the band 0.0205: grms 11.349, 3σ 68.10 MPa. Allowable 80: +0.1894, PASS. Allowable 67.5: +0.0036 at fn but -0.0088 at the
//!   highest ASD: Not checked. With Q 10 the band is 1.05 each side, the ASD changes by 10.25 %: not flat, Not checked.
//!   Table (100, 0.01) and (1000, 0.02): ASD at the middle of the scale, 316.2278 Hz, is 0.01 · sqrt(2) = 0.014142.

use std::process::Command;

mod common;
use common::TempDir;

const FLAT: &str = "frequency,asd\n20,0.04\n2000,0.04\nend of the spectrum\n";
const SLOPE: &str = "frequency,asd\n100,0.01\n1000,0.1\nend of the spectrum\n";

fn run(t: &TempDir, text: &str, args: &[&str]) -> (i32, String, String) {
    let f = t.write("s.csv", text);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("random").arg(&f).args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn json(t: &TempDir, text: &str, args: &[&str]) -> (i32, serde_json::Value) {
    let mut a = args.to_vec();
    a.push("--json");
    let (c, out, err) = run(t, text, &a);
    (c, serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}")))
}

fn near(a: f64, b: f64) { assert!((a - b).abs() <= 1e-9 * b.abs().max(1e-12), "{a} is not {b}") }

#[test]
fn a_flat_spectrum_gives_grms_and_the_three_sigma_stress_by_hand_and_passes_or_fails_with_its_margin() {
    let t = TempDir::new("rv-flat");
    let g = (std::f64::consts::PI / 2. * 100. * 10. * 0.04).sqrt();
    assert!((g - 7.9266).abs() < 1e-4);
    let (code, j) = json(&t, FLAT, &["--fn", "100", "--q", "10", "--stress-per-g", "2 MPa", "--allowable", "60 MPa"]);
    assert_eq!(code, 0, "{j}");
    near(j["grms"].as_f64().unwrap(), g);
    near(j["three_sigma_stress_pa"].as_f64().unwrap(), 3. * g * 2e6);
    near(j["margin"].as_f64().unwrap(), 60e6 / (3. * g * 2e6) - 1.);
    assert!((j["margin"].as_f64().unwrap() - 0.2616).abs() < 1e-3);
    assert_eq!(j["result"], "pass");
    let (code, j) = json(&t, FLAT, &["--fn", "100", "--q", "10", "--stress-per-g", "2", "--allowable", "40"]);
    assert_eq!(code, 3, "{j}");
    assert!((j["margin"].as_f64().unwrap() + 0.1590).abs() < 1e-3);
    let (code, text, _) = run(&t, FLAT, &["--fn", "100", "--q", "10", "--stress-per-g", "2", "--allowable", "40"]);
    assert!(code == 3 && text.contains("FAIL, margin -0.159") && text.contains("grms = sqrt(pi/2"), "{text}");
}

#[test]
fn the_asd_is_read_by_log_log_interpolation_and_a_pass_that_the_band_can_overturn_is_not_checked() {
    let t = TempDir::new("rv-loglog");
    let (code, j) = json(&t, "frequency,asd\n100,0.01\n1000,0.02\nend of the spectrum\n", &["--fn", "316.227766", "--q", "20", "--stress-per-g", "2 MPa", "--allowable", "1000 MPa"]);
    assert_eq!(code, 0, "{j}");
    near(j["asd_at_fn"].as_f64().unwrap(), 0.01 * 2f64.sqrt());
    // Slope 1: ASD is f / 10000.
    let a = |allow: &str| json(&t, SLOPE, &["--fn", "200", "--q", "20", "--stress-per-g", "2 MPa", "--allowable", allow]);
    let (code, j) = a("80 MPa");
    assert_eq!(code, 0, "{j}");
    near(j["asd_at_fn"].as_f64().unwrap(), 0.02);
    let g = (std::f64::consts::PI / 2. * 200. * 20. * 0.02).sqrt();
    near(j["grms"].as_f64().unwrap(), g);
    near(j["margin"].as_f64().unwrap(), 80e6 / (6. * g * 1e6) - 1.);
    assert!((j["asd_change_across_the_band"].as_f64().unwrap() - 1.025 * 1.025).abs() < 1e-9);
    let (code, j) = a("67.5 MPa");
    assert_eq!(code, 5, "{j}");
    assert!(j["margin"].as_f64().unwrap() > 0. && j["margin_with_highest_asd_of_the_band"].as_f64().unwrap() < 0., "{j}");
    assert!(j["not_checked"][0].as_str().unwrap().contains("highest ASD of the band"), "{j}");
}

#[test]
fn a_spectrum_that_is_not_flat_round_fn_or_that_does_not_cover_it_is_said_and_not_checked() {
    let t = TempDir::new("rv-notflat");
    // Q 10: the band is 1.05 each side and the ASD of slope 1 changes by 10.25 %: not flat.
    let (code, j) = json(&t, SLOPE, &["--fn", "200", "--q", "10", "--stress-per-g", "2", "--allowable", "1000"]);
    assert_eq!(code, 5, "{j}");
    assert!(j["not_checked"][0].as_str().unwrap().contains("not flat"), "{j}");
    assert!(j["grms"].as_f64().unwrap() > 7.9, "the number is shown for information: {j}");
    // A notch between table points, inside the band: not flat even though the two ends are equal.
    let (code, j) = json(&t, "frequency,asd\n20,0.04\n100,0.001\n2000,0.04\nend of the spectrum\n", &["--fn", "100", "--q", "10", "--stress-per-g", "2", "--allowable", "1000"]);
    assert_eq!(code, 5, "{j}");
    assert!(j["not_checked"][0].as_str().unwrap().contains("not flat"), "{j}");
    // Outside the table, and a band that sticks out of it.
    let (code, j) = json(&t, SLOPE, &["--fn", "5000", "--q", "10", "--stress-per-g", "2", "--allowable", "1000"]);
    assert!(code == 5 && j["not_checked"][0].as_str().unwrap().contains("outside the table") && j["grms"].is_null(), "{j}");
    let (code, j) = json(&t, SLOPE, &["--fn", "102", "--q", "10", "--stress-per-g", "2", "--allowable", "1000"]);
    assert!(code == 5 && j["not_checked"][0].as_str().unwrap().contains("not all in the table"), "{j}");
    let (code, j) = json(&t, SLOPE, &["--fn", "50", "--q", "10", "--stress-per-g", "2", "--allowable", "1000"]);
    assert!(code == 5 && j["not_checked"][0].as_str().unwrap().contains("outside the table"), "{j}");
}

/// With Q 1 the response of the same body is sqrt(1 + 1 / Q²) = 1.41 times what Miles' equation says, so a pass of it is none. A fail stays.
#[test]
fn a_low_q_gives_no_pass() {
    let t = TempDir::new("rv-low-q");
    let ask = |allow: &str| json(&t, FLAT, &["--fn", "100", "--q", "1", "--stress-per-g", "2 MPa", "--allowable", allow]);
    // sqrt(pi/2 x 100 x 1 x 0.04) = 2.5066 g, three sigma 15.04 MPa, and in truth 21.3 MPa.
    let (code, j) = ask("18 MPa");
    assert!(code == 5 && j["result"] == "not checked" && j["not_checked"][0].as_str().unwrap().contains("light damping"), "{j}");
    assert_eq!(ask("14 MPa").0, 3);
    let (code, _, err) = run(&t, FLAT, &["--fn", "100", "--fn", "200", "--q", "10", "--stress-per-g", "2", "--allowable", "60"]);
    assert!(code == 2 && err.contains("there twice"), "{err}");
}

#[test]
fn nothing_is_taken_for_fn_q_the_stress_per_g_or_the_allowable_and_a_bad_spectrum_is_refused() {
    let t = TempDir::new("rv-refuse");
    let all = ["--fn", "100", "--q", "10", "--stress-per-g", "2", "--allowable", "60"];
    for skip in 0..4 {
        let mut a: Vec<&str> = vec![];
        for (k, p) in all.chunks(2).enumerate() { if k != skip { a.extend(p) } }
        let (code, _, err) = run(&t, FLAT, &a);
        assert!(code == 2 && err.contains("is not given"), "skip {skip}: {code} {err}");
    }
    let (_, _, err) = run(&t, FLAT, &["--fn", "100", "--stress-per-g", "2", "--allowable", "60"]);
    assert!(err.contains("Q is never assumed"), "{err}");
    for (bad, word) in [(["--fn", "0"], "more than 0"), (["--fn", "abc"], "--fn"), (["--fn", "100 mm"], "--fn")] {
        let mut a: Vec<&str> = bad.to_vec();
        a.extend(["--q", "10", "--stress-per-g", "2", "--allowable", "60"]);
        let (code, _, err) = run(&t, FLAT, &a);
        assert!(code == 2 && err.contains(word), "{bad:?}: {err}");
    }
    let go = |text: &str| run(&t, text, &all);
    for (text, word) in [
        ("", "empty"),
        ("frequency,asd\n20,0.04\n2000,0.04\n", "may be cut"),
        ("frequency,asd\n20,0.04\nend of the spectrum\n", "at least two points"),
        ("frequency,asd\n20,0.04\n20,0.05\nend of the spectrum\n", "rise from row to row"),
        ("frequency,asd\n20,0.04\n2000,0\nend of the spectrum\n", "more than 0"),
        ("frequency,asd\n20,0.04\n2000,\nend of the spectrum\n", "blank"),
        ("frequency,asd\n20,0.04\n2000,x\nend of the spectrum\n", "not a number"),
        ("frequency,asd\n20,0.04\n2000,0.04,1\nend of the spectrum\n", "decimal comma"),
        ("frequency,level\n20,0.04\n2000,0.04\nend of the spectrum\n", "\"level\" is not known"),
    ] {
        let (code, _, err) = go(text);
        assert!(code == 2 && err.contains(word), "{word}: {code} {err}");
    }
}
