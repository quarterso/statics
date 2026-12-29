//! Row 79: contact stress between curved parts, after Hertz: a sphere or a cylinder, on another one, on a flat, or in a socket.
//! Every number is worked out by hand here (the books were not opened: Johnson, Contact Mechanics, chapters 3 and 4, and Shigley,
//! chapter 3, are the usual place of these formulas), then held against the sum, the sheet, and the command a person types.
//!
//! Two bodies of steel, E = 210 GPa and ν = 0.3, so E* = 1 / (2·(1 − 0.09) / 210e9) = 210e9 / 1.82 = 115.3846 GPa.
//! Sphere:   1/R = 1/R1 + 1/R2 (R2 negative in a socket, none on a flat)   a = (3·F·R / (4·E*))^(1/3)   p0 = 3·F / (2·π·a²)
//! Line:     b = √(4·F·R / (π·L·E*))   p0 = 2·F / (π·b·L)
//! Shear under the surface, on the axis, as a part of p0, with s = z / a (z / b for a line), compression positive:
//!   sphere  σz = 1 / (1 + s²)   σr = σθ = (1 + ν)·(1 − s·atan(1/s)) − 1 / (2·(1 + s²))   τ = (σz − σr) / 2
//!           at s = 0.48, ν = 0.3: atan(2.0833) = 1.1226, σr = 1.3·(1 − 0.53885) − 0.40637 = 0.19313, σz = 0.81274, τ = 0.3098.
//!   line    σz = 1 / √(1 + s²)   σx = (1 + 2·s²) / √(1 + s²) − 2·s   σy = ν·(σx + σz)
//!           at s = 0.786: √(1 + s²) = 1.27193, σx = 2.0 · 1.38188… = 0.18565, σz = 0.78619, τ = 0.30027.

use std::process::Command;

use quarter_report::limits::Answer;
use statics::sheet::{Check, Made, Now, Sheet};
use statics::sums::{full, start, Field, Notes, Out, SUMS};

mod common;
use common::TempDir;

fn sum() -> &'static statics::sums::Sum {
    SUMS.iter().find(|s| s.id == "hertz").expect("the sum Contact stress between curved parts")
}

/// Steel of 1000 MPa yield, typed (the sixth choice of the list is the one that is typed), isotropic. A sphere on a flat.
const BASE: [(&str, &str); 14] = [("material", "6"), ("material_e", "210"), ("material_s", "1000"), ("material_nu", "0.3"), ("material_same", "0"), ("want", "1.25"), ("change", "1"), ("shape", "0"), ("setting", "1"), ("r1", "10"), ("r2", "30"), ("l", "20"), ("f", "100"), ("e2", "")];

fn work(more: &[(&str, &str)]) -> Result<(Vec<Out>, Notes), String> {
    let s = sum();
    let given = |f: &str| more.iter().chain(BASE.iter()).find(|g| g.0 == f).map(|g| g.1.to_string()).unwrap_or_else(|| s.fields.iter().find(|x: &&Field| x.id == f).map(start).unwrap_or_default());
    full(s, &given, None)
}

fn get(v: &[Out], id: &str) -> f64 {
    v.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("no {id}")).value
}

fn mark(n: &Notes, sign: &str) -> f64 {
    n.marks.iter().find(|m| m.sign == sign).unwrap_or_else(|| panic!("no mark {sign}")).value
}

#[track_caller]
fn near(got: f64, want: f64, part: f64) {
    assert!((got - want).abs() <= want.abs() * part, "Statics has {got}, by hand {want}");
}

