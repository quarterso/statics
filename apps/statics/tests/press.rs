//! Press fit: a shaft pressed into a hub. Each number is compared with a closed-form answer worked out in the comment above it
//! (not with the formula of the program), then the sheet is held to PASS, FAIL with its margin, and Not checked.
//!
//! Formulas (Shigley and Budynas, Mechanical Engineering Design, ch. 7, press and shrink fits; Lamé's thick-walled cylinder,
//! Timoshenko and Goodier, Theory of Elasticity, art. 28). Radii r = d/2, r_o = D/2, r_i = d_i/2, radial interference δ/2, same E:
//!   p      = E·(δ/2) / ( r·[ (r_o² + r²)/(r_o² − r²) + (r² + r_i²)/(r² − r_i²) ] )        contact pressure
//!   hub bore:  σ_t = +p·(r_o² + r²)/(r_o² − r²),  σ_r = −p                                 tension round the hole
//!   shaft:     σ_t = −2·p·r²/(r² − r_i²),  σ_r = 0 at the bore of a hollow shaft (its worst place); solid: −p and −p
//!   von Mises with no stress along the shaft: √(σ_t² − σ_t·σ_r + σ_r²) = √(((σ_t − σ_r)² + σ_r² + σ_t²) / 2)
//!   F_c    = µ·p·π·d·L          force along the shaft that makes it slip (friction on the whole fit)
//!   T_c    = F_c·d/2            torque that makes it slip
//!   load   = √(F² + (2·T/d)²)   a force along the shaft and the torque as a force round it, at right angles
//!   n_slip = F_c / load,   n_yield = S / the larger von Mises stress

use quarter_report::limits::Answer;
use statics::sheet::{Check, Made, Sheet};
use statics::sums::{full, run, start, Field, Out, SUMS};

const STEEL: &str = "3"; // Steel S235 of the list: E = 210 GPa, S = 235 MPa up to 16 mm, 225 over 16 to 40, 215 over 40 to 100

fn sum() -> &'static statics::sums::Sum {
    SUMS.iter().find(|s| s.id == "press").expect("the sum Press fit")
}

fn given_of<'a>(given: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> String + 'a {
    let s = sum();
    move |f| given.iter().find(|g| g.0 == f).map(|g| g.1.to_string()).unwrap_or_else(|| s.fields.iter().find(|x: &&Field| x.id == f).map(start).unwrap_or_default())
}

fn try_of(given: &[(&str, &str)]) -> Result<Vec<Out>, String> {
    run(sum(), &given_of(given))
}

/// d, L, D in mm, the interference in mm, steel, a solid shaft, friction 0.12, and the others as given.
fn of(d: &str, l: &str, od: &str, dd: &str, more: &[(&str, &str)]) -> Vec<Out> {
    let mut g = vec![("d", d), ("l", l), ("od", od), ("dd", dd), ("material", STEEL)];
    g.extend_from_slice(more);
    try_of(&g).unwrap()
}

fn get(v: &[Out], id: &str) -> f64 {
    v.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("no {id}")).value
}

/// A result in MPa, N, N·m or plain, against the reference in the same unit.
#[track_caller]
fn is(v: &[Out], id: &str, want: f64) {
    let got = get(v, id);
    let got = if matches!(id, "pressure" | "hoop" | "hub" | "shaft") { got / 1e6 } else { got };
    assert!((got - want).abs() <= 1e-9 * want.abs().max(1.), "{id}: Statics has {got}, the reference {want}");
}

/// Von Mises from the three principal stresses, whatever the part: the check of the two special forms of the program.
fn mises(hoop: f64, radial: f64) -> f64 {
    ((hoop - radial).powi(2) + radial.powi(2) + hoop.powi(2)).sqrt() / 2f64.sqrt()
}

