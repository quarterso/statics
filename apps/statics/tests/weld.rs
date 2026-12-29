//! Fillet welds: two parallel welds under a load that is off to one side. Each number is compared with a closed-form answer
//! worked out in the comment above it, one of them again by adding up the stress of many small pieces of weld, then the
//! sheet is held to PASS, FAIL with its margin, and Not checked.
//!
//! Formulas (Shigley and Budynas, Mechanical Engineering Design, 11th ed., ch. 9, AWS D1.1):
//!   throat  = 0.707·h                          the shortest way through a fillet weld of leg h (45 degree triangle)
//!   A       = 2·0.707·h·d = 1.414·h·d          throat area of two welds of length d
//!   τ_1     = F / A                            direct shear on the throat
//!   Ju      = d·(3·b² + d²) / 6                unit polar moment of two lines d long, b apart: 2·(d·(b/2)² + d³/12)
//!   J       = 0.707·h·Ju
//!   τ_2     = T·r / J, T = F·a                 shear from the torque, at the weld end, r = √((b/2)² + (d/2)²)
//!   τ       = √(τ_1² + 2·τ_1·τ_2·cosθ + τ_2²), cosθ = (b/2) / r        at the end where the two add
//!   S_a     = 0.30·S_ut                        allowable shear on the throat, weld metal (Shigley table 9-4, AWS D1.1)
//!   n       = S_a / τ
//!   h_min   = 1/8, 3/16, 1/4, 5/16 in          for the thickest part up to 1/4, 1/2, 3/4 in and over (Shigley table 9-6)
//! E70 electrode: S_ut = 482 MPa, so S_a = 144.6 MPa. E60: 414 MPa, S_a = 124.2 MPa.

use quarter_report::limits::Answer;
use statics::sheet::{Check, Made, Sheet};
use statics::sums::{run, start, Field, Out, SUMS};

fn sum() -> &'static statics::sums::Sum {
    SUMS.iter().find(|s| s.id == "weld").expect("the sum Fillet weld")
}

fn try_of(given: &[(&str, &str)]) -> Result<Vec<Out>, String> {
    let s = sum();
    run(s, &|f| given.iter().find(|g| g.0 == f).map(|g| g.1.to_string()).unwrap_or_else(|| s.fields.iter().find(|x: &&Field| x.id == f).map(start).unwrap_or_default()))
}

/// h, d, b in mm, F in N, a in mm, thickest part in mm, S_ut in MPa.
fn of(h: &str, d: &str, b: &str, f: &str, a: &str) -> Vec<Out> {
    try_of(&[("h", h), ("d", d), ("b", b), ("f", f), ("a", a), ("plate", "10"), ("su", "482")]).unwrap()
}

fn get(v: &[Out], id: &str) -> f64 {
    v.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("no {id}")).value
}

#[track_caller]
fn is(v: &[Out], id: &str, want: f64) {
    // The sum gives pascals and metres, the comment MPa and mm. The two safety factors are plain numbers.
    let got = get(v, id);
    let got = match id { "strength" | "size" => got, "least" => got * 1e3, _ => got / 1e6 };
    assert!((got - want).abs() <= 1e-9 * want.abs().max(1.) + 1e-9, "{id}: Statics has {got}, the reference {want}");
}

#[test]
fn a_load_on_the_middle_is_plain_shear_on_the_throat() {
    // h = 6, d = 100, b = 50, F = 50 000 N, a = 0. A = 1.414·6·100 = 848.4 mm². τ_1 = 50000/848.4 = 58.934465 MPa.
    // T = 0, so τ_2 = 0 and τ = τ_1. S_a = 0.30·482 = 144.6. n = 144.6 / 58.934465 = 2.453573.
    let v = of("6", "100", "50", "50000", "0");
    is(&v, "direct", 50000. / 848.4);
    is(&v, "turn", 0.);
    is(&v, "shear", 50000. / 848.4);
    is(&v, "allow", 144.6);
    is(&v, "strength", 144.6 / (50000. / 848.4));
}

