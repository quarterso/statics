//! Stress at a point: principal stresses, Mohr's circle, and the safety factor by von Mises and by maximum shear. Each number
//! is compared with a closed-form answer worked out in the comment above it, then the sheet is held to PASS, FAIL with its
//! margin, and Not checked.
//!
//! Formulas (Shigley and Budynas, Mechanical Engineering Design, 11th ed.):
//!   eq. 3-13  σ1,2 = (σx + σy)/2 ± √(((σx − σy)/2)² + τxy²)         principal stresses, plane stress
//!   eq. 5-3   n = S / (σ1 − σ3)                                     maximum shear theory, S the yield strength
//!   eq. 5-15  σ' = √(σx² − σx·σy + σy² + 3·τxy²),  n = S / σ'        distortion energy, plane stress
//! The stress out of the plane is 0, so σ3 = 0 and the ordering σ1 ≥ σ2 ≥ σ3 puts 0 among the three. Steel S235 yields at 235 MPa.

use quarter_report::limits::Answer;
use statics::sheet::{Check, Made, Sheet};
use statics::sums::{run, start, Field, Out, MATERIALS, SUMS};

const STEEL: &str = "3";

fn sum() -> &'static statics::sums::Sum {
    SUMS.iter().find(|s| s.id == "stress").expect("the sum Stress at a point")
}

fn try_of(given: &[(&str, &str)]) -> Result<Vec<Out>, String> {
    let s = sum();
    run(s, &|f| given.iter().find(|g| g.0 == f).map(|g| g.1.to_string()).unwrap_or_else(|| s.fields.iter().find(|x: &&Field| x.id == f).map(start).unwrap_or_default()))
}

fn of(sx: &str, sy: &str, txy: &str) -> Vec<Out> {
    try_of(&[("sx", sx), ("sy", sy), ("txy", txy), ("material", STEEL)]).unwrap()
}

#[track_caller]
fn is(v: &[Out], id: &str, want: f64) {
    let got = v.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("no {id}")).value;
    // The sum gives pascals, the comment MPa.
    let (got, want) = if matches!(id, "yield" | "tresca") { (got, want) } else { (got / 1e6, want) };
    assert!((got - want).abs() <= 1e-9 * want.abs().max(1.) + 1e-9, "{id}: Statics has {got}, the reference {want}");
}

#[test]
fn uniaxial_tension_is_the_tension_test() {
    // σx = 100, σy = 0, τ = 0: C = 50, R = 50, σ1 = 100, σ2 = 0. σ' = 100. σ1 − σ3 = 100. n = 235/100 = 2.35 by both. τmax = 50.
    let v = of("100", "0", "0");
    is(&v, "p1", 100.);
    is(&v, "p2", 0.);
    is(&v, "vm", 100.);
    is(&v, "tmax", 50.);
    is(&v, "centre", 50.);
    is(&v, "radius", 50.);
    is(&v, "yield", 2.35);
    is(&v, "tresca", 2.35);
}

#[test]
fn pure_shear_is_root_three_by_von_mises_and_two_by_maximum_shear() {
    // τxy = 50 alone: C = 0, R = 50, σ1 = 50, σ2 = −50. σ' = √(3·50²) = 86.6025. σ1 − σ2 = 100.
    // n(von Mises) = 235/86.6025 = 2.71362, n(max shear) = 235/100 = 2.35. The two theories differ by 2/√3 = 1.1547 here.
    let v = of("0", "0", "50");
    is(&v, "p1", 50.);
    is(&v, "p2", -50.);
    is(&v, "vm", 50. * 3f64.sqrt());
    is(&v, "yield", 235. / (50. * 3f64.sqrt()));
    is(&v, "tresca", 2.35);
    is(&v, "tmax", 50.);
}