#[test]
fn a_solid_shaft_in_a_thick_hub() {
    // d = 50, D = 100, L = 60, δ = 0.05 mm, E = 210 000 MPa. r = 25, r_o = 50: (2500 + 625)/(2500 − 625) = 5/3. Shaft term 1.
    // p = 210000·0.025 / (25·(5/3 + 1)) = 5250 / 66.6667 = 78.75 MPa. Hub bore σ_t = 78.75·5/3 = 131.25 MPa.
    // σ_v = √(131.25² + 131.25·78.75 + 78.75²) = 78.75·7/3 = 183.75 MPa. The solid shaft has −p and −p: σ_v = p = 78.75.
    // n_yield = 215/183.75, S for the 50 mm of the shaft. F_c = 0.12·78.75e6·π·0.05·0.06 N, T_c = F_c·0.025.
    let v = of("50", "60", "100", "0.05", &[("mu", "0.12")]);
    is(&v, "pressure", 78.75);
    is(&v, "hoop", 131.25);
    is(&v, "hub", 183.75);
    is(&v, "shaft", 78.75);
    is(&v, "yield", 215. / 183.75);
    let f = 0.12 * 78.75e6 * std::f64::consts::PI * 0.05 * 0.06;
    is(&v, "axial", f);
    is(&v, "torque", f * 0.025);
    assert!((get(&v, "hub") / 1e6 - mises(131.25, -78.75)).abs() < 1e-9 && (get(&v, "shaft") / 1e6 - mises(-78.75, -78.75)).abs() < 1e-9);
    assert!(v.iter().all(|o| o.id != "slip"), "no load was entered, so no slip factor");
}

#[test]
fn a_hollow_shaft_takes_less_pressure_and_is_the_worse_for_it() {
    // d_i = 30: shaft term (625 + 225)/(625 − 225) = 17/8. p = 5250/(25·(5/3 + 17/8)) = 210·24/91 = 720/13 = 55.3846 MPa.
    // Hub: σ_t = p·5/3 = 1200/13 = 92.3077, σ_v = p·7/3 = 1680/13 = 129.2308. Shaft bore: σ_t = −2·p·625/400 = −3.125·p, σ_r = 0:
    // σ_v = 3.125·p = 173.0769 MPa. The shaft governs. The hub wall of 25 mm has S = 225: n = 225/173.0769 = 1.3.
    let v = of("50", "60", "100", "0.05", &[("di", "30")]);
    is(&v, "pressure", 720. / 13.);
    is(&v, "hoop", 1200. / 13.);
    is(&v, "hub", 1680. / 13.);
    let p = 720. / 13.;
    is(&v, "shaft", mises(-3.125 * p, 0.));
    is(&v, "yield", 225. / (3.125 * p));
    // A thin tube on a thin hub: here the shaft is the weaker part. d_i = 46 (wall 2), D = 200: k_h = (40000 + 2500)/(40000 − 2500) = 17/15,
    // k_s = (2500 + 2116)/(2500 − 2116) = 4616/384 = 12.0208. p = 210000·0.025/(25·(1.13333 + 12.0208)) = 15.9645 MPa.
    // Shaft bore σ_v = 2·p·2500/384 = 15.9645·13.02 ≈ 208 MPa, hub only p·√(k_h² + k_h + 1) = 15.9645·1.8 ≈ 30 MPa.
    let w = of("50", "60", "200", "0.05", &[("di", "46")]);
    let (kh, ks) = (17. / 15., 4616. / 384.);
    let p = 210000. * 0.025 / (25. * (kh + ks));
    is(&w, "pressure", p);
    let bore = mises(-2. * p * 2500. / 384., 0.);
    is(&w, "shaft", bore);
    assert!(get(&w, "shaft") > get(&w, "hub") * 5.);
    // The hub wall is 75 mm.
    is(&w, "yield", 215. / bore);
}

#[test]
fn a_hub_as_thick_as_the_world_leaves_a_shaft_in_a_hole() {
    // D → ∞: k_h → 1, and p = E·δ / (2d) = 210000·0.05/100 = 105 MPa, with the hub bore at σ_t = p. With D = 100 m the
    // factor is 1 + 2·(d/D)² = 1 + 5e-7, so the answer is within 1e-6 of the limit.
    let v = of("50", "60", "100000", "0.05", &[]);
    assert!((get(&v, "pressure") / 1e6 / 105. - 1.).abs() < 1e-6, "{}", get(&v, "pressure"));
    assert!((get(&v, "hoop") / get(&v, "pressure") - 1.).abs() < 1e-6);
}