#[test]
fn a_sphere_on_a_flat() {
    // R = 10 mm, F = 100 N. a³ = 3·100·0.01 / (4·115.3846e9) = 6.5e-12, a = 1.866256e-4 m. a² = 3.482755e-8.
    // a² = 3.482912e-8, p0 = 300 / (2π·a²) = 1.37088e9 Pa; the same from p0 = (6·F·E*² / (π³·R²))^(1/3) = (2.576275e27)^(1/3).
    // c = 0.3098, so τ = 0.42470e9. n = 500e6 / 424.70e6 = 1.17730.
    let (v, n) = work(&[]).unwrap();
    near(get(&v, "radius"), 1.866256e-4, 1e-6);
    near(get(&v, "pressure"), 1.37088e9, 2e-5);
    near(get(&v, "reff"), 0.01, 1e-12);
    near(get(&v, "modulus"), 210e9 / 1.82, 1e-12);
    near(get(&v, "shear"), 0.3098 * 1.37088e9, 2e-3);
    near(get(&v, "yield"), 500e6 / (0.3098 * 1.37088e9), 2e-3);
    // Where the shear is largest: 0.48 of the radius of the circle.
    near(get(&v, "depth"), 0.48 * 1.866256e-4, 0.02);
    near(get(&v, "small"), 0.01866256, 1e-5);
    // The shear is looked for by steps, so what it found is what Johnson prints for ν = 0.3, and at least what is worked out above.
    assert!((0.3095..0.3102).contains(&mark(&n, "c_τ")) && (0.47..0.49).contains(&mark(&n, "k_z")), "{} at {}", mark(&n, "c_τ"), mark(&n, "k_z"));
    assert!(n.stops.is_empty(), "{:?}", n.stops);
}

#[test]
fn a_sphere_on_another_sphere_and_in_a_socket() {
    // Two spheres of 10 mm, F = 10 N: R = 5 mm. a³ = 3·10·0.005 / 4.615384e11 = 3.25e-13, a = 6.8753e-5 m, a² = 4.727e-9.
    // p0 = 30 / (2π·4.727e-9) = 1.01006e9 Pa.
    let (v, _) = work(&[("setting", "0"), ("r2", "10"), ("f", "10")]).unwrap();
    near(get(&v, "reff"), 0.005, 1e-12);
    near(get(&v, "radius"), 6.8753e-5, 1e-4);
    near(get(&v, "pressure"), 1.01006e9, 1e-4);
    // A sphere of R1 = 10 mm in a socket of R2 = 12 mm, F = 100 N: 1/R = 1/10 − 1/12 = 1/60 per mm, R = 60 mm. a³ = 3.9e-11,
    // a = 3.3912e-4 m, a² = 1.150024e-7. p0 = 300 / (2π·1.150024e-7) = 4.15177e8 Pa. a / R1 = 0.033912.
    let (v, _) = work(&[("setting", "2"), ("r2", "12")]).unwrap();
    near(get(&v, "reff"), 0.06, 1e-12);
    near(get(&v, "radius"), 3.3912e-4, 1e-4);
    near(get(&v, "pressure"), 4.15177e8, 1e-4);
    near(get(&v, "small"), 0.033912, 1e-4);
    // The hollow has to be larger than the part in it. The same radius or less is a surface contact, and nothing is worked out.
    for r2 in ["10", "9", "-12", "0", ""] {
        assert!(work(&[("setting", "2"), ("r2", r2)]).is_err(), "{r2}");
    }
    assert!(work(&[("setting", "2"), ("r2", "10")]).unwrap_err().contains("larger than the part"));
    // The other radius is not asked for on a flat, so a stale value in its box is not used.
    let (a, _) = work(&[("setting", "1"), ("r2", "5")]).unwrap();
    near(get(&a, "reff"), 0.01, 1e-12);
}

