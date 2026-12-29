//! A joint that slips: the bolts lean on their holes, so they are sheared, and the holes are pressed and torn. A limit for slip does not cover that. The numbers
//! are worked out by hand, and once more with python3 apart from the program.

mod on_paper;

use on_paper::*;
use quarter_report::limits::Answer;
use statics::sheet::{Judged, Sheet};

const LBF: f64 = 4.448_221_615_260_5;
const POINT: &str = "Bolt shear and hole bearing";
const CUT: &str = "Safety factor, bolt shear";
const BOTH: &str = "Safety factor, bolt under tension and shear";
const HOLE: &str = "Safety factor, bearing and tear-out at the hole";

/// A sheet with one bolted joint, by the names in the brackets.
fn joint(given: &[(&str, &str)]) -> String {
    let lines: String = given.iter().map(|(k, v)| format!("x [{k}] = {v}\n")).collect();
    format!("Statics check sheet 1\n\ntitle = Joint that slips\ncompany =\nby =\n\n[Bolted joint]\nname = Bolts\nfrom =\n{lines}\nend of the sheet\n")
}

/// One M12 of class 8.8, 84.266 mm². 70 N·m at K = 0.2 are 29 167 N, so 21 875 N at least, and friction holds 0.15 · 21 875 = 3281 N. The head and the thread are worked out,
/// so the sheet can pass as a whole.
const M12: [(&str, &str); 22] = [
    ("thread", "M12"), ("class", "8.8"), ("n", "1"), ("torque", "70 N·m"), ("pull", "0"), ("push", "1 kN"), ("k", "0.2"), ("mu", "0.15"), ("share", "0.2"), ("scatter", "0.25"), ("change", "Steady"),
    ("head_by", "Work it out"), ("face", "22 mm"), ("hole", "13.5 mm"), ("allow", "235 MPa"), ("nut_by", "Work it out"), ("le", "10 mm"), ("nut_s", "640 MPa"), ("nut_d", "Yes: 5 % elongation at break or more"),
    ("limit proof", "1"), ("limit seat", "1.2"), ("limit thread", "1"),
];

/// The plate that the bolts lean on: 10 mm with a tensile strength of 360 MPa, a hole of 13 mm, and 40 mm to the edge.
const WORKED: [(&str, &str); 5] = [("slip_by", "Work it out"), ("cut_t", "10 mm"), ("cut_su", "360 MPa"), ("cut_h", "13 mm"), ("cut_e", "40 mm")];

#[track_caller]
fn is(j: &Judged, id: &str, want: f64) {
    near(value(j, id), want, 1e-6);
}

/// 100 kN across one M12 have a factor of 0.0328 against slip. With a limit of 0.01 for slip the sheet passed as a whole, and the bolt shears at 31 kN.
#[test]
fn a_slip_limit_of_0_01_does_not_pass_a_joint_that_shears() {
    let slips = with(&joint(&M12), &[("push", "100 kN"), ("limit slip", "0.01")]);
    let j = judge(&slips, &[]);
    assert_eq!(of(&j, "Safety factor, joint slip").answer, Answer::Held);
    not(&j, POINT, "Bolt shear");
    not(&j, POINT, "a limit for slip does not cover them");
    let (code, text) = check("shear-slips", &slips);
    assert!(code == 5 && line(&text, "bolt shear and hole bearing").starts_with("[not checked]"), "{code}: {text}");
    // A limit for slip that is not met fails as before.
    assert_eq!(check("shear-slip-limit", &with(&slips, &[("limit slip", "1")])).0, 3);
    // A document closes the point, and stays the word of a person.
    let j = judge(&slips, &[("seen shear", "FEA-112, page 4")]);
    assert!(j.elsewhere.len() == 1 && j.elsewhere[0].what == POINT && j.verdicts.iter().all(|v| v.answer == Answer::Held), "{:?}", j.verdicts);
    assert_eq!(check("shear-typed", &with(&slips, &[("seen shear", "FEA-112, page 4")])).0, 5);
}

