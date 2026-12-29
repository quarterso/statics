//! The bolts of a bracket, from what is clamped to the verdict: the joint constant from the clamped parts, the torque from the
//! wanted preload, the pressure under the head and the thread, and
//! the load of each bolt from the force and the moment on the bracket.

mod on_paper;

use on_paper::*;
use quarter_report::limits::Answer;
use quarter_units::{Kind, read};
use statics::sheet::Judged;
use statics::sums::{Ask, MATERIALS, SUMS};

const LBF: f64 = 4.448_221_615_260_5;
const INCH: f64 = 0.0254;

/// A sheet with one bolted joint, by the names in the brackets.
fn joint(given: &[(&str, &str)]) -> String {
    let lines: String = given.iter().map(|(k, v)| format!("x [{k}] = {v}\n")).collect();
    format!("Statics check sheet 1\n\ntitle = Bracket\ncompany =\nby =\n\n[Bolted joint]\nname = Bolts\nfrom =\n{lines}\nend of the sheet\n")
}

#[track_caller]
fn near(j: &Judged, id: &str, want: f64, part: f64) {
    let v = value(j, id);
    assert!((v - want).abs() <= want.abs() * part, "{id}: {v} and not {want}");
}

/// Sandia SAND2008-0371, appendix C, tables C1 to C3, analysis 2, osti.gov/servlets/purl/929124 (the case of Shigley, example 8-5).
/// 5/8"-11, stress area 0.226 in², a washer of 1/16" and a plate of 5/8" of 30e6 psi, in 5/8" of tapped cast iron of 16e6 psi. The
/// bolt is threaded all along. Preload 14 400 lbf by 1800 lbf·in at K = 0.2, and a pull of 5000 lbf.
const SANDIA: [(&str, &str); 26] = [
    ("thread", "Other (enter values)"), ("own_d", "0.625 in"), ("own_a", "0.226 in2"), ("class", "Other (enter values)"), ("own_proof", "85 ksi"), ("n", "1"), ("tight", "By a torque"), ("torque", "1800 lbf*in"), ("pull", "5000 lbf"), ("push", "0"), ("k", "0.2"), ("mu", "0.15"), ("scatter", "0"),
    ("parts", "Work it out from 3 clamped parts"), ("end", "A tapped hole in the last part"), ("shank", "0"), ("bolt_e", "30e6 psi"),
    ("g1", "0.0625 in"), ("m1", "Other (enter E)"), ("e1", "30e6 psi"), ("g2", "0.625 in"), ("m2", "Other (enter E)"), ("e2", "30e6 psi"), ("g3", "0.625 in"), ("m3", "Other (enter E)"), ("e3", "16e6 psi"),
];

/// Printed: bolt 6.78e6 lbf/in, parts 1.741e7 lbf/in, C 0.28, factor against opening 4.002.
#[test]
fn the_joint_constant_of_the_sandia_example() {
    let j = judge(&joint(&SANDIA), &[("limit open", "3")]);
    near(&j, "bolt_k", 6.78e6 * LBF / INCH, 1e-6);
    near(&j, "parts_k", 1.741e7 * LBF / INCH, 5e-4);
    near(&j, "share", 0.28, 2e-3);
    near(&j, "open", 4.002, 5e-4);
    // To the last digit, by the same formulas in another language: 17 405 662.35 lbf/in and 0.280331.
    near(&j, "parts_k", 17_405_662.351 * LBF / INCH, 1e-8);
    near(&j, "share", 0.280_331_376, 1e-8);
    assert_eq!(j.verdicts[0].answer, Answer::Held);
    // The clamped length counts half of the tapped plate: 1/16 + 5/8 + 5/16 = 1 in.
    near(&j, "grip", INCH, 1e-9);
    // The same joint does not hold a factor of 5, and a pull of 25 000 lbf opens it.
    assert_eq!(judge(&joint(&SANDIA), &[("limit open", "5")]).verdicts[0].answer, Answer::Crossed);
    let j = judge(&joint(&SANDIA), &[("limit open", "1"), ("pull", "25000 lbf")]);
    near(&j, "open", 4.001_841_8 / 5., 1e-6);
    assert_eq!(j.verdicts[0].answer, Answer::Crossed);
}

/// mechanicalc.com/calculators/bolted-joint-analysis/validation, case 1: 1/4-20, stress area 0.0318 in², bolt and two washers of
/// 0.065 in of 28e6 psi, plates of 0.4 and 0.5 in of 30e6 psi, 0.75 in of shank, tightened to 0.67 of 30 ksi, pulled with 500 lbf.
/// Printed: bolt 1 162 882 lbf/in, parts 6 233 981 lbf/in, C 0.157, preload 640 lbf, opens at 759 lbf.
const PAGE: [(&str, &str); 32] = [
    ("thread", "Other (enter values)"), ("own_d", "0.25 in"), ("own_a", "0.0318 in2"), ("class", "Other (enter values)"), ("own_proof", "30 ksi"), ("n", "1"), ("tight", "To a part of a yield strength that I enter"), ("part", "67 %"), ("own_yield", "30 ksi"), ("pull", "500 lbf"), ("push", "0"), ("k", "0.2"), ("mu", "0.15"), ("scatter", "0"),
    ("parts", "Work it out from 4 clamped parts"), ("end", "A nut"), ("shank", "0.75 in"), ("bolt_e", "28e6 psi"),
    ("g1", "0.065 in"), ("m1", "Other (enter E)"), ("e1", "28e6 psi"), ("g2", "0.4 in"), ("m2", "Other (enter E)"), ("e2", "30e6 psi"), ("g3", "0.5 in"), ("m3", "Other (enter E)"), ("e3", "30e6 psi"), ("g4", "0.065 in"), ("m4", "Other (enter E)"), ("e4", "28e6 psi"),
    ("limit open", "1.3"), ("heat", "Not included"),
];

/// The page takes one mean elastic modulus over the thickness, 29.75e6 psi, for all of the cone. The washers are soft and lie where the
/// cone is narrow, so layer by layer the parts give a little more: 0.1592 and not 0.1572.
#[test]
fn the_joint_constant_by_layers_and_with_one_mean_modulus() {
    let j = judge(&joint(&PAGE), &[]);
    near(&j, "bolt_k", 1_162_882. * LBF / INCH, 1e-3);
    near(&j, "share", 0.159_156_7, 1e-6);
    near(&j, "share", 0.157, 0.02);
    // One part of 1.03 in with the mean modulus is what the page works out.
    let one = judge(&joint(&PAGE), &[("parts", "Work it out from 1 clamped part"), ("g1", "1.03 in"), ("e1", "29747573 psi")]);
    near(&one, "parts_k", 6_233_981. * LBF / INCH, 1e-6);
    near(&one, "share", 0.157, 2e-3);
    // 0.67 · 30 000 psi · 0.0318 in² = 639.18 lbf, and by K = 0.2 the torque is 31.959 lbf·in.
    near(&j, "preload", 639.18 * LBF, 1e-9);
    near(&j, "tighten", 31.959 * LBF * INCH, 1e-9);
    near(&j, "open", 759. / 500., 0.02);
    assert_eq!(j.verdicts[0].answer, Answer::Held);
    assert_eq!(judge(&joint(&PAGE), &[("limit open", "1.6")]).verdicts[0].answer, Answer::Crossed);
    // Wider holes make the parts softer: with 0.28 in in each part C is 0.1729.
    near(&judge(&joint(&PAGE), &[("h1", "0.28 in"), ("h2", "0.28 in"), ("h3", "0.28 in"), ("h4", "0.28 in")]), "share", 0.172_943_6, 1e-6);
}

/// What is not known is asked for, and passes nothing.
#[test]
fn clamped_parts_that_are_not_all_there_pass_nothing() {
    for (changes, why) in [
        (vec![("m2", "Not stated")], "Part 2: select its material"), (vec![("m2", "")], "Part 2: select its material"), (vec![("end", "Not stated")], "Say what the bolt is held by"), (vec![("g3", "")], "Clamped part 3: thickness"), (vec![("e4", "")], "Clamped part 4: elastic modulus"),
        (vec![("shank", "")], "shank without thread"), (vec![("shank", "2 in")], "longer than the clamped length"), (vec![("h1", "0.2 in")], "smaller than the bolt"), (vec![("h1", "0.4 in")], "as wide as the head"), (vec![("bolt_e", "28e9 psi")], "Check the unit"),
        (vec![("part", "")], "part of the yield strength"), (vec![("part", "67")], "less than 1"), (vec![("own_yield", "20 ksi")], "lower than its proof strength"), (vec![("tight", "To a part of the yield strength of the property class")], "is not known here"),
    ] {
        let j = judge(&joint(&PAGE), &changes);
        assert!(matches!(&j.verdicts[0].answer, Answer::NotChecked(w) if w.contains(why)), "{changes:?}: {:?}", j.verdicts[0].answer);
    }
    let (code, text) = check("bracket-open", &with(&joint(&PAGE), &[("m2", "Not stated")]));
    assert!(code == 5 && line(&text, "joint separation").starts_with("[not checked]"), "{code}: {text}");
}