#[test]
fn a_thirty_forty_fifty_circle() {
    // σx = 50, σy = −10, τxy = 40: C = 20, R = √(30² + 40²) = 50, σ1 = 70, σ2 = −30.
    // σ' = √(2500 + 500 + 100 + 4800) = √7900 = 88.8819. σ1 − σ2 = 100 (the zero lies between). τmax = 50.
    // n(von Mises) = 235/88.8819 = 2.64403. n(max shear) = 2.35.
    let v = of("50", "-10", "40");
    is(&v, "centre", 20.);
    is(&v, "radius", 50.);
    is(&v, "p1", 70.);
    is(&v, "p2", -30.);
    is(&v, "vm", 7900f64.sqrt());
    is(&v, "tmax", 50.);
    is(&v, "yield", 235. / 7900f64.sqrt());
    is(&v, "tresca", 2.35);
}

#[test]
fn a_thin_cylinder_has_its_third_stress_at_zero() {
    // Closed thin cylinder, outer surface: σ_hoop = p·r/t = 100, σ_long = 50, no shear, σ3 = 0 (Shigley sec. 3-13).
    // σ' = √(100² − 100·50 + 50²) = √7500 = 86.6025, and σ1 − σ3 = 100 − 0. n = 2.71362 and 2.35.
    let v = of("100", "50", "0");
    is(&v, "vm", 7500f64.sqrt());
    is(&v, "yield", 235. / 7500f64.sqrt());
    is(&v, "tresca", 2.35);
    // The largest shear is in a plane that is not the one of the page: (σ1 − σ3)/2 = 50, not R = 25.
    is(&v, "tmax", 50.);
    is(&v, "radius", 25.);
}

#[test]
fn equal_biaxial_tension_and_equal_biaxial_compression() {
    // σx = σy = 100: R = 0, σ1 = σ2 = 100, σ' = 100 (σx² − σx·σy + σy² = σ²), σ1 − σ3 = 100. τmax = 50 from the circle through 0 and 100.
    let v = of("100", "100", "0");
    is(&v, "radius", 0.);
    is(&v, "vm", 100.);
    is(&v, "tresca", 2.35);
    is(&v, "tmax", 50.);
    // σx = σy = −100: σ1 = σ2 = −100, σ3 = 0 is the largest: σ_s = 0 − (−100) = 100, so n = 2.35 as well.
    let v = of("-100", "-100", "0");
    is(&v, "p1", -100.);
    is(&v, "vm", 100.);
    is(&v, "tresca", 2.35);
}

#[test]
fn tension_against_compression_on_two_axes() {
    // σx = 100, σy = −100: C = 0, R = 100, σ1 = 100, σ2 = −100. σ' = √(10⁴ + 10⁴ + 10⁴) = 173.205. σ1 − σ2 = 200, n = 1.175.
    let v = of("100", "-100", "0");
    is(&v, "vm", 100. * 3f64.sqrt());
    is(&v, "yield", 235. / (100. * 3f64.sqrt()));
    is(&v, "tresca", 1.175);
    is(&v, "tmax", 100.);
}

#[test]
fn another_material_has_its_own_yield_strength() {
    // Aluminum 6061-T6 yields at 276 MPa in the list: uniaxial 100 MPa gives 2.76.
    let v = try_of(&[("sx", "100"), ("sy", "0"), ("txy", "0"), ("material", "0")]).unwrap();
    is(&v, "yield", 2.76);
    // A material that a person typed: 400 MPa, shear 100 gives n = 400/173.205 = 2.3094 and 400/200 = 2 by maximum shear.
    let v = try_of(&[("sx", "0"), ("sy", "0"), ("txy", "100"), ("material", &MATERIALS.len().to_string()), ("material_e", "200"), ("material_s", "400"), ("material_rho", "7.8"), ("material_nu", "0.3"), ("material_same", "0")]).unwrap();
    is(&v, "yield", 400. / (100. * 3f64.sqrt()));
    is(&v, "tresca", 2.);
}

