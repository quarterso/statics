//! Rows 190 to 192: `statics crack FILE.crack`, growth by the Paris law, residual strength, inspection interval.
//! Worked a second way by a small Python script of plain `math` (the integral by the trapezoid rule on 400 000 steps in ln a, the critical
//! size by bisection), and for the wide plate by the closed form N = (a0^-0.5 - ac^-0.5) / (0.5 C (S sqrt(pi))^3):
//!   Base: C = 1e-11 (m/cycle, MPa*sqrt(m)), m = 3, range 100 MPa at R 0.1 (largest stress 111.11 MPa), a0 = 1 mm, toughness 60 MPa*sqrt(m),
//!   limit stress 200 MPa.
//!   Wide plate: ac = (60/200)² / pi = 28.6478898 mm. N(1 mm to ac) = 923 602.098 cycles (closed form), N(2 mm to ac) = 590 931.435.
//!   Residual at 10 mm: 60 / sqrt(pi 0.01) = 338.51375 MPa, margin 0.69256875.
//!   Centre crack, W = 100 mm: beta = sqrt(sec(pi a / W)): ac = 22.0467405 mm (2a/W = 0.441), N = 866 398.807, N(2 mm) = 534 240.305.
//!     Yield 400: net section a = 25 mm, the toughness decides. Yield 250: net section a = W (1 - 200/250) / 2 = 10 mm decides: N = 768 130.187,
//!     N(2 mm) = 435 971.685. Residual at 10 mm with yield 250: 250 · (100 - 20) / 100 = 200 MPa = the limit stress, and toughness
//!     and yielding together (strip yield) give less, so it is no PASS.
//!   Edge crack, W = 50 mm: ac = 12.6096410 mm (x = 0.2522), N = 522 591.059, N(2 mm) = 286 885.845. F(0.5) = 2.826375, F(0.1) = 1.183719.
//!     Edge W = 100 mm, toughness 60: allowable at a = 50 mm 53.5625851 MPa, at 10 mm 285.974754 MPa.
//!   m = 2, C = 1e-10: N = ln(ac / a0) / (C (S sqrt(pi))²) = 1 067 955.0643. R = -1, range 100: largest 50 MPa, N = 7 388 816.783.
//!   The same C in other units: 3.162277660168379e-13 (mm/cycle, MPa*sqrt(mm)) and 5.223646834005272e-10 (in/cycle, ksi*sqrt(in)) are 1e-11.
//!   dK at a0 = 1 mm: 100 sqrt(pi 0.001) = 5.604991 MPa*sqrt(m); at 2 mm 7.926655.

use std::process::Command;

mod common;
use common::TempDir;

fn base(case: &str, extra: &str) -> String {
    format!("Statics crack 1\ntitle = invented test plate\ncase = {case}\ninitial size = 1 mm\nstress range = 100 MPa\nR = 0.1\nC = 1e-11\nC units = m/cycle, MPa*sqrt(m)\nparis exponent = 3\ntoughness = 60 MPa*sqrt(m)\nlimit stress = 200 MPa\n{extra}end of the crack\n")
}

fn wide(extra: &str) -> String {
    base("wide plate", &format!("yield strength = 400 MPa\n{extra}"))
}

fn centre(extra: &str) -> String {
    base("centre crack", &format!("width = 100 mm\nyield strength = 400 MPa\n{extra}"))
}

fn edge(extra: &str) -> String {
    base("edge crack", &format!("width = 50 mm\n{extra}"))
}

fn run(t: &TempDir, text: &str, more: &[&str]) -> (i32, String, String) {
    let f = t.write("c.crack", text);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("crack").arg(&f).args(more).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn json(t: &TempDir, text: &str) -> (i32, serde_json::Value) {
    let (c, out, err) = run(t, text, &["--json"]);
    (c, serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}")))
}

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol * b.abs().max(1e-300), "{a} is not {b}");
}

fn f(v: &serde_json::Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"))
}

fn check<'a>(j: &'a serde_json::Value, name: &str) -> &'a serde_json::Value {
    j["checks"].as_array().unwrap().iter().find(|c| c["check"].as_str().unwrap().contains(name)).unwrap_or_else(|| panic!("no check {name}: {j}"))
}

