//! A result asks only for the boxes that it needs. An empty box holds back what needs it, with its name, and nothing else. A sheet with one never passes as a whole.
//! The numbers are worked out by hand.

mod on_paper;

use on_paper::*;
use quarter_report::limits::Answer;
use statics::sheet::{Check, Judged, Made, Sheet};
use statics::sums::{run, start, SUMS};

const PROOF: &str = "Safety factor, bolt proof load";
const OPEN: &str = "Safety factor, joint separation";
const SLIP: &str = "Safety factor, joint slip";

/// One M12 of class 8.8 with a stress area of 84.2664 mm² and a proof load of 580 · 84.2664 = 48 874.5 N. 70 N·m at K = 0.2 are 70 / (0.2 · 0.012) = 29 166.7 N, so with
/// 25 % of scatter 36 458.3 N at most and 21 875 N at least. 10 kN pull on it with C = 0.2.
///   Proof load: 48 874.5 / (36 458.3 + 0.2 · 10 000) = 1.270843. Separation: 21 875 / (0.8 · 10 000) = 2.734375.
const JOINT: [(&str, &str); 13] = [
    ("thread", "M12"), ("class", "8.8"), ("n", "1"), ("torque", "70 N·m"), ("pull", "10 kN"), ("push", "0"), ("k", "0.2"), ("mu", ""), ("share", "0.2"), ("scatter", "0.25"), ("change", "Steady"),
    ("limit proof", "1"), ("limit open", "2"),
];

fn joint() -> String {
    let lines: String = JOINT.iter().map(|(k, v)| format!("x [{k}] = {v}\n")).collect();
    format!("Statics check sheet 1\n\ntitle = Mount\ncompany =\nby =\n\n[Bolted joint]\nname = Bolts\nfrom =\n{lines}\nend of the sheet\n")
}

#[track_caller]
fn both_hold(j: &Judged) {
    near(value(j, "proof"), 1.270_842_73, 1e-7);
    near(value(j, "open"), 2.734_375, 1e-12);
    assert_eq!((&of(j, PROOF).answer, &of(j, OPEN).answer), (&Answer::Held, &Answer::Held), "{:?}", j.verdicts);
}

/// A joint that is only pulled does not slip, so nobody is asked for the friction: not in the sheet, not by the command, and not in the report.
#[test]
fn a_joint_that_is_only_pulled_needs_no_friction() {
    let j = judge(&joint(), &[]);
    both_hold(&j);
    assert!(j.refused.is_none() && j.notes.stops.is_empty() && j.verdicts.iter().all(|v| !v.what.to_lowercase().contains("slip")), "{:?}", j.verdicts);
    let (_, text) = check("empty-pulled", &joint());
    assert!(line(&text, "safety factor, bolt proof load").starts_with("[pass]") && line(&text, "safety factor, joint separation").starts_with("[pass]"), "{text}");
    assert!(!text.contains("A number is needed here") && !page(&joint()).contains("A number is needed here"), "{text}");
    // With the friction entered it is the same joint.
    both_hold(&judge(&joint(), &[("mu", "0.15")]));
    // A wrong value is still refused, also where it is not needed.
    refused(&judge(&joint(), &[("mu", "much")]), "Coefficient of friction");
}