/// What counts is the factor with the metal settled. 3.2 kN have 3281.25 / 3200 = 1.025, and 0.15 · 18 958.3 / 3200 = 0.889 with it. A joint that opens in one case
/// has no friction there, also when the other case alone would not slip: 25 kN take 20 000 N of the 18 958 N that are left.
#[test]
fn a_joint_that_slips_or_opens_only_after_it_settled_is_open_too() {
    not(&judge(&joint(&M12), &[("push", "3.2 kN"), ("limit slip", "0.5")]), POINT, "can slip");
    let j = judge(&joint(&M12), &[("cases", "2"), ("pull", "25 kN"), ("push", "0"), ("pull2", "0"), ("push2", "1 kN"), ("limit slip", "1"), ("limit open", "0.1")]);
    not(&j, POINT, "can open");
    // Worked out it stays open: the bolts are bent then too.
    not(&judge(&joint(&M12), &[&[("cases", "2"), ("pull", "25 kN"), ("push", "0"), ("pull2", "0"), ("push2", "1 kN"), ("limit cut", "1"), ("limit both", "0.5"), ("limit bear", "1")][..], &WORKED].concat()), POINT, "bent and sheared");
}

/// 0.577 · 640 · 84.266 / 100 000 = 0.311.
#[test]
fn the_bolt_shear_is_judged() {
    let own = with(&with(&joint(&M12), &WORKED), &[("push", "100 kN"), ("limit cut", "1")]);
    let j = judge(&own, &[]);
    is(&j, "cut", 0.311_178_842);
    assert_eq!(of(&j, CUT).answer, Answer::Crossed);
    let (code, text) = check("shear-judged", &own);
    assert!(code == 3 && line(&text, "safety factor, bolt shear").starts_with("[fail]"), "{code}: {text}");
    // Two shear planes have twice the area, and the shank has all of 113.097 mm².
    is(&judge(&own, &[("cut_n", "2 shear planes")]), "cut", 2. * 0.311_178_842);
    is(&judge(&own, &[("cut_at", "The shank without thread")]), "cut", 0.577 * 640. * 113.097_335_529 / 100e3);
}

#[test]
fn a_limit_of_0_2_on_bolt_shear_does_not_pass() {
    let own = with(&with(&joint(&M12), &WORKED), &[("push", "100 kN"), ("limit slip", "0.01"), ("limit cut", "0.2"), ("limit both", "0.2"), ("limit bear", "0.5")]);
    let j = judge(&own, &[]);
    not(&j, CUT, "below 1");
    not(&j, BOTH, "below 1");
    assert_eq!(check("shear-low-limit", &own).0, 5);
    // The hole too: 2.4 · 12 · 10 · 360 = 103 680 N, and 0.518 for 200 kN.
    let j = judge(&own, &[("push", "200 kN"), ("limit cut", "0.1"), ("limit both", "0.1"), ("limit slip", "0.001")]);
    is(&j, "bear", 0.5184);
    not(&j, HOLE, "below 1");
}

/// 5 kN along the bolt and 2 kN across: 29 167 · 1.25 + 0.2 · 5000 = 37 458 N, so 444.5 MPa, and 23.73 MPa of shear. 580 / √(444.5² + 3 · 23.73²) = 1.299. With the
/// torsion of tightening and the root of the thread it is 1.034.
#[test]
fn tension_and_shear_together() {
    let own = with(&with(&joint(&M12), &WORKED), &[("pull", "5 kN"), ("push", "2 kN"), ("limit both", "1")]);
    let j = judge(&own, &[]);
    is(&j, "both", 1.299_225_688);
    near(j.notes.worst(j.outs.iter().find(|o| o.id == "both").unwrap()).unwrap().0, 1.033_792_344, 1e-6);
    assert_eq!(of(&j, BOTH).answer, Answer::Held);
    not(&judge(&own, &[("limit both", "1.2")]), BOTH, "Torsion");
    assert_eq!(of(&judge(&own, &[("limit both", "1.35")]), BOTH).answer, Answer::Crossed);
}

