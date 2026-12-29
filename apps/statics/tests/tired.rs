//! Job 60: fatigue of any part. Endurance limit, Marin factors and the Goodman line, from the file of a sheet to the words.
//!
//! The example of samples/fatigue.check, by hand. 25 x 16 mm, S_u 590 MPa, 90 to -30 MPa, K_t 1.8, q 0.8, 99 %.
//!   K_f = 1 + 0.8·0.8 = 1.64. S_0 = 295 MPa. k_a = 3.04·590^-0.217 = 0.7614. d_e = 0.808·√(25·16) = 16.16 mm,
//!   k_b = 1.24·16.16^-0.107 = 0.9207. k_c = 1, k_d = 1, k_e = 1 − 0.08·2.326 = 0.8139.
//!   S_e = 295·0.7614·0.9207·0.8139 = 168.3 MPa. σ_a = 1.64·60 = 98.4, σ_m = 1.64·30 = 49.2 MPa.
//!   n = 1 / (98.4 / 168.3 + 49.2 / 590) = 1.497. First cycle: 490 / (1.64·90) = 3.320.

mod common;

use common::TempDir;
use quarter_report::limits::{Answer, Verdict};
use statics::sample::TIRED;
use statics::sheet::{Judged, Now, Sheet};
use std::process::Command;

fn statics(text: &str) -> (i32, String) {
    let d = TempDir::new(&format!("tired-{}", &quarter_report::sha256(text.as_bytes())[..12]));
    let f = d.write("part.check", text);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("check").arg(f).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr))
}

/// The sample with other values, by the names in the brackets or at the start of a line.
fn with(changes: &[(&str, &str)]) -> String {
    let mut lines: Vec<String> = TIRED.lines().map(String::from).collect();
    for (k, v) in changes {
        let key = format!("[{k}] =");
        let at = lines.iter().position(|l| l.contains(&key) || l.starts_with(&format!("{k} =")));
        match at {
            Some(n) if lines[n].contains(&key) => lines[n] = format!("x {key} {v}"),
            Some(n) => lines[n] = format!("{k} = {v}"),
            None => {
                let end = lines.iter().position(|l| l.starts_with("end of")).unwrap();
                lines.insert(end, format!("x {key} {v}"));
            }
        }
    }
    lines.join("\n") + "\n"
}

fn judge(changes: &[(&str, &str)]) -> Judged {
    Sheet::read(with(changes).as_bytes()).unwrap().judge(0)
}

fn value(j: &Judged, id: &str) -> f64 {
    j.outs.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("no {id}: {j:?}")).value
}

#[track_caller]
fn near(a: f64, b: f64, part: f64) {
    assert!((a / b - 1.).abs() <= part, "{a} and not {b}");
}

fn of<'a>(j: &'a Judged, what: &str) -> &'a Verdict {
    j.verdicts.iter().find(|v| v.what.starts_with(what)).unwrap_or_else(|| panic!("no {what}: {:?}", j.verdicts))
}

#[track_caller]
fn not(j: &Judged, why: &str) {
    let v = of(j, "Safety factor, fatigue");
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains(why)), "{v:?} does not say \"{why}\"");
}

/// 1.497 is under 1.6: FAIL. Against 1.5 it would be too close to call.
#[test]
fn a_sheet_goes_in_and_every_factor_comes_out() {
    let (code, text) = statics(TIRED);
    assert_eq!(code, 3, "{text}");
    let line = |what: &str| text.lines().find(|l| l.contains(what)).unwrap_or_else(|| panic!("no {what} in {text}"));
    assert!(line("safety factor, fatigue").starts_with("[fail]") && line("safety factor, fatigue").contains("1.497"), "{text}");
    assert!(line("safety factor, yield").starts_with("[pass]") && line("safety factor, yield").contains("3.32"), "{text}");
    assert!(line("weld, corrosion").starts_with("[not checked]"), "{text}");
    let j = judge(&[]);
    for (id, v) in [("notch", 1.64), ("half", 295e6), ("ka", 0.761375), ("de", 16.16), ("kb", 0.920701), ("kc", 1.), ("kd", 1.), ("ke", 0.81392), ("limit", 168.314e6), ("goes", 98.4e6), ("stays", 49.2e6), ("fatigue", 1.49698), ("yield", 3.31978)] {
        near(value(&j, id), v, 1e-5);
    }
    // Each factor names where it is from, also in the saved page.
    let page = quarter_report::page::page(&Sheet::read(TIRED.as_bytes()).unwrap().report(&Now::None, None));
    for w in ["Surface factor k_a", "Shigley table 6-2", "Size factor k_b", "equation 6-19", "equation 6-24", "Load factor k_c", "equation 6-25", "Temperature factor k_d", "Reliability factor k_e", "after Goodman"] {
        assert!(page.contains(w), "the page has no {w}");
    }
}