/// With a shear load slip does need the friction, and so does what comes after it. The other two stay as they are. A FAIL stays a FAIL.
#[test]
fn a_shear_load_without_the_friction_leaves_slip_open_and_nothing_else() {
    let pushed = with(&joint(), &[("push", "1 kN")]);
    let j = judge(&pushed, &[("limit slip", "1")]);
    both_hold(&j);
    not(&j, SLIP, "Coefficient of friction between the parts: A number is needed here. It is needed for: joint slip.");
    assert!(j.outs.iter().all(|o| !o.id.starts_with("slip")), "{:?}", j.outs);
    // Without a limit it is named too, and so is what a joint that slips does to its bolts.
    let j = judge(&pushed, &[]);
    both_hold(&j);
    not(&j, "Joint slip", "Coefficient of friction");
    not(&j, "Bolt shear and hole bearing", "Slip was not checked");
    let (code, text) = check("empty-pushed", &pushed);
    assert!(code == 5 && line(&text, "safety factor, joint separation").starts_with("[pass]") && text.lines().any(|l| l.starts_with("[not checked]") && l.contains("Coefficient of friction")), "{code}: {text}");
    assert!(page(&pushed).contains("Coefficient of friction between the parts: A number is needed here."));
    let (code, text) = check("empty-fails", &with(&pushed, &[("limit proof", "1.5")]));
    assert!(code == 3 && line(&text, "safety factor, bolt proof load").starts_with("[fail]"), "{code}: {text}");
    // The friction gives 0.15 · (21 875 − 8000) / 1000 = 2.08125.
    near(value(&judge(&pushed, &[("mu", "0.15")]), "slip"), 2.081_25, 1e-9);
}

/// An empty shear load is not 0. Slip and the shear of the bolts wait for it, in each load case, and the rest does not.
#[test]
fn an_empty_shear_load_is_not_taken_for_none() {
    for changes in [vec![("push", "")], vec![("push", "1 kN"), ("mu", "0.15"), ("cases", "2"), ("pull2", "1 kN"), ("push2", "")]] {
        let j = judge(&with(&joint(), &changes), &[("limit slip", "1")]);
        both_hold(&j);
        not(&j, SLIP, "shear load");
        assert!(j.outs.iter().all(|o| !o.id.starts_with("slip") && !matches!(o.id, "push" | "shear")), "{:?}", j.outs);
        not(&judge(&with(&joint(), &changes), &[]), "Joint slip", "shear load");
    }
}

/// The torque, K and the scatter make the preload, and all of the joint rests on that.
#[test]
fn without_the_preload_nothing_is_told() {
    for (id, name) in [("k", "Nut factor K"), ("torque", "Tightening torque"), ("scatter", "Preload scatter"), ("pull", "Total tensile load"), ("n", "Number of bolts"), ("share", "Joint constant C")] {
        refused(&judge(&joint(), &[(id, "")]), name);
        assert_eq!(check("empty-preload", &with(&joint(), &[(id, "")])).0, 5, "{id}");
    }
}

/// The proof strength is for the bolt, and separation does without it. C is for a tensile load: with none the bolt has 36 458.3 N at most, and 48 874.5 / 36 458.3 = 1.340558.
#[test]
fn the_proof_strength_and_the_joint_constant_are_asked_for_where_they_count() {
    let j = judge(&joint(), &[("class", "Other (enter values)"), ("own_proof", "")]);
    near(value(&j, "open"), 2.734_375, 1e-12);
    assert_eq!(of(&j, OPEN).answer, Answer::Held);
    not(&j, PROOF, "Proof strength");
    assert!(j.outs.iter().all(|o| !matches!(o.id, "proof" | "use" | "use_high" | "torque")), "{:?}", j.outs);
    let j = judge(&joint(), &[("pull", "0"), ("share", ""), ("limit open", "")]);
    near(value(&j, "proof"), 1.340_557_53, 1e-7);
    assert_eq!(of(&j, PROOF).answer, Answer::Held);
}

