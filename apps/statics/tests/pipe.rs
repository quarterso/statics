//! Row 148: pressure drop in a pipe or a duct. Worked by hand (Darcy-Weisbach, Colebrook; textbooks, not opened), and the numbers were
//! also iterated outside the program:
//!   Water in 50 mm steel: Q = 2 L/s, rho 998, mu 0.001, roughness 0.045 mm, 10 m. A = 1.963495e-3 m², v = 1.018592 m/s, Re = 50 827.7,
//!   rr = 0.045 / 50 = 9e-4. Colebrook: s = 1/√f = 6.497294, f = 0.0236884 (Haaland, an approximation, gives 0.0233922, 1.27 % lower).
//!   Δp = f·(L / D)·rho·v² / 2 = 0.0236884 · 200 · 998 · 1.037 / 2 · ... = 2452.8 Pa. With fittings K = 2.5: + 2.5 · 998 · 1.0375 / 2 = 1294.3 Pa, 3747.1 Pa.
//!   Laminar: oil rho 900, mu 0.1, d 20 mm, Q 0.1 L/s, 5 m: v = 0.31831, Re = 57.296, f = 64 / Re = 1.11701, Δp = 12 732.4 Pa; the second way,
//!   Hagen-Poiseuille 128·mu·L·Q / (pi·d⁴) = 128·0.1·5·1e-4 / (pi·1.6e-7) = 12 732.4 Pa.
//!   Duct 200 x 100 mm, air rho 1.2, mu 1.8e-5, Q = 0.5 m³/s, 10 m: D_h = 2·0.2·0.1 / 0.3 = 0.13333 m, v = 25 m/s, Re = 222 222, f = 0.017736,
//!   Δp = 498.8 Pa, 0.49 % of 101.325 kPa.

use std::process::Command;

use quarter_report::limits::Answer;
use statics::sheet::{Check, Made, Sheet};
use statics::sums::{full, start, Field, Notes, Out, SUMS};

mod common;
use common::TempDir;

fn sum() -> &'static statics::sums::Sum {
    SUMS.iter().find(|s| s.id == "pipe").expect("the sum Pressure drop in a pipe or duct")
}

fn try_full(more: &[(&str, &str)]) -> Result<(Vec<Out>, Notes), String> {
    let s = sum();
    let given = |f: &str| more.iter().find(|g| g.0 == f).map(|g| g.1.to_string()).unwrap_or_else(|| s.fields.iter().find(|x: &&Field| x.id == f).map(start).unwrap_or_default());
    full(s, &given, None)
}

fn try_of(more: &[(&str, &str)]) -> Result<Vec<Out>, String> {
    try_full(more).map(|r| r.0)
}

fn get(v: &[Out], id: &str) -> f64 {
    v.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("no {id}")).value
}

#[track_caller]
fn near(got: f64, want: f64, part: f64) {
    assert!((got - want).abs() <= part * want.abs().max(1e-12), "Statics has {got}, by hand {want}");
}

const LAMINAR: [(&str, &str); 6] = [("d", "20 mm"), ("len", "5 m"), ("q", "0.1 L/s"), ("rho", "900 kg/m³"), ("mu", "0.1 Pa·s"), ("eps", "0.045 mm")];
const DUCT: [(&str, &str); 8] = [("shape", "1"), ("w", "200 mm"), ("ht", "100 mm"), ("len", "10 m"), ("q", "500 L/s"), ("rho", "1.2 kg/m³"), ("mu", "1.8e-5 Pa·s"), ("eps", "0.045 mm")];

