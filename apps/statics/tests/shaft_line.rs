//! Job 61: a shaft from its loads and the places of its bearings, from the file of a sheet to the words that a person reads.
//!
//! The example of samples/shaft.check, by hand. d = 30 mm, bearings at 0 and 400 mm, 1200 N at 200 mm, 500 N at 500 mm.
//!   R_B = (1200·200 + 500·500) / 400 = 1225 N, R_A = 1700 − 1225 = 475 N.
//!   M(200) = 475·0.2 = 95 N·m, M(400) = −500·0.1 = −50 N·m, so 95 N·m decides.
//!   σ = 32·95 / (π·0.03³) = 35.84 MPa, τ = 16·80 / (π·0.03³) = 15.09 MPa, σ_v = √(35.84² + 3·15.09²) = 44.36 MPa, 345 / 44.36 = 7.778.
//!   I = π·30⁴ / 64 = 39 761 mm⁴, E·I = 8349.8 N·m².
//!   Slope at the first bearing (Missouri S&T, rows 1 and 7): 1200·0.4² / (16·E·I) − 50·0.4 / (6·E·I) = 0.0014372 − 0.0003992 = 0.001038 rad.
//!   Deflection: 0.1322 mm at 191 mm, integrated twice by a small program of its own. At midspan by the table 0.1916 − 0.0599 = 0.1317 mm.
//!   Twist: 80·0.2 / (80.77e9·7.952e-8) = 0.002491 rad = 0.1427°.
//!   Fatigue: S_e = 245·0.7927·0.8617·0.814 = 136.2 MPa, σ_a = 1.5·35.84 = 53.76, σ_m = √3·1.3·15.09 = 33.98, n = 1 / (53.76/136.2 + 33.98/490) = 2.155.
//!   Critical speed: the bare span 22 850 rpm. 20 kg at midspan: 20·0.4³ / (48·E·I) = 3.194e-6. 2 kg at the end: 2·0.1²·0.5 / (3·E·I) = 3.99e-7,
//!   and the 100 mm outside 3.5e-8. n = 4897 rpm, over 1500 is 3.265.

mod common;

use common::TempDir;
use quarter_report::limits::{Answer, Verdict};
use statics::sample::LINE;
use statics::sheet::{Judged, Sheet};
use std::process::Command;

fn statics(text: &str, more: &[&str]) -> (i32, String) {
    let d = TempDir::new(&format!("line-{}", quarter_report::sha256(text.as_bytes())[..12].to_owned() + &more.join("")));
    let f = d.write("shaft.check", text);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("check").arg(f).args(more).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr))
}