/// Shigley, 11th edition, solutions of chapter 6. The answers of the book are rounded on the way.
#[test]
fn it_gives_the_answers_of_the_book() {
    let half = ("sure", "50 %");
    // Rotating bar of 25 mm, S_u 570, S_y 310, 317.8 MPa turning round: k_a 0.767, k_b 0.879, S_e 192 MPa, n 0.60, n_y 0.98.
    let j = judge(&[half, ("yield", "310 MPa"), ("su", "570 MPa"), ("shape", "Round, and it rotates"), ("d", "25 mm"), ("top", "317.8 MPa"), ("low", "-317.8 MPa"), ("notch", "Fatigue notch factor Kf"), ("kf", "1")]);
    for (id, v) in [("ka", 0.767), ("kb", 0.879), ("limit", 192e6), ("fatigue", 0.604), ("yield", 0.975)] { near(value(&j, id), v, 2e-3) }
    // Problem 6-25: a flat bar pulled and pushed, 147.4 MPa, K_t 2.44, q 0.83: K_f 2.20, k_a 0.76, S_e 190.6 MPa, n 0.59.
    let j = judge(&[half, ("load", "Axial (pulled or pushed)"), ("top", "147.4 MPa"), ("low", "-147.4 MPa"), ("kt", "2.44"), ("q", "0.83")]);
    for (id, v) in [("notch", 2.195), ("kb", 1.), ("kc", 0.85), ("limit", 190.6e6), ("fatigue", 0.59)] { near(value(&j, id), v, 4e-3) }
    // Hashemite University, chapter 6, page 19: 0 to 100 kN on a 40 mm bar, K_f 1.85, S_ut 630: S_e 218.8 MPa, n 2.21 there, with
    // 620 for 630 in one step. With 630 all through, 3.04·630^-0.217 is 0.7506 and not 0.817 (their older constants, 4.51 and
    // -0.265). The lower one counts: 315·0.7506·0.85 = 200.98, and 1 / (73.6/200.98 + 73.6/630) = 2.070.
    let j = judge(&[half, ("yield", "530 MPa"), ("load", "Axial (pulled or pushed)"), ("shape", "Round, and it does not rotate"), ("d", "40 mm"), ("top", "79.577 MPa"), ("low", "0 MPa"), ("notch", "Fatigue notch factor Kf"), ("kf", "1.85"), ("su", "630 MPa")]);
    near(value(&j, "goes"), 73.609e6, 1e-4);
    near(value(&j, "fatigue"), 2.070, 1e-3);
}

/// Torsion, 80 mm, 450 °C, 90 %, hot-rolled, S_u 570, 60 to -20 MPa, K_t 1.5 without q. k_a = 57.7·570^-0.718 = 0.6060 (the other
/// edition gives 0.6245), k_b = 1.51·80^-0.157 = 0.7589, k_c 0.59, 842 °F: k_d = 0.98 + 0.2947 − 0.44665 = 0.82805, k_e = 0.89696.
/// S_e = 57.44 MPa, τ_a = 1.5·40 = 60, τ_m = 1.5·20 = 30, S_m = 0.67·0.82805·570 = 316.2, n = 0.8776.
#[test]
fn torsion_heat_and_a_rough_surface() {
    let j = judge(&[("yield", "310 MPa"), ("su", "570 MPa"), ("load", "Torsion"), ("shape", "Round, and it does not rotate"), ("d", "80 mm"), ("top", "60 MPa"), ("low", "-20 MPa"), ("kt", "1.5"), ("q", ""), ("surface", "Hot-rolled"), ("heat_c", "450 °C"), ("sure", "90 %"), ("limit yield", "1.5")]);
    for (id, v) in [("notch", 1.5), ("ka", 0.605979), ("kb", 0.758913), ("kc", 0.59), ("kd", 0.828053), ("ke", 0.89696), ("limit", 57.4351e6), ("bears", 316.233e6), ("fatigue", 0.877559)] { near(value(&j, id), v, 1e-5) }
    // The yield strength was typed for a cold part, so a hot one gets no pass for it.
    assert!(matches!(&of(&j, "Safety factor, yield").answer, Answer::NotChecked(w) if w.contains("room temperature")));
}