#[test]
fn a_turbulent_pipe_is_worked_by_colebrook_with_its_reynolds_number_by_hand() {
    let v = try_of(&[]).unwrap();
    near(get(&v, "speed"), 1.018592, 1e-6);
    near(get(&v, "re"), 50_827.72, 1e-6);
    let (re, rr) = (get(&v, "re"), 0.045 / 50.);
    near(get(&v, "f"), 0.0236884, 1e-5);
    // The equation itself, with the f that came out: 1/√f + 2·log10(rr/3.7 + 2.51 / (Re·√f)) = 0.
    let f = get(&v, "f");
    assert!((1. / f.sqrt() + 2. * (rr / 3.7 + 2.51 / (re * f.sqrt())).log10()).abs() < 1e-10);
    // An approximation is not what is used: Haaland is 1.3 % away.
    let haaland = (-1.8 * ((rr / 3.7).powf(1.11) + 6.9 / re).log10()).powi(-2);
    assert!((f / haaland - 1.).abs() > 0.01 && (f / haaland - 1.).abs() < 0.02, "{f} {haaland}");
    near(get(&v, "drop"), 2452.82, 1e-5);
    assert!(v.iter().all(|o| o.id != "fittings"));
    let w = try_of(&[("fit", "2.5")]).unwrap();
    near(get(&w, "fittings"), 1294.317, 1e-5);
    near(get(&w, "drop"), 3747.137, 1e-5);
    // Other units, the same pipe: 2 L/s is 7.2 m³/h, 50 mm is 1.9685 in.
    near(get(&try_of(&[("q", "7.2 m³/h"), ("d", "0.05 m")]).unwrap(), "drop"), 2452.82, 1e-5);
}

#[test]
fn a_laminar_pipe_is_64_over_re_and_agrees_with_hagen_poiseuille() {
    let v = try_of(&LAMINAR).unwrap();
    near(get(&v, "re"), 57.2958, 1e-6);
    near(get(&v, "f"), 64. / 57.29577951, 1e-8);
    near(get(&v, "drop"), 12_732.395, 1e-6);
    near(get(&v, "drop"), 128. * 0.1 * 5. * 1e-4 / (std::f64::consts::PI * 0.02f64.powi(4)), 1e-9);
    // The roughness does not matter in laminar flow.
    let mut smooth = LAMINAR.to_vec();
    smooth.retain(|x| x.0 != "eps");
    smooth.push(("eps", "0"));
    near(get(&try_of(&smooth).unwrap(), "drop"), 12_732.395, 1e-6);
}

#[test]
fn between_2300_and_4000_nothing_is_worked_out_and_the_regime_is_named_on_both_sides() {
    // Water in 50 mm: Q for Re = 2500 is 0.09837 L/s, for Re = 2000 it is 0.0787 L/s, for 5000 it is 0.1967 L/s.
    let (outs, notes) = try_full(&[("q", "0.09837 L/s")]).unwrap();
    assert!(outs.iter().all(|o| o.id != "drop" && o.id != "f"), "{:?}", outs.iter().map(|o| o.id).collect::<Vec<_>>());
    assert!((get(&outs, "re") - 2500.).abs() < 1. && notes.stop("drop").unwrap().contains("between 2300 and 4000"));
    let (outs, notes) = try_full(&[("q", "0.0787 L/s")]).unwrap();
    assert!(outs.iter().any(|o| o.id == "drop") && notes.said.iter().any(|s| s.starts_with("Laminar")));
    let (outs, notes) = try_full(&[("q", "0.1967 L/s")]).unwrap();
    assert!(outs.iter().any(|o| o.id == "drop") && notes.said.iter().any(|s| s.starts_with("Turbulent")));
    // Just inside the middle zone on both sides, and just outside it.
    let at = |re: f64| format!("{} L/s", re / (998. * 0.05 / 0.001) * std::f64::consts::PI * 0.05 * 0.05 / 4. * 1000.);
    let has_drop = |re: f64| try_of(&[("q", at(re).as_str())]).unwrap().iter().any(|o| o.id == "drop");
    assert!(!has_drop(2300.5) && !has_drop(3999.5), "inside 2300 to 4000 nothing is worked");
    assert!(has_drop(2299.5) && has_drop(4000.5), "outside it the drop is worked");
}