/// 6 mm of plate with 360 MPa, a hole of 13 mm and 24 mm to the edge: 24 - 6.5 = 17.5 mm are clear. 1.2 · 17.5 · 6 · 360 = 45 360 N tear out, and 2.4 · 12 · 6 · 360 = 62 208 N
/// press the hole wide. 20 kN have 45 360 / 20 000 = 2.268.
#[test]
fn the_hole_by_hand() {
    let own = with(&with(&joint(&M12), &WORKED), &[("push", "20 kN"), ("cut_t", "6 mm"), ("cut_e", "24 mm"), ("limit bear", "2")]);
    let j = judge(&own, &[]);
    is(&j, "clear", 0.0175);
    is(&j, "bear_f", 45_360.);
    is(&j, "bear", 2.268);
    assert_eq!(of(&j, HOLE).answer, Answer::Held);
    assert_eq!(of(&judge(&own, &[("limit bear", "2.5")]), HOLE).answer, Answer::Crossed);
    // Far from the edge the hole is pressed wide first.
    is(&judge(&own, &[("cut_e", "60 mm")]), "bear", 3.1104);
    // The next hole can be nearer than the edge: 30 - 13 = 17 mm.
    let two = [("layout", "By their places: 2 bolts"), ("x1", "0"), ("y1", "0"), ("x2", "30 mm"), ("y2", "0"), ("fx", "40 kN"), ("fy", "0"), ("fz", "0"), ("px", "15 mm"), ("py", "0"), ("pz", "0"), ("mx", "0"), ("my", "0"), ("mz", "0")];
    is(&judge(&own, &two), "bear", 1.2 * 17. * 6. * 360. / 20e3);
    // The page says where the formula is from, and that a person has to compare it.
    assert!(page(&own).contains("AISC 360, section J3.10") && page(&own).contains("written from memory"));
    assert!(j.notes.said.iter().any(|s| s.contains("no person has compared it with the book yet")), "{:?}", j.notes.said);
}

/// Union College, MER419, lecture 12: 1/2-13 of grade 5 in double shear through the shank. 2 · 0.19635 in² · 0.577 · 92 ksi = 20 846 lbf. The slides say about 21 000.
#[test]
fn a_published_bolt() {
    let j = judge(&with(&joint(&M12), &WORKED), &[("thread", "1/2-13 UNC"), ("class", "SAE J429 grade 5"), ("torque", "780 lbf*in"), ("push", "10000 lbf"), ("cut_n", "2 shear planes"), ("cut_at", "The shank without thread"), ("cut_h", "14 mm")]);
    near(value(&j, "cut") * 10_000., 20_846.04, 1e-5);
    near(value(&j, "cut") * 10_000. * LBF, 21_000. * LBF, 1e-2);
}

/// Two bolts 100 mm apart. Bolt 1 is pulled with 10 kN and has 2 kN across, bolt 2 has 2 kN and 10 kN. By hand: 1.26572 and 1.20011, so bolt 2 is the worst. The largest pull
/// with the largest shear load would be 1.1587, and that bolt is not there.
#[test]
fn each_bolt_is_judged_with_its_own_pair() {
    let own = with(&joint(&M12), &[("head_by", "Not worked out"), ("limit seat", ""), ("layout", "By their places: 2 bolts"), ("x1", "0"), ("y1", "0"), ("x2", "0"), ("y2", "100 mm"), ("fx", "12 kN"), ("fy", "0"), ("fz", "12 kN"), ("px", "0"), ("py", "50 mm"), ("pz", "0"), ("mx", "-400 N·m"), ("my", "0"), ("mz", "-400 N·m")]);
    let j = judge(&with(&own, &WORKED), &[]);
    is(&j, "pull", 10_000.);
    is(&j, "push", 10_000.);
    is(&j, "both", 1.200_106_309);
    assert!(j.notes.said.iter().any(|s| s.contains("Bolt 2 has the worst pair")), "{:?}", j.notes.said);
    // The two turned round: bolt 1 has 2 kN and 10 kN then.
    let j = judge(&with(&own, &WORKED), &[("mx", "400 N·m"), ("mz", "400 N·m")]);
    is(&j, "both", 1.200_106_309);
    assert!(j.notes.said.iter().any(|s| s.contains("Bolt 1 has the worst pair")), "{:?}", j.notes.said);
}

/// Friction holds these, so nothing is new for them, also without the new lines in the file.
#[test]
fn old_sheets_with_slip_of_one_or_more_keep_their_answer() {
    assert_eq!(check("shear-friction", &with(&joint(&M12), &[("limit slip", "1.5")])).0, 0);
    let sample = statics::sample::BOLTS;
    assert_eq!(check("shear-sample", sample).0, 0);
    let old: String = sample.lines().filter(|l| !["[slip_by]", "[limit cut]", "[limit both]", "[limit bear]", "[seen shear]", "[na shear]"].iter().any(|k| l.contains(k))).map(|l| format!("{l}\n")).collect();
    assert_eq!(check("shear-sample-old", &old).0, 0);
    for text in [include_str!("files/arm-first.check"), include_str!("files/arm-old-words.check"), statics::sample::SHEET] {
        let j = Sheet::read(text.as_bytes()).unwrap().judge(1);
        assert!(j.outs.iter().any(|o| o.id == "slip") && j.verdicts.iter().all(|v| v.what != POINT), "{:?}", j.verdicts);
    }
}