/// Class 8.8 yields at 640 MPa up to 16 mm and at 660 MPa above (ISO 898-1, table 3). M8 has 36.608 mm², so 65 % is 15 229 N, and with
/// K = 0.2 that is 24.37 N·m.
#[test]
fn a_preload_by_the_property_class_gives_the_torque() {
    let m8 = [("thread", "M8"), ("class", "8.8"), ("n", "4"), ("tight", "To a part of the yield strength of the property class"), ("part", "0.65"), ("pull", "8 kN"), ("push", "1 kN"), ("k", "0.2"), ("mu", "0.15"), ("share", "0.2"), ("scatter", "0.25")];
    let j = judge(&joint(&m8), &[]);
    let area = std::f64::consts::PI / 4. * (8f64 - 0.9382 * 1.25).powi(2);
    near(&j, "preload", 0.65 * 640. * area, 1e-9);
    near(&j, "tighten", 0.65 * 640. * area * 0.2 * 0.008, 1e-9);
    // The torque that comes out gives the same joint when it is typed.
    let typed = judge(&joint(&m8), &[("tight", "By a torque"), ("torque", &format!("{} N·m", value(&j, "tighten")))]);
    for id in ["proof", "open", "slip"] {
        near(&typed, id, value(&j, id), 1e-9);
    }
    let area = std::f64::consts::PI / 4. * (20f64 - 0.9382 * 2.5).powi(2);
    near(&judge(&joint(&m8), &[("thread", "M20")]), "preload", 0.65 * 660. * area, 1e-9);
}

/// The list of metals in a clamped part is the list of materials, and a sheet keeps what was entered.
#[test]
fn the_metals_are_those_of_the_materials_and_the_sheet_keeps_them() {
    let f = SUMS.iter().find(|s| s.id == "bolt").unwrap().fields.iter().find(|f| f.id == "m1").unwrap();
    let Ask::Choice(names) = &f.ask else { panic!("no choice") };
    assert_eq!(names[1..names.len() - 1], MATERIALS.map(|m| m.name));
    let s = statics::sheet::Sheet::read(joint(&PAGE).as_bytes()).unwrap();
    let text = s.to_text();
    assert_eq!(statics::sheet::Sheet::read(text.as_bytes()).unwrap().to_text(), text);
    assert!(text.contains("[g4] = 0.065 in") && !text.contains("[g5]") && !text.contains("[e5]") && !text.contains("[share]"), "{text}");
}

/// One M10 of class 8.8 with 40 N·m at K = 0.2, so 20 kN and 25 kN at most. It is pushed with 1 kN. Everything that Statics looks at is
/// worked out: the head has a face of 14.6 mm on a hole of 11 mm, and 10 mm of thread stand in a steel of 640 MPa.
const M10: [(&str, &str); 24] = [
    ("thread", "M10"), ("class", "8.8"), ("n", "1"), ("torque", "40 N·m"), ("pull", "0"), ("push", "1 kN"), ("k", "0.2"), ("mu", "0.15"), ("share", "0.2"), ("scatter", "0.25"), ("change", "Steady"),
    ("head_by", "Work it out"), ("face", "14.6 mm"), ("hole", "11 mm"), ("allow", "600 MPa"), ("nut_by", "Work it out"), ("le", "10 mm"), ("nut_s", "640 MPa"), ("nut_d", "Yes: 5 % elongation at break or more"),
    ("limit proof", "1"), ("limit slip", "1.5"), ("limit seat", "1.2"), ("limit thread", "1.5"), ("heat", "Not included"),
];

/// trfastenings.com/knowledge-base/metric-screws/surface-pressure-data, class 8.8, M10: a face of 14.6 mm on a hole of 11 mm has
/// 72.3 mm² and 375 N/mm², a face of 15.6 mm has 96.1 mm² and 282 N/mm². Both are 27.1 kN: 54.2 N·m at K = 0.2 without scatter.
#[test]
fn the_pressure_under_the_head_as_it_is_published() {
    for (face, ring, p) in [("14.6 mm", 72.3, 375.), ("15.6 mm", 96.1, 282.)] {
        let j = judge(&joint(&M10), &[("torque", "54.2 N·m"), ("scatter", "0"), ("face", face)]);
        near(&j, "ring", ring * 1e-6, 2e-3);
        near(&j, "under", p * 1e6, 2e-3);
        near(&j, "seat", 600. / p, 2e-3);
    }
}

/// Areas by hand from the limits of ISO 965-2 for M10, 6g and 6H (9.732, 8.862, 8.676 and 9.206 mm): 155.80 mm² of the bolt and
/// 214.77 mm² of the metal round it. 0.577·580·155.80 = 52.14 kN and 0.577·640·214.77 = 79.31 kN, against 25 kN.
/// Statics works the limits out from the formulas of ISO 965-1 and rounds the tolerance of the hole up, to 315 µm where the standard has
/// 300 µm. Its hole is 8.691 mm, so the bolt has 154.49 mm² and 51.70 kN: 0.8 % less than by hand, on the safe side.
#[test]
fn a_good_joint_passes_as_a_whole_and_each_soft_part_fails() {
    let (code, text) = check("bracket-good", &joint(&M10));
    assert_eq!(code, 0, "{text}");
    let j = judge(&joint(&M10), &[]);
    near(&j, "thread", 51_703. / 25_000., 1e-4);
    near(&j, "thread", 52_138.5 / 25_000., 1e-2);
    assert!(value(&j, "thread") < 52_138.5 / 25_000.);
    near(&j, "seat", 600. * 72.382 / 25_000., 1e-3);
    assert!(j.notes.missed.iter().all(|m| m.worked) && j.verdicts.iter().all(|v| v.answer == Answer::Held), "{:?}", j.verdicts);
    // A soft plate under the head: 235 MPa against 345 MPa. A thread in cast aluminum of 145 MPa holds 17.97 kN of the 25 kN.
    let (code, text) = check("bracket-soft-seat", &with(&joint(&M10), &[("allow", "235 MPa")]));
    assert!(code == 3 && line(&text, "safety factor, pressure under the head").starts_with("[fail]"), "{code}: {text}");
    let (code, text) = check("bracket-soft-thread", &with(&joint(&M10), &[("nut_s", "145 MPa")]));
    assert!(code == 3 && line(&text, "safety factor, thread stripping").starts_with("[fail]"), "{code}: {text}");
    near(&judge(&joint(&M10), &[("nut_s", "145 MPa")]), "thread", 17_968.7 / 25_000., 2e-3);
    // A limit below 1 lets no thread strip.
    let j = judge(&joint(&M10), &[("nut_s", "145 MPa"), ("limit thread", "0.5")]);
    assert!(j.verdicts.iter().any(|v| v.what == "Safety factor, thread stripping" && matches!(&v.answer, Answer::NotChecked(w) if w.contains("below 1"))), "{:?}", j.verdicts);
}

/// What is worked out and has no limit stays open with its number, and no word of a person closes it. What is not worked out stays open.
#[test]
fn the_head_and_the_thread_stay_open_without_a_limit_or_an_input() {
    let open = |changes: &[(&str, &str)], what: &str, why: &str| {
        let j = judge(&joint(&M10), changes);
        assert!(j.verdicts.iter().any(|v| v.what == what && matches!(&v.answer, Answer::NotChecked(w) if w.contains(why))), "{changes:?}: {:?}", j.verdicts);
    };
    open(&[("limit seat", "")], "Pressure under the head", "No limit was set");
    open(&[("limit thread", ""), ("seen thread", "calculation 12, page 3")], "Thread stripping", "No limit was set");
    open(&[("head_by", "Not worked out")], "Safety factor, pressure under the head", "Set \"Pressure under the head\"");
    open(&[("nut_by", "Not worked out")], "Safety factor, thread stripping", "Set \"Thread stripping\"");
    open(&[("nut_d", "Not stated")], "Safety factor, thread stripping", "ductile");
    open(&[("nut_d", "No: brittle, such as gray cast iron")], "Safety factor, thread stripping", "brittle");
    open(&[("face", "30 mm")], "Safety factor, pressure under the head", "bends");
    open(&[("allow", "")], "Safety factor, pressure under the head", "Permitted pressure");
    open(&[("hole", "9 mm")], "Safety factor, bolt proof load (tension only)", "smaller than the bolt");
}