#[test]
fn a_cylinder_on_a_flat_on_another_and_in_a_socket() {
    // R = 10 mm, L = 20 mm, F = 2000 N, so 1e5 N/m. b = √(4·2000·0.01 / (π·0.02·115.3846e9)) = √(80 / 7.24983e9) = 1.050462e-4 m.
    // p0 = 4000 / (π·1.050462e-4·0.02) = 6.06038e8 Pa. τ = 0.3003·p0 = 1.8199e8. n = 500e6 / 1.8199e8 = 2.7474.
    let (v, n) = work(&[("shape", "1"), ("f", "2000")]).unwrap();
    near(get(&v, "radius"), 1.050462e-4, 1e-5);
    near(get(&v, "pressure"), 6.06038e8, 1e-5);
    near(get(&v, "shear"), 0.3003 * 6.06038e8, 2e-3);
    near(get(&v, "depth"), 0.786 * 1.050462e-4, 0.02);
    assert!((0.2995..0.3012).contains(&mark(&n, "c_τ")) && (0.76..0.81).contains(&mark(&n, "k_z")), "{} at {}", mark(&n, "c_τ"), mark(&n, "k_z"));
    // Two cylinders of 10 mm: R = 5 mm. b = √(4·2000·0.005 / 7.24983e9) = 7.4279e-5, p0 = 4000 / (π·7.4279e-5·0.02) = 8.5708e8 (that of the flat times √2).
    let (v, _) = work(&[("shape", "1"), ("f", "2000"), ("setting", "0"), ("r2", "10")]).unwrap();
    near(get(&v, "pressure"), 8.5708e8, 1e-3);
    // In a groove of 12 mm: R = 60 mm. b = √(4·2000·0.06 / 7.24983e9) = 2.5731e-4, p0 = 4000 / (π·2.5731e-4·0.02) = 2.4742e8.
    let (v, _) = work(&[("shape", "1"), ("f", "2000"), ("setting", "2"), ("r2", "12")]).unwrap();
    near(get(&v, "pressure"), 2.4742e8, 1e-3);
    // A sphere and a cylinder are not the same sum: the sphere takes no length, and the line one needs it.
    assert!(work(&[("shape", "1"), ("l", "")]).is_err() && work(&[("shape", "1"), ("l", "0")]).is_err());
    assert!(work(&[("shape", "0"), ("l", "")]).is_ok());
}

#[test]
fn a_second_material_changes_the_pair_and_leaves_the_yield_of_the_other_open() {
    // Steel on aluminum (70 GPa, 0.33): 1/E* = 0.91 / 210e9 + 0.8911 / 70e9 = 1.706333e-11, E* = 5.86049e10. R = 10 mm, F = 100 N.
    // a³ = 3 / (4·5.86049e10) = 1.279728e-11, a = 2.33905e-4 m, a² = 5.47118e-8, p0 = 300 / (2π·5.47118e-8) = 8.7270e8.
    let (v, n) = work(&[("e2", "70"), ("nu2", "0.33")]).unwrap();
    near(get(&v, "modulus"), 5.86049e10, 1e-5);
    near(get(&v, "pressure"), 8.7270e8, 1e-3);
    assert!(n.open("yield").is_some_and(|w| w.contains("other part")), "{:?}", n.unknown);
    // One of the two is not enough, and nothing is taken for the other.
    for more in [&[("e2", "70")][..], &[("nu2", "0.33")], &[("e2", "70"), ("nu2", "0.5")], &[("e2", "70"), ("nu2", "0")], &[("e2", "0"), ("nu2", "0.3")]] {
        assert!(work(more).is_err(), "{more:?}");
    }
    assert!(work(&[("e2", "70")]).unwrap_err().contains("both E and Poisson"));
}