#[test]
fn a_three_four_five_group_with_the_load_off_the_middle() {
    // h = 5, d = 80, b = 60, F = 20 000 N, a = 100. The weld end is at (30, 40): r = 50, cosθ = 0.6 (a 3-4-5 triangle).
    // A = 1.414·5·80 = 565.6. Ju = 80·(3·3600 + 6400)/6 = 229 333.33. J = 0.707·5·Ju = 810 693.33. T = 2 000 000 N·mm.
    // τ_1 = 20000/565.6 = 35.360679. τ_2 = 2e6·50/810693.33 = 123.351206.
    // τ = √(35.360679² + 1.2·35.360679·123.351206 + 123.351206²) = 147.309322. n = 144.6/147.309322 = 0.981608.
    let v = of("5", "80", "60", "20000", "100");
    is(&v, "direct", 35.360678925035366);
    is(&v, "turn", 123.35120555244895);
    is(&v, "shear", 147.30932209045486);
    is(&v, "strength", 144.6 / 147.30932209045486);
}

#[test]
fn another_three_four_five_group_in_an_e60_weld() {
    // h = 8, d = 120, b = 90, F = 30 000, a = 200, S_ut = 414. r = √(45² + 60²) = 75, cosθ = 45/75 = 0.6.
    // A = 1.414·8·120 = 1357.44. Ju = 120·(3·8100 + 14400)/6 = 774 000. J = 0.707·8·774000 = 4 377 744. T = 6e6.
    // τ_1 = 22.100424. τ_2 = 6e6·75/4377744 = 102.792671. τ = √(τ_1² + 1.2·τ_1·τ_2 + τ_2²) = 117.391976.
    // S_a = 0.30·414 = 124.2. n = 124.2/117.391976 = 1.057994.
    let v = try_of(&[("h", "8"), ("d", "120"), ("b", "90"), ("f", "30000"), ("a", "200"), ("plate", "10"), ("su", "414")]).unwrap();
    is(&v, "direct", 22.100424328147103);
    is(&v, "turn", 102.79267129370744);
    is(&v, "shear", 117.39197592373151);
    is(&v, "allow", 124.2);
    is(&v, "strength", 124.2 / 117.39197592373151);
}

#[test]
fn many_small_pieces_of_weld_add_up_to_the_same_largest_stress() {
    // Not the formula again: both welds cut into 4000 pieces, the stress of every piece worked out from its place, and the
    // largest taken. A piece at (x, y) from the middle carries F/A along the load and T/J·(−y, x) from the torque.
    let (h, d, b, f, a) = (5., 80., 60., 20000., 100.);
    let n = 4000;
    let area = 2. * 0.707 * h * d;
    let mut j = 0.;
    let mut pieces = vec![];
    for side in [-1., 1.] {
        for k in 0..n {
            let y = -d / 2. + d * (k as f64 + 0.5) / n as f64;
            let x = side * b / 2.;
            j += 0.707 * h * (x * x + y * y) * d / n as f64;
            pieces.push((x, y));
        }
    }
    let t = f * a;
    let top = pieces.iter().map(|&(x, y)| { let (sx, sy) = (-t * y / j, f / area + t * x / j); sx.hypot(sy) }).fold(0., f64::max);
    let v = of("5", "80", "60", "20000", "100");
    // The pieces are never at the very end of a weld, so the largest is a little less: by about (d/n)/2 of a 1/d slope.
    assert!((top / (get(&v, "shear") / 1e6) - 1.).abs() < 2e-4, "{top} against {}", get(&v, "shear") / 1e6);
    assert!(top < get(&v, "shear") / 1e6, "the corner is the worst point");
}

#[test]
fn the_least_leg_goes_by_the_thickest_part() {
    // 1/8 in = 3.175 mm, 3/16 in = 4.7625, 1/4 in = 6.35, 5/16 in = 7.9375. Up to 1/4 in, 1/2 in = 12.7 mm, 3/4 in = 19.05 mm.
    for (plate, least) in [("3", 3.175), ("6.35", 3.175), ("6.4", 4.7625), ("12.7", 4.7625), ("12.8", 6.35), ("19.05", 6.35), ("19.1", 7.9375), ("40", 7.9375)] {
        let v = try_of(&[("plate", plate), ("su", "482")]).unwrap();
        is(&v, "least", least);
    }
    // A 5 mm leg on a 10 mm part is 5/4.7625 = 1.049869 times the least, and 4 mm is 0.839895 times it.
    let v = try_of(&[("h", "5"), ("plate", "10")]).unwrap();
    is(&v, "size", 5. / 4.7625);
    let v = try_of(&[("h", "4"), ("plate", "10")]).unwrap();
    is(&v, "size", 4. / 4.7625);
}