/// Prying that was not worked out stays open, also when all else is. A person can name a document for it. That is shown as relied on, and the sheet does
/// not pass as a whole.
#[test]
fn prying_stays_open_until_a_person_names_a_document() {
    let pulled = with(&joint(&M10), &[("pull", "2 kN"), ("limit open", "2")]);
    let (code, text) = check("bracket-pry", &pulled);
    assert!(code == 5 && line(&text, "prying").starts_with("[not checked]"), "{code}: {text}");
    let (code, text) = check("bracket-pry-typed", &with(&pulled, &[("seen head", "FEA-112, page 4")]));
    let said = line(&text, "FEA-112");
    assert!(code == 5 && said.starts_with("[statement, not checked here]") && said.contains("Prying"), "{code}: {text}");
    assert!(!text.lines().any(|l| l.starts_with("[pass]") && l.to_lowercase().contains("prying")), "{text}");
    assert!(page(&with(&pulled, &[("seen head", "FEA-112, page 4")])).contains("FEA-112"));
}

/// A joint of M12, class 8.8, with 70 N·m at K = 0.2: 29 167 N, so 21 875 N at least and 36 458 N at most. The loads come on top.
const M12: [(&str, &str); 9] = [("thread", "M12"), ("class", "8.8"), ("torque", "70 N·m"), ("k", "0.2"), ("mu", "0.15"), ("share", "0.2"), ("scatter", "0.25"), ("change", "Steady"), ("heat", "Not included")];

/// The table of the bolts: the pull and the shear load of each, in N.
fn table(j: &Judged) -> Vec<(f64, f64)> {
    let t = j.notes.rows.as_ref().unwrap_or_else(|| panic!("no table: {j:?}"));
    assert!(t.of_bolts());
    t.rows.iter().map(|r| (read(&r[2], Kind::FORCE, "N").unwrap(), read(&r[3], Kind::FORCE, "N").unwrap())).collect()
}

/// mechanicalc.com/calculators/bolt-pattern-force-distribution/validation: bolts at (-5, 4), (-5, -4), (5, 4) and (5, -4) in, a force of
/// (250, 100, 1000) lbf at (0, 0, 5) in and a moment of (-250, 250, 1000) lbf·in. Printed: a pull of 278.125, 371.875, 128.125 and
/// 221.875 lbf, and a shear load of 38.503, 87.063, 67.315 and 103.096 lbf.
#[test]
fn the_load_of_each_bolt_as_it_is_published() {
    let bolts = [("layout", "By their places: 4 bolts"), ("x1", "-5 in"), ("y1", "4 in"), ("x2", "-5 in"), ("y2", "-4 in"), ("x3", "5 in"), ("y3", "4 in"), ("x4", "5 in"), ("y4", "-4 in"), ("fx", "250 lbf"), ("fy", "100 lbf"), ("fz", "1000 lbf"), ("px", "0"), ("py", "0"), ("pz", "5 in"), ("mx", "-250 lbf*in"), ("my", "250 lbf*in"), ("mz", "1000 lbf*in")];
    let j = judge(&joint(&M12), &bolts);
    for ((pull, push), (p, q)) in table(&j).into_iter().zip([(278.125, 38.503), (371.875, 87.063), (128.125, 67.315), (221.875, 103.096)]) {
        assert!((pull / LBF - p).abs() < p * 2e-3 && (push / LBF - q).abs() < q * 2e-3, "{} {} and not {p} {q}", pull / LBF, push / LBF);
    }
    // The worst bolt is the one that is judged: by its pull bolt 2, and by its shear load bolt 4.
    near(&j, "pull", 371.875 * LBF, 1e-9);
    near(&j, "push", 103.096_125 * LBF, 1e-7);
    // Any corner can be the place that is measured from.
    let moved = judge(&joint(&M12), &[&bolts[..], &[("x1", "0"), ("y1", "8 in"), ("x2", "0"), ("y2", "0"), ("x3", "10 in"), ("y3", "8 in"), ("x4", "10 in"), ("y4", "0"), ("px", "5 in"), ("py", "4 in")]].concat());
    near(&moved, "pull", 371.875 * LBF, 1e-9);
    near(&moved, "push", 103.096_125 * LBF, 1e-7);
}

/// Union College, MER419, lecture 12, rbb.union.edu/courses/mer419/content/data/Lectures/MER419%20L12%20Dynamic%20and%20Shear%20Loading%20of%20Joints.pdf:
/// three bolts at (±150, 400) and (0, 100) mm, 144 kN down, 150 mm beside their middle. Printed: the worst bolt has 81.5 kN.
#[test]
fn a_load_beside_the_middle_of_three_bolts_as_it_is_published() {
    let j = judge(&joint(&M12), &[("layout", "By their places: 3 bolts"), ("x1", "-150"), ("y1", "400"), ("x2", "150"), ("y2", "400"), ("x3", "0"), ("y3", "100"), ("fx", "0"), ("fy", "-144 kN"), ("fz", "0"), ("px", "150"), ("py", "0"), ("pz", "0"), ("mx", "0"), ("my", "0"), ("mz", "0"), ("limit slip", "1")]);
    near(&j, "push", 81.5e3, 1e-3);
    // An equal share would be 48 kN. There is no pull, so nothing is said of separation.
    assert!(j.outs.iter().all(|o| o.id != "open") && table(&j).iter().all(|b| b.0 == 0.));
    assert_eq!(j.verdicts[0].answer, Answer::Crossed);
}

/// A bracket on four bolts, 60 mm apart and 80 mm high. 8 kN hang 100 mm in front of the wall. By hand: 800 N·m over 4 · 40 mm, so the
/// upper bolts have 5 kN and the lower ones -5 kN, and each has 2 kN across.
const BRACKET: [(&str, &str); 21] = [
    ("layout", "By their places: 4 bolts"), ("x1", "0"), ("y1", "0"), ("x2", "60 mm"), ("y2", "0"), ("x3", "0"), ("y3", "80 mm"), ("x4", "60 mm"), ("y4", "80 mm"), ("fx", "0"), ("fy", "-8 kN"), ("fz", "0"), ("px", "30 mm"), ("py", "40 mm"), ("pz", "100 mm"), ("mx", "0"), ("my", "0"), ("mz", "0"),
    ("limit open", "2"), ("limit slip", "1"), ("pull", "0"),
];

#[test]
fn the_worst_bolt_of_a_bracket_is_judged() {
    let own = joint(&M12);
    let j = judge(&own, &BRACKET);
    let want = [(-5000., 2000.), (-5000., 2000.), (5000., 2000.), (5000., 2000.)];
    assert!(table(&j).iter().zip(want).all(|(a, b)| (a.0 - b.0).abs() < 5. && (a.1 - b.1).abs() < 5.), "{:?}", table(&j));
    // 21 875 / (0.8 · 5000) = 5.46875, and 0.15 · (21 875 - 4000) / 2000 = 1.340625.
    near(&j, "open", 5.46875, 1e-9);
    near(&j, "slip", 1.340_625, 1e-9);
    assert!(j.verdicts[..2].iter().all(|v| v.answer == Answer::Held), "{:?}", j.verdicts);
    let (code, text) = check("bracket-bolts", &with(&own, &BRACKET));
    assert!(code == 5 && line(&text, "Bolt 3").starts_with("[bolt]"), "{code}: {text}");
    // Three times the load and more: the upper bolts lift off by the limit, and the joint slips.
    let much = with(&with(&own, &BRACKET), &[("fy", "-30 kN")]);
    let (code, text) = check("bracket-too-much", &much);
    assert!(code == 3 && line(&text, "joint separation").starts_with("[fail]"), "{code}: {text}");
    // The same 8 kN shared equally show no pull at all. The page says for which load that holds.
    let equal = with(&own, &[("n", "4"), ("pull", "0"), ("push", "8 kN"), ("limit slip", "1")]);
    near(&judge(&equal, &[]), "slip", 0.15 * 21_875. / 2000., 1e-9);
    assert!(page(&equal).contains("only when the load goes through the middle of the bolts"));
    assert!(!page(&with(&own, &BRACKET)).contains("only when the load goes through the middle of the bolts"));
}