/// The stress state turned by an angle is the same state: σ' = C + ((σx − σy)/2)·cos 2θ + τ·sin 2θ and so on (Shigley eq. 3-8 to
/// 3-10). The principal stresses, the von Mises stress and the safety factors may not change with the axes that the person chose.
#[test]
fn turning_the_axes_changes_nothing() {
    for (sx, sy, t) in [(50., -10., 40.), (-80., 35., -22.), (120., 0., 0.), (0., 0., 75.), (10., 10., 3.)] {
        let base = of(&sx.to_string(), &sy.to_string(), &t.to_string());
        for k in 1..24 {
            let a = (k as f64 * 7.5_f64).to_radians() * 2.;
            let (c, h) = ((sx + sy) / 2., (sx - sy) / 2.);
            let (x, y, s) = (c + h * a.cos() + t * a.sin(), c - h * a.cos() - t * a.sin(), -h * a.sin() + t * a.cos());
            let v = of(&format!("{x:.12}"), &format!("{y:.12}"), &format!("{s:.12}"));
            for id in ["p1", "p2", "vm", "tmax", "radius", "centre"] {
                let (a, b) = (base.iter().find(|o| o.id == id).unwrap().value, v.iter().find(|o| o.id == id).unwrap().value);
                assert!((a - b).abs() <= 1e-6 * 1e6 * 1e-3 + a.abs() * 1e-9, "{id} for ({sx}, {sy}, {t}) turned by {k}: {a} against {b}");
            }
            for id in ["yield", "tresca"] {
                let (a, b) = (base.iter().find(|o| o.id == id).unwrap().value, v.iter().find(|o| o.id == id).unwrap().value);
                assert!((a / b - 1.).abs() < 1e-9, "{id} for ({sx}, {sy}, {t}) turned by {k}: {a} against {b}");
            }
        }
    }
}

#[test]
fn reversing_every_stress_swaps_the_principal_ones_and_keeps_the_safety_factors() {
    let (a, b) = (of("50", "-10", "40"), of("-50", "10", "-40"));
    is(&b, "p1", 30.);
    is(&b, "p2", -70.);
    for id in ["yield", "tresca", "vm", "tmax"] {
        let (x, y) = (a.iter().find(|o| o.id == id).unwrap().value, b.iter().find(|o| o.id == id).unwrap().value);
        assert!((x / y - 1.).abs() < 1e-12, "{id}");
    }
}

#[test]
fn units_are_read_and_nonsense_is_refused() {
    // 100 MPa is 14 503.77 psi.
    let a = of("100 MPa", "0", "0");
    let b = of("14503.7738 psi", "0", "0");
    assert!((a[0].value / b[0].value - 1.).abs() < 1e-6);
    assert!((of("0.1 GPa", "0", "0")[0].value / a[0].value - 1.).abs() < 1e-12);
    // Nothing loaded is not a result.
    assert!(try_of(&[("sx", "0"), ("sy", "0"), ("txy", "0"), ("material", STEEL)]).unwrap_err().contains("no stress"));
    assert!(try_of(&[("sx", "-0"), ("sy", "0"), ("txy", "0.0 MPa"), ("material", STEEL)]).is_err());
    for id in ["sx", "sy", "txy", "t", "want"] {
        for bad in ["", "abc", "5 parsecs", "3 N"] {
            assert!(try_of(&[(id, bad), ("material", STEEL)]).is_err(), "{id} {bad}");
        }
    }
    // A stress beyond what a float holds, squared.
    assert!(try_of(&[("sx", "1e300 MPa"), ("sy", "0"), ("txy", "0"), ("material", STEEL)]).is_err());
    // A safety factor wanted of 0 or less, a wall of 0, and a material with fibres.
    assert!(try_of(&[("want", "0"), ("material", STEEL)]).is_err());
    assert!(try_of(&[("t", "0"), ("material", STEEL)]).is_err());
    let own = [("material", "6"), ("material_e", "200"), ("material_s", "300"), ("material_rho", "7.8"), ("material_nu", "0.3"), ("material_same", "1")];
    assert!(try_of(&own).unwrap_err().contains("not isotropic"));
}

// ---------- the sheet and the report

fn sheet(given: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut c = Check::new("stress");
    for (k, v) in [("sx", "100"), ("sy", "0"), ("txy", "0"), ("t", "10")].iter().chain(given) {
        c.given.insert(k, v.to_string());
    }
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    Sheet { title: "Bracket".into(), by: "A. Person".into(), made: Made::known(0), checks: vec![c], ..Sheet::default() }
}

fn first(s: &Sheet, what: &str) -> quarter_report::limits::Verdict {
    s.judge(0).verdicts.into_iter().find(|v| v.what == what).unwrap_or_else(|| panic!("no verdict \"{what}\""))
}