#[test]
fn yielding_and_a_patch_that_is_not_small_stop_the_sum() {
    // F = 1000 N on the flat: p0 = 1.37088e9·10^(1/3) = 2.9535e9, τ = 0.915e9, over half of the yield strength of 1000 MPa.
    let (_, n) = work(&[("f", "1000")]).unwrap();
    assert!(n.stop("pressure").is_some_and(|w| w.contains("gives way") && w.contains("half of the yield strength")), "{:?}", n.stops);
    // Hard enough not to yield (1e5 MPa), a = 1.866256e-4·150^(1/3) = 9.916e-4 m: 9.9 % of 10 mm holds, a = 1.0132e-3 at 160 times
    // the load is 10.1 % and does not.
    let hard = [("material_s", "100000")];
    let (_, n) = work(&[&hard[..], &[("f", "15000")]].concat()).unwrap();
    assert!(n.stops.is_empty(), "{:?}", n.stops);
    let (v, n) = work(&[&hard[..], &[("f", "16000")]].concat()).unwrap();
    near(get(&v, "small"), 0.10132, 1e-3);
    assert!(n.stop("shear").is_some_and(|w| w.contains("not small") && w.contains("10 %")), "{:?}", n.stops);
    // A cylinder only 2 mm long, with the contact 0.21 mm wide: it needs 10 times that.
    let (v, n) = work(&[("shape", "1"), ("f", "200"), ("l", "2")]).unwrap();
    near(get(&v, "radius"), 1.050462e-4, 1e-5);
    assert!(n.stop("pressure").is_some_and(|w| w.contains("at least 10 times")), "{:?}", n.stops);
    assert!(work(&[("shape", "1"), ("f", "220"), ("l", "2.2")]).unwrap().1.stops.is_empty());
    // Not an isotropic material.
    assert!(work(&[("material_same", "1")]).unwrap_err().contains("not isotropic"));
}

#[test]
fn nonsense_is_refused_and_never_filled_in() {
    for id in ["r1", "f"] {
        for bad in ["", "0", "-5", "nan", "x", "5 N·m"] {
            assert!(work(&[(id, bad)]).is_err(), "{id} {bad}");
        }
    }
    assert!(work(&[("material_e", "")]).is_err() && work(&[("material_s", "0")]).is_err() && work(&[("material_nu", "0.5")]).is_err());
    // Huge: the radius of the contact and the pressure are numbers, or the sum says that they are not.
    assert!(work(&[("f", "1e300")]).is_err() || work(&[("f", "1e300")]).unwrap().1.stop("pressure").is_some());
}

fn typed() -> Made {
    Made { name: "Hard steel".into(), source: "Made up for the test".into(), e: "210 GPa".into(), yields: "1000 MPa".into(), density: "7.85 g/cm³".into(), nu: "0.3".into(), same: Some(true) }
}

fn sheet(given: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut c = Check::new("hertz");
    for (k, v) in [("shape", "0"), ("setting", "1"), ("r1", "10 mm"), ("f", "100 N"), ("change", "1")].iter().chain(given) {
        c.given.insert(k, v.to_string());
    }
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    Sheet { title: "Roller".into(), by: "A. Person".into(), made: typed(), checks: vec![c], ..Sheet::default() }
}

fn first(s: &Sheet, what: &str) -> quarter_report::limits::Verdict {
    s.judge(0).verdicts.into_iter().find(|v| v.what == what).unwrap_or_else(|| panic!("no verdict \"{what}\""))
}

const P: &str = "Largest contact pressure";
const S: &str = "Largest shear under the surface";
const N: &str = "Safety factor against first yield under the surface";