#[test]
fn a_duct_goes_by_its_hydraulic_diameter_with_its_error_said_and_a_slender_one_is_not_worked() {
    let v = try_of(&DUCT).unwrap();
    near(get(&v, "dh"), 0.133333, 1e-5);
    near(get(&v, "speed"), 25., 1e-9);
    near(get(&v, "re"), 222_222.2, 1e-6);
    near(get(&v, "f"), 0.017736, 1e-4);
    near(get(&v, "drop"), 498.82, 1e-4);
    let (_, notes) = try_full(&DUCT).unwrap();
    assert!(notes.doubt("drop").unwrap().0 >= 0.15 && notes.doubt("drop").unwrap().1.contains("hydraulic diameter"));
    // A round pipe has no such doubt.
    assert!(try_full(&[]).unwrap().1.doubt("drop").is_none());
    // 500 x 100 is 5 to 1: past the limit of 4 to 1. 400 x 100 is exactly 4 to 1 and holds.
    let wide = |w: &'static str| try_full(&[("shape", "1"), ("w", w), ("ht", "100 mm"), ("q", "500 L/s"), ("rho", "1.2"), ("mu", "1.8e-5")]).unwrap().1;
    assert!(wide("500 mm").stop("drop").unwrap().contains("5 times as wide"));
    assert!(wide("400 mm").stop("drop").is_none());
    // Turned by a quarter it is the same duct.
    let a = try_of(&[("shape", "1"), ("w", "300 mm"), ("ht", "100 mm"), ("q", "500 L/s")]).unwrap();
    let b = try_of(&[("shape", "1"), ("w", "100 mm"), ("ht", "300 mm"), ("q", "500 L/s")]).unwrap();
    assert_eq!(get(&a, "drop"), get(&b, "drop"));
}

#[test]
fn a_gas_is_worked_only_for_a_small_pressure_change_and_a_wall_too_rough_is_not_worked() {
    let air = |l: &'static str| { let mut g = DUCT.to_vec(); g.retain(|x| x.0 != "len"); g.extend([("fluid", "1"), ("pabs", "101.325 kPa"), ("len", l)]); try_full(&g).unwrap() };
    let (outs, notes) = air("10 m");
    near(get(&outs, "drop") / 101_325., 0.0049230, 1e-3);
    assert!(notes.stops.is_empty() && notes.said.iter().any(|s| s.contains("A gas, taken as of one density")));
    // 2000 m of it is 99 kPa of 101: far over a tenth.
    let (_, notes) = air("2000 m");
    assert!(notes.stop("drop").unwrap().contains("absolute pressure"));
    // 10 m³/s through 10 mm of it is 500 m/s: a drop of some 200 Pa, and the dynamic pressure 1.2 · 500² / 2 = 150 kPa is over the pressure itself.
    let mut fast = DUCT.to_vec();
    fast.retain(|x| x.0 != "len" && x.0 != "q");
    fast.extend([("fluid", "1"), ("pabs", "101.325 kPa"), ("len", "10 mm"), ("q", "10 m³/s")]);
    assert!(try_full(&fast).unwrap().1.stop("drop").unwrap().contains("dynamic pressure"));
    // The absolute pressure is needed for a gas, and not for a liquid.
    let mut g = DUCT.to_vec();
    g.push(("fluid", "1"));
    g.push(("pabs", ""));
    assert!(try_of(&g).is_err());
    assert!(try_of(&[("pabs", "")]).is_ok());
    // Roughness of 3 mm in 50 mm is 6 %: past the Moody chart at 5 %. 2.5 mm is exactly 5 % and holds.
    assert!(try_full(&[("eps", "3 mm")]).unwrap().1.stop("drop").unwrap().contains("Colebrook"));
    assert!(try_full(&[("eps", "2.5 mm")]).unwrap().1.stop("drop").is_none());
    // A smooth wall is a typed 0, and a blank is not.
    assert!(try_of(&[("eps", "0")]).is_ok() && try_of(&[("eps", "")]).is_err() && try_of(&[("eps", "-0.1 mm")]).unwrap_err().contains("less than 0"));
}