#[test]
fn it_scales_the_way_the_formulas_say() {
    let a = of("50", "60", "100", "0.05", &[]);
    // Twice the interference: twice the pressure, the stress and the torque, and half the yield factor.
    let b = of("50", "60", "100", "0.1", &[]);
    assert!((get(&b, "pressure") / get(&a, "pressure") - 2.).abs() < 1e-12 && (get(&b, "torque") / get(&a, "torque") - 2.).abs() < 1e-12);
    assert!((get(&b, "yield") * 2. / get(&a, "yield") - 1.).abs() < 1e-12);
    // The whole fit twice as large with twice the interference: the same pressure and stress (it is a ratio of sizes), and
    // the torque goes by the cube (d²·L) and the force along the shaft by the square (d·L).
    let c = of("100", "120", "200", "0.1", &[]);
    assert!((get(&c, "pressure") / get(&a, "pressure") - 1.).abs() < 1e-12 && (get(&c, "hub") / get(&a, "hub") - 1.).abs() < 1e-12);
    assert!((get(&c, "torque") / get(&a, "torque") - 8.).abs() < 1e-12 && (get(&c, "axial") / get(&a, "axial") - 4.).abs() < 1e-12);
    // A longer fit holds in proportion to its length and does not change the pressure.
    let d = of("50", "90", "100", "0.05", &[]);
    assert!((get(&d, "axial") / get(&a, "axial") - 1.5).abs() < 1e-12 && get(&d, "pressure") == get(&a, "pressure"));
    // Pressure goes by E and not by the yield strength: stainless steel 304 (E = 193 GPa) of the list against S235 (210).
    let s = try_of(&[("d", "50"), ("l", "60"), ("od", "100"), ("dd", "0.05"), ("material", "5")]).unwrap();
    assert!((get(&s, "pressure") / get(&a, "pressure") - 193. / 210.).abs() < 1e-12);
    // A shaft that is more slippery holds less, in proportion.
    let e = of("50", "60", "100", "0.05", &[("mu", "0.06")]);
    assert!((get(&e, "axial") / get(&a, "axial") - 0.5).abs() < 1e-12);
}

#[test]
fn the_load_is_a_force_and_a_torque_at_right_angles() {
    // Reference fit above: F_c = 0.12·78.75e6·π·0.05·0.06 = 89 065.8 N, T_c = 2226.6 N·m.
    let f_c = 0.12 * 78.75e6 * std::f64::consts::PI * 0.05 * 0.06;
    // Only a torque of 1500 N·m: 2T/d = 60 000 N. n = 89 065.8 / 60 000 = 1.48443.
    let v = of("50", "60", "100", "0.05", &[("tq", "1500")]);
    is(&v, "slip", f_c / 60_000.);
    // Only a force of 40 kN along the shaft: n = 89 065.8 / 40 000.
    let w = of("50", "60", "100", "0.05", &[("ax", "40 kN")]);
    is(&w, "slip", f_c / 40_000.);
    // Both: √(20000² + 60000²) = 63 245.55 N.
    let x = of("50", "60", "100", "0.05", &[("tq", "1500 N·m"), ("ax", "20000")]);
    is(&x, "slip", f_c / (20_000f64.powi(2) + 60_000f64.powi(2)).sqrt());
    // The same load in the other units: 1500 N·m is 1106.34 lbf·ft, 40 kN is 8992.36 lbf.
    let y = of("50", "60", "100", "0.05", &[("tq", "1106.3418 lbf·ft"), ("ax", "4496.1792 lbf")]);
    let z = of("50", "60", "100", "0.05", &[("tq", "1500 N·m"), ("ax", "20 kN")]);
    assert!((get(&y, "slip") / get(&z, "slip") - 1.).abs() < 1e-5, "{} {}", get(&y, "slip"), get(&z, "slip"));
    // The two kinds of load count the same where F = 2T/d.
    let (a, b) = (of("50", "60", "100", "0.05", &[("tq", "1000")]), of("50", "60", "100", "0.05", &[("ax", "40000")]));
    assert!((get(&a, "slip") / get(&b, "slip") - 1.).abs() < 1e-12);
}

#[test]
fn above_yield_nothing_is_called_valid() {
    // δ = 0.2 mm in the reference fit: p = 315 MPa, σ_v = 735 MPa in the hub, above the 215 of S235 at 50 mm. n = 0.2925.
    let s = sum();
    let g: &[(&str, &str)] = &[("d", "50"), ("l", "60"), ("od", "100"), ("dd", "0.2"), ("material", STEEL), ("tq", "1500")];
    let (outs, notes) = full(s, &given_of(g), None).unwrap();
    assert!(get(&outs, "yield") < 1. && (get(&outs, "yield") - 215. / 735.).abs() < 1e-9);
    for id in ["pressure", "hoop", "torque", "axial", "slip"] {
        assert!(notes.stop(id).is_some_and(|w| w.contains("above yield")), "{id} should stop");
    }
    for id in ["yield", "hub", "shaft"] {
        assert!(notes.stop(id).is_none(), "{id} says why it is a failure, so it stays");
    }
}