const VM: &str = "Safety factor, yield (von Mises)";
const MS: &str = "Safety factor, yield (maximum shear, Tresca)";

#[test]
fn the_sheet_says_pass_fail_with_a_margin_or_not_checked() {
    // Uniaxial 100 MPa on S235: n = 2.35 against a limit of 2 holds, with 0.35 to spare (17.5 %).
    let s = sheet(&[], &[("yield", "2"), ("tresca", "2")]);
    let v = first(&s, VM);
    assert_eq!(v.answer, Answer::Held);
    let m = v.margin().unwrap();
    assert!((m.amount - 0.35).abs() < 1e-9 && (m.percent.unwrap() - 17.5).abs() < 1e-6, "{m:?}");
    assert_eq!(first(&s, MS).answer, Answer::Held);
    // The same part with a limit of 3 fails by 0.65 (21.67 % of 3).
    let s = sheet(&[], &[("yield", "3")]);
    let v = first(&s, VM);
    assert_eq!(v.answer, Answer::Crossed);
    let m = v.margin().unwrap();
    assert!((m.amount + 0.65).abs() < 1e-9 && (m.percent.unwrap() + 650. / 30.).abs() < 1e-6, "{m:?}");
    // A part loaded to 300 MPa: n = 0.7833, a limit of 1 is crossed, and the page says FAIL.
    let s = sheet(&[("sx", "300")], &[("yield", "1")]);
    assert_eq!(first(&s, VM).answer, Answer::Crossed);
    assert!(first(&s, VM).margin().unwrap().amount < 0.);
    let page = quarter_report::page::page(&s.report(&statics::sheet::Now::None, None));
    assert!(page.contains("FAIL"), "{page}");
    assert!(s.report(&statics::sheet::Now::None, None).result().contains("FAILED"));
    // The limit on the stress itself: von Mises 100 MPa against at most 120 holds.
    assert_eq!(first(&sheet(&[], &[("vm", "120 MPa")]), "Von Mises stress").answer, Answer::Held);
    assert_eq!(first(&sheet(&[], &[("vm", "90 MPa")]), "Von Mises stress").answer, Answer::Crossed);
}

#[test]
fn a_result_on_the_limit_or_without_its_inputs_is_never_a_pass() {
    // 2.35 against a limit of 2.35 is too close to call.
    let v = first(&sheet(&[], &[("yield", "2.35")]), VM);
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("Too close")), "{:?}", v.answer);
    // A box left empty, a wrong unit, a thick plate of a steel that has less yield there.
    for (id, bad, says) in [("sx", "", "σx"), ("txy", "5 N", "Shear"), ("t", "50", "does not apply at that thickness"), ("t", "", "Thickness")] {
        let v = first(&sheet(&[(id, bad)], &[("yield", "2")]), VM);
        assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains(says)), "{id}: {:?}", v.answer);
    }
    // Nothing loaded.
    let v = first(&sheet(&[("sx", "0")], &[("yield", "2")]), VM);
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("no stress")), "{:?}", v.answer);
    // Fibres, and no limit at all.
    let mut s = sheet(&[], &[("yield", "2")]);
    s.made.same = Some(false);
    assert!(matches!(&first(&s, VM).answer, Answer::NotChecked(w) if w.contains("not isotropic")));
    assert!(matches!(&first(&sheet(&[], &[]), "Stress at a point").answer, Answer::NotChecked(w) if w.contains("No limit")));
}