#[test]
fn a_blank_or_a_zero_is_never_a_stand_in_and_the_fittings_stay_open_until_they_are_typed() {
    for id in ["d", "len", "q", "rho", "mu", "eps"] {
        for bad in ["", "abc", "5 parsecs"] {
            assert!(try_of(&[(id, bad)]).is_err(), "{id} {bad}");
        }
    }
    for id in ["d", "len", "q", "rho", "mu"] {
        assert!(try_of(&[(id, "0")]).unwrap_err().contains("greater than 0"), "{id}");
    }
    assert!(try_of(&[("fit", "abc")]).is_err());
    assert!(try_full(&[]).unwrap().1.missed.iter().any(|m| m.id == "fit"));
    assert!(try_full(&[("fit", "0")]).unwrap().1.missed.iter().all(|m| m.id != "fit"));
}

fn sheet(given: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut c = Check::new("pipe");
    for (k, v) in [("d", "50 mm"), ("len", "10 m"), ("q", "2 L/s"), ("rho", "998 kg/m³"), ("mu", "0.001 Pa·s"), ("eps", "0.045 mm"), ("fit", "0")].iter().chain(given) {
        c.given.insert(k, v.to_string());
    }
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    Sheet { title: "Cooling water".into(), by: "A. Person".into(), made: Made::known(0), checks: vec![c], ..Sheet::default() }
}

fn first(s: &Sheet, what: &str) -> quarter_report::limits::Verdict {
    s.judge(0).verdicts.into_iter().find(|v| v.what == what).unwrap_or_else(|| panic!("no verdict \"{what}\""))
}

const DROP: &str = "Pressure drop, all of it";

#[test]
fn the_sheet_says_pass_fail_with_a_margin_or_not_checked() {
    // 2452.8 Pa: at most 3 kPa holds, at most 2 kPa does not.
    assert_eq!(first(&sheet(&[], &[("drop", "3 kPa")]), DROP).answer, Answer::Held);
    let v = first(&sheet(&[], &[("drop", "2 kPa")]), DROP);
    assert_eq!(v.answer, Answer::Crossed);
    assert!((v.margin().unwrap().amount - (2000. - 2452.82)).abs() < 0.1, "{:?}", v.margin());
    assert_eq!(first(&sheet(&[], &[("speed", "1.5 m/s")]), "Mean speed").answer, Answer::Held);
    // The middle zone, a duct that is too slender, and a blank: not checked.
    assert!(matches!(first(&sheet(&[("q", "0.09837 L/s")], &[("drop", "3 kPa")]), DROP).answer, Answer::NotChecked(w) if w.contains("neither laminar nor turbulent")));
    assert!(matches!(first(&sheet(&[("shape", "1"), ("w", "500 mm"), ("ht", "100 mm")], &[("drop", "3 kPa")]), DROP).answer, Answer::NotChecked(w) if w.contains("5 times")));
    for id in ["d", "len", "q", "rho", "mu", "eps"] {
        let s = sheet(&[(id, "")], &[("drop", "3 kPa")]);
        assert!(s.judge(0).verdicts.iter().all(|v| matches!(v.answer, Answer::NotChecked(_))) && s.judge(0).outs.is_empty(), "{id}");
    }
    // Fittings left blank leave a point open, which a typed 0 does not.
    let names = |s: &Sheet| s.judge(0).verdicts.iter().map(|v| v.what.clone()).collect::<Vec<_>>();
    assert!(names(&sheet(&[("fit", "")], &[("drop", "3 kPa")])).contains(&"Fittings, valves and entries: none were entered".to_string()));
    assert!(!names(&sheet(&[], &[("drop", "3 kPa")])).contains(&"Fittings, valves and entries: none were entered".to_string()));
}

fn check(text: &str, t: &TempDir) -> (Option<i32>, String) {
    let f = t.write("pipe.check", text);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("check").arg(&f).output().unwrap();
    (o.status.code(), String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr))
}