#[test]
fn units_are_read_and_nonsense_is_refused() {
    let a = of("50", "60", "100", "0.05", &[]);
    // 50 mm is 1.968504 in, 60 mm is 2.362205 in, 100 mm is 3.937008 in, 0.05 mm is 1.968504 thou.
    let b = of("1.968503937 in", "2.362204724 in", "3.937007874 in", "0.001968503937 in", &[]);
    assert!((get(&a, "pressure") / get(&b, "pressure") - 1.).abs() < 1e-8);
    assert!((get(&a, "torque") / get(&b, "torque") - 1.).abs() < 1e-8);
    for id in ["d", "l", "od", "dd", "mu"] {
        for bad in ["", "0", "-3", "abc", "5 parsecs"] {
            assert!(try_of(&[(id, bad)]).is_err(), "{id} {bad:?}");
        }
    }
    // Wrong kinds: a force for a length, a length for a torque.
    assert!(try_of(&[("d", "50 N")]).is_err() && try_of(&[("tq", "5 m")]).is_err() && try_of(&[("ax", "5 N·m")]).is_err());
    for id in ["tq", "ax", "di"] {
        for bad in ["0", "-3", "abc"] {
            assert!(try_of(&[(id, bad)]).is_err(), "{id} {bad:?}");
        }
    }
    // The hub has to be larger than the shaft, a bore smaller than it, and a coefficient of friction is no more than 1.
    assert!(try_of(&[("od", "50")]).unwrap_err().contains("hub"));
    assert!(try_of(&[("od", "40")]).is_err());
    assert!(try_of(&[("di", "50")]).unwrap_err().contains("bore"));
    assert!(try_of(&[("di", "60")]).is_err());
    assert!(try_of(&[("mu", "1.5")]).unwrap_err().contains("friction"));
}

// ---------- the sheet and the report

/// A 12 mm shaft in a 30 mm hub, 15 mm long, steel S235 of the sheet (E 210 GPa, S 235 MPa): the example that ships.
/// By hand: k_h = (900 + 144)/(900 − 144) = 29/21, p = 210000·0.006/(6·(29/21 + 1)) = 88.2 MPa, hub σ_v = p·√(k_h² + k_h + 1)
/// = 182.6396 MPa, n_yield = 1.286687. F_c = 0.12·88.2e6·π·0.012·0.015 = 5985.111 N, T_c = 35.9107 N·m.
fn sheet(given: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut c = Check::new("press");
    for (k, v) in [("d", "12"), ("l", "15"), ("od", "30"), ("dd", "0.012"), ("mu", "0.12")].iter().chain(given) {
        c.given.insert(k, v.to_string());
    }
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    Sheet { title: "Hub".into(), by: "A. Person".into(), made: Made::known(0), checks: vec![c], ..Sheet::default() }
}

fn first(s: &Sheet, what: &str) -> quarter_report::limits::Verdict {
    s.judge(0).verdicts.into_iter().find(|v| v.what == what).unwrap_or_else(|| panic!("no verdict \"{what}\""))
}

const YIELD: &str = "Safety factor, yield (the weaker of hub and shaft)";
const SLIP: &str = "Safety factor, slip of the fit";
const P: &str = "Contact pressure of the fit";
const N_YIELD: f64 = 235e6 / 182.63964520333477e6;

