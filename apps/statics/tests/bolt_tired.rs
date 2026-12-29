//! Fatigue of the bolt in the bolted joint, from a sheet to the verdict: the endurance limit of VDI 2230 for metric bolts, the Goodman
//! line for inch grades, and what stops both.

mod on_paper;

use on_paper::*;
use quarter_report::limits::Answer;
use statics::sheet::{Judged, Sheet};

const LBF: f64 = 4.448_221_615_260_5;
const KSI: f64 = 6.894_757_293e6;
const BEFORE: &str = "VDI 2230, thread rolled before heat treatment (the usual bolt)";
const AFTER: &str = "VDI 2230, thread rolled after heat treatment";
const SAE: &str = "Goodman line, SAE grade 5 or 8 with a rolled thread";
const OWN: &str = "Goodman line, with an endurance strength that I enter";

fn joint(given: &[(&str, &str)]) -> String {
    let lines: String = given.iter().map(|(k, v)| format!("x [{k}] = {v}\n")).collect();
    format!("Statics check sheet 1\n\ntitle = Fatigue\ncompany =\nby =\n\n[Bolted joint]\nname = Bolts\nfrom =\n{lines}\nend of the sheet\n")
}

/// One M10 of class 8.8 with 40 N·m at K = 0.2: 20 kN, 15 to 25 kN with the scatter. 6 kN come and go, and C = 0.2 of them goes through the bolt.
/// By hand: A = π/4·(10 − 1.4073)² = 57.9895 mm², σ_a = 0.2 · 6000 / 2 / 57.9895 = 10.3467 MPa. σ_A = 0.85·(150/10 + 45) = 51 MPa. 51 / 10.3467 = 4.9291.
const M10: [(&str, &str); 14] = [
    ("thread", "M10"), ("class", "8.8"), ("n", "1"), ("torque", "40 N·m"), ("pull", "6 kN"), ("push", "0"), ("k", "0.2"), ("mu", "0.15"), ("share", "0.2"), ("scatter", "0.25"), ("change", "Cyclic"), ("fat_by", BEFORE), ("fat_r", "0"), ("limit cycles", "2"),
];

/// Shigley, example 8-5, from memory: a cap screw 5/8-11 of SAE grade 5, preload 14.4 kip, C = 0.28, a load of 0 to 5 kip. Printed: alternating
/// stress 3.10 ksi, stress of the preload 63.7 ksi, S_a = 7.55 ksi and a factor of 2.44 by the Goodman line.
const SHIGLEY: [(&str, &str); 14] = [
    ("thread", "5/8-11 UNC"), ("class", "SAE J429 grade 5"), ("n", "1"), ("torque", "1800 lbf*in"), ("pull", "5000 lbf"), ("push", "0"), ("k", "0.2"), ("mu", "0.15"), ("share", "0.28"), ("scatter", "0"), ("change", "Cyclic"), ("fat_by", SAE), ("fat_r", "0"), ("limit cycles", "2"),
];

#[track_caller]
fn first(j: &Judged) -> &Answer {
    &j.verdicts[0].answer
}

#[track_caller]
fn not_checked(j: &Judged, why: &str) {
    assert!(matches!(first(j), Answer::NotChecked(w) if w.contains(why)), "no \"{why}\" in {:?}", j.verdicts[0]);
}