#[test]
fn compression_and_a_small_part_give_no_bonus() {
    let j = judge(&[("top", "20 MPa"), ("low", "-100 MPa")]);
    assert_eq!(value(&j, "stays"), 0.);
    near(value(&j, "fatigue"), 168.314 / 98.4, 1e-5);
    // The first cycle is judged by the larger end, 100 MPa in compression: 490 / 164.
    near(value(&j, "yield"), 490. / 164., 1e-9);
    // 0.37·9.525 mm = 3.52 mm: the formula gives 1.08, and the book takes 1 (problem 6-28).
    assert_eq!(value(&judge(&[("shape", "Round, and it does not rotate"), ("d", "9.525 mm")]), "kb"), 1.);
    // Over 1400 MPa the test bar does not get better.
    near(value(&judge(&[("su", "1600 MPa")]), "half"), 700e6, 1e-9);
}

#[test]
fn outside_of_a_formula_there_is_no_answer() {
    not(&judge(&[("surface", "Not stated")]), "surface finish");
    not(&judge(&[("sure", "Not stated")]), "reliability");
    not(&judge(&[("E", "69 GPa")]), "steel only");
    not(&judge(&[("heat_c", "-40 °C")]), "more brittle");
    not(&judge(&[("heat_c", "538 °C")]), "1000 °F");
    not(&judge(&[("top", "50 MPa"), ("low", "50 MPa")]), "nothing is cyclic");
    not(&judge(&[("load", "Torsion")]), "rectangular bar");
    let round = |d: &str| judge(&[("shape", "Round, and it rotates"), ("d", d), ("limit fatigue", "1.2")]);
    not(&round("2.78 mm"), "2.79 to 254");
    not(&round("254.1 mm"), "2.79 to 254");
    // Exactly at the ends it is still known.
    for d in ["2.79 mm", "254 mm"] { assert!(!matches!(of(&round(d), "Safety factor, fatigue").answer, Answer::NotChecked(_)), "{d}") }
    near(value(&round("254 mm"), "kb"), 0.63302, 1e-4);
    // The axial load has no size factor, so any size is known.
    assert!(!matches!(of(&judge(&[("shape", "Round, and it rotates"), ("d", "400 mm"), ("load", "Axial (pulled or pushed)"), ("limit fatigue", "1.2")]), "Safety factor, fatigue").answer, Answer::NotChecked(_)));
}

#[test]
fn what_is_missing_or_cannot_be_is_never_a_pass() {
    for (k, v, says) in [("top", "", "Highest nominal stress"), ("low", "", "Lowest nominal stress"), ("su", "", "Tensile strength"), ("kt", "", "Kt"), ("kt", "0.9", "1 or more"), ("q", "1.2", "between 0 and 1"), ("low", "95 MPa", "above the highest"), ("su", "400 MPa", "lower than the yield"), ("heat_c", "", "Temperature"), ("heat_c", "300 K", "°C"), ("b", "", "Width"), ("top", "NaN", "Highest"), ("yield", "", "")] {
        let j = judge(&[(k, v)]);
        assert!(j.outs.is_empty() && j.verdicts.iter().all(|v| matches!(v.answer, Answer::NotChecked(_))), "{k} {v}: {:?}", j.verdicts);
        assert!(j.refused.as_deref().unwrap().contains(says), "{k} {v}: {:?}", j.refused);
    }
    let (code, text) = statics(&with(&[("low", "")]));
    assert!(code == 5 && !text.contains("[pass]"), "{code}: {text}");
}

/// The allowance of 8 %: 1.497·0.92 = 1.377. A limit between the two is not called.
#[test]
fn near_the_limit_it_is_not_called() {
    not(&judge(&[("limit fatigue", "1.45")]), "8 %");
    not(&judge(&[("limit fatigue", "1.5")]), "Too close");
    assert_eq!(of(&judge(&[("limit fatigue", "1.37")]), "Safety factor, fatigue").answer, Answer::Held);
}

/// Rotating bar of 25 mm, S_u 570, 300 MPa turning round, K_f 1: k_a 0.767, k_b 0.879, k_e 0.814, S_e = 156 MPa, n = 156/300 = 0.52.
/// Only the yield limit is set (450/300 = 1.5 against 1.2). Fatigue fails, and the sheet has to say so.
#[test]
fn a_fatigue_factor_below_1_is_said_without_a_limit_for_it() {
    let changes = [("yield", "450 MPa"), ("su", "570 MPa"), ("shape", "Round, and it rotates"), ("d", "25 mm"), ("top", "300 MPa"), ("low", "-300 MPa"), ("notch", "Fatigue notch factor Kf"), ("kf", "1"), ("limit fatigue", ""), ("limit yield", "1.2")];
    let j = judge(&changes);
    near(value(&j, "fatigue"), 0.5213, 1e-3);
    let v = of(&j, "Safety factor, fatigue");
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("below 1")) && v.found.starts_with("0.52"), "{v:?}");
    let (code, text) = statics(&with(&changes));
    assert_eq!(code, 5, "{text}");
    assert!(text.lines().any(|l| l.contains("safety factor, fatigue") && l.contains("0.52")), "{text}");
}