/// Bolts on one line hold a moment along the line and none about it, and what is not given is asked for.
#[test]
fn a_bracket_that_its_bolts_cannot_hold_passes_nothing() {
    let two = [("layout", "By their places: 2 bolts"), ("x2", "0"), ("y2", "80 mm"), ("px", "0")];
    // One over the other, 80 mm apart: 800 N·m / 80 mm = 10 kN.
    near(&judge(&with(&joint(&M12), &BRACKET), &two), "pull", 10e3, 1e-9);
    for (changes, why) in [
        (vec![("layout", "By their places: 2 bolts"), ("px", "30 mm")], "stand on one line"), (vec![("x2", "5 mm")], "nearer to each other"), (vec![("fz", "")], "Force on the bracket away from its base"), (vec![("y4", "")], "Bolt 4: place y"), (vec![("pz", "")], "height over the base"), (vec![("mz", "")], "Moment on the bracket about the bolts"),
    ] {
        let j = judge(&with(&joint(&M12), &BRACKET), &changes);
        assert!(matches!(&j.verdicts[0].answer, Answer::NotChecked(w) if w.contains(why)), "{changes:?}: {:?}", j.verdicts[0].answer);
    }
    // A bolt that lifts off: the load of the others is not known then, so the bolt itself is not called good.
    let j = judge(&with(&joint(&M12), &BRACKET), &[("fy", "-48 kN"), ("limit open", ""), ("limit slip", ""), ("limit proof", "1")]);
    assert!(matches!(&j.verdicts[0].answer, Answer::NotChecked(w) if w.contains("lifts off")), "{:?}", j.verdicts);
    // Also a limit below 1 calls nothing good there. With 48 kN the upper bolts have 30 kN, and 21 875 / 24 000 = 0.911. With 41.6 kN they have
    // 26 kN: 20 800 N are under the 21 875 N at first, and over the 21 875 − 2 916.7 = 18 958.3 N that are left when the metal has settled.
    for (load, open) in [("-48 kN", 21_875. / 24_000.), ("-41.6 kN", 21_875. / 20_800.)] {
        let j = judge(&with(&joint(&M12), &BRACKET), &[("fy", load), ("limit open", "0.5"), ("limit slip", "")]);
        near(&j, "open", open, 1e-9);
        assert!(matches!(&j.verdicts[0].answer, Answer::NotChecked(w) if w.contains("lifts off")), "{load}: {:?}", j.verdicts);
    }
}

/// With the head and the thread worked out, a sheet can pass as a whole. Not when a factor was worked out and nobody set a limit for it.
#[test]
fn a_joint_passes_as_a_whole_only_with_a_limit_for_each_factor() {
    for (limit, said) in [("limit slip", "joint slip"), ("limit proof", "bolt proof load")] {
        let (code, text) = check("bracket-no-limit", &with(&joint(&M10), &[(limit, "")]));
        let l = line(&text, said);
        assert!(code == 5 && l.starts_with("[not checked]") && l.contains("No limit was set"), "{code}: {text}");
    }
}

/// Two inputs that cannot both be true: 10 mm of thread in a plate of 8 mm, and a hole under the head that is narrower than that of the part.
#[test]
fn inputs_that_speak_against_each_other_pass_nothing() {
    let tapped = with(&joint(&M10), &[("parts", "Work it out from 2 clamped parts"), ("end", "A tapped hole in the last part"), ("shank", "0"), ("bolt_e", "205 GPa"), ("g1", "10 mm"), ("m1", "Steel S235"), ("h1", "11 mm"), ("g2", "12 mm"), ("m2", "Steel S235")]);
    let j = judge(&tapped, &[]);
    assert!(j.verdicts.iter().all(|v| v.answer == Answer::Held), "{:?}", j.verdicts);
    let nut = ("end", "A nut");
    for (changes, why) in [
        (vec![("g2", "8 mm")], "longer than the tapped part is thick"), (vec![("h1", "13 mm")], "The hole of part 1"), (vec![("h2", "8.5 mm")], "Part 2 has the thread"), (vec![nut, ("h2", "13 mm")], "The hole of part 2"),
    ] {
        let j = judge(&tapped, &changes);
        assert!(j.verdicts.iter().all(|v| matches!(&v.answer, Answer::NotChecked(w) if w.contains(why))), "{changes:?}: {:?}", j.verdicts);
    }
    // The nut stands behind a plate of 8 mm: its thread is not in that plate.
    assert!(judge(&tapped, &[nut, ("g2", "8 mm")]).refused.is_none());
}

/// Which way the wall of the bracket runs, in the words of the sheet.
const ALONG_X: &str = "Along x, with one row of bolts on each side at most";
const ALONG_Y: &str = "Along y, with one row of bolts on each side at most";
const ROUND: &str = "All round, inside the circle of bolts";
const UNSAID: &str = "Not stated";

/// The plate of the bracket: 12 mm of S235, 30 mm from the bolts to the wall and 30 mm to the edge, 60 mm wide for each bolt. The wall runs along x.
const PLATE: [(&str, &str); 15] = [
    ("head_by", "Work it out"), ("face", "22 mm"), ("hole", "13.5 mm"), ("allow", "235 MPa"),
    ("pry_by", "Work it out"), ("pry_t", "12 mm"), ("pry_b", "30 mm"), ("pry_a", "30 mm"), ("pry_w", "60 mm"), ("pry_s", "235 MPa"), ("pry_d", "Yes: 5 % elongation at break or more"), ("pry_wall", ALONG_X),
    ("limit plate", "1.5"), ("limit proof", "1"), ("limit seat", "1.2"),
];

/// By hand, with the 5 kN of the upper bolts: b' = 30 - 6 = 24 mm, a' = 30 + 6 = 36 mm, so the edge presses with 24/36 of the pull, 3333.3 N,
/// and the bolt has 8333.3 N. The strip bends with 5 kN · 24 mm = 120 N·m and yields right through at 60 · 12² · 235 / 4 = 507.6 N·m: 4.23.
/// Separation 21 875 / (0.8 · 8333.3) = 3.28125, the largest tension 36 458.3 + 0.2 · 8333.3 = 38 125 N. Slip is the 1.340625 of before.
#[test]
fn prying_loads_the_bolts_and_bends_the_plate() {
    let own = with(&with(&joint(&M12), &BRACKET), &PLATE);
    let j = judge(&own, &[]);
    near(&j, "pry_q", 5. / 3., 1e-9);
    // The sheet says what it takes for granted of the wall.
    assert!(j.notes.said.iter().any(|s| s.contains("A second row of bolts behind the first")), "{:?}", j.notes.said);
    near(&j, "pry", 10_000. / 3., 1e-9);
    near(&j, "plate", 507.6 / 120., 1e-9);
    near(&j, "open", 3.28125, 1e-9);
    near(&j, "most", 38_125., 1e-6);
    near(&j, "slip", 1.340_625, 1e-9);
    near(&j, "pull", 5000., 1e-9);
    assert!(j.verdicts.iter().any(|v| v.what == "Safety factor, bending of the plate" && v.answer == Answer::Held), "{:?}", j.verdicts);
    // Without the plate the sheet is the one of before, and prying is what stays open.
    let j = judge(&own, &[("pry_by", "Not worked out"), ("limit plate", "")]);
    near(&j, "open", 5.46875, 1e-9);
    assert!(j.outs.iter().all(|o| !matches!(o.id, "plate" | "pry" | "pry_q")));
    assert!(j.verdicts.iter().any(|v| v.what == "Prying" && matches!(&v.answer, Answer::NotChecked(w) if w.contains("Work it out"))), "{:?}", j.verdicts);
    // A far edge counts up to 1.25 · 30 = 37.5 mm, and a wide plate up to 2 · 30 = 60 mm. Neither makes the joint better than it is.
    let j = judge(&own, &[("pry_a", "200 mm"), ("pry_w", "500 mm")]);
    near(&j, "pry_q", 1. + 24. / 43.5, 1e-9);
    near(&j, "plate", 4.23, 1e-9);
    assert!(page(&with(&own, &[("pry_w", "500 mm")])).contains("of the width of the plate was counted"));
}