#[test]
fn a_metric_bolt_against_the_endurance_limit_of_vdi_2230() {
    let j = judge(&joint(&M10), &[]);
    near(value(&j, "tired_a"), 10.346_705e6, 1e-6);
    near(value(&j, "tired_l"), 51e6, 1e-12);
    near(value(&j, "cycles"), 4.929_105, 1e-6);
    assert_eq!(*first(&j), Answer::Held);
    // Worked out and held, so the point is not open any more.
    assert!(j.verdicts.iter().all(|v| v.what != "Cyclic load (fatigue)"), "{:?}", j.verdicts);
    // Just over: 4.929 is under 5. Within half a percent nothing is called.
    assert_eq!(*first(&judge(&joint(&M10), &[("limit cycles", "5")])), Answer::Crossed);
    assert!(matches!(first(&judge(&joint(&M10), &[("limit cycles", "4.93")])), Answer::NotChecked(_)));
    // A load that reverses changes by twice as much, and one that only falls to a half by half as much.
    near(value(&judge(&joint(&M10), &[("fat_r", "-1")]), "cycles"), 4.929_105 / 2., 1e-6);
    near(value(&judge(&joint(&M10), &[("fat_r", "0.5")]), "cycles"), 4.929_105 * 2., 1e-6);
    // A stiff bolt in soft parts: half of 10 kN goes through it. 0.5 · 10 000 / 2 / 57.9895 = 43.11 MPa, a factor of 1.183.
    let soft = [("share", "0.5"), ("pull", "10 kN"), ("limit cycles", "1.2")];
    near(value(&judge(&joint(&M10), &soft), "cycles"), 1.182_985, 1e-5);
    let (code, text) = check("tired-soft", &with(&joint(&M10), &soft));
    assert!(code == 3 && line(&text, "fatigue of the bolt").starts_with("[fail]"), "{code}: {text}");
    let (code, text) = check("tired-good", &joint(&M10));
    assert!(code == 5 && line(&text, "safety factor, fatigue of the bolt").starts_with("[pass]"), "{code}: {text}");
}

/// 0.85·(150/d + 45) by hand: M8 54.1875, M10 51, M12 48.875, M16 46.21875 MPa. Under M6 the limit of M6, 59.5 MPa, and not more.
#[test]
fn the_endurance_limit_by_diameter() {
    let half = [("tight", "To a part of the yield strength of the property class"), ("part", "50 %"), ("pull", "10 N")];
    for (thread, want) in [("M5", 59.5), ("M6", 59.5), ("M8", 54.1875), ("M10", 51.), ("M12", 48.875), ("M16", 46.21875)] {
        near(value(&judge(&joint(&M10), &[&half[..], &[("thread", thread)]].concat()), "tired_l"), want * 1e6, 1e-12);
    }
}

/// Rolled after heat treatment, by hand: M10 of class 10.9 with 60 N·m, so 30 kN and 37.5 kN at most. The mean tension is 37 500 + 600 N, over
/// 57.9895 · 940 = 54 510 N: 0.69895. σ_A = (2 − 0.69895) · 51 = 66.353 MPa, and with σ_a = 10.3467 a factor of 6.4130.
#[test]
fn a_thread_that_was_rolled_after_heat_treatment_goes_by_its_preload() {
    let hard = [("fat_by", AFTER), ("class", "10.9"), ("torque", "60 N·m")];
    let j = judge(&joint(&M10), &hard);
    near(value(&j, "tired_l"), 66.353_4e6, 1e-6);
    near(value(&j, "cycles"), 6.412_998, 1e-6);
    assert_eq!(*first(&j), Answer::Held);
    // A loose bolt has no more than 1.7 times the limit: 1.7 · 51 = 86.7 MPa.
    near(value(&judge(&joint(&M10), &[&hard[..], &[("torque", "16 N·m"), ("pull", "1 kN")]].concat()), "tired_l"), 86.7e6, 1e-9);
    // More preload leaves less: at 66 N·m the mean is 41.85 kN of 54.51 kN, and 1.2323 · 51 is left.
    let more = judge(&joint(&M10), &[&hard[..], &[("torque", "66 N·m")]].concat());
    assert!(value(&more, "tired_l") < value(&j, "tired_l") && value(&more, "tired_l") > 51e6);
}