#[test]
fn a_wide_plate_grows_to_the_critical_size_and_the_integration_meets_the_closed_form() {
    let t = TempDir::new("crack-wide");
    let (c, j) = json(&t, &wide(""));
    assert_eq!(c, 0, "{j}");
    near(f(&j["critical_size_m"]), 0.028_647_889_756_541_16, 1e-12);
    near(f(&j["closed_form_cycles"]), 923_602.097_911_495_8, 1e-12);
    near(f(&j["integration_cycles"]), 923_602.097_911_495_8, 1e-9);
    near(f(&j["life_initial_to_critical_cycles"]), 923_602.097_911_495_8, 1e-9);
    near(f(&j["delta_k_initial_mpa_sqrt_m"]), 5.604_991_216_397_929, 1e-12);
    assert_eq!(j["critical_size_by"], "fracture toughness");
    let (c, text, _) = run(&t, &wide(""), &[]);
    assert!(c == 0 && text.contains("Critical size at the limit stress: 28.65 mm") && text.contains("Closed form for the wide plate: 923602 cycles, integration 923602 cycles, they agree"), "{text}");
    // The exponent 2 has a closed form of its own, with a logarithm.
    let (c, j) = json(&t, &wide("").replace("C = 1e-11", "C = 1e-10").replace("paris exponent = 3", "paris exponent = 2"));
    assert_eq!(c, 0, "{j}");
    near(f(&j["closed_form_cycles"]), 1_067_955.064_335_641, 1e-12);
    near(f(&j["integration_cycles"]), 1_067_955.064_335_641, 1e-9);
}

#[test]
fn residual_strength_and_the_inspection_interval_of_a_wide_plate() {
    let t = TempDir::new("crack-resid");
    let (c, j) = json(&t, &wide("residual size = 10 mm\ndetectable size = 2 mm\nscatter factor = 2\nrequired life = 900000 cycles\nplanned interval = 290000 cycles\n"));
    assert_eq!(c, 0, "{j}");
    near(f(&j["residual_allowable_mpa"]), 338.513_750_128_653_8, 1e-12);
    let r = check(&j, "residual");
    near(f(&r["margin"]), 0.692_568_750_643_269, 1e-9);
    near(f(&j["life_detectable_to_critical_cycles"]), 590_931.435_121_664_2, 1e-9);
    near(f(&j["inspection_interval_cycles"]), 295_465.717_560_832_1, 1e-9);
    near(f(&check(&j, "required life")["margin"]), 923_602.097_911_495_8 / 900_000. - 1., 1e-9);
    near(f(&check(&j, "planned interval")["margin"]), 295_465.717_560_832_1 / 290_000. - 1., 1e-9);
    // A required life above the growth life fails, and so does an interval that is planned too long.
    let (c, j) = json(&t, &wide("required life = 1000000 cycles\n"));
    assert_eq!(c, 3, "{j}");
    assert_eq!(check(&j, "required life")["result"], "FAIL");
    let (c, j) = json(&t, &wide("detectable size = 2 mm\nscatter factor = 2\nplanned interval = 300000 cycles\n"));
    assert_eq!(c, 3, "{j}");
    assert_eq!(check(&j, "planned interval")["result"], "FAIL");
    // A residual size past the critical size has no strength at the limit load.
    let (c, j) = json(&t, &wide("residual size = 30 mm\n"));
    assert_eq!(c, 3, "{j}");
    assert!(f(&check(&j, "residual")["margin"]) < 0.);
    // A crack that is critical at the start fails.
    let (c, j) = json(&t, &wide("").replace("initial size = 1 mm", "initial size = 30 mm"));
    assert_eq!(c, 3, "{j}");
    assert_eq!(check(&j, "initial crack")["result"], "FAIL");
}