/// 5 mm bend at 60 · 25 · 235 / 4 = 88.1 N·m under 120 N·m. What is missing or does not fit is asked for, and passes nothing.
#[test]
fn a_thin_plate_fails_and_an_unknown_one_stays_open() {
    let own = with(&with(&joint(&M12), &BRACKET), &PLATE);
    let (code, text) = check("bracket-thin-plate", &with(&own, &[("pry_t", "5 mm")]));
    assert!(code == 3 && line(&text, "bending of the plate").starts_with("[fail]"), "{code}: {text}");
    near(&judge(&own, &[("pry_t", "5 mm")]), "plate", 88.125 / 120., 1e-9);
    // 20 mm thick and 12 mm from the wall, so b' = 6 mm and 24 mm of width count: it shears before it bends, 0.577·24·20·235 / 5000.
    near(&judge(&own, &[("pry_b", "12 mm"), ("pry_t", "20 mm")]), "plate", 0.577 * 24. * 20. * 235. / 5000., 1e-9);
    let plate = |changes: &[(&str, &str)], why: &str| {
        let j = judge(&own, changes);
        let v = j.verdicts.iter().find(|v| v.what == "Safety factor, bending of the plate").unwrap_or_else(|| panic!("{:?}", j.verdicts));
        assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains(why)), "{changes:?}: {:?}", v.answer);
    };
    plate(&[("pry_d", "Not stated")], "Say whether the plate is ductile");
    plate(&[("pry_d", "No: brittle, such as gray cast iron")], "The plate is brittle");
    plate(&[("pry_by", "Not worked out")], "Set \"Prying\"");
    plate(&[("pry_t", "")], "thickness");
    plate(&[("pry_s", "")], "Yield strength of the plate");
    plate(&[("pry_b", "8 mm")], "its head needs");
    plate(&[("pry_a", "6 mm")], "reaches the edge");
    plate(&[("pry_w", "13 mm")], "more than the hole");
    plate(&[("pry_a", "9 mm")], "its head needs");
    // A limit under 1 calls no plate good that has yielded.
    plate(&[("pry_t", "5 mm"), ("limit plate", "0.5")], "below 1");
    // Worked out and without a limit: it is named with its number, and the word of a person does not close it.
    let j = judge(&own, &[("limit plate", ""), ("seen head", "FEA-112, page 4")]);
    assert!(j.verdicts.iter().any(|v| v.what == "Bending of the plate" && matches!(&v.answer, Answer::NotChecked(w) if w.contains("4.23") && w.contains("No limit was set"))), "{:?}", j.verdicts);
}

/// The joint opens for the bolt at the pull with prying. At 21 kN on one bolt and q = 5/3 it has 35 kN, over the 21 875 N of preload: it opens,
/// and the bolt has 36 458 + 0.2 · 35 000 = 43 458 N. Shared evenly between two bolts, how evenly stays a question of its own.
#[test]
fn prying_counts_in_each_case_and_an_even_share_stays_open() {
    let own = with(&with(&joint(&M12), &[("n", "2"), ("push", "0"), ("pull", "10 kN"), ("limit open", "2")]), &PLATE);
    let j = judge(&own, &[]);
    near(&j, "open", 3.28125, 1e-9);
    assert!(j.verdicts.iter().any(|v| v.what == "Uneven load sharing") && j.verdicts.iter().all(|v| v.what != "Prying"), "{:?}", j.verdicts);
    let j = judge(&own, &[("cases", "2"), ("pull2", "42 kN"), ("push2", "0")]);
    near(&j, "open_1", 3.28125, 1e-9);
    near(&j, "open_2", 21_875. / 28_000., 1e-9);
    near(&j, "open", 21_875. / 28_000., 1e-9);
    near(&j, "most_2", 36_458.333_333 + 7000., 1e-6);
    assert_eq!(j.verdicts.iter().find(|v| v.what == "Safety factor, joint separation").unwrap().answer, Answer::Crossed);
}

/// The stress of a cycle has the prying force in it: with q = 5/3 it is 5/3 of the one without. VDI 2230 for M12, not worked with prying, is
/// 0.2 · 5000 / (2 · 84.266) = 5.933 MPa.
#[test]
fn prying_raises_the_stress_of_a_cycle() {
    let own = with(&with(&joint(&M12), &[("n", "1"), ("push", "0"), ("pull", "5 kN"), ("change", "Cyclic"), ("fat_by", "VDI 2230, thread rolled before heat treatment (the usual bolt)"), ("fat_r", "0"), ("limit cycles", "2")]), &PLATE);
    let (with_it, without) = (judge(&own, &[]), judge(&own, &[("pry_by", "Not worked out")]));
    // σ_ASV = 0.85 · (150 / 12 + 45) = 48.875 MPa.
    near(&without, "cycles", 48.875 / 5.933_565, 1e-5);
    near(&with_it, "cycles", 48.875 / 5.933_565 * 0.6, 1e-5);
}

/// The smallest load of a cycle is for the fatigue of the bolt. One bolt with an even share has its plate and its separation without it, with the numbers of the two tests
/// above: 507.6 / 120 = 4.23, and 21 875 / (0.8 · 8333.3) = 3.28125.
#[test]
fn an_empty_load_of_a_cycle_holds_back_the_fatigue_and_not_the_plate() {
    let own = with(&with(&joint(&M12), &[("n", "1"), ("push", "0"), ("pull", "5 kN"), ("change", "Cyclic"), ("fat_by", "VDI 2230, thread rolled before heat treatment (the usual bolt)"), ("fat_r", ""), ("limit cycles", "2"), ("limit open", "2")]), &PLATE);
    let j = judge(&own, &[]);
    near(&j, "plate", 4.23, 1e-9);
    near(&j, "open", 3.28125, 1e-9);
    not(&j, "Safety factor, fatigue of the bolt", "Smallest load of a cycle");
}

/// The bracket of the sample, from the force to one page: 6.8 kN at 150 mm, bolts 170 mm apart, so 1020 N·m / (4 · 85 mm) = 3000 N for each
/// upper bolt and 1700 N across. The other numbers are worked out apart from the program, with python3 and the formulas of this file:
/// C 0.213988, 71.188 N·m, q = 1 + 29/31, 1.27544 to the proof load, 1.06256 with the torsion.
#[test]
fn a_good_bracket_passes_from_the_load_to_the_page() {
    let sample = statics::sample::BOLTS;
    assert_eq!(statics::sheet::Sheet::read(sample.as_bytes()).unwrap().to_text(), sample);
    let (code, text) = check("bracket-whole", sample);
    assert_eq!(code, 0, "{text}");
    let j = judge(sample, &[]);
    for (id, want) in [("pull", 3000.), ("push", 1700.), ("share", 0.213_988_04), ("tighten", 71.188_227), ("pry_q", 1. + 29. / 31.), ("plate", 4.862_069), ("proof", 1.275_44), ("open", 4.874_367), ("slip", 1.754_849), ("seat", 1.453_392), ("thread", 1.477_73)] {
        near(&j, id, want, 1e-5);
    }
    assert!(j.verdicts.len() == 6 && j.verdicts.iter().all(|v| v.answer == Answer::Held), "{:?}", j.verdicts);
    let page = page(sample);
    assert!(["Bolt 4", "Prying force per bolt", "Safety factor, bending of the plate"].iter().all(|w| page.contains(w)));
    // Three times the force: 5100 N across each bolt, against the friction of 2276 N.
    let (code, text) = check("bracket-whole-heavy", &with(sample, &[("fy", "-20.4 kN")]));
    assert!(code == 3 && line(&text, "joint slip").starts_with("[fail]"), "{code}: {text}");
    // The clamped parts are 12 and 15 mm: a plate of 27 mm is not one of them.
    assert!(judge(sample, &[("pry_t", "27 mm")]).refused.is_some_and(|why| why.contains("thicker than each clamped part")));
    // And one limit less leaves it open.
    assert_eq!(check("bracket-whole-open", &with(sample, &[("limit plate", "")])).0, 5);
}

/// Two bolts cannot use the same strip of the plate. The bolts of the sample are 60 mm apart. With the wall 100 mm away and 200 mm typed for each bolt the
/// plate would have 200 · 10² · 235 / (4 · 94 · 3000) = 4.16667. With the 60 mm that a bolt has it is 1.25, under the limit of 1.5.
#[test]
fn two_bolts_do_not_use_the_same_strip_of_the_plate() {
    let far = with(statics::sample::BOLTS, &[("pry_b", "100 mm"), ("pry_w", "200 mm"), ("pry_t", "10 mm")]);
    let j = judge(&far, &[]);
    near(&j, "plate", 200. * 100. * 235. / (4. * 94. * 3000.), 1e-9);
    for v in &j.verdicts {
        if v.what == "Safety factor, bending of the plate" {
            assert!(matches!(&v.answer, Answer::NotChecked(w) if w.contains("the nearest two bolts are") && w.contains("the same part of the plate")), "{:?}", v.answer);
        } else {
            assert_eq!(v.answer, Answer::Held, "{}", v.what);
        }
    }
    assert_eq!(check("bracket-shared-strip", &far).0, 5);
    let plate = |changes: &[(&str, &str)]| {
        let j = judge(&far, changes);
        j.verdicts.iter().find(|v| v.what == "Safety factor, bending of the plate").unwrap().answer.clone()
    };
    // The width that a bolt has: 1.25 fails, and with 12 mm it is 1.8 and holds.
    near(&judge(&far, &[("pry_w", "60 mm")]), "plate", 1.25, 1e-9);
    assert_eq!(plate(&[("pry_w", "60 mm")]), Answer::Crossed);
    assert_eq!(plate(&[("pry_w", "60 mm"), ("pry_t", "12 mm")]), Answer::Held);
    // 5 mm have 1.0417 with all of the 200 mm. Less width makes it worse, so that fails and does not stay open.
    assert_eq!(plate(&[("pry_t", "5 mm")]), Answer::Crossed);
    // A wide plate near the wall counts only 2 · 25 = 50 mm for a bolt, so no strip is used twice.
    assert_eq!(plate(&[("pry_b", "25 mm")]), Answer::Held);
}