#[test]
fn an_inch_bolt_against_the_goodman_line() {
    let j = judge(&joint(&SHIGLEY), &[]);
    near(value(&j, "tired_a"), 3.10 * KSI, 2e-3);
    near(value(&j, "tired_l"), 18.6 * KSI, 1e-9);
    near(value(&j, "cycles"), 2.44, 2e-3);
    // The same in the closed form for a load that comes and goes: 2·S_e·(S_ut·A − F_i) / (C·P·(S_ut + S_e)).
    near(value(&j, "cycles"), 2. * 18.6 * (120. * 0.226_001_635 - 14.4) / (0.28 * 5. * 138.6), 1e-6);
    assert_eq!(*first(&j), Answer::Held);
    assert_eq!(*first(&judge(&joint(&SHIGLEY), &[("limit cycles", "2.5")])), Answer::Crossed);
    // It is said how far the other method lies from it.
    assert!(j.notes.said.iter().any(|s| s.contains("VDI 2230 permits only")), "{:?}", j.notes.said);
    // Entered by hand it is the same bolt.
    near(value(&judge(&joint(&SHIGLEY), &[("fat_by", OWN), ("fat_se", "18.6 ksi"), ("fat_su", "120 ksi")]), "cycles"), value(&j, "cycles"), 1e-7);
    // Grade 8, 1/2-13, 10 000 lbf of preload and 0 to 4000 lbf at C = 0.25, worked out in another program: 3.02317.
    let eight = [("thread", "1/2-13"), ("class", "SAE J429 grade 8"), ("torque", "1000 lbf*in"), ("pull", "4000 lbf"), ("share", "0.25")];
    near(value(&judge(&joint(&SHIGLEY), &eight), "cycles"), 3.023_172_7, 1e-6);
}

/// Union College, MER419, slides 4 to 9 of the lecture on bolted joints: 1/2-20, 12 232 lbf of preload, C = 0.2978, 0 to 600 lbf. Printed: alternating
/// stress 558.7 psi and mean stress 77.06 ksi, with an area of 0.1599 in².
#[test]
fn the_stresses_of_a_printed_example() {
    let j = judge(&joint(&SHIGLEY), &[("thread", "1/2-20 UNF"), ("torque", "1223.2 lbf*in"), ("pull", "600 lbf"), ("share", "0.2978")]);
    near(value(&j, "tired_a"), 0.5587 * KSI, 1e-3);
    near(value(&j, "tired_m"), 77.06 * KSI, 1e-3);
    near(value(&j, "preload"), 12_232. * LBF, 1e-9);
}

/// What makes the stress of a cycle unknown gives a reason and no pass.
#[test]
fn a_joint_that_cannot_be_worked_out_passes_nothing() {
    for (changes, why) in [
        // 0.8 · 17 kN = 13.6 kN, over the 13 kN that are left of 20 kN by the scatter and the settling.
        (vec![("pull", "17 kN")], "The joint can open"), (vec![("push", "1.5 kN")], "can slip under the shear load"),
        // 34.4 kN and more in a bolt with a proof load of 33.6 kN.
        (vec![("torque", "55 N·m")], "more than its proof load"), (vec![("class", "A2-70"), ("torque", "20 N·m"), ("pull", "1 kN")], "class 8.8, 10.9 and 12.9"),
        (vec![("thread", "M10x1.25")], "fine thread"), (vec![("change", "Steady")], "Steady"), (vec![("fat_r", "1")], "nothing changes"), (vec![("pull", "0")], "no tensile load"), (vec![("share", "0")], "joint constant C is 0"),
        (vec![("fat_r", "")], "Smallest load of a cycle"), (vec![("fat_r", "-2")], "from -1 to 1"), (vec![("fat_r", "6 kN")], "Smallest load of a cycle"), (vec![("fat_by", SAE)], "SAE J429 grade 5 and 8"),
        (vec![("fat_by", OWN), ("fat_se", ""), ("fat_su", "800 MPa")], "Endurance strength"), (vec![("fat_by", OWN), ("fat_se", "500 MPa"), ("fat_su", "800 MPa")], "more than half"), (vec![("fat_by", OWN), ("fat_se", "50 MPa"), ("fat_su", "500 MPa")], "lower than its proof strength"),
        (vec![("fat_by", "Not worked out")], "Set \"Fatigue of the bolt\""),
        (vec![("thread", "Other (enter values)"), ("own_d", "10 mm"), ("own_a", "58 mm2")], "not known to be one"),
    ] {
        not_checked(&judge(&joint(&M10), &changes), why);
        assert_eq!(check("tired-open", &with(&joint(&M10), &changes)).0, 5, "{changes:?}");
    }
    // 1.2 kN of shear hold: 0.15 · (13 000 − 4800) = 1230 N.
    assert_eq!(*first(&judge(&joint(&M10), &[("push", "1.2 kN")])), Answer::Held);
    // A fine thread that fails the limit of a coarse one fails.
    assert_eq!(*first(&judge(&joint(&M10), &[("thread", "M10x1.25"), ("limit cycles", "8")])), Answer::Crossed);
    // The metric method on an inch bolt.
    not_checked(&judge(&joint(&SHIGLEY), &[("fat_by", BEFORE)]), "class 8.8, 10.9 and 12.9");
    // A limit below 1 does not make a bolt good that breaks.
    let weak = [("share", "0.6"), ("pull", "14 kN"), ("torque", "38 N·m"), ("limit cycles", "0.5")];
    let j = judge(&joint(&M10), &weak);
    assert!(value(&j, "cycles") < 1.);
    not_checked(&j, "below 1");
}