/// What is missing or does not fit is asked for, and nothing passes.
#[test]
fn half_a_choice_is_not_checked() {
    let own = with(&with(&joint(&M12), &WORKED), &[("push", "8 kN"), ("limit cut", "1"), ("limit both", "0.5"), ("limit bear", "1")]);
    // An empty box holds back only what needs it. The hole needs the plate, and the bolt does not: 0.577 · 640 · 84.266 / 8000 = 3.890.
    for (id, says) in [("cut_su", "tensile strength"), ("cut_t", "Thinnest plate"), ("cut_h", "Diameter of the hole"), ("cut_e", "to the edge of the plate")] {
        let j = judge(&own, &[(id, "")]);
        not(&j, HOLE, says);
        assert!(j.outs.iter().all(|o| !matches!(o.id, "bear" | "bear_f" | "clear")), "{id}: {:?}", j.outs);
        is(&j, "cut", 3.889_735_52);
        assert_eq!((&of(&j, CUT).answer, &of(&j, "Safety factor, bolt proof load").answer), (&Answer::Held, &Answer::Held), "{id}");
    }
    assert_eq!(check("shear-half", &with(&own, &[("cut_su", "")])).0, 5);
    // With the shank in the shear plane the thickness says how long it has to be, so the bolt waits for it too.
    let j = judge(&own, &[("cut_t", ""), ("cut_at", "The shank without thread")]);
    for what in [CUT, BOTH, HOLE] { not(&j, what, "Thinnest plate") }
    refused(&judge(&own, &[("cut_h", "12 mm")]), "larger than the bolt");
    refused(&judge(&own, &[("cut_e", "6.5 mm")]), "reaches the edge");
    // The clamped parts say something else: a bolt that is threaded all along has no shank in the shear plane, and two parts of 8 mm have no plate of 10 mm.
    let parts = [("parts", "Work it out from 2 clamped parts"), ("end", "A nut"), ("shank", "0"), ("bolt_e", "205 GPa"), ("g1", "12 mm"), ("m1", "Steel S235"), ("g2", "12 mm"), ("m2", "Steel S235")];
    let own = with(&own, &parts);
    assert!(judge(&own, &[]).refused.is_none(), "{:?}", judge(&own, &[]).refused);
    refused(&judge(&own, &[("cut_at", "The shank without thread")]), "does not reach the shear plane");
    assert!(judge(&own, &[("cut_at", "The shank without thread"), ("shank", "14 mm")]).refused.is_none());
    refused(&judge(&own, &[("g1", "8 mm")]), "fewer than two of the clamped parts");
    // A class that is not in the list has no yield strength here. It is not guessed.
    let j = judge(&own, &[("class", "Other (enter values)"), ("own_proof", "580 MPa")]);
    not(&j, CUT, "yield strength of the bolt is not known");
    not(&j, POINT, "yield strength of the bolt is not known");
    // A limit without the choice names the choice.
    not(&judge(&joint(&M12), &[("limit cut", "1")]), CUT, "Set \"If the joint slips\"");
}

/// Three clamped parts of 3, 10 and 10 mm and one shear plane: the plane can be 13 mm from the head, and a shank of 4 mm passes only the washer. One part of 20 mm that
/// stands for two plates has its plane 10 mm from the head at least.
#[test]
fn a_shank_that_may_not_reach_the_shear_plane_is_no_pass() {
    let own = with(&with(&joint(&M12), &WORKED), &[("push", "8 kN"), ("limit cut", "1"), ("cut_at", "The shank without thread"), ("end", "A nut"), ("bolt_e", "205 GPa")]);
    let washer = [("parts", "Work it out from 3 clamped parts"), ("g1", "3 mm"), ("m1", "Steel S235"), ("g2", "10 mm"), ("m2", "Steel S235"), ("g3", "10 mm"), ("m3", "Steel S235")];
    let washer = with(&own, &washer);
    refused(&judge(&washer, &[("shank", "4 mm")]), "does not reach the shear plane");
    assert!(judge(&washer, &[("shank", "14 mm")]).refused.is_none(), "{:?}", judge(&washer, &[("shank", "14 mm")]).refused);
    let one = with(&own, &[("parts", "Work it out from 1 clamped part"), ("g1", "20 mm"), ("m1", "Steel S235")]);
    refused(&judge(&one, &[("shank", "4 mm")]), "does not reach the shear plane");
    assert!(judge(&one, &[("shank", "12 mm")]).refused.is_none(), "{:?}", judge(&one, &[("shank", "12 mm")]).refused);
}