#[test]
fn the_sheet_says_pass_fail_with_a_margin_or_not_checked() {
    // n_yield = 1.286687: at least 1.2 holds, with 0.086687 to spare. At least 1.5 fails by 0.213313.
    let v = first(&sheet(&[], &[("yield", "1.2")]), YIELD);
    assert_eq!(v.answer, Answer::Held);
    assert!((v.margin().unwrap().amount - (N_YIELD - 1.2)).abs() < 1e-9, "{:?}", v.margin());
    let s = sheet(&[], &[("yield", "1.5")]);
    let v = first(&s, YIELD);
    assert_eq!(v.answer, Answer::Crossed);
    assert!((v.margin().unwrap().amount - (N_YIELD - 1.5)).abs() < 1e-9 && v.margin().unwrap().amount < 0.);
    let page = quarter_report::page::page(&s.report(&statics::sheet::Now::None, None));
    assert!(page.contains("FAIL"), "{page}");
    assert!(s.report(&statics::sheet::Now::None, None).result().contains("FAILED"));
    // 25 N·m with T_c = 35.9107: n = 1.436427. At least 1.3 holds, at least 1.5 fails, and 1 kN of force on top gives 1.396763.
    assert_eq!(first(&sheet(&[("tq", "25")], &[("slip", "1.3")]), SLIP).answer, Answer::Held);
    let v = first(&sheet(&[("tq", "25 N·m")], &[("slip", "1.5")]), SLIP);
    assert_eq!(v.answer, Answer::Crossed);
    assert!((v.value.unwrap() - 1.4364266390896767).abs() < 1e-9 && (v.margin().unwrap().amount - (1.4364266390896767 - 1.5)).abs() < 1e-9);
    let both = first(&sheet(&[("tq", "25"), ("ax", "1000")], &[("slip", "1.3")]), SLIP);
    assert_eq!(both.answer, Answer::Held);
    assert!((both.value.unwrap() - 1.3967630240773534).abs() < 1e-9);
    // The pressure is 88.2 MPa: at most 100 holds, at most 80 fails.
    assert_eq!(first(&sheet(&[], &[("pressure", "100")]), P).answer, Answer::Held);
    assert_eq!(first(&sheet(&[], &[("pressure", "80 MPa")]), P).answer, Answer::Crossed);
    assert_eq!(first(&sheet(&[], &[("pressure", "0.1 GPa")]), P).answer, Answer::Held);
}

#[test]
fn a_result_on_the_limit_or_without_its_inputs_is_never_a_pass() {
    let limit = format!("{N_YIELD}");
    let v = first(&sheet(&[], &[("yield", &limit)]), YIELD);
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("Too close")), "{:?}", v.answer);
    // No torque and no force: nothing to hold the fit against, and a limit for slip is not passed.
    assert!(matches!(&first(&sheet(&[], &[("slip", "1")]), SLIP).answer, Answer::NotChecked(_)));
    for (id, bad, says) in [("d", "", "Diameter"), ("l", "0", "Length"), ("od", "", "Outside"), ("dd", "-1", "Interference"), ("mu", "abc", "friction"), ("tq", "abc", "Torque"), ("od", "10", "hub")] {
        let v = first(&sheet(&[(id, bad)], &[("yield", "1")]), YIELD);
        assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains(says)), "{id}: {:?}", v.answer);
    }
    // The friction is for what holds the fit alone. Without it the stress is worked out as before, 1.286687, and slip waits.
    let s = sheet(&[("mu", ""), ("tq", "25")], &[("yield", "1.2"), ("slip", "1.3"), ("pressure", "80 MPa")]);
    assert!(first(&s, YIELD).answer == Answer::Held && (first(&s, YIELD).value.unwrap() - N_YIELD).abs() < 1e-9 && first(&s, P).answer == Answer::Crossed);
    assert!(matches!(&first(&s, SLIP).answer, Answer::NotChecked(w) if w.contains("friction") && w.contains("needed for: slip of the fit")), "{:?}", first(&s, SLIP).answer);
    assert!(s.judge(0).outs.iter().all(|o| !matches!(o.id, "slip" | "torque" | "axial")));
    // Without a limit for slip it is still named, so the sheet does not pass.
    assert!(matches!(&first(&sheet(&[("mu", "")], &[("yield", "1.2")]), "Slip of the fit").answer, Answer::NotChecked(w) if w.contains("friction")));
    // A limit of 0 or less, or of the wrong kind, is refused.
    for bad in ["0", "-5", "5 N"] {
        assert!(matches!(&first(&sheet(&[], &[("pressure", bad)]), P).answer, Answer::NotChecked(w) if w.contains("limit")), "{bad}");
    }
    // Above yield the slip factor is not valid, and a limit for it is not passed.
    let v = first(&sheet(&[("dd", "0.05"), ("tq", "25")], &[("slip", "1")]), SLIP);
    assert!(matches!(&v.answer, Answer::NotChecked(_)), "{:?}", v.answer);
    // No limit at all.
    assert!(matches!(&first(&sheet(&[], &[]), "Press fit").answer, Answer::NotChecked(w) if w.contains("No limit")));
}