/// With heat the largest preload counts, and it is said that the change of temperature is no part of the cycle. Without a change the factor stays.
#[test]
fn a_change_of_temperature_is_told_beside_the_fatigue() {
    let heat = [("heat", "Included"), ("hot", "0"), ("cold", "0"), ("eb", "205 GPa"), ("ab", "12 µm/m/K"), ("am", "12 µm/m/K")];
    let j = judge(&joint(&M10), &heat);
    near(value(&j, "cycles"), 4.929_105, 1e-6);
    let told = |j: &Judged| j.notes.said.iter().any(|s| s.contains("a cycle of its own"));
    assert!(*first(&j) == Answer::Held && told(&j) && !told(&judge(&joint(&M10), &[])), "{:?}", j.notes.said);
}

/// The preload that goes up and down with the temperature is a cycle that the factor does not have. The M10 in aluminum, by hand: 200 GPa · 78.5398 mm² ·
/// 0.8 · 11.6 µm/m/K = 145.770 N for each K. 10 K up and 10 K down are 2915.4 N, or ±25.137 MPa beside the ±10.347 of the load: 51 / 35.484 = 1.437, under the
/// limit of 2 that the load alone keeps with 4.929.
#[test]
fn a_preload_that_moves_with_the_temperature_is_not_called_good() {
    let warm = [("heat", "Included"), ("hot", "10"), ("cold", "10"), ("eb", "200 GPa"), ("ab", "12 µm/m/K"), ("am", "23.6 µm/m/K")];
    let of = |more: &[(&str, &str)]| judge(&joint(&M10), &[&warm[..], more].concat());
    let j = of(&[]);
    near(value(&j, "gains") + value(&j, "loses"), 2915.398, 1e-6);
    near(value(&j, "cycles"), 4.929_105, 1e-6);
    not_checked(&j, "moves the preload");
    // One way is a cycle too, there and back.
    not_checked(&of(&[("hot", "0")]), "moves the preload");
    not_checked(&of(&[("cold", "0")]), "moves the preload");
    // What the load alone breaks stays broken, and parts that grow like the bolt move nothing.
    assert_eq!(*first(&of(&[("limit cycles", "5")])), Answer::Crossed);
    assert_eq!(*first(&of(&[("am", "12 µm/m/K")])), Answer::Held);
}