#[test]
fn a_centre_crack_uses_the_secant_correction_and_the_net_section() {
    let t = TempDir::new("crack-centre");
    let (c, j) = json(&t, &centre("residual size = 10 mm\ndetectable size = 2 mm\nscatter factor = 1\n"));
    assert_eq!(c, 0, "{j}");
    near(f(&j["critical_size_m"]), 0.022_046_740_489_115_087, 1e-9);
    assert_eq!(j["critical_size_by"], "fracture toughness");
    near(f(&j["life_initial_to_critical_cycles"]), 866_398.806_564_899_5, 1e-8);
    near(f(&j["life_detectable_to_critical_cycles"]), 534_240.305_009_227_8, 1e-8);
    near(f(&j["residual_allowable_by_toughness_mpa"]), 330.125_807_722_229_8, 1e-9);
    near(f(&j["residual_allowable_net_section_mpa"]), 320., 1e-12);
    near(f(&check(&j, "residual")["margin"]), 0.6, 1e-9);
    assert!(j["checks"].as_array().unwrap().iter().all(|c| c["check"] != "net section collapse"), "{j}");
    // Yield 250: the net section yields at 10 mm, before the toughness is reached.
    let c250 = |extra: &str| json(&t, &centre(extra).replace("yield strength = 400 MPa", "yield strength = 250 MPa"));
    let (c, j) = c250("detectable size = 2 mm\nscatter factor = 1\n");
    assert_eq!(c, 0, "{j}");
    near(f(&j["critical_size_m"]), 0.01, 1e-12);
    assert_eq!(j["critical_size_by"], "net section yield");
    near(f(&j["life_initial_to_critical_cycles"]), 768_130.186_682_074_3, 1e-8);
    near(f(&j["life_detectable_to_critical_cycles"]), 435_971.685_126_660_2, 1e-8);
    // At exactly the limit load toughness and yielding together do not carry it; a little more crack fails by itself.
    let (c, j) = c250("residual size = 10 mm\n");
    assert_eq!(c, 5, "{j}");
    assert_eq!(check(&j, "residual")["result"], "Not checked");
    near(f(&j["residual_allowable_mpa"]), 200., 1e-9);
    // Yield 400 and 20 mm: 215.3 MPa by toughness and 240 by the net section, but 182.0 together.
    let (c, j) = json(&t, &centre("residual size = 20 mm\n"));
    assert_eq!(c, 5, "{j}");
    assert!(check(&j, "residual")["detail"].as_str().unwrap().contains("together give 182 MPa"), "{j}");
    let (c, j) = c250("residual size = 10.5 mm\n");
    assert_eq!(c, 3, "{j}");
    near(f(&check(&j, "residual")["margin"]), 197.5 / 200. - 1., 1e-9);
    // A limit stress at yield leaves no crack that the net section carries.
    let (c, j) = json(&t, &centre("").replace("yield strength = 400 MPa", "yield strength = 200 MPa"));
    assert_eq!(c, 3, "{j}");
    // The correction stops at 2a/W = 0.6 (30 mm here): past it is Not checked.
    let (c, j) = json(&t, &centre("residual size = 35 mm\n"));
    assert_eq!(c, 5, "{j}");
    assert_eq!(check(&j, "residual")["result"], "Not checked");
    // Tougher than the correction reaches: the critical size is Not checked, and so is the life.
    let (c, j) = json(&t, &centre("required life = 1000 cycles\n").replace("toughness = 60", "toughness = 600").replace("yield strength = 400 MPa", "yield strength = 4000 MPa"));
    assert_eq!(c, 5, "{j}");
    assert!(j["critical_size_m"].is_null() && j["life_initial_to_critical_cycles"].is_null(), "{j}");
    assert_eq!(check(&j, "required life")["result"], "Not checked");
}

#[test]
fn an_edge_crack_uses_the_polynomial_and_never_passes_without_the_net_section() {
    let t = TempDir::new("crack-edge");
    let (c, j) = json(&t, &edge("detectable size = 2 mm\nscatter factor = 1\n"));
    // Net section collapse of the ligament is not worked out: Not checked, exit 5, never PASS.
    assert_eq!(c, 5, "{j}");
    assert_eq!(check(&j, "net section")["result"], "Not checked");
    near(f(&j["critical_size_m"]), 0.012_609_641_024_038_857, 1e-9);
    near(f(&j["life_initial_to_critical_cycles"]), 522_591.058_517_094_6, 1e-8);
    near(f(&j["life_detectable_to_critical_cycles"]), 286_885.845_083_975_1, 1e-8);
    assert_eq!(j["result"], "not checked");
    // The polynomial at x = 0.5 and 0.1, through the residual strength.
    let w100 = |size: &str| json(&t, &base("edge crack", &format!("width = 100 mm\nresidual size = {size}\n")));
    let (_, j) = w100("50 mm");
    near(f(&j["residual_allowable_by_toughness_mpa"]), 53.562_585_050_182_506, 1e-9);
    let (_, j) = w100("10 mm");
    near(f(&j["residual_allowable_by_toughness_mpa"]), 285.974_754_252_195_77, 1e-9);
    // A toughness that is not enough fails even though the net section is not checked.
    let (c, j) = json(&t, &edge("residual size = 5 mm\n").replace("toughness = 60", "toughness = 20"));
    assert_eq!(c, 3, "{j}");
    near(f(&j["residual_allowable_mpa"]), 134.809_791_986_588_92, 1e-9);
    assert_eq!(check(&j, "residual")["result"], "FAIL");
    // 0.6 of the width is the last size: past it is Not checked.
    let (c, j) = json(&t, &edge("residual size = 31 mm\n"));
    assert_eq!(c, 5, "{j}");
    assert_eq!(check(&j, "residual")["result"], "Not checked");
}