#[test]
fn the_yield_strength_of_a_listed_steel_goes_by_the_thickness_of_what_is_pressed() {
    // S235 up to 16 mm: a 50 mm shaft is thicker, so the value does not apply.
    let v = first(&sheet(&[("d", "50"), ("l", "60"), ("od", "100")], &[("yield", "1")]), YIELD);
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("does not apply at that thickness")), "{:?}", v.answer);
    // A hub of 8 mm wall on a 12 mm shaft is under 16 mm, and so is the 12 mm shaft.
    assert_eq!(first(&sheet(&[("od", "28"), ("dd", "0.01")], &[("yield", "1")]), YIELD).answer, Answer::Held);
    // A hollow shaft counts by its wall: 40 mm over a 30 mm bore is 5 mm, and a hub wall of 10 mm: under 16.
    let hollow = sheet(&[("d", "40"), ("di", "30"), ("od", "60"), ("dd", "0.02")], &[("yield", "1")]);
    assert_eq!(first(&hollow, YIELD).answer, Answer::Held);
}

#[test]
fn what_can_break_first_stays_not_checked_until_a_person_closes_it() {
    let s = sheet(&[("change", "0")], &[("yield", "1")]);
    let names: Vec<_> = s.judge(0).verdicts.iter().map(|v| v.what.clone()).collect();
    for n in ["Surface roughness: part of the interference is smoothed away", "Hub ends: higher pressure, fretting and a notch", "Cyclic load (fatigue)"] {
        assert!(names.contains(&n.to_string()), "{n} is not in {names:?}");
    }
    // A load that is steady needs no fatigue point.
    let steady = sheet(&[("change", "1")], &[("yield", "1")]);
    assert!(!steady.judge(0).verdicts.iter().any(|v| v.what.starts_with("Cyclic")));
    let result = s.report(&statics::sheet::Now::None, None).result();
    assert!(result.contains("Not checked") && !result.starts_with("All"), "{result}");
    // A document closes one, a reason closes the other.
    let mut s = sheet(&[("change", "1")], &[("yield", "1")]);
    s.checks[0].seen.insert("ends", "Hub drawing H-204, sheet 2".into());
    s.checks[0].waived.insert("rough", "The fit is ground and the report of 3 May, section 4, allows for the smoothing.".into());
    let names: Vec<_> = s.judge(0).verdicts.iter().map(|v| v.what.clone()).collect();
    assert!(!names.iter().any(|n| n.starts_with("Hub ends") || n.starts_with("Surface roughness")), "{names:?}");
    assert!(s.report(&statics::sheet::Now::None, None).result().contains("PASS"));
}

#[test]
fn the_sheet_is_saved_and_read_again() {
    let s = sheet(&[("tq", "25"), ("ax", "500 N"), ("di", "4 mm")], &[("yield", "1.1"), ("slip", "1.2"), ("pressure", "120")]);
    let t = s.to_text();
    assert!(t.contains("[Press fit]") && t.contains("Torque on the fit (optional) [tq] = 25 N·m"), "{t}");
    let again = Sheet::read(t.as_bytes()).unwrap_or_else(|e| panic!("{e}\n{t}"));
    assert_eq!(again.to_text(), t);
    assert_eq!(again.judge(0).verdicts, s.judge(0).verdicts);
    assert!(again.judge(0).refused.is_none());
}

/// The example that ships with the app is this sheet. By hand (the fit above): n_yield = 1.286687 holds a limit of 1.2, and the
/// slip factor 1.436427 for 25 N·m fails a limit of 1.5 by 0.063573.
#[test]
fn the_example_sheet_is_the_one_that_ships_and_reads_as_it_should() {
    // Pressing force: 0.2·88.2 MPa·π·12 mm·15 mm = 9975.2 N, and 13 566 N with the 36 % of room. The press has 15 kN.
    let mut s = sheet(&[("tq", "25 N·m"), ("change", "1"), ("mup", "0.2")], &[("yield", "1.2"), ("slip", "1.5"), ("push", "15000 N")]);
    s.title = "Gear hub on a motor shaft".into();
    s.by = String::new();
    s.checks[0].name = "Gear hub, 12 mm shaft".into();
    s.checks[0].why = "Made up for this sample. A 30 mm hub pressed 15 mm onto a 12 mm shaft, 25 N·m on it".into();
    for (k, v) in [("d", "12 mm"), ("l", "15 mm"), ("od", "30 mm"), ("dd", "0.012 mm")] {
        s.checks[0].given.insert(k, v.into());
    }
    s.checks[0].seen.insert("ends", "Hub drawing H-204, sheet 2, chamfer and relief at the ends (example, not a real document)".into());
    if let Some(out) = std::env::var_os("OUT") {
        std::fs::write(std::path::Path::new(&out).join("press.check"), s.to_text()).unwrap();
    }
    assert_eq!(s.to_text(), statics::sample::PRESS, "the example in samples/press.check is not this sheet");
    let again = Sheet::read(statics::sample::PRESS.as_bytes()).unwrap();
    let (a, b) = (first(&again, YIELD), first(&again, SLIP));
    assert_eq!(a.answer, Answer::Held);
    assert!((a.value.unwrap() - N_YIELD).abs() < 1e-9);
    assert_eq!(b.answer, Answer::Crossed);
    assert!((b.value.unwrap() - 1.4364266390896767).abs() < 1e-9);
    assert!((b.margin().unwrap().amount - (1.4364266390896767 - 1.5)).abs() < 1e-9);
    let rep = again.report(&statics::sheet::Now::None, None).result();
    assert!(rep.contains("FAILED") && rep.contains("Not checked") && rep.contains("PASS"), "{rep}");
}