/// Without a limit the point stays open with its number, and no document closes it. What was not worked out stays as it was.
#[test]
fn a_factor_without_a_limit_stays_open() {
    let open = |changes: &[(&str, &str)]| judge(&joint(&M10), changes).verdicts.iter().filter(|v| v.what == "Cyclic load (fatigue)").map(|v| format!("{:?}", v.answer)).collect::<Vec<_>>();
    let one = open(&[("limit cycles", ""), ("limit proof", "1"), ("seen cycles", "calculation 12, page 3")]);
    assert!(one.len() == 1 && one[0].contains("a safety factor of 4.929") && one[0].contains("No limit was set"), "{one:?}");
    let old = [("limit cycles", ""), ("limit proof", "1"), ("fat_by", "Not worked out")];
    assert!(open(&old)[0].contains("alternates by"));
    assert!(open(&[&old[..], &[("seen cycles", "calculation 12, page 3")]].concat()).is_empty());
    // A file from before the box was there reads as before, and what is written is read again.
    let before: String = joint(&M10).lines().filter(|l| !l.contains("[fat_") && !l.contains("[limit cycles]")).map(|l| format!("{l}\n")).collect();
    let j = judge(&before, &[("limit proof", "1")]);
    assert!(j.refused.is_none() && j.outs.iter().all(|o| o.id != "cycles"));
    let text = Sheet::read(joint(&M10).as_bytes()).unwrap().to_text();
    assert!(text.contains(BEFORE) && Sheet::read(text.as_bytes()).unwrap().to_text() == text, "{text}");
}

/// From one load case to the next the bolt has the range of both: 6 kN in one and 2 kN in the other, each falling to 0.9 of itself. That is 6 down to
/// 1.8 kN, 0.7 of the range of 6 kN: 4.9291 / 0.7 = 7.0416.
#[test]
fn the_range_goes_over_all_load_cases() {
    let j = judge(&joint(&M10), &[("fat_r", "0.9"), ("cases", "2"), ("pull2", "2 kN"), ("push2", "0")]);
    near(value(&j, "cycles"), 7.041_579, 1e-6);
    // Each case steady, and the load goes from one to the other: 4 kN, two thirds of 6 kN. 4.9291 · 1.5 = 7.3937.
    let steady = [("fat_r", "1"), ("cases", "2"), ("pull2", "2 kN"), ("push2", "0")];
    near(value(&judge(&joint(&M10), &steady), "cycles"), 7.393_658, 1e-6);
    not_checked(&judge(&joint(&M10), &[&steady[..], &[("pull2", "6 kN")]].concat()), "nothing changes");
}

/// From a pull of 6 kN in one case to a push of 6 kN in the next is a range of 12 kN: 0.2 · 12 000 / 2 / 57.9895 = 20.693 MPa, and 51 / 20.693 = 2.4646.
#[test]
fn a_load_that_turns_from_one_case_to_the_next_has_the_range_of_both() {
    let turn = [("fat_r", "0.9"), ("cases", "2"), ("pull2", "-6 kN"), ("push2", "0"), ("limit cycles", "5")];
    let of = |more: &[(&str, &str)]| judge(&joint(&M10), &[&turn[..], more].concat());
    let j = of(&[]);
    near(value(&j, "tired_a"), 20.693_41e6, 1e-6);
    near(value(&j, "cycles"), 2.464_553, 1e-6);
    assert_eq!(*first(&j), Answer::Crossed);
    assert_eq!(*first(&of(&[("limit cycles", "2")])), Answer::Held);
    // The other way round it is the same bolt, and with two pulls of 6 kN only the 10 % of each case are left: 49.291.
    near(value(&of(&[("pull", "-6 kN"), ("pull2", "6 kN")]), "cycles"), 2.464_553, 1e-6);
    let same = of(&[("pull2", "6 kN")]);
    near(value(&same, "cycles"), 49.291_05, 1e-6);
    assert_eq!(*first(&same), Answer::Held);
    // One load alone, entered with a minus, is taken as a pull, as in the other factors.
    near(value(&judge(&joint(&M10), &[("pull", "-6 kN")]), "cycles"), 4.929_105, 1e-6);
}

const BRACKET: [(&str, &str); 30] = [
    ("thread", "M12"), ("class", "8.8"), ("torque", "70 N·m"), ("k", "0.2"), ("mu", "0.15"), ("share", "0.2"), ("scatter", "0.25"), ("change", "Cyclic"), ("heat", "Not included"),
    ("layout", "By their places: 4 bolts"), ("x1", "0"), ("y1", "0"), ("x2", "60 mm"), ("y2", "0"), ("x3", "0"), ("y3", "80 mm"), ("x4", "60 mm"), ("y4", "80 mm"), ("fx", "0"), ("fy", "-8 kN"), ("fz", "0"), ("px", "30 mm"), ("py", "40 mm"), ("pz", "100 mm"), ("mx", "0"), ("my", "0"), ("mz", "0"),
    ("fat_by", BEFORE), ("fat_r", "0"), ("limit cycles", "3"),
];