/// What is worked out beside the bolt waits for its own boxes alone.
#[test]
fn each_part_that_is_worked_out_waits_for_its_own_boxes() {
    let head = [("head_by", "Work it out"), ("face", "22 mm"), ("hole", "13.5 mm"), ("allow", "235 MPa"), ("limit seat", "1.2")];
    let thread = [("nut_by", "Work it out"), ("le", "10 mm"), ("nut_s", "640 MPa"), ("nut_d", "Yes: 5 % elongation at break or more"), ("limit thread", "1")];
    let tired = [("change", "Cyclic"), ("fat_by", "Goodman line, with an endurance strength that I enter"), ("fat_r", "0"), ("fat_se", "50 MPa"), ("fat_su", "800 MPa"), ("limit cycles", "1")];
    let seat = "Safety factor, pressure under the head";
    let strips = "Safety factor, thread stripping";
    let cycles = "Safety factor, fatigue of the bolt";
    for (block, what, id, says) in [
        (&head[..], seat, "allow", "Permitted pressure"), (&head[..], seat, "face", "bearing face"), (&head[..], seat, "hole", "Diameter of the hole"),
        (&thread[..], strips, "le", "Engaged length"), (&thread[..], strips, "nut_s", "Yield strength of the nut"),
        (&tired[..], cycles, "fat_r", "Smallest load of a cycle"), (&tired[..], cycles, "fat_se", "Endurance strength"), (&tired[..], cycles, "fat_su", "Tensile strength of the bolt"),
    ] {
        let whole = with(&joint(), block);
        assert!(!matches!(of(&judge(&whole, &[]), what).answer, Answer::NotChecked(_)), "{what} with all its boxes: {:?}", judge(&whole, &[]).verdicts);
        let j = judge(&whole, &[(id, "")]);
        both_hold(&j);
        not(&j, what, says);
        assert_eq!(check("empty-block", &with(&whole, &[(id, "")])).0, 5, "{id}");
    }
}

/// A round shaft of 16 mm with 50 N·m: τ = 16·50 000 / (π·16³) = 62.170 MPa, √3 times that is 107.681 MPa, and S235 has 235 / 107.681 = 2.182363. The speed and the bearing
/// span are for the critical speed.
#[test]
fn the_stress_of_a_shaft_needs_no_speed_and_no_bearing_span() {
    let shaft = |turns: &str, l: &str| {
        let mut c = Check::new("shaft");
        for (k, v) in [("d", "16"), ("inner", "0"), ("torque", "50"), ("bend", "0"), ("turns", turns), ("l", l)] { c.given.insert(k, v.to_string()); }
        for (k, v) in [("yield", "1.5"), ("whirl", "2")] { c.limits.insert(k, v.to_string()); }
        Sheet { title: "Shaft".into(), by: "A. Person".into(), made: Made::known(0), checks: vec![c], ..Sheet::default() }
    };
    for (turns, l, says) in [("", "200", "Speed"), ("3000 rpm", "", "Bearing span"), ("", "", "Bearing span")] {
        let s = shaft(turns, l);
        let j = s.judge(0);
        near(value(&j, "yield"), 2.182_363_4, 1e-7);
        assert_eq!(j.verdicts[0].answer, Answer::Held, "{:?}", j.verdicts);
        assert!(j.verdicts.iter().any(|v| matches!(&v.answer, Answer::NotChecked(w) if w.contains(says) && w.contains("critical speed"))), "{:?}", j.verdicts);
        assert!(j.outs.iter().all(|o| o.id != "whirl" && o.value.is_finite()) && j.outs.iter().any(|o| o.id == "critical") == !l.is_empty(), "{:?}", j.outs);
        // The report has the reason, and it does not name the method for fatigue, which was not worked out.
        let page = page(&s.to_text());
        assert!(page.contains(says) && page.contains("A number is needed here") && !page.contains("modified Goodman with von Mises"), "{page}");
    }
    assert!(shaft("3000 rpm", "200").judge(0).outs.iter().any(|o| o.id == "whirl"));
}

/// Who takes the numbers alone, without what is said beside them, gets an error for an empty box and not a list that is short of one.
#[test]
fn the_numbers_alone_are_never_short_of_one() {
    for (id, empty) in [("bolt", "mu"), ("bolt", "push"), ("press", "mu"), ("weld", "su"), ("weld", "plate"), ("shaft", "turns"), ("shaft", "l")] {
        let s = SUMS.iter().find(|s| s.id == id).unwrap();
        let given = |f: &str| if f == empty { String::new() } else { s.fields.iter().find(|x| x.id == f).map(start).unwrap_or_default() };
        assert!(run(s, &given).unwrap_err().contains("A number is needed here"), "{id} {empty}");
    }
}