#[test]
fn the_command_reads_a_sheet_of_the_pipe_and_says_pass_fail_or_not_checked() {
    let t = TempDir::new("pipe-cli");
    let closed = |limits: &[(&'static str, &str)]| {
        let mut s = sheet(&[], limits);
        for id in ["rough", "other"] {
            s.checks[0].seen.insert(id, "Pipe schedule PS-2, new steel".into());
        }
        s.to_text()
    };
    let (code, text) = check(&closed(&[("drop", "3 kPa"), ("speed", "2 m/s")]), &t);
    assert!(code == Some(5) && text.matches("[pass]").count() == 2 && text.contains("pressure drop, all of it"), "{code:?} {text}");
    let (code, text) = check(&closed(&[("drop", "2 kPa")]), &t);
    assert!(code == Some(3) && text.contains("[fail]"), "{code:?} {text}");
    let (code, text) = check(&sheet(&[], &[("drop", "3 kPa")]).to_text(), &t);
    assert!(code == Some(5) && text.contains("[not checked]"), "{code:?} {text}");
    let (code, text) = check(&closed(&[("drop", "3 kPa")]).replace("[rho] = 998 kg/m³", "[rho] ="), &t);
    assert!(code != Some(0) && !text.contains("[pass]"), "{code:?} {text}");
}

/// A duct that runs down. 40 x 10 mm, 10 m, 0.2 L/s of oil with 900 kg/m³ and 0.1 Pa·s: v = 0.5 m/s, D_h = 16 mm, Re = 72, f = 64 / 72, and
/// Δp_f = 0.88889·625·112.5 = 62 500 Pa. 6 m down take 900·9.80665·6 = 52 955.9 Pa off, so 9544.1 Pa are left. The friction of a 4 to 1 duct is
/// 72.93 / Re and not 64 / Re (a table of textbooks, not opened): 71 220.7 Pa, and the drop is 18 264.8 Pa. 15 % of the friction are 9375 Pa, 18 919.1 Pa in all.
#[test]
fn the_error_of_a_duct_that_runs_down_is_a_part_of_its_friction() {
    let duct = |dz: &'static str, limit: &'static str| sheet(&[("shape", "1"), ("w", "40 mm"), ("ht", "10 mm"), ("q", "0.2 L/s"), ("rho", "900 kg/m³"), ("mu", "0.1 Pa·s"), ("dz", dz)], &[("drop", limit)]);
    let s = duct("-6 m", "15 kPa");
    let v = first(&s, DROP);
    near(v.value.unwrap(), 9544.09, 1e-5);
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("runs down")), "{:?}", v.answer);
    let j = s.judge(0);
    near(j.notes.worst(j.outs.iter().find(|o| o.id == "drop").unwrap()).unwrap().0, 18_919.09, 1e-5);
    assert_eq!(first(&duct("-6 m", "20 kPa"), DROP).answer, Answer::Held);
    assert_eq!(first(&duct("-6 m", "9 kPa"), DROP).answer, Answer::Crossed);
    // 7.2 m down: 62 500 − 63 547.1 = −1047.1 Pa, and up to −1047.1 + 9375 = 8327.9 Pa with the error: 5 kPa are not a pass, and 10 kPa are one.
    // 8.5 m down: 62 500 − 75 020.9 = −12 520.9 Pa, still below 0 with the error.
    assert!(matches!(&first(&duct("-7.2 m", "5 kPa"), DROP).answer, Answer::NotChecked(w) if w.contains("runs down")));
    let v = first(&duct("-7.2 m", "10 kPa"), DROP);
    assert!(v.answer == Answer::Held && v.found.contains("up to"), "{v:?}");
    let j = duct("-7.2 m", "10 kPa").judge(0);
    near(j.notes.worst(j.outs.iter().find(|o| o.id == "drop").unwrap()).unwrap().0, 8327.9, 1e-4);
    assert_eq!(first(&duct("-8.5 m", "5 kPa"), DROP).answer, Answer::Held);
    // Level, and lifted by 1 m, it is 15 % of all of it as before: 62 500 Pa, and 62 500 + 8825.985 = 71 326.0 Pa.
    for (dz, all) in [("0 m", 62_500.), ("1 m", 71_325.985)] {
        let j = duct(dz, "90 kPa").judge(0);
        near(j.notes.worst(j.outs.iter().find(|o| o.id == "drop").unwrap()).unwrap().0, all * 1.15, 1e-6);
    }
    // A round pipe has no such error, also when it runs down.
    assert!(try_full(&[("dz", "-2 m")]).unwrap().1.doubt("drop").is_none());
}