/// The Goodman line for a bolt that is pressed and never pulled. By hand, falling to 0.9: σ_a = 0.2 · 500 / 2 / 84.2664 = 0.59336 MPa, and the mean is 11.2738 MPa
/// above the 432.656 of the preload for the upper bolts and as much below for the lower ones. The upper ones have 50 · (800 − 432.656) / (800 · 0.59336 +
/// 50 · 11.2738) = 17.688. For the lower ones the line would give -206, which is no factor. Without the help of the pressure they have 38.69.
#[test]
fn a_pressed_bolt_of_a_bracket_does_not_turn_the_goodman_factor_negative() {
    let own = [("fat_by", OWN), ("fat_se", "50 MPa"), ("fat_su", "800 MPa"), ("fat_r", "0.9")];
    let of = |more: &[(&str, &str)]| judge(&joint(&BRACKET), &[&own[..], more].concat());
    let j = of(&[]);
    near(value(&j, "cycles"), 17.688_435, 1e-6);
    assert_eq!(*first(&j), Answer::Held);
    assert_eq!(*first(&of(&[("limit cycles", "18")])), Answer::Crossed);
    // Pressed on with 40 kN every bolt is pressed, with 5 kN or 15 kN. 15 kN that come and go: 50 · 367.344 / (800 · 17.8007) = 1.28978.
    let j = of(&[("fz", "-40 kN"), ("fat_r", "0"), ("limit cycles", "1.2")]);
    near(value(&j, "cycles"), 1.289_782, 1e-6);
    assert_eq!(*first(&j), Answer::Held);
    assert!(j.outs.iter().any(|o| o.id == "cycles" && !o.how.contains("σ_p")), "{:?}", j.outs);
    assert_eq!(*first(&of(&[("fz", "-40 kN"), ("fat_r", "0"), ("limit cycles", "1.4")])), Answer::Crossed);
}

/// The bracket on four M12 of tests/bolted_bracket.rs: the upper bolts have 5 kN and the lower ones -5 kN. By hand: 0.2 · 5000 / 2 / 84.2664 = 5.9336 MPa
/// against 48.875 MPa is 8.2370. When the load reverses, half of that.
#[test]
fn the_worst_bolt_of_a_bracket_by_its_own_range() {
    let own = joint(&BRACKET);
    near(value(&judge(&own, &[]), "cycles"), 8.237_037, 1e-6);
    let j = judge(&own, &[("fat_r", "-1"), ("limit proof", "1"), ("limit open", "1.5")]);
    near(value(&j, "cycles"), 8.237_037 / 2., 1e-6);
    assert!(j.verdicts[..3].iter().all(|v| v.answer == Answer::Held), "{:?}", j.verdicts);
    // Pressed on with 6 kN besides: 3.5 kN above and -6.5 kN below. Reversed the lower ones are pulled with 6.5 kN, which is more than was entered,
    // so separation is not called good. The bolt itself is: 0.2 · 13 000 / 2 / 84.2664 = 15.427 MPa, a factor of 3.1681.
    let j = judge(&own, &[("fz", "-6 kN"), ("fat_r", "-1"), ("limit open", "1.5")]);
    near(value(&j, "cycles"), 3.168_091, 1e-5);
    not_checked(&j, "The load reverses");
    assert_eq!(j.verdicts[1].answer, Answer::Held);
    // The same load that only comes and goes.
    assert_eq!(*first(&judge(&own, &[("fz", "-6 kN"), ("limit open", "1.5")])), Answer::Held);
    // A bracket that lifts off at a bolt.
    not_checked(&judge(&own, &[("fy", "-40 kN")]), "can open");
}