/// The sample with a load that comes and goes: 0.213988 · 5806.45 / (2 · 84.2664) = 7.37252 MPa in the bolt against 48.875 MPa, a factor of 6.62935. The bolt
/// holds, and nobody has checked the plate, the wall and its weld for fatigue. So the sheet does not pass as a whole. A person can name a document for it.
#[test]
fn a_cyclic_load_leaves_the_fatigue_of_the_plate_open() {
    let cyclic = with(statics::sample::BOLTS, &[("change", "Cyclic"), ("fat_by", "VDI 2230, thread rolled before heat treatment (the usual bolt)"), ("fat_r", "0"), ("limit cycles", "2")]);
    let j = judge(&cyclic, &[]);
    near(&j, "cycles", 6.629_35, 1e-5);
    let (open, held): (Vec<_>, Vec<_>) = j.verdicts.iter().partition(|v| v.answer != Answer::Held);
    assert_eq!((open.len(), held.len()), (1, 7), "{:?}", j.verdicts);
    assert!(open[0].what == "Fatigue of the plate and the wall" && matches!(&open[0].answer, Answer::NotChecked(w) if w.contains("its weld by fatigue")), "{:?}", open[0]);
    let (code, text) = check("bracket-cyclic", &cyclic);
    assert!(code == 5 && line(&text, "fatigue of the plate and the wall").starts_with("[not checked]"), "{code}: {text}");
    // The word of a person closes it and stays their word. One for prying does not.
    let j = judge(&cyclic, &[("seen wall", "FEA-112, page 4")]);
    assert!(j.verdicts.iter().all(|v| v.answer == Answer::Held) && j.elsewhere.len() == 1 && j.elsewhere[0].what == "Fatigue of the plate and the wall", "{:?}", j.verdicts);
    // Where prying is open too, there are two points, each with its own reason.
    let j = judge(&cyclic, &[("pry_by", "Not worked out"), ("limit plate", "")]);
    assert_eq!(open_points(&j), ["Prying", "Fatigue of the plate and the wall"]);
    assert!(j.verdicts.iter().any(|v| v.what == "Prying" && matches!(&v.answer, Answer::NotChecked(w) if !w.contains("its weld by fatigue"))), "{:?}", j.verdicts);
}

/// 12 kN press the bracket of the sample through the middle of its bolts, and the load reverses. Each bolt is then pulled with 3 kN, so the plate, the wall
/// and its weld can tire, although no bolt is pulled by the load as it was entered.
#[test]
fn a_load_that_presses_and_reverses_leaves_the_fatigue_of_the_plate_open() {
    let pressed = with(statics::sample::BOLTS, &[("fy", "0"), ("fz", "-12 kN"), ("change", "Cyclic"), ("fat_by", "VDI 2230, thread rolled before heat treatment (the usual bolt)"), ("fat_r", "-1"), ("limit cycles", "2")]);
    let j = judge(&pressed, &[]);
    assert!(j.verdicts.iter().any(|v| v.what == "Fatigue of the plate and the wall"), "{:?}", j.verdicts);
}

/// The names of what is Not checked, in their order.
fn open_points(j: &Judged) -> Vec<&str> {
    j.verdicts.iter().filter(|v| matches!(v.answer, Answer::NotChecked(_))).map(|v| v.what.as_str()).collect()
}

/// A document for prying says nothing of fatigue. The cover of samples/inch-bolt.check has a load that comes and goes, and prying is not worked out.
#[test]
fn a_document_for_prying_does_not_close_the_fatigue_of_the_plate() {
    let cover = include_str!("../samples/inch-bolt.check");
    let fatigue = "Fatigue of the plate and the wall";
    assert_eq!(open_points(&judge(cover, &[])), ["Prying", fatigue]);
    let j = judge(cover, &[("seen head", "FEA-112")]);
    assert_eq!(open_points(&j), [fatigue]);
    assert!(j.elsewhere.len() == 1 && j.elsewhere[0].what == "Prying", "{:?}", j.elsewhere);
    let (code, text) = check("inch-pry-typed", &with(cover, &[("seen head", "FEA-112")]));
    assert!(code == 5 && line(&text, "fatigue of the plate and the wall").starts_with("[not checked]"), "{code}: {text}");
    // The document stays in the file when prying is worked out later. It was for prying, so it closes nothing now.
    let plate = [("pry_by", "Work it out"), ("pry_t", "1 in"), ("pry_b", "1 in"), ("pry_a", "1 in"), ("pry_w", "1.5 in"), ("pry_s", "36 ksi"), ("pry_d", "Yes: 5 % elongation at break or more"), ("limit plate", "1.5"), ("seen head", "FEA-112")];
    let j = judge(cover, &plate);
    assert!(j.refused.is_none() && open_points(&j) == [fatigue] && j.elsewhere.is_empty(), "{:?}", j.verdicts);
    // Each document closes its own point, and the other way round too.
    let j = judge(cover, &[("seen wall", "FEA-113")]);
    assert!(open_points(&j) == ["Prying"] && j.elsewhere[0].what == fatigue, "{:?}", j.verdicts);
    assert!(open_points(&judge(cover, &[("seen head", "FEA-112"), ("seen wall", "FEA-113")])).is_empty());
    // Both stay in the file, and a steady load has no such point.
    let kept = statics::sheet::Sheet::read(with(cover, &[("seen wall", "FEA-113")]).as_bytes()).unwrap().to_text();
    assert!(kept.contains("[seen wall] = FEA-113") && statics::sheet::Sheet::read(kept.as_bytes()).unwrap().to_text() == kept, "{kept}");
    assert_eq!(open_points(&judge(cover, &[("change", "Steady"), ("fat_by", "Not worked out"), ("limit cycles", "")])), ["Prying"]);
    // While the fatigue of the bolt is not worked out either, one point names both. A document for prying does not close that one.
    let j = judge(cover, &[("fat_by", "Not worked out"), ("limit cycles", ""), ("seen head", "FEA-112")]);
    assert_eq!(open_points(&j), ["Cyclic load (fatigue)"]);
    assert!(j.verdicts.iter().any(|v| v.what == "Cyclic load (fatigue)" && v.answer.why().contains("the wall of the bracket and its weld")), "{:?}", j.verdicts);
    // Two bolts with an equal share: how evenly is a question of its own too.
    let j = judge(cover, &[&plate[..8], &[("n", "2"), ("pull", "6000 lbf")]].concat());
    assert_eq!(open_points(&j), ["Uneven load sharing", fatigue]);
}

/// M12 bolts at these places in mm, each pulled with 3 kN along the bolts and nothing else. The plate is 8 mm of S235 with 50 mm of width for each
/// bolt, 30 mm from the bolt to the wall and to the edge.
fn pulled_at(at: &[(f64, f64)], more: &[(&str, &str)]) -> Judged {
    // Whole micrometers, so that the force goes through the middle of the places as they are entered.
    let whole = |v: f64| (v * 1e3).round() / 1e3;
    let at: Vec<(f64, f64)> = at.iter().map(|p| (whole(p.0), whole(p.1))).collect();
    let n = at.len() as f64;
    let mean = |of: fn(&(f64, f64)) -> f64| at.iter().map(of).sum::<f64>() / n;
    let mut given: Vec<(String, String)> = at.iter().enumerate().flat_map(|(i, p)| [(format!("x{}", i + 1), format!("{:.3} mm", p.0)), (format!("y{}", i + 1), format!("{:.3} mm", p.1))]).collect();
    given.push(("layout".into(), format!("By their places: {} bolts", at.len())));
    given.extend([("px", mean(|p| p.0)), ("py", mean(|p| p.1))].map(|(k, v)| (k.to_string(), format!("{v:.6} mm"))));
    given.push(("fz".into(), format!("{} N", 3000. * n)));
    given.extend(["fx", "fy", "pz", "mx", "my", "mz", "pull"].map(|k| (k.to_string(), "0".to_string())));
    let given: Vec<(&str, &str)> = given.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    judge(&with(&joint(&M12), &PLATE), &[&given[..], &[("pry_t", "8 mm"), ("pry_w", "50 mm"), ("limit open", "2"), ("nut_by", "Work it out"), ("le", "12 mm"), ("nut_s", "640 MPa"), ("nut_d", "Yes: 5 % elongation at break or more"), ("limit thread", "1")], more].concat())
}