/// The sample with other values, by the names in the brackets. A key that is not in it is added.
fn with(changes: &[(&str, &str)]) -> String {
    let mut lines: Vec<String> = LINE.lines().map(String::from).collect();
    for (k, v) in changes {
        let key = format!("[{k}] =");
        match lines.iter_mut().find(|l| l.contains(&key)) {
            Some(l) => *l = format!("x {key} {v}"),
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
fn not(v: &Verdict, why: &str) {
    assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains(why)), "{v:?} does not say \"{why}\"");
}

#[test]
fn a_sheet_goes_in_and_every_answer_comes_out() {
    let (code, text) = statics(LINE, &[]);
    assert_eq!(code, 3, "{text}");
    let line = |what: &str| text.lines().find(|l| l.contains(what)).unwrap_or_else(|| panic!("no {what} in {text}"));
    for (what, word, value) in [("safety factor, yield", "[pass]", "7.778"), ("safety factor, fatigue", "[pass]", "2.155"), ("critical speed ratio", "[pass]", "3.265"), ("largest deflection", "[pass]", "0.1322 mm"), ("slope at the bearing", "[fail]", "0.001038"), ("angle of twist", "[pass]", "0.1427")] {
        assert!(line(what).starts_with(word) && line(what).contains(value), "{}", line(what));
    }
    // What the calculation does not know is said, so nobody reads five times PASS as all of it.
    assert!(line("shoulders and other diameters").starts_with("[not checked]") && line("soft bearings").starts_with("[not checked]"), "{text}");
    let j = judge(&[]);
    for (id, v) in [("moment", 95.), ("first_bearing", 475.), ("second_bearing", 1225.), ("bending", 35.839e6), ("shear", 15.090e6), ("all", 44.358e6), ("limit", 136.23e6), ("goes", 53.759e6), ("stays", 33.978e6), ("loaded", 4897.0 / 60.), ("critical", 22_850. / 60.)] {
        near(value(&j, id), v, 1e-4);
    }
}

/// 1000 N at 100 mm and 1000 N at 300 mm, at right angles, bearings 400 mm apart: each plane has 75 and 25 N·m at the two
/// loads, so both see √(75² + 25²) = 79.06 N·m. In one plane it is 100 N·m, and with the second one turned round 50 N·m.
#[test]
fn loads_in_two_directions_are_not_added_as_if_they_were_one() {
    let at = |angle: &str| value(&judge(&[("f1", "1000 N"), ("x1", "100 mm"), ("k1", ""), ("f2", "1000 N"), ("x2", "300 mm"), ("a2", angle)]), "moment");
    near(at("90"), 79.0569, 1e-5);
    near(at("0"), 100., 1e-9);
    near(at("180"), 50., 1e-9);
}

/// 1000 N, 100 mm outside a bearing, on a span of 400 mm: M = 100 N·m, the end sinks F·c²·(L + c) / (3·E·I) =
/// 1000·0.01·0.5 / (3·8349.8) = 0.1996 mm, and the bearing beside it tilts by M·L / (3·E·I) = 0.001597 rad.
#[test]
fn a_load_outside_the_bearings() {
    let j = judge(&[("f1", "1000 N"), ("x1", "500 mm"), ("k1", ""), ("f2", ""), ("x2", ""), ("a2", ""), ("k2", "")]);
    near(value(&j, "moment"), 100., 1e-9);
    near(value(&j, "bend"), 0.19960e-3, 1e-4);
    near(value(&j, "slope"), 0.0015968, 1e-4);
    near(value(&j, "second_bearing"), 1250., 1e-9);
}

/// The shaft weighs 7850·7.0686e-4·9.80665 = 54.42 N/m. At most 54.42·0.4² / 8 = 1.088 N·m, which beats 54.42·0.1² / 2.
#[test]
fn the_weight_of_the_shaft_is_added_when_it_is_not_in_the_loads() {
    let j = judge(&[("weight", "Allow for it in the check")]);
    near(value(&j, "moment"), 96.0883, 1e-5);
    assert!(j.notes.doubt("bend").unwrap().1.contains("weight of the shaft"));
    // 0.1322 mm by the loads. A limit just over that is not a pass while the weight and shear are open.
    not(of(&judge(&[("weight", "Allow for it in the check"), ("limit bend", "0.1335")]), "Largest deflection"), "weight of the shaft");
    // 20 kg weigh 196 N. A load of 100 N there cannot have the weight in it.
    let light = [("f1", "100 N"), ("f2", ""), ("x2", ""), ("a2", ""), ("k2", "")];
    not(of(&judge(&light), "Safety factor, yield"), "Enter the load with the weight in it");
    assert_eq!(of(&judge(&[&light[..], &[("weight", "The shaft stands upright")]].concat()), "Safety factor, yield").answer, Answer::Held);
}

#[test]
fn what_is_missing_is_never_a_pass() {
    // Fatigue: each of its values, and a hollow shaft.
    for (k, v, says) in [("su", "", "the tensile strength"), ("kf", "", "the notch factor for bending"), ("kfs", "", "the notch factor for torsion"), ("surface", "Not stated", "the surface finish"), ("change", "Not stated", "the torque type"), ("inner", "10 mm", "only for a solid shaft")] {
        not(of(&judge(&[(k, v)]), "Safety factor, fatigue"), says);
    }
    // Half a load, no material, no density: no answer at all, or none for what needs it.
    for (k, v, says) in [("x2", "", "Load 2 is not complete"), ("a2", "", "Load 2 is not complete"), ("f2", "", "Load 2 is not complete"), ("f1", "", "Load 1"), ("bb", "", "Second bearing"), ("turns", "", "Speed"), ("torque", "", "Torque"), ("d", "NaN", "Diameter"), ("f1", "0", "")] {
        let j = judge(&[(k, v), if k == "f1" && v == "0" { ("f2", "0") } else { ("limit yield", "2") }]);
        assert!(j.outs.is_empty() && j.verdicts.iter().all(|v| matches!(v.answer, Answer::NotChecked(_))), "{k} {v}: {:?}", j.verdicts);
        assert!(j.refused.as_deref().unwrap().contains(says), "{k}: {:?}", j.refused);
    }
    let no_density = |t: String| t.replace("density = 7.85 g/cm³", "density =");
    let j = Sheet::read(no_density(with(&[])).as_bytes()).unwrap().judge(0);
    not(of(&j, "Critical speed ratio"), "density");
    assert_eq!(of(&j, "Safety factor, yield").answer, Answer::Held);
    let j = Sheet::read(no_density(with(&[("weight", "Allow for it in the check")])).as_bytes()).unwrap().judge(0);
    assert!(j.refused.unwrap().contains("needs the density"));
    // A mass that nobody entered lowers the critical speed, so there is no pass without it. 0 is an answer.
    not(of(&judge(&[("k2", "")]), "Critical speed ratio"), "mass at load 2 was not entered");
    assert_eq!(of(&judge(&[("k2", "0")]), "Critical speed ratio").answer, Answer::Held);
    let (code, text) = statics(&with(&[("bb", "")]), &[]);
    assert!(code == 5 && !text.contains("[pass]"), "{code}: {text}");
}

#[test]
fn what_cannot_be_is_refused() {
    for (changes, says) in [
        (&[("bb", "600 mm")][..], "Both bearings must be on the shaft"),
        (&[("ba", "400 mm")], "farther from the left end"),
        (&[("x1", "501 mm")], "between 0 and the length"),
        (&[("t2", "0 mm")], "same place"),
        (&[("inner", "30 mm")], "bore must be smaller"),
        (&[("x1", "0 mm"), ("x2", "400 mm")], "nothing bends the shaft"),
        (&[("d", "1e300 m")], ""),
    ] {
        assert!(judge(changes).refused.unwrap_or_else(|| panic!("{changes:?} was worked out")).contains(says), "{changes:?}");
    }
    // A short span: only strength is told. Over yield: no deflection is told, and yield itself fails.
    let j = judge(&[("bb", "149 mm"), ("x1", "80 mm")]);
    for w in ["Largest deflection", "Slope", "Critical speed ratio"] { not(of(&j, w), "at least 5 times") }
    let j = judge(&[("f1", "20 kN")]);
    assert_eq!(of(&j, "Safety factor, yield").answer, Answer::Crossed);
    not(of(&j, "Largest deflection"), "above yield");
}

/// At its limit a value is not called: 7.778 against 7.78. And one step to each side it is.
#[test]
fn a_value_at_its_limit_is_not_called() {
    not(of(&judge(&[("limit yield", "7.7777")]), "Safety factor, yield"), "Too close to the limit");
    assert_eq!(of(&judge(&[("limit yield", "7.7")]), "Safety factor, yield").answer, Answer::Held);
    assert_eq!(of(&judge(&[("limit yield", "7.85")]), "Safety factor, yield").answer, Answer::Crossed);
}

/// Dunkerley may be too low and never too high. Two equal masses at a third and two thirds of a massless span have the exact
/// answer 1 / ω² = m·(δ11 + δ12), with δ11 = 4·L³ / (243·E·I) and δ12 = 7·L³ / (486·E·I).
#[test]
fn the_critical_speed_is_on_the_safe_side() {
    let j = judge(&[("len", "400 mm"), ("x1", "133.3333333 mm"), ("k1", "100 kg"), ("x2", "266.6666667 mm"), ("k2", "100 kg"), ("f2", "1200 N")]);
    let (ei, l) = (8349.8, 0.4f64);
    let exact = 1. / (100. * (4. / 243. + 7. / 486.) * l.powi(3) / ei).sqrt() / 2. / std::f64::consts::PI;
    let got = value(&j, "loaded");
    assert!(got < exact && got > 0.93 * exact, "{got} Hz against {exact}");
}

/// 40 kN, 5 mm beside the first bearing, no torque. By hand: R_A = 40000·395 / 400 = 39 500 N, M = 39500·0.005 = 197.5 N·m, so
/// σ = 32·197.5 / (π·0.03³) = 74.508 MPa and 345 / 74.508 = 4.630. The shear force gives 4/3·39500 / (π·0.03² / 4) = 74.508 MPa at half the height
/// (the same number, because x = d/6 here), and √3 times that is 129.05 MPa: 345 / 129.05 = 2.673.
#[test]
fn the_shear_force_close_to_a_bearing_counts_for_yield() {
    let near_it = [("f1", "40 kN"), ("x1", "5 mm"), ("k1", "0"), ("f2", ""), ("x2", ""), ("a2", ""), ("k2", ""), ("torque", "0")];
    let at = |more: &[(&str, &str)]| judge(&[&near_it[..], more].concat());
    let j = at(&[("limit yield", "3")]);
    near(value(&j, "yield"), 4.6304, 1e-4);
    not(of(&j, "Safety factor, yield"), "The shear force is not in this value");
    let worst = |j: &Judged| j.notes.worst(j.outs.iter().find(|o| o.id == "yield").unwrap()).unwrap().0;
    near(worst(&j), 2.6733, 1e-4);
    assert_eq!(of(&at(&[("limit yield", "2.5")]), "Safety factor, yield").answer, Answer::Held);
    // 80 N·m from 0 to 200 mm go through that place: √3·(74.508 + 15.090) = 155.19 MPa, 2.2231. From 200 to 400 mm they do not.
    near(worst(&at(&[("torque", "80 N·m"), ("t1", "0 mm"), ("t2", "200 mm")])), 2.2231, 1e-4);
    near(worst(&at(&[("torque", "80 N·m"), ("t1", "200 mm"), ("t2", "400 mm")])), 2.6733, 1e-4);
    // The shaft of the example is bent by far more than it is sheared: the shear force adds under 0.1 % to the 44.4 MPa. Nothing changes there.
    let j = judge(&[]);
    assert!(j.notes.doubt("yield").is_none() && j.notes.doubt("goes").is_none());
}

/// The shaft turns under the shear force, so it counts for fatigue too. The shaft above, S_e = 136.23 MPa as in the head of this file, Kf = 1.5 and
/// Kfs = 1.3: by bending 136.23 / (1.5·74.508 = 111.76) = 1.219, by shear 136.23 / (√3·1.3·74.508 = 167.77) = 0.812. With the 8 % of allowance
/// beside it, 1.219·(0.812 / 1.219 − 0.08) = 0.7145.
#[test]
fn the_shear_force_counts_for_fatigue_too() {
    let near_it = [("f1", "40 kN"), ("x1", "5 mm"), ("k1", "0"), ("f2", ""), ("x2", ""), ("a2", ""), ("k2", ""), ("torque", "0")];
    let at = |limit: &str| judge(&[&near_it[..], &[("limit fatigue", limit)]].concat());
    let j = at("1");
    near(value(&j, "fatigue"), 1.2189, 1e-3);
    not(of(&j, "Safety factor, fatigue"), "The shaft turns under it");
    near(j.notes.worst(j.outs.iter().find(|o| o.id == "fatigue").unwrap()).unwrap().0, 0.7145, 1e-3);
    let found = &of(&j, "Safety factor, fatigue").found;
    assert!(found.contains("down to") && !found.contains("allowance"), "{found}");
    // A limit of 0.6 is met with the shear force too, and below 1 the strength is exceeded all the same.
    not(of(&at("0.6"), "Safety factor, fatigue"), "below 1");
}

/// Between the top and half the height. 40 kN at 15 mm and 385 N·m from 0 to 200 mm: V = 40000·385 / 400 = 38 500 N, M = 577.5 N·m,
/// σ = 217.86 MPa, τ = 16·385 / (π·0.03³) = 72.62 MPa, τ_v = 4/3·38500 / 706.86 = 72.62 MPa. At the top √(σ² + 3·τ²) = 251.57 MPa, at half the height
/// √3·145.24 = 251.57 MPa, and at cos θ = 0.5 between them √(0.75·217.86² + 3·108.93²) = 266.83 MPa: 345 / 266.83 = 1.293 and not 1.371.
#[test]
fn the_stress_can_be_largest_between_the_top_and_half_the_height() {
    let j = judge(&[("f1", "40 kN"), ("x1", "15 mm"), ("k1", "0"), ("f2", ""), ("x2", ""), ("a2", ""), ("k2", ""), ("torque", "385 N·m"), ("t1", "0 mm"), ("t2", "200 mm"), ("limit yield", "1.33")]);
    near(value(&j, "yield"), 1.3714, 1e-3);
    not(of(&j, "Safety factor, yield"), "The shear force is not in this value");
    near(j.notes.worst(j.outs.iter().find(|o| o.id == "yield").unwrap()).unwrap().0, 1.2930, 1e-3);
}