/// The bracket pressed on with 6 kN, as above, and the proof strength is not known. The factor for separation is that of the entered load, 21 875 / (0.8 · 3500) =
/// 7.8125, and reversed a bolt has 6.5 kN and not 3.5. So it is not called good, also when the fatigue of the bolt itself has to wait for the proof strength.
#[test]
fn a_load_that_reverses_is_told_without_the_proof_strength() {
    let changes = [("class", "Other (enter values)"), ("own_proof", ""), ("fz", "-6 kN"), ("fat_r", "-1"), ("limit open", "1.5")];
    let j = judge(&joint(&BRACKET), &changes);
    near(value(&j, "open"), 7.8125, 1e-9);
    not(&j, "Safety factor, joint separation", "The load reverses");
    not(&j, "Safety factor, fatigue of the bolt", "Proof strength");
    // The same load that only comes and goes.
    let j = judge(&joint(&BRACKET), &[&changes[..], &[("fat_r", "0")]].concat());
    assert_eq!(of(&j, "Safety factor, joint separation").answer, Answer::Held);
    not(&j, "Safety factor, fatigue of the bolt", "Proof strength");
}

/// 800 N·m about x pull the two upper bolts with 800 / (4 · 0.04) = 5 kN and press the lower ones with as much, so the largest pull is the same when the load reverses.
/// 4 kN along x are 1 kN for each bolt, and 200 N·m about z add 200 · 0.04 / 0.01 = 800 N along x, against it above and with it below, and 600 N along y. So the upper
/// bolts have √(200² + 600²) = 632 N of shear and the lower ones √(1800² + 600²) = 1897 N. Reversed, the lower ones are pulled too, and the joint slips sooner. With
/// -200 N·m the upper ones have the 1897 N from the start, and reversed it slips later. The friction changes nothing of that, so an empty one says the same.
#[test]
fn a_load_that_reverses_is_told_without_the_friction() {
    for mu in ["0.15", ""] {
        let of_turn = |turn: &str| judge(&joint(&BRACKET), &[("mu", mu), ("fy", "0"), ("fx", "4 kN"), ("pz", "0"), ("mx", "800 N·m"), ("mz", turn), ("fat_r", "-1"), ("limit proof", "1"), ("limit open", "1.5")]);
        let sooner = of_turn("200 N·m");
        not(&sooner, "Safety factor, bolt proof load", "The load reverses");
        not(&sooner, "Safety factor, joint separation", "The load reverses");
        let later = of_turn("-200 N·m");
        assert_eq!((&of(&later, "Safety factor, bolt proof load").answer, &of(&later, "Safety factor, joint separation").answer), (&Answer::Held, &Answer::Held), "{mu}: {:?}", later.verdicts);
    }
}

#[test]
fn the_page_shows_the_method_and_its_source() {
    let text = page(&joint(&M10));
    for words in ["Alternating stress in the bolt", "2 million cycles", "0.85·(150 / d + 45)", "Not opened: VDI 2230"] {
        assert!(text.contains(words), "no {words}");
    }
}

/// The sample of an inch bolt: everything that is worked out holds. Prying and the fatigue of all but the bolt are left to a person, each by itself.
#[test]
fn the_sample_of_an_inch_bolt() {
    let text = include_str!("../samples/inch-bolt.check");
    let j = judge(text, &[]);
    assert!(j.refused.is_none() && j.verdicts[..5].iter().all(|v| v.answer == Answer::Held), "{:?}", j.verdicts);
    near(value(&j, "cycles"), 4.192_188, 1e-5);
    assert!(j.verdicts.len() == 7 && j.verdicts[5].what == "Prying" && j.verdicts[6].what == "Fatigue of the plate and the wall", "{:?}", j.verdicts);
    let (code, out) = check("inch-sample", text);
    assert_eq!(code, 5, "{out}");
    assert!(page(text).contains("SAE J429 grade 5"));
    assert_eq!(check("inch-sample-hard", &with(text, &[("pull", "8000 lbf")])).0, 3);
}