#[track_caller]
fn plate_of(j: &Judged) -> &Answer {
    &j.verdicts.iter().find(|v| v.what == "Safety factor, bending of the plate").unwrap_or_else(|| panic!("{:?}", j.verdicts)).answer
}

/// Four M12 at x 0 and 60 mm and y 0 and 50 mm, 3 kN each, with the wall 30 mm below the first row. By hand for one bolt with its own strip: 50 · 8² · 235 / 4 =
/// 188 N·m against 3 kN · 24 mm = 72 N·m, which is 2.61. But both rows bend the same 50 mm: 3 kN · (24 + 74) mm = 294 N·m, so the plate has 0.64.
#[test]
fn a_second_row_behind_the_first_is_no_pass_for_the_plate() {
    let grid = [(0., 0.), (60., 0.), (0., 50.), (60., 50.)];
    let j = pulled_at(&grid, &[]);
    near(&j, "plate", 188. / 72., 1e-9);
    assert!(matches!(plate_of(&j), Answer::NotChecked(w) if w.contains("A second row behind the first") && w.contains("Check the distance from the bolt to the wall")), "{:?}", j.verdicts);
    // The prying force was worked out for a bolt beside the wall, so what is made of it is open too. Slip has none of it.
    assert!(j.verdicts.iter().all(|v| matches!(&v.answer, Answer::NotChecked(w) if w.contains("A second row behind the first"))), "{:?}", j.verdicts);
    // What fails with a strip for each bolt fails. 5 mm: 73.4 N·m against 72 N·m.
    let j = pulled_at(&grid, &[("pry_t", "5 mm")]);
    near(&j, "plate", 50. * 25. * 0.235 / 4. / 72., 1e-9);
    assert_eq!(*plate_of(&j), Answer::Crossed);
}

/// Which places of the bolts get a verdict, each with the wall that was entered. In each the plate has 2.61 against a limit of 1.5, and the bolts are 30 mm from the wall.
#[test]
fn one_row_and_two_sides_of_a_wall_keep_their_verdict() {
    let turned = |all: &[(f64, f64)]| { let (s, c) = 30f64.to_radians().sin_cos(); all.iter().map(|(x, y)| (c * x - s * y, s * x + c * y)).collect::<Vec<_>>() };
    let circle = |n: usize, r: f64| (0..n).map(|i| { let (s, c) = (std::f64::consts::TAU * i as f64 / n as f64).sin_cos(); (r * c, r * s) }).collect::<Vec<_>>();
    let row: Vec<(f64, f64)> = (0..4).map(|i| (60. * f64::from(i), 0.)).collect();
    let sides = [(0., 0.), (60., 0.), (0., 70.), (60., 70.)];
    let good = [
        ("two bolts", vec![(0., 0.), (60., 0.)], ALONG_X, "along the row of bolts"),
        ("two bolts along y", vec![(0., 0.), (0., 60.)], ALONG_Y, "along the row of bolts"),
        ("one row of four", row.clone(), ALONG_X, "along the row of bolts"),
        ("two rows 70 mm apart", sides.to_vec(), ALONG_X, "between the two rows of bolts"),
        ("two rows of three", vec![(0., 0.), (60., 0.), (120., 0.), (0., 100.), (60., 100.), (120., 100.)], ALONG_X, "between the two rows of bolts"),
        ("four on a circle", circle(4, 80.), ROUND, "round and inside the circle"),
        ("six on a circle", circle(6, 100.), ROUND, "round and inside the circle"),
        ("eight on a circle", circle(8, 110.), ROUND, "round and inside the circle"),
    ];
    for (what, at, runs, wall) in good {
        let j = pulled_at(&at, &[("pry_wall", runs)]);
        near(&j, "plate", 188. / 72., 1e-6);
        assert!(j.verdicts.iter().all(|v| v.answer == Answer::Held), "{what}: {:?}", j.verdicts);
        assert!(j.notes.said.iter().any(|s| s.contains(wall)), "{what}: {:?}", j.notes.said);
    }
    let open = [
        // The wall between them has a thickness, so 60 mm are not enough for 30 mm on each side.
        ("two rows 60 mm apart", vec![(0., 0.), (60., 0.), (0., 60.), (60., 60.)]),
        ("three rows of two", vec![(0., 0.), (60., 0.), (0., 50.), (60., 50.), (0., 100.), (60., 100.)]),
        ("five with one in the middle", vec![(0., 0.), (150., 0.), (0., 150.), (150., 150.), (75., 75.)]),
        // The wall was entered along x, and these rows are not. Their places along the wall and square to it are the ones above.
        ("one row, turned by 30°", turned(&row)),
        ("two rows 70 mm apart, turned by 30°", turned(&sides)),
    ];
    for (what, at) in open {
        let j = pulled_at(&at, &[]);
        assert!(value(&j, "plate") > 1.6 && matches!(plate_of(&j), Answer::NotChecked(w) if w.contains("A second row behind the first")), "{what}: {:?}", j.verdicts);
    }
}

/// The sheet looked at the places of the bolts alone, and called a plate good that has 0.64 when the wall runs the other way. Without the wall nothing of the
/// plate is called good for two bolts or more. The sentence names the box. With the wall entered, a second row behind the first is not called good either.
#[test]
fn places_that_fit_two_walls_are_not_called_good_without_the_wall() {
    // By hand with the second row 50 mm behind the first: 188 N·m against 3 kN · (24 + 74) mm = 294 N·m.
    let grid = |x: f64| vec![(0., 0.), (x, 0.), (0., 50.), (x, 50.)];
    let near_wall: &[(&str, &str)] = &[("pry_b", "29 mm")];
    let one_behind = vec![(0., 0.), (0., 50.)];
    for (what, at, more) in [("x 61 mm", grid(61.), &[][..]), ("x 60 mm and 29 mm to the wall", grid(60.), near_wall), ("one behind the other", one_behind.clone(), &[][..]), ("one row", vec![(0., 0.), (60., 0.)], &[][..])] {
        let j = pulled_at(&at, &[more, &[("pry_wall", UNSAID)]].concat());
        assert!(value(&j, "plate") > 2.6 && matches!(plate_of(&j), Answer::NotChecked(w) if w.contains("does not say which way the wall runs") && w.contains("Plate: which way the wall runs")), "{what}: {:?}", j.verdicts);
        // All that has the prying force in it stays open with it.
        assert!(j.verdicts.iter().all(|v| v.answer != Answer::Held), "{what}: {:?}", j.verdicts);
    }
    // Along x the second row is behind the first. Along y the columns of the grid at 61 mm have the wall between them, and at 60 mm it is 29 mm away.
    for (at, more) in [(grid(61.), &[][..]), (grid(60.), near_wall), (one_behind.clone(), &[][..])] {
        assert!(matches!(plate_of(&pulled_at(&at, more)), Answer::NotChecked(w) if w.contains("A second row behind the first")));
    }
    for (at, more) in [(grid(61.), &[][..]), (grid(60.), near_wall), (one_behind, &[][..])] {
        let j = pulled_at(&at, &[more, &[("pry_wall", ALONG_Y)]].concat());
        assert!(j.verdicts.iter().all(|v| v.answer == Answer::Held), "{:?}", j.verdicts);
    }
    // What fails with a strip for each bolt fails, whether the wall is entered or not. 5 mm have 1.02.
    assert_eq!(*plate_of(&pulled_at(&grid(61.), &[("pry_wall", UNSAID), ("pry_t", "5 mm")])), Answer::Crossed);
}

