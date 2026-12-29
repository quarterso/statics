//! Job 58: deflection and stiffness of beams, shafts and springs in more than one load case, from the file to the words.
//!
//! The beam of samples/cases.check, by hand. 40 x 15 mm, I = 40·15³ / 12 = 11 250 mm⁴, E·I = 2362.5 N·m², 800 mm, fixed left and
//! resting right: one support more than balance needs.
//!   Case 1, 300 N in the middle: M = 3·P·L / 16 = 45 N·m, σ = 45 / 1500 mm³ = 30 MPa, δ = P·L³ / (48·√5·E·I) = 0.6057 mm.
//!   Case 2, 500 N spread: M = W·L / 8 = 50 N·m, 33.33 MPa, δ = W·L³ / (184.6·E·I) = 0.5869 mm.
//!   Case 3, -250 N, 350 N at 600 mm and 100 N spread: M = 33.67 N·m, δ = 0.2615 mm, by a finite element program of its own.
//!   So the stress is worst in case 2 and the deflection in case 1. Stiffness at load 1: 768·E·I / (7·L³) = 506.25 N/mm.

mod on_paper;

use on_paper::*;
use quarter_report::limits::Answer;
use statics::sample::{CASES, SPRING};

#[test]
fn every_case_stands_in_a_table_and_the_worst_is_named() {
    let (code, text) = check("cases", CASES);
    assert_eq!(code, 3, "{text}");
    assert!(line(&text, "safety factor, yield").starts_with("[pass]") && line(&text, "safety factor, yield").contains("10.65"), "{text}");
    assert!(line(&text, "largest deflection of all cases").starts_with("[fail]") && line(&text, "largest deflection of all cases").contains("0.6057 mm"), "{text}");
    assert!(line(&text, "stiffness at load 1").starts_with("[pass]") && line(&text, "stiffness at load 1").contains("506.2"), "{text}");
    let (one, two, three) = (line(&text, "Case 1. "), line(&text, "Case 2. "), line(&text, "Case 3. "));
    assert!(one.contains("45 N·m") && one.contains("30 MPa") && one.contains("0.6057 mm") && one.ends_with("Worst of all for: deflection."), "{one}");
    assert!(two.contains("50 N·m") && two.contains("33.33 MPa") && two.contains("0.5869 mm") && two.ends_with("Worst of all for: stress."), "{two}");
    assert!(three.contains("33.67 N·m") && three.contains("0.2615 mm") && !three.contains("Worst"), "{three}");
    let page = page(CASES);
    for w in ["Load cases", "Worst of all for", "Case 3", "Worst case for the stress: 2. Worst case for the deflection: 1."] { assert!(page.contains(w), "{w}") }
    let d = Room::new("cases-json");
    let j: serde_json::Value = serde_json::from_str(&statics(&["check", &d.write("a.check", CASES), "--json"]).1).unwrap();
    assert_eq!(j["checks"][0]["load_cases"][1]["Worst of all for"], "stress");
}

/// Fixed at both ends, 300 N in the middle: P·L / 8 = 30 N·m and P·L³ / (192·E·I) = 0.33862 mm. Two loads at once on two supports,
/// 100 N at 200 and 600 mm: 20 N·m, and P·a·(3·L² − 4·a²) / (24·E·I) = 0.62081 mm in the middle.
#[test]
fn the_other_supports() {
    let one = [("cases", "1"), ("held", "Fixed at both ends"), ("x2", ""), ("q1", "")];
    let j = judge(CASES, &one);
    near(value(&j, "moment_1"), 30., 1e-9);
    near(value(&j, "bend"), 0.338_624e-3, 1e-5);
    let j = judge(CASES, &[("cases", "1"), ("held", "Resting at both ends"), ("x1", "200 mm"), ("p1", "100 N"), ("q1", "100 N")]);
    near(value(&j, "moment_1"), 20., 1e-9);
    near(value(&j, "bend"), 100. * 0.2 * (3. * 0.64 - 4. * 0.04) / 24. / 2362.5, 1e-6);
    // An arm with the load at its end: P·L³ / (3·E·I), and k = 3·E·I / L³ = 13.84 N/mm.
    let j = judge(CASES, &[("cases", "1"), ("held", "Cantilever: fixed at the left end"), ("x1", "800 mm"), ("p1", "50 N"), ("x2", ""), ("q1", "")]);
    near(value(&j, "bend"), 50. * 0.512 / 3. / 2362.5, 1e-9);
    near(value(&j, "stiff"), 13_842.8, 1e-5);
}