#[test]
fn the_stress_goes_by_the_load_the_leg_and_the_lever() {
    // The stress is proportional to the load, and the safety factor to its inverse.
    let a = of("5", "80", "60", "20000", "100");
    let b = of("5", "80", "60", "40000", "100");
    assert!((get(&b, "shear") / get(&a, "shear") - 2.).abs() < 1e-12);
    assert!((get(&b, "strength") * 2. / get(&a, "strength") - 1.).abs() < 1e-12);
    // Area and J are both proportional to the leg: twice the leg is half the stress.
    let c = of("10", "80", "60", "20000", "100");
    assert!((get(&c, "shear") * 2. / get(&a, "shear") - 1.).abs() < 1e-12);
    // The side that the load is on makes no difference.
    let d = of("5", "80", "60", "20000", "-100");
    assert_eq!(get(&d, "shear"), get(&a, "shear"));
    // A longer lever is worse, and never better than the sum of the two shears.
    let e = of("5", "80", "60", "20000", "50");
    assert!(get(&e, "shear") < get(&a, "shear"));
    assert!(get(&a, "shear") <= get(&a, "direct") + get(&a, "turn") + 1e-6);
    // A weld metal of S_ut 414 instead of 482 has 414/482 of the strength.
    let f = try_of(&[("su", "414")]).unwrap();
    let g = try_of(&[("su", "482")]).unwrap();
    assert!((get(&f, "strength") / get(&g, "strength") - 414. / 482.).abs() < 1e-12);
}

#[test]
fn units_are_read_and_nonsense_is_refused() {
    // 6.35 mm is 0.25 in, 20 kN is 4496.18 lbf, 482 MPa is 69 908.2 psi.
    let a = of("6.35", "80", "60", "20000", "100");
    let b = try_of(&[("h", "0.25 in"), ("d", "80"), ("b", "60"), ("f", "20 kN"), ("a", "100"), ("plate", "10"), ("su", "482")]).unwrap();
    assert!((get(&a, "shear") / get(&b, "shear") - 1.).abs() < 1e-9);
    let c = try_of(&[("f", "4496.1790 lbf"), ("su", "69908.2 psi")]).unwrap();
    let d = try_of(&[("f", "20 kN"), ("su", "482 MPa")]).unwrap();
    assert!((get(&c, "strength") / get(&d, "strength") - 1.).abs() < 1e-5);
    for id in ["h", "d", "b", "f", "plate", "su"] {
        for bad in ["", "0", "-3", "abc", "5 parsecs"] {
            assert!(try_of(&[(id, bad)]).is_err(), "{id} {bad:?}");
        }
    }
    for bad in ["", "abc", "3 N"] {
        assert!(try_of(&[("a", bad)]).is_err(), "a {bad:?}");
    }
    assert!(try_of(&[("f", "1e300 N"), ("su", "482")]).is_err() || get(&try_of(&[("f", "1e300 N")]).unwrap(), "shear").is_finite());
}

// ---------- the sheet and the report

fn sheet(given: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut c = Check::new("weld");
    for (k, v) in [("h", "5"), ("d", "80"), ("b", "60"), ("f", "20000"), ("a", "100"), ("plate", "10"), ("su", "482")].iter().chain(given) {
        c.given.insert(k, v.to_string());
    }
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    Sheet { title: "Bracket".into(), by: "A. Person".into(), made: Made::known(0), checks: vec![c], ..Sheet::default() }
}

fn first(s: &Sheet, what: &str) -> quarter_report::limits::Verdict {
    s.judge(0).verdicts.into_iter().find(|v| v.what == what).unwrap_or_else(|| panic!("no verdict \"{what}\""))
}

const N: &str = "Safety factor, weld throat shear";
const SIZE: &str = "Weld leg against the least size";