#[test]
fn the_units_of_c_are_asked_for_in_full_and_the_same_c_in_other_units_gives_the_same_life() {
    let t = TempDir::new("crack-units");
    let (_, want) = json(&t, &wide(""));
    let life = f(&want["life_initial_to_critical_cycles"]);
    let mm = wide("").replace("C = 1e-11", "C = 3.162277660168379e-13").replace("m/cycle, MPa*sqrt(m)", "mm/cycle, MPa*sqrt(mm)");
    let (c, j) = json(&t, &mm);
    assert_eq!(c, 0, "{j}");
    near(f(&j["life_initial_to_critical_cycles"]), life, 1e-9);
    near(f(&j["paris_c_si"]), 1e-11, 1e-9);
    let inch = wide("").replace("C = 1e-11", "C = 5.223646834005272e-10").replace("m/cycle, MPa*sqrt(m)", "in/cycle, ksi*sqrt(in)");
    let (c, j) = json(&t, &inch);
    assert_eq!(c, 0, "{j}");
    near(f(&j["life_initial_to_critical_cycles"]), life, 1e-9);
    // The toughness may be typed in other units too.
    let (_, j) = json(&t, &wide("").replace("toughness = 60 MPa*sqrt(m)", "toughness = 54.6034 ksi*sqrt(in)"));
    near(f(&j["critical_size_m"]), 0.028_647_9, 1e-4);
    // Without the units, or with C in a unit that is not known, nothing runs.
    for (text, why) in [
        (wide("").replace("C units = m/cycle, MPa*sqrt(m)\n", ""), "\"c units\" is missing"),
        (wide("").replace("m/cycle, MPa*sqrt(m)", "m/cycle"), "two parts"),
        (wide("").replace("m/cycle, MPa*sqrt(m)", "m, MPa*sqrt(m)"), "m/cycle, mm/cycle or in/cycle"),
        (wide("").replace("m/cycle, MPa*sqrt(m)", "ft/cycle, MPa*sqrt(m)"), "not known"),
        (wide("").replace("m/cycle, MPa*sqrt(m)", "m/cycle, MPa*m"), "unit of dK"),
        (wide("").replace("paris exponent = 3", "paris exponent = 1e-11").replace("C = 1e-11", "C = 3"), "wrong way round"),
        (wide("").replace("paris exponent = 3", "paris exponent = 20"), "between 1 and 10"),
        (wide("").replace("toughness = 60 MPa*sqrt(m)", "toughness = 60"), "needs a number, a space and its unit"),
        (wide("").replace("toughness = 60 MPa*sqrt(m)", "toughness = 60 MPa"), "not known"),
    ] {
        let (c, out, err) = run(&t, &text, &[]);
        assert!(c == 2 && out.is_empty() && err.starts_with("refused:") && err.contains(why), "{why}: exit {c}, {err}");
    }
    // A C of an impossible size (a slip of units) is Not checked, with the reason, and never a pass.
    let (c, j) = json(&t, &wide("required life = 1000 cycles\n").replace("C = 1e-11", "C = 1e-3"));
    assert_eq!(c, 5, "{j}");
    assert_eq!(check(&j, "required life")["result"], "Not checked");
    assert!(check(&j, "required life")["detail"].as_str().unwrap().contains("units of C may be wrong"), "{j}");
}

#[test]
fn a_negative_r_counts_only_the_tension_and_a_threshold_stops_growth() {
    let t = TempDir::new("crack-r");
    let (c, j) = json(&t, &wide("").replace("R = 0.1", "R = -1"));
    assert_eq!(c, 0, "{j}");
    near(f(&j["largest_stress_mpa"]), 50., 1e-12);
    near(f(&j["life_initial_to_critical_cycles"]), 7_388_816.783_302_866, 1e-8);
    // dK of 5.605 at the start: a threshold above it means no growth, and that passes a required life.
    let (c, j) = json(&t, &wide("threshold = 8 MPa*sqrt(m)\nrequired life = 1000000000 cycles\n"));
    assert_eq!(c, 0, "{j}");
    assert!(j["life_initial_to_critical_cycles"].is_null() && j["life_not_worked_out"].is_null(), "{j}");
    assert_eq!(check(&j, "required life")["result"], "PASS");
    let (_, text, _) = run(&t, &wide("threshold = 8 MPa*sqrt(m)\n"), &[]);
    assert!(text.contains("no growth (at or below the threshold)"), "{text}");
    // A threshold under it changes nothing.
    let (_, j) = json(&t, &wide("threshold = 5 MPa*sqrt(m)\n"));
    near(f(&j["life_initial_to_critical_cycles"]), 923_602.097_911_495_8, 1e-9);
    // R of 1 or more and a largest stress above the limit stress are refused.
    for (text, why) in [(wide("").replace("R = 0.1", "R = 1"), "below 1"), (wide("").replace("limit stress = 200 MPa", "limit stress = 100 MPa"), "above the limit stress")] {
        let (c, _, err) = run(&t, &text, &[]);
        assert!(c == 2 && err.contains(why), "{why}: {err}");
    }
}