/// The torque and the force go through the shaft itself. By hand, with p = 88.2 MPa of the fit above, 30 mm long:
/// 60 N·m give τ = 16·60 / (π·0.012³) = 176.839 MPa, so the solid shaft has √(88.2² + 3·176.839²) = 318.740 MPa, above the 235 of the steel, and the
/// factor is 235 / 318.740 = 0.7373. The hub alone has 182.640 MPa and 1.2867, and the fit slips at 71.8213 / 60 = 1.197.
#[test]
fn the_torque_and_the_force_stress_the_shaft_itself() {
    let s = sheet(&[("l", "30"), ("tq", "60")], &[("yield", "1.2"), ("slip", "1.1")]);
    let v = first(&s, YIELD);
    assert!((v.value.unwrap() - N_YIELD).abs() < 1e-9);
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("stress the shaft itself")), "{:?}", v.answer);
    // Changed: this said PASS for slip. 1.197 rests on the elastic pressure of 88.2 MPa, which is not there once the shaft is at 318.7 MPa against 235.
    // The number stays, and it is Not checked with the reason and what to do.
    let v = first(&s, SLIP);
    assert!((v.value.unwrap() - 1.1970221992413974).abs() < 1e-9, "{v:?}");
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("The torque brings the shaft above yield") && w.contains("318.7 MPa against 235 MPa") && w.contains("larger shaft")), "{:?}", v.answer);
    let j = s.judge(0);
    let o = |id: &str| j.outs.iter().find(|o| o.id == id).unwrap();
    assert!((j.notes.worst(o("yield")).unwrap().0 - 235. / 318.740).abs() < 1e-5);
    assert!((j.notes.worst(o("shaft")).unwrap().0 / 318.740e6 - 1.).abs() < 1e-5);
    // Without a limit it is named too, because the factor is below 1.
    assert!(matches!(first(&sheet(&[("l", "30"), ("tq", "60")], &[("slip", "1.1")]), YIELD).answer, Answer::NotChecked(_)));
    // Hollow, 8 mm bore, 30 N·m and 4 kN: k_h = 29/21, k_s = (144 + 64) / (144 − 64) = 2.6, p = 210000·0.006 / (6·3.980952) = 52.7512 MPa.
    // At the bore: hoop −3.6·p = −189.904, along 4000 / (π·(12² − 8²) / 4) = 63.662, τ = 110.184·8/12 = 73.456 MPa, τ outside 16·30 / (π·0.012³·(1 − (8/12)⁴)).
    // √((189.904² + 253.566² + 63.662²) / 2 + 3·73.456²) = 261.52 MPa: 0.8986, and 235 / 189.904 = 1.2375 without the loads.
    let s = sheet(&[("l", "30"), ("di", "8"), ("tq", "30"), ("ax", "4 kN")], &[("yield", "1.2")]);
    let v = first(&s, YIELD);
    assert!((v.value.unwrap() - 1.2374654).abs() < 1e-6 && matches!(v.answer, Answer::NotChecked(_)), "{v:?}");
    let j = s.judge(0);
    assert!((j.notes.worst(j.outs.iter().find(|o| o.id == "yield").unwrap()).unwrap().0 - 0.898587).abs() < 1e-5);
    // 25 N·m on the fit that ships: √(88.2² + 3·73.683²) = 155.13 MPa, under the 182.64 of the hub. Nothing changes.
    let s = sheet(&[("tq", "25")], &[("yield", "1.2")]);
    assert_eq!(first(&s, YIELD).answer, Answer::Held);
    assert!(s.judge(0).notes.doubt("yield").is_none());
}