/// A shaft of 30 mm and 600 mm between its supports: 800 N in the middle, and 400 N with 200 N·m. I = 39 760.8 mm⁴.
///   Case 1: M = 120 N·m, σ = 45.27 MPa, δ = 800·0.6³ / (48·E·I) = 0.43115 mm.
///   Case 2: M = 60, σ = 22.64, τ = 200·15 / 79 521.6 = 37.73 MPa, σ_v = 69.15 MPa. θ = 200·0.6 / (80.77e9·7.952e-8) = 1.0705°.
#[test]
fn a_shaft_bends_and_twists_in_its_cases() {
    let shaft = [("yield", "345 MPa"), ("material", "Steel S355, over 16 to 40 mm thick"), ("held", "Resting at both ends"), ("l", "600 mm"), ("section", "Round bar"), ("d", "30 mm"), ("x1", "300 mm"), ("x2", ""), ("cases", "2"), ("p1", "800 N"), ("q1", ""), ("p2", "400 N"), ("q2", ""), ("w2", "0"), ("m2", "200 N·m"), ("limit twist", "1")];
    let (_, text) = check("cases-shaft", &with(CASES, &shaft));
    assert!(line(&text, "angle of twist").starts_with("[fail]") && line(&text, "angle of twist").contains("1.07"), "{text}");
    assert!(line(&text, "Case 1. ").ends_with("deflection.") && line(&text, "Case 2. ").ends_with("stress, twist."), "{text}");
    let j = judge(CASES, &shaft);
    near(value(&j, "stress_1"), 45.2707e6, 1e-5);
    near(value(&j, "stress"), 69.1522e6, 1e-5);
    near(value(&j, "bend"), 0.431_150e-3, 1e-5);
    near(value(&j, "twist"), 1.070_47, 1e-5);
    near(value(&j, "turn_stiff"), 186.834, 1e-5);
    // A flat bar twists otherwise, so it is refused and not guessed.
    refused(&judge(CASES, &[("m3", "5 N·m")]), "only for a round bar");
}

/// k = 80 000·1.2⁴ / (8·9.6³·8) = 2.9297 N/mm. 20, 35 and 30 N: 6.827, 11.947 and 10.24 mm. K_W = 31/28 + 0.615/8 = 1.18402, and
/// τ = 8·35·9.6 / (π·1.728)·1.18402 = 586.3 MPa, so 0.45·2000 / 586.3 = 1.535 in case 2.
#[test]
fn a_spring_has_its_cases_too() {
    let given = [("by", "Load"), ("f", "20 N"), ("cases", "3"), ("f2", "35 N"), ("f3", "30 N"), ("limit move", "11 mm")];
    let (code, text) = check("cases-spring", &with(SPRING, &given));
    assert_eq!(code, 3, "{text}");
    assert!(line(&text, "safety factor, shear").starts_with("[pass]") && line(&text, "safety factor, shear").contains("1.535"), "{text}");
    assert!(line(&text, ", deflection: ").starts_with("[fail]") && line(&text, ", deflection: ").contains("11.95 mm"), "{text}");
    assert!(line(&text, "Case 1. ").contains("6.827 mm") && line(&text, "Case 2. ").ends_with("Worst of all for: stress, deflection.") && line(&text, "Case 3. ").contains("10.24 mm"), "{text}");
    // The largest one counts wherever it stands, and a case without its load is no case.
    let j = judge(SPRING, &[("by", "Load"), ("f", "35 N"), ("cases", "2"), ("f2", "20 N")]);
    near(value(&j, "strength"), 1.535, 1e-3);
    refused(&judge(SPRING, &[("by", "Load"), ("f", "20 N"), ("cases", "3"), ("f2", "35 N"), ("f3", "")]), "Case 3");
    refused(&judge(SPRING, &[("by", "Load"), ("f", "0"), ("cases", "2"), ("f2", "35 N")]), "Case 1 has no load");
    refused(&judge(SPRING, &[("cases", "2"), ("f2", "35 N")]), "choose Load");
}

#[test]
fn a_case_that_is_not_complete_is_never_a_pass() {
    refused(&judge(CASES, &[("w2", "0")]), "Case 2 has no load");
    refused(&judge(CASES, &[("p3", "")]), "Case 3");
    refused(&judge(CASES, &[("q3", "")]), "Case 3 has no load 2");
    refused(&judge(CASES, &[("x2", "")]), "its place is not entered");
    refused(&judge(CASES, &[("cases", "4")]), "Case 4");
    refused(&judge(CASES, &[("p1", "NaN")]), "Case 1");
    refused(&judge(CASES, &[("x1", "801 mm")]), "between 0 and the length");
    refused(&judge(CASES, &[("cases", "1"), ("x1", "800 mm")]), "stands on a support");
    refused(&judge(CASES, &[("l", "")]), "Length");
    // Its weight, 37 N, is in no load here: 25.7 N in the middle would make 0.035 mm. So 0.62 mm is not called.
    let own = [("weight", "Allow for it in the check"), ("limit bend", "0.62 mm")];
    not(&judge(CASES, &own), "Largest deflection", "self-weight");
    not(&judge(CASES, &[&own[..], &[("density", "")]].concat()), "Safety factor, yield", "no density");
    // Over yield: that fails, and no deflection is told. Far too short: nothing is told.
    let j = judge(CASES, &[("p1", "4 kN"), ("yield", "355 MPa")]);
    assert_eq!(of(&j, "Safety factor, yield").answer, Answer::Crossed);
    not(&j, "Largest deflection", "Case 1 is above yield");
    not(&judge(CASES, &[("l", "74 mm"), ("x1", "30 mm"), ("x2", "40 mm")]), "Safety factor, yield", "at least 5 times");
    let (code, text) = check("cases-open", &with(CASES, &[("q3", "")]));
    assert!(code == 5 && !text.contains("[pass]"), "{code}: {text}");
}