#[test]
fn the_sheet_says_pass_fail_with_a_margin_or_not_checked() {
    // Half the load of the 3-4-5 group: the stress is half and n = 2 · 0.981608 = 1.963216. A limit of 1.5 holds, with 0.463216 to
    // spare. (A limit of 0.9 would read Not checked: it allows a weld that is calculated to fail.)
    let s = sheet(&[("f", "10000")], &[("strength", "1.5")]);
    let v = first(&s, N);
    assert_eq!(v.answer, Answer::Held);
    let m = v.margin().unwrap();
    assert!((m.amount - (2. * 144.6 / 147.30932209045486 - 1.5)).abs() < 1e-9, "{m:?}");
    assert!(matches!(&first(&sheet(&[], &[("strength", "0.9")]), N).answer, Answer::NotChecked(w) if w.contains("below 1")));
    // A limit of 1.5 fails by 0.518392 (34.56 % of 1.5).
    let s = sheet(&[], &[("strength", "1.5")]);
    let v = first(&s, N);
    assert_eq!(v.answer, Answer::Crossed);
    let m = v.margin().unwrap();
    assert!((m.amount - (144.6 / 147.30932209045486 - 1.5)).abs() < 1e-9 && m.amount < 0., "{m:?}");
    let page = quarter_report::page::page(&s.report(&statics::sheet::Now::None, None));
    assert!(page.contains("FAIL"), "{page}");
    assert!(s.report(&statics::sheet::Now::None, None).result().contains("FAILED"));
    // The stress itself: 147.3 MPa against at most 160 holds, against at most 140 does not.
    assert_eq!(first(&sheet(&[], &[("shear", "160 MPa")]), "Largest throat shear stress").answer, Answer::Held);
    assert_eq!(first(&sheet(&[], &[("shear", "140 MPa")]), "Largest throat shear stress").answer, Answer::Crossed);
    // The leg: 5 mm is 1.049869 times the least for a 10 mm part and holds a limit of 1. 4 mm is 0.84 and does not.
    assert_eq!(first(&sheet(&[], &[("size", "1")]), SIZE).answer, Answer::Held);
    assert_eq!(first(&sheet(&[("h", "4")], &[("size", "1")]), SIZE).answer, Answer::Crossed);
    // Light load, strong weld: holds a limit of 2.
    assert_eq!(first(&sheet(&[("f", "5000")], &[("strength", "3")]), N).answer, Answer::Held);
}

#[test]
fn a_result_on_the_limit_or_without_its_inputs_is_never_a_pass() {
    // On the limit is too close to call.
    let v = of("5", "80", "60", "20000", "100");
    let limit = format!("{}", get(&v, "strength"));
    let v = first(&sheet(&[], &[("strength", &limit)]), N);
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("Too close")), "{:?}", v.answer);
    // A box left empty, a wrong unit.
    for (id, bad, says) in [("h", "", "Leg"), ("f", "5 m", "Load"), ("a", "", "Distance"), ("su", "", "Tensile strength"), ("plate", "0", "Thickness")] {
        let v = first(&sheet(&[(id, bad)], &[("strength", "1")]), N);
        assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains(says)), "{id}: {:?}", v.answer);
    }
    // The thickness is for the least leg alone, and the strength of the weld metal for the safety factor alone. 5 mm on a 10 mm part is 1.049869 times the least.
    let s = sheet(&[("plate", ""), ("f", "10000")], &[("strength", "1.5"), ("size", "1")]);
    assert!(first(&s, N).answer == Answer::Held && matches!(&first(&s, SIZE).answer, Answer::NotChecked(w) if w.contains("Thickness")), "{:?}", s.judge(0).verdicts);
    let s = sheet(&[("su", "")], &[("size", "1"), ("shear", "160 MPa")]);
    assert!(first(&s, SIZE).answer == Answer::Held && first(&s, "Largest throat shear stress").answer == Answer::Held);
    assert!(matches!(&first(&s, "Weld throat shear").answer, Answer::NotChecked(w) if w.contains("Tensile strength")), "{:?}", s.judge(0).verdicts);
    // A weld shorter than 4 legs is not a weld of that size: nothing is passed, whatever the stress.
    let v = first(&sheet(&[("d", "15")], &[("strength", "0.1")]), N);
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("4 times")), "{:?}", v.answer);
    let v = first(&sheet(&[("d", "15")], &[("shear", "100000 MPa")]), "Largest throat shear stress");
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("4 times")), "{:?}", v.answer);
    // No limit at all.
    assert!(matches!(&first(&sheet(&[], &[]), "Fillet weld").answer, Answer::NotChecked(w) if w.contains("No limit")));
}