/// Two plates have one shear plane. With two selected the bolt had twice its area: 40 kN over an M12 read 1.556, and it has 0.778.
#[test]
fn two_shear_planes_through_two_plates_are_refused() {
    let own = with(&with(&joint(&M12), &WORKED), &[("push", "40 kN"), ("limit cut", "1.25"), ("end", "A nut"), ("bolt_e", "205 GPa"), ("shank", "14 mm"), ("g1", "10 mm"), ("m1", "Steel S235"), ("g2", "10 mm"), ("m2", "Steel S235")]);
    let two = with(&own, &[("parts", "Work it out from 2 clamped parts")]);
    refused(&judge(&two, &[("cut_n", "2 shear planes")]), "three plates or more");
    is(&judge(&two, &[]), "cut", 0.777_947_105);
    // With the third plate two planes are right.
    let three = with(&own, &[("parts", "Work it out from 3 clamped parts"), ("g3", "10 mm"), ("m3", "Steel S235")]);
    is(&judge(&three, &[("cut_n", "2 shear planes")]), "cut", 1.555_894_21);
}

/// The plates can be of two metals, and the thinner one is not always the weaker one. So the sheet asks for the lowest tensile strength, and says that it took the holes
/// as round. 6 mm and 200 MPa: 1.2 · 17.5 · 6 · 200 = 25 200 N, so 20 kN have 1.26.
#[test]
fn the_hole_is_judged_with_the_lowest_strength_that_is_asked_for() {
    let own = with(&with(&joint(&M12), &WORKED), &[("push", "20 kN"), ("cut_t", "6 mm"), ("cut_su", "200 MPa"), ("cut_e", "24 mm"), ("limit bear", "2")]);
    let j = judge(&own, &[]);
    is(&j, "bear", 1.26);
    assert_eq!(of(&j, HOLE).answer, Answer::Crossed);
    not(&judge(&own, &[("cut_su", "")]), HOLE, "the lowest of them");
    assert!(j.notes.said.iter().any(|s| s.contains("lowest tensile strength") && s.contains("holes were taken as round")), "{:?}", j.notes.said);
}

/// A joint that may slip and has bolts and holes for it passes as a whole, without a limit for slip. 30 N·m are 12 500 N, and 8 kN slip at 0.176. Shear 3.890, or 3.519 at
/// the root of the thread. The hole has 103 680 / 8000 = 12.96.
#[test]
fn a_joint_that_slips_passes_when_its_bolts_and_its_hole_are_strong_enough() {
    let own = with(&with(&joint(&M12), &WORKED), &[("torque", "30 N·m"), ("push", "8 kN"), ("limit cut", "2"), ("limit both", "1.5"), ("limit bear", "2")]);
    let j = judge(&own, &[]);
    is(&j, "cut", 3.889_735_525);
    is(&j, "bear", 12.96);
    assert!(j.verdicts.iter().all(|v| v.answer == Answer::Held), "{:?}", j.verdicts);
    let (code, text) = check("shear-good", &own);
    assert_eq!(code, 0, "{text}");
    // The report says that it slips.
    assert!(page(&own).contains("The joint can slip"));
    // One limit less leaves it open, and no document closes that.
    for (id, what) in [("limit cut", "Bolt shear"), ("limit both", "Bolt under tension and shear"), ("limit bear", "Bearing and tear-out at the hole")] {
        let less = with(&own, &[(id, ""), ("seen shear", "FEA-112, page 4")]);
        not(&judge(&less, &[]), what, "No limit was set");
        assert_eq!(check("shear-one-less", &less).0, 5, "{id}");
    }
}