#[test]
fn bad_input_is_refused_with_its_line_and_never_dropped() {
    let t = TempDir::new("crack-bad");
    let good = centre("residual size = 10 mm\ndetectable size = 2 mm\nscatter factor = 2\n");
    assert_eq!(run(&t, &good, &[]).0, 0);
    let cases: Vec<(String, &str)> = vec![
        (String::new(), "empty"),
        (good.replace("Statics crack 1", "Statics laminate 1"), "not a crack file"),
        (good.replace("end of the crack\n", ""), "may be cut"),
        (good.replace("case = centre crack", "case = round crack"), "not known"),
        (good.replace("width = 100 mm\n", ""), "\"width\" is missing"),
        (wide("width = 100 mm\n"), "no width"),
        (good.replace("initial size = 1 mm\n", ""), "\"initial size\" is missing"),
        (good.replace("initial size = 1 mm", "initial size = 1"), "has no unit"),
        (good.replace("initial size = 1 mm", "initial size = 0 mm"), "more than 0"),
        (good.replace("initial size = 1 mm", "initial size = 1,5 mm"), "comma"),
        (good.replace("stress range = 100 MPa", "stress range = nan MPa"), "number"),
        (good.replace("C = 1e-11", "C = -1e-11"), "more than 0"),
        (good.replace("R = 0.1\n", ""), "\"r\" is missing"),
        (good.replace("toughness = 60 MPa*sqrt(m)\n", ""), "\"toughness\" is missing"),
        (good.replace("yield strength = 400 MPa\n", ""), "\"yield strength\" is missing"),
        (good.replace("scatter factor = 2\n", ""), "\"scatter factor\" is missing"),
        (good.replace("detectable size = 2 mm\nscatter factor = 2\n", "scatter factor = 2\n"), "no detectable size"),
        (good.replace("scatter factor = 2", "scatter factor = 0"), "more than 0"),
        (good.replace("end of the crack", "required life = 10 hours\nend of the crack"), "number and the word cycles"),
        (good.replace("end of the crack", "planned interval = 1000 cycles\nend of the crack").replace("detectable size = 2 mm\nscatter factor = 2\n", ""), "planned interval was given"),
        (good.replace("limit stress = 200 MPa", "limit stress = 200 MPa\nlimit stress = 250 MPa"), "twice"),
        (good.replace("title =", "colour = red\ntitle ="), "not known"),
    ];
    for (text, why) in cases {
        let (c, out, err) = run(&t, &text, &[]);
        assert!(c == 2 && out.is_empty() && err.starts_with("refused:") && err.contains(why), "{why}: exit {c}, {err}");
    }
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(["crack", "/nonexistent/x.crack"]).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn a_wide_plate_near_its_yield_strength_is_no_pass() {
    let t = TempDir::new("crack-yield");
    // No yield strength, no pass.
    let (c, j) = json(&t, &wide("").replace("yield strength = 400 MPa\n", ""));
    assert_eq!(c, 5, "{j}");
    assert_eq!(check(&j, "yielding at the crack tip")["result"], "Not checked");
    // Yield 250: at 166.67 MPa the size is (60 / 166.67)^2 / pi = 41.25 mm, and the line reaches 200 MPa at 3 x 41.25 x 0.2 = 24.75 mm, under 28.65.
    let (c, j) = json(&t, &wide("").replace("yield strength = 400", "yield strength = 250"));
    assert_eq!(c, 5, "{j}");
    assert!(check(&j, "yielding at the crack tip")["detail"].as_str().unwrap().contains("24.75 mm"), "{j}");
    // A life to that size is no pass, and neither is a first crack between the two sizes.
    let (_, j) = json(&t, &wide("required life = 900000 cycles\n").replace("yield strength = 400", "yield strength = 250").replace("initial size = 1 mm", "initial size = 1.01 mm"));
    assert_eq!(check(&j, "required life")["result"], "Not checked");
    let (_, j) = json(&t, &wide("").replace("yield strength = 400", "yield strength = 250").replace("initial size = 1 mm", "initial size = 26 mm"));
    assert_eq!(check(&j, "initial crack")["result"], "Not checked");
    let (c, j) = json(&t, &wide("").replace("yield strength = 400", "yield strength = 190"));
    assert_eq!(c, 3, "{j}");
}