#[test]
fn what_can_break_first_stays_not_checked_until_a_person_closes_it() {
    let s = sheet(&[("f", "10000")], &[("strength", "1.5")]);
    let names: Vec<_> = s.judge(0).verdicts.iter().map(|v| v.what.clone()).collect();
    for n in ["Base metal at the weld: tearing along the fusion face", "Weld process, electrode and inspection", "Cyclic load (fatigue)"] {
        assert!(names.contains(&n.to_string()), "{n} is not in {names:?}");
    }
    let result = s.report(&statics::sheet::Now::None, None).result();
    assert!(result.contains("Not checked") && !result.starts_with("All"), "{result}");
    // A steady load closes the cycles point, a document and a reason close the other two.
    let mut s = sheet(&[("change", "1"), ("f", "10000")], &[("strength", "1.5")]);
    s.checks[0].seen.insert("joint", "Weld procedure WPS-12 and inspection report 3".into());
    s.checks[0].waived.insert("base", "The plate is 10 mm and the weld is 5 mm: it is checked in the drawing, sheet 2, as a plate in shear.".into());
    let names: Vec<_> = s.judge(0).verdicts.iter().map(|v| v.what.clone()).collect();
    assert!(!names.iter().any(|n| n.starts_with("Base metal") || n.starts_with("Weld process") || n == "Cyclic load (fatigue)"), "{names:?}");
    let result = s.report(&statics::sheet::Now::None, None).result();
    assert!(result.contains("PASS"), "{result}");
}

#[test]
fn the_sheet_is_saved_and_read_again() {
    let s = sheet(&[("a", "50")], &[("strength", "1.2"), ("size", "1.1")]);
    let t = s.to_text();
    assert!(t.contains("[Fillet weld]") && t.contains("Leg of each weld"), "{t}");
    let again = Sheet::read(t.as_bytes()).unwrap_or_else(|e| panic!("{e}\n{t}"));
    assert_eq!(again.to_text(), t);
    assert_eq!(again.judge(0).verdicts, s.judge(0).verdicts);
    // a = 50: the leg is 1.049869 of the least and does not hold 1.1.
    assert_eq!(first(&again, SIZE).answer, Answer::Crossed);
}

/// The example that ships with the app is this sheet. By hand (the 3-4-5 group above): n = 0.9816 against a limit of 1.5 fails
/// by 0.5184, and the leg of 5 mm is 1.0499 of the 4.7625 mm that a 10 mm part needs, which holds a limit of 1.
#[test]
fn the_example_sheet_is_the_one_that_ships_and_reads_as_it_should() {
    let mut s = sheet(&[("f", "20 kN"), ("change", "1")], &[("strength", "1.5"), ("size", "1")]);
    s.title = "Bracket on two fillet welds".into();
    s.by = String::new();
    s.checks[0].name = "Bracket, two welds".into();
    s.checks[0].why = "Made up for this sample. 20 kN hang 100 mm off the middle of two 80 mm welds, 60 mm apart".into();
    s.checks[0].given.insert("h", "5 mm".into());
    s.checks[0].seen.insert("joint", "Weld procedure WPS-12 and inspection report 3 (example, not a real document)".into());
    if let Some(out) = std::env::var_os("OUT") {
        std::fs::write(std::path::Path::new(&out).join("weld.check"), s.to_text()).unwrap();
    }
    assert_eq!(s.to_text(), statics::sample::WELD, "the example in samples/weld.check is not this sheet");
    let again = Sheet::read(statics::sample::WELD.as_bytes()).unwrap();
    let (a, b) = (first(&again, N), first(&again, SIZE));
    assert_eq!(a.answer, Answer::Crossed);
    assert!((a.value.unwrap() - 144.6 / 147.30932209045486).abs() < 1e-9);
    assert!(a.margin().unwrap().amount < 0.);
    assert_eq!(b.answer, Answer::Held);
    // The plate is still open, so the sheet is not green.
    let rep = again.report(&statics::sheet::Now::None, None).result();
    assert!(rep.contains("FAILED") && rep.contains("Not checked") && rep.contains("PASS"), "{rep}");
}