#[test]
fn the_sheet_says_pass_fail_with_a_margin_or_not_checked() {
    // p0 = 1370.9 MPa. The patch is 1.9 % of the radius, so the doubt is 1.9 %: 26 MPa.
    assert_eq!(first(&sheet(&[], &[("pressure", "1500 MPa")]), P).answer, Answer::Held);
    assert_eq!(first(&sheet(&[], &[("pressure", "1300")]), P).answer, Answer::Crossed);
    // 1390 is 1.4 % above the value, less than the doubt of the theory: not called.
    assert!(matches!(first(&sheet(&[], &[("pressure", "1390 MPa")]), P).answer, Answer::NotChecked(w) if w.contains("Too close")));
    // τ = 424.7 MPa.
    assert_eq!(first(&sheet(&[], &[("shear", "500 MPa")]), S).answer, Answer::Held);
    assert_eq!(first(&sheet(&[], &[("shear", "400 MPa")]), S).answer, Answer::Crossed);
    // n = 1.17727: 1.1 holds, 1.2 does not. The yield of the other part is not known, only when it is another material.
    assert_eq!(first(&sheet(&[], &[("yield", "1.1")]), N).answer, Answer::Held);
    assert_eq!(first(&sheet(&[], &[("yield", "1.2")]), N).answer, Answer::Crossed);
    let v = first(&sheet(&[("e2", "70 GPa"), ("nu2", "0.33")], &[("yield", "1.1")]), N);
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("other part")), "{:?}", v.answer);
    // A load that makes it yield: nothing is judged, however high the limit.
    for (what, id) in [(P, "pressure"), (S, "shear"), (N, "yield")] {
        let v = first(&sheet(&[("f", "1000 N")], &[(id, if id == "yield" { "0.5" } else { "100000 MPa" })]), what);
        assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("gives way")), "{what}: {:?}", v.answer);
    }
    // A box that was left blank.
    for (id, bad) in [("r1", ""), ("f", ""), ("r1", "0 mm")] {
        let s = sheet(&[(id, bad)], &[("pressure", "1500 MPa")]);
        assert!(matches!(first(&s, P).answer, Answer::NotChecked(_)) && s.judge(0).outs.is_empty(), "{id}");
    }
}

fn check(text: &str, t: &TempDir) -> (Option<i32>, String) {
    let f = t.write("hertz.check", text);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("check").arg(&f).output().unwrap();
    (o.status.code(), String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr))
}

/// Through the command that a person types, from the file of the sheet to the words and the exit code.
#[test]
fn the_command_reads_a_sheet_of_the_contact_and_says_pass_fail_or_not_checked() {
    let t = TempDir::new("hertz-cli");
    let closed = |given: &[(&'static str, &str)], limits: &[(&'static str, &str)]| {
        let mut s = sheet(given, limits);
        for (id, w) in [("cycles", "Rig test T-9, page 3"), ("depth", "Drawing D-12, case depth 2 mm"), ("slide", "Rig note R-4, rolling only")] {
            s.checks[0].seen.insert(id, w.into());
        }
        s.to_text()
    };
    let (code, text) = check(&closed(&[], &[("pressure", "1500 MPa"), ("shear", "500 MPa")]), &t);
    assert!(code == Some(5) && text.matches("[pass]").count() == 2 && text.contains("largest contact pressure"), "{code:?} {text}");
    let (code, text) = check(&closed(&[], &[("shear", "400 MPa")]), &t);
    assert!(code == Some(3) && text.contains("[fail]"), "{code:?} {text}");
    // A cylinder in a groove, as a file says it: the line of the shape is read, and the length is used.
    let (code, text) = check(&closed(&[("shape", "1"), ("setting", "2"), ("r2", "12 mm"), ("l", "20 mm"), ("f", "2 kN")], &[("pressure", "300 MPa")]), &t);
    assert!(code == Some(5) && text.contains("[pass]"), "{code:?} {text}");
    // It yields: nothing is passed, and the words say why.
    let (code, text) = check(&closed(&[("f", "1 kN")], &[("pressure", "100000 MPa")]), &t);
    assert!(code == Some(5) && !text.contains("[pass]") && text.contains("gives way"), "{code:?} {text}");
    // The ends of the file: a sheet that was cut is refused.
    let whole = closed(&[], &[("pressure", "1500 MPa")]);
    let (code, text) = check(&whole[..whole.len() - 20], &t);
    assert!(code == Some(2) && !text.contains("[pass]"), "{code:?} {text}");
    let again = Sheet::read(sheet(&[], &[("pressure", "1500 MPa")]).to_text().as_bytes()).unwrap();
    assert_eq!(again.judge(0).verdicts, sheet(&[], &[("pressure", "1500 MPa")]).judge(0).verdicts);
    assert!(again.report(&Now::None, None).result().contains("Not checked"));
}