#[test]
fn what_can_break_first_stays_not_checked_until_a_person_closes_it() {
    let s = sheet(&[], &[("yield", "2")]);
    let names: Vec<_> = s.judge(0).verdicts.iter().map(|v| v.what.clone()).collect();
    for n in ["Stress concentration at holes, notches, welds", "Brittle material", "Cyclic load (fatigue)"] {
        assert!(names.contains(&n.to_string()), "{n} is not in {names:?}");
    }
    let result = s.report(&statics::sheet::Now::None, None).result();
    assert!(result.contains("Not checked") && !result.starts_with("All"), "{result}");
    // A steady load closes the cycles point, and a person's reason closes the other two.
    let mut s = sheet(&[("change", "1")], &[("yield", "2")]);
    s.checks[0].waived.insert("notch", "Holes are in the drawing, with the factor 2.5 in the stress that was entered".into());
    s.checks[0].waived.insert("brittle", "The part is S235 steel, which is ductile.".into());
    let names: Vec<_> = s.judge(0).verdicts.iter().map(|v| v.what.clone()).collect();
    assert!(!names.iter().any(|n| n.starts_with("Stress concentration") || n == "Brittle material" || n == "Cyclic load (fatigue)"), "{names:?}");
    let result = s.report(&statics::sheet::Now::None, None).result();
    assert!(result.contains("PASS"), "{result}");
}

#[test]
fn the_sheet_is_saved_and_read_again() {
    let s = sheet(&[("sx", "50"), ("sy", "-10"), ("txy", "40")], &[("yield", "2"), ("tresca", "2.5")]);
    let t = s.to_text();
    assert!(t.contains("[Stress at a point]") && t.contains("Normal stress σx") , "{t}");
    let again = Sheet::read(t.as_bytes()).unwrap_or_else(|e| panic!("{e}\n{t}"));
    assert_eq!(again.to_text(), t);
    assert_eq!(again.judge(0).verdicts, s.judge(0).verdicts);
    // n = 2.644 holds a limit of 2 and 2.35 does not hold 2.5.
    assert_eq!(first(&again, VM).answer, Answer::Held);
    assert_eq!(first(&again, MS).answer, Answer::Crossed);
}

/// The example that ships with the app is this sheet, and it reads PASS for one limit, FAIL for the other with its margin, and
/// names what nobody checked. By hand: σ' = √(118² − 118·31 + 31² + 3·47²) = √17854 = 133.62 MPa, n = 235/133.62 = 1.759;
/// C = 74.5, R = √(43.5² + 47²) = 64.04, σ1 = 138.54, σ2 = 10.46, σ1 − 0 = 138.54, n = 235/138.54 = 1.696.
#[test]
fn the_example_sheet_is_the_one_that_ships_and_reads_as_it_should() {
    let mut s = sheet(&[("sx", "118 MPa"), ("sy", "31 MPa"), ("txy", "47 MPa"), ("t", "12 mm")], &[("yield", "1.5"), ("tresca", "1.8")]);
    s.title = "Lug of a lifting bracket, point stress".into();
    s.by = String::new();
    s.checks[0].name = "Lug, edge of the hole".into();
    s.checks[0].why = "Made up for this sample. The stresses are from a hand calculation at the worst point".into();
    s.checks[0].seen.insert("notch", "Hand calculation 4, factor 2.4 for the hole (example, not a real document)".into());
    s.checks[0].waived.insert("brittle", "The part is S235 steel, which is ductile".into());
    if let Some(out) = std::env::var_os("OUT") {
        std::fs::write(std::path::Path::new(&out).join("stress.check"), s.to_text()).unwrap();
    }
    assert_eq!(s.to_text(), statics::sample::STRESS, "the example in samples/stress.check is not this sheet");
    let again = Sheet::read(statics::sample::STRESS.as_bytes()).unwrap();
    let (a, b) = (first(&again, VM), first(&again, MS));
    assert_eq!(a.answer, Answer::Held);
    assert!((a.value.unwrap() - 235. / 17854f64.sqrt()).abs() < 1e-9);
    assert_eq!(b.answer, Answer::Crossed);
    let (r, p1) = ((43.5f64.powi(2) + 47f64.powi(2)).sqrt(), 74.5 + (43.5f64.powi(2) + 47f64.powi(2)).sqrt());
    assert!((b.value.unwrap() - 235. / p1).abs() < 1e-9 && (r - 64.04).abs() < 1e-2);
    assert!(b.margin().unwrap().amount < 0.);
    // The fatigue point is still open, so the sheet is not green.
    let rep = again.report(&statics::sheet::Now::None, None).result();
    assert!(rep.contains("FAILED") && rep.contains("Not checked") && rep.contains("PASS"), "{rep}");
}