/// One bolt has no other one behind it, so the wall does not matter. 5 kN: 60 · 12² · 235 / 4 = 507.6 N·m against 120 N·m.
#[test]
fn one_bolt_keeps_its_verdict_without_the_wall() {
    let one = with(&with(&joint(&M12), &[("n", "1"), ("push", "0"), ("pull", "5 kN"), ("limit open", "2")]), &PLATE);
    let j = judge(&one, &[("pry_wall", UNSAID)]);
    near(&j, "plate", 4.23, 1e-9);
    assert_eq!(*plate_of(&j), Answer::Held);
    // One bolt of a bracket that is pulled is one bolt too. 5 kN at 80 mm, square to the row, and nothing else: 5 kN on the upper bolt and as much off the lower.
    let two = [("layout", "By their places: 2 bolts"), ("x2", "0"), ("y2", "80 mm"), ("px", "0"), ("fy", "-4 kN"), ("pry_wall", UNSAID)];
    let j = judge(&with(&with(&joint(&M12), &BRACKET), &PLATE), &two);
    near(&j, "pull", 5000., 1e-9);
    assert_eq!(*plate_of(&j), Answer::Held, "{:?}", j.verdicts);
}

/// Six bolts on a radius of 100 mm are 100 mm apart, and 70 mm nearer to the middle the parts of two bolts are 100 · (1 - 70 / 100) = 30 mm wide. 50 mm are too
/// much, and the sheet says that 30 mm are enough: 30 · 16² · 235 / (4 · 64 · 3000) = 2.35.
#[test]
fn a_circle_that_is_open_for_its_width_alone_says_which_width_is_enough() {
    let six: Vec<(f64, f64)> = (0..6).map(|i| { let (s, c) = (std::f64::consts::TAU * f64::from(i) / 6.).sin_cos(); (100. * c, 100. * s) }).collect();
    let of = |more: &[(&str, &str)]| pulled_at(&six, &[&[("pry_b", "70 mm"), ("pry_t", "16 mm")], more].concat());
    let j = of(&[("pry_wall", ROUND)]);
    assert!(matches!(plate_of(&j), Answer::NotChecked(w) if w.contains("A smaller width is enough") && w.contains("enter 30 mm or less")), "{:?}", j.verdicts);
    let j = of(&[("pry_wall", ROUND), ("pry_w", "30 mm")]);
    near(&j, "plate", 2.35, 1e-6);
    assert!(j.verdicts.iter().all(|v| v.answer == Answer::Held), "{:?}", j.verdicts);
    // Without the wall it stays open, and says both.
    let j = of(&[("pry_wall", UNSAID)]);
    assert!(matches!(plate_of(&j), Answer::NotChecked(w) if w.contains("Plate: which way the wall runs") && w.contains("enter 30 mm or less")), "{:?}", j.verdicts);
    // A bolt that is off the circle has a different distance to the wall. No width helps there, also not one of 20 mm: 20 · 16² · 235 / (4 · 64 · 3000) = 1.567,
    // over the limit of 1.5, and Not checked. All that has the prying force in it is open too.
    let mut off = six.clone();
    off[0] = (120., 0.);
    let j = pulled_at(&off, &[("pry_b", "70 mm"), ("pry_t", "16 mm"), ("pry_wall", ROUND), ("pry_w", "20 mm")]);
    near(&j, "plate", 20. * 256. * 235. / (4. * 64. * 3000.), 1e-6);
    assert!(matches!(plate_of(&j), Answer::NotChecked(w) if w.contains("A second row behind the first") && !w.contains("smaller width")), "{:?}", j.verdicts);
    assert!(j.verdicts.iter().all(|v| matches!(&v.answer, Answer::NotChecked(w) if w.contains("A second row behind the first"))), "{:?}", j.verdicts);
    // The plate of 8 mm, 30 mm from the bolt to the wall, has 20 · 8² · 235 / (4 · 24 · 3000) = 1.044 with that width. What fails with a strip for each bolt fails.
    let j = pulled_at(&off, &[("pry_wall", ROUND), ("pry_w", "20 mm")]);
    near(&j, "plate", 20. * 64. * 235. / (4. * 24. * 3000.), 1e-6);
    assert_eq!(*plate_of(&j), Answer::Crossed);
}

/// A sheet from before the wall was asked for opens, and reads as "Not stated". The sample has two bolts that are pulled, so its plate is Not checked until the wall
/// is entered. All else is as it was.
#[test]
fn a_sheet_without_the_wall_opens_and_asks_for_it() {
    let sample = statics::sample::BOLTS;
    let old: String = sample.lines().filter(|l| !["[pry_wall]", "[slip_by]", "[limit cut]", "[limit both]", "[limit bear]", "[seen shear]", "[na shear]"].iter().any(|k| l.contains(k))).map(|l| format!("{l}\n")).collect();
    assert_eq!(old.lines().count() + 7, sample.lines().count());
    let (then, now) = (judge(&old, &[]), judge(sample, &[]));
    assert!(then.refused.is_none(), "{:?}", then.refused);
    assert_eq!(then.outs.iter().map(|o| (o.id, o.value)).collect::<Vec<_>>(), now.outs.iter().map(|o| (o.id, o.value)).collect::<Vec<_>>());
    assert!(matches!(plate_of(&then), Answer::NotChecked(w) if w.contains("Plate: which way the wall runs")), "{:?}", then.verdicts);
    assert_eq!(then.verdicts.iter().find(|v| v.what == "Safety factor, joint slip").unwrap().answer, Answer::Held);
    let written = statics::sheet::Sheet::read(old.as_bytes()).unwrap().to_text();
    assert!(written.contains("Plate: which way the wall runs [pry_wall] = Not stated"), "{written}");
}

/// A moment pulls the upper row and presses the lower one. Only the bolts that are pulled bend the plate, so the 50 mm between the rows do not matter: 12 kN at
/// 25 mm over 50 mm and two bolts are 3 kN each. When the load reverses, the lower row has its own turn, and it is one row too.
#[test]
fn a_row_that_is_pressed_does_not_pull_on_the_plate() {
    let grid = [(0., 0.), (60., 0.), (0., 50.), (60., 50.)];
    let load = [("fz", "0"), ("fy", "-12 kN"), ("pz", "25 mm"), ("limit open", ""), ("limit proof", ""), ("limit seat", "")];
    let j = pulled_at(&grid, &load);
    near(&j, "pull", 3000., 1e-9);
    assert_eq!(*plate_of(&j), Answer::Held, "{:?}", j.verdicts);
    // Three rows, and only the upper one is pulled. Turned round, two rows are, 50 mm apart: both would bend the same strip.
    let three = [(0., 0.), (60., 0.), (0., 50.), (60., 50.), (0., 200.), (60., 200.)];
    let cycle = [("change", "Cyclic"), ("fat_by", "VDI 2230, thread rolled before heat treatment (the usual bolt)")];
    let of = |low: &str| pulled_at(&three, &[&load[..], &cycle, &[("fy", "-20 kN"), ("fat_r", low)]].concat());
    assert_eq!(*plate_of(&of("0")), Answer::Held, "{:?}", of("0").verdicts);
    assert!(matches!(plate_of(&of("-0.5")), Answer::NotChecked(w) if w.contains("A second row behind the first")), "{:?}", of("-0.5").verdicts);
}

/// The plate numbers were typed for prying, and prying was then set back to look at the difference. A save keeps them, so that
/// they are there again after the sheet was closed. Nothing is worked out from them meanwhile.
#[test]
fn plate_numbers_stay_in_the_sheet_when_prying_is_set_back() {
    use statics::sheet::{Check, Sheet};
    let sample = Sheet::read(statics::sample::BOLTS.as_bytes()).unwrap();
    let mut s = sample.clone();
    s.checks[0].given.insert("pry_by", "0".into());
    let text = s.to_text();
    let mut back = Sheet::read(text.as_bytes()).unwrap();
    for id in ["pry_t", "pry_b", "pry_a", "pry_w", "pry_s", "pry_d", "pry_wall"] {
        assert_eq!(back.checks[0].given.get(id), sample.checks[0].given.get(id), "{id}: {text}");
    }
    assert_eq!(back.to_text(), text);
    assert!(!text.contains("\nunits ="), "{text}");
    // What no box shows changes no verdict.
    let mut without = s.clone();
    for id in ["pry_t", "pry_b", "pry_a", "pry_w", "pry_s", "pry_d", "pry_wall"] {
        without.checks[0].given.remove(id);
    }
    assert_eq!(back.judge(0).verdicts, without.judge(0).verdicts);
    back.checks[0].given.insert("pry_by", "1".into());
    assert_eq!(back.judge(0).verdicts, sample.judge(0).verdicts);
    // A new calculation writes no line for a box that nobody has seen.
    let new = Sheet { checks: vec![Check::new("bolt")], ..Sheet::default() }.to_text();
    assert!(!new.contains("[pry_d]") && !new.contains("[pry_wall]") && !new.contains("[pry_t]"), "{new}");
}