/// What rests on the pressure once the loads bring the shaft past yield: 60 N·m on the 30 mm long fit above, 318.7 MPa against 235.
/// The hub has 182.64 MPa from the pressure alone, so nothing yields before the load is on.
#[test]
fn past_yield_by_the_loads_nothing_passes_on_the_pressure() {
    let at = |given: &[(&'static str, &str)], limits: &[(&'static str, &str)]| sheet(&[&[("l", "30")][..], given].concat(), limits);
    // Slip has 1.197: a limit of 1.3 is not met, and that stays a FAIL. So does the pressure of 88.2 MPa over 80, and under 100 it is no PASS.
    let v = first(&at(&[("tq", "60")], &[("slip", "1.3")]), SLIP);
    assert_eq!(v.answer, Answer::Crossed);
    assert!((v.margin().unwrap().amount - (1.1970221992413974 - 1.3)).abs() < 1e-9);
    assert_eq!(first(&at(&[("tq", "60")], &[("pressure", "80")]), P).answer, Answer::Crossed);
    assert!(matches!(first(&at(&[("tq", "60")], &[("pressure", "100")]), P).answer, Answer::NotChecked(w) if w.contains("above yield")));
    // The hoop stress and the loads at which it slips have no valid value, and the report says why. With a range, so has the lower pressure.
    let s = at(&[("tq", "60"), ("dd", "0.008"), ("dx", "0.012")], &[("slip", "0.5")]);
    let j = s.judge(0);
    for id in ["hoop", "torque", "axial", "held"] {
        assert!(j.notes.stop(id).is_some_and(|w| w.contains("above yield")), "{id}");
        assert_eq!(j.notes.shown(j.outs.iter().find(|o| o.id == id).unwrap()), "not valid", "{id}");
    }
    for id in ["yield", "hub", "shaft"] {
        assert!(j.notes.stop(id).is_none(), "{id} says why it is a failure, so it stays");
    }
    // F_c = 0.12·58.8 MPa·π·12·30 = 7980.15 N against 10 000 N: 0.798, over the limit of 0.5 and no PASS.
    let v = first(&s, SLIP);
    assert!((v.value.unwrap() - 0.798015).abs() < 1e-6 && matches!(v.answer, Answer::NotChecked(_)), "{v:?}");
    // The shaft is pressed in before the torque is on it: 0.2·88.2 MPa·π·12·30 = 19 950.4 N, 27 132 N with the 36 % of room.
    let push = "Largest force to press the shaft in";
    assert_eq!(first(&at(&[("tq", "60"), ("mup", "0.2")], &[("push", "28 kN")]), push).answer, Answer::Held);
    // A force alone, on a fit 60 mm long: 18 kN over π·12²/4 = 113.097 mm² are 159.155 MPa, and with 88.2 all round the shaft that is their sum, 247.35 MPa.
    // It slips at 23 940.44 / 18 000 = 1.33. With 16 kN it is 141.471 + 88.2 = 229.67 MPa, below 235, and 1.496 holds.
    let v = first(&at(&[("l", "60"), ("ax", "18 kN")], &[("slip", "1.1")]), SLIP);
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("The force along the shaft brings") && w.contains("247.4 MPa")), "{:?}", v.answer);
    assert_eq!(first(&at(&[("l", "60"), ("ax", "16 kN")], &[("slip", "1.1")]), SLIP).answer, Answer::Held);
    // A torque on both sides of yield: 42 N·m give √(88.2² + 3·123.787²) = 231.84 MPa and hold, 43 N·m give 236.57 MPa and do not.
    assert_eq!(first(&at(&[("l", "60"), ("tq", "42")], &[("slip", "1.1")]), SLIP).answer, Answer::Held);
    assert!(matches!(first(&at(&[("l", "60"), ("tq", "43")], &[("slip", "1.1")]), SLIP).answer, Answer::NotChecked(_)));
    // Hollow, 8 mm bore, 30 N·m and 4 kN: 261.52 MPa at the bore (worked out above), and 7159.22 / √(4000² + 5000²) = 1.118.
    let v = first(&at(&[("di", "8"), ("tq", "30"), ("ax", "4 kN")], &[("slip", "1.05")]), SLIP);
    assert!((v.value.unwrap() - 1.1180829).abs() < 1e-6, "{v:?}");
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("The torque and the force along the shaft bring") && w.contains("261.5 MPa")), "{:?}", v.answer);
}
