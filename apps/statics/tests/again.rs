//! Job 48: a sheet is run again after a change of maker, material or architecture. What was changed, and which verdicts with it.
//!
//! samples/stack.check, by hand: 30 +0.2/0, less two bearings of 10 +0/-0.12 and a spacer of 9.5 ±0.05.
//!   Smallest 30 − 10 − 9.55 − 10 = 0.45 mm, largest 30.2 − 9.88 − 9.45 − 9.88 = 0.99 mm against at most 0.9: FAIL.
//!   Bearings of another maker with 10 +0/-0.05: largest 30.2 − 9.95 − 9.45 − 9.95 = 0.85 mm: PASS.

mod on_paper;

use on_paper::*;
use statics::sample::{CASES, STACK};

fn again(room: &str, old: &str, new: &str, more: &[&str]) -> (i32, String) {
    let d = Room::new(room);
    let (a, b) = (d.write("old.check", old), d.write("new.check", new));
    statics(&[&["again", &a, &b], more].concat())
}

#[test]
fn a_bearing_of_another_maker() {
    let new = STACK.replace("Bearing A, width | 10 | 0 | 0.12", "Bearing A, width, other maker | 10 | 0 | 0.05").replace("Bearing B, width | 10 | 0 | 0.12", "Bearing B, width | 10 | 0 | 0.05");
    let (code, text) = again("again-maker", STACK, &new, &[]);
    assert_eq!(code, 0, "{text}");
    assert!(text.starts_with("3 changes between the two runs. 1 verdict changed with it."), "{text}");
    assert!(line(&text, "is now").contains("\"Bearing A, width\" is now \"Bearing A, width, other maker\""), "{text}");
    assert!(line(&text, "size \"Bearing B, width\", minus").contains("from \"0.12\" to \"0.05\""), "{text}");
    let turned = line(&text, "largest gap, worst case");
    assert!(turned.starts_with("[verdict changed]") && turned.contains("before: FAIL, 0.99 mm") && turned.contains("now: PASS, 0.85 mm"), "{turned}");
    let same = line(&text, "smallest gap, worst case");
    assert!(same.starts_with("[same verdict]") && same.contains("0.45 mm"), "{same}");
    // The other way round it is a PASS that became a FAIL, and the new run decides the exit code.
    let (code, text) = again("again-back", &new, STACK, &[]);
    assert!(code == 3 && line(&text, "largest gap").contains("now: FAIL"), "{code}: {text}");
}

/// The beam of samples/cases.check has 33.33 MPa at most. Steel of 355 MPa: 10.65. Aluminum of 276 MPa and 68.9 GPa: 8.28, and it bends
/// 210 / 68.9 times as far, 1.846 mm. The stiffness goes from 506.25 to 166.1 N/mm, under the 400 that are asked for.
#[test]
fn another_material() {
    let old = with(CASES, &[("limit bend", "1 mm")]);
    let new = with(&old, &[("material", "Aluminum 6061-T6 (example)"), ("source", "Typed for this test"), ("E", "68.9 GPa"), ("yield", "276 MPa"), ("density", "2.7 g/cm³"), ("poisson", "0.33")]);
    let (code, text) = again("again-material", &old, &new, &[]);
    assert_eq!(code, 3, "{text}");
    assert!(text.starts_with("6 changes between the two runs. 2 verdicts changed with it."), "{text}");
    assert!(line(&text, "[changed] Yield strength").contains("from \"355 MPa\" to \"276 MPa\""), "{text}");
    let bend = line(&text, "Largest deflection of all cases");
    assert!(bend.starts_with("[verdict changed]") && bend.contains("before: PASS, 0.6057 mm") && bend.contains("now: FAIL, 1.846 mm"), "{bend}");
    assert!(line(&text, "Stiffness at load 1").contains("now: FAIL, 166.1"), "{text}");
    let yields = line(&text, "Safety factor, yield");
    assert!(yields.starts_with("[same verdict]") && yields.contains("10.65") && yields.contains("8.28"), "{yields}");
    let j: serde_json::Value = serde_json::from_str(&again("again-json", &old, &new, &["--json"]).1).unwrap();
    assert_eq!((j["exit_code"].as_i64(), j["verdicts"].as_array().unwrap().iter().filter(|v| v["changed"] == true).count()), (Some(3), 2));
}

/// One bearing and no spacer: another chain. 30 − 10 = 20 and up to 30.2 − 9.88 = 20.32 mm.
#[test]
fn another_architecture() {
    let new: String = STACK.lines().filter(|l| !l.contains("[size 3]") && !l.contains("[size 4]")).map(|l| format!("{l}\n")).collect();
    let (code, text) = again("again-chain", STACK, &new, &[]);
    assert_eq!(code, 3, "{text}");
    assert!(text.contains("the size \"Spacer, length\" is no longer in the chain") && text.contains("the size \"Bearing B, width\" is no longer in the chain"), "{text}");
    assert!(line(&text, "largest gap").contains("20.32 mm"), "{text}");
    let longer = STACK.replace("\nend of", "Size 5: name | nominal | plus | minus | direction, +1 or -1 [size 5] = Shim | 0.1 | 0 | 0 | -1\n\nend of");
    let (_, text) = again("again-shim", STACK, &longer, &[]);
    // 0.99 − 0.1 = 0.89, and 0.45 − 0.1 = 0.35.
    assert!(text.contains("new in the chain is the size \"Shim\"") && line(&text, "largest gap").contains("now: PASS, 0.89 mm"), "{text}");
}

#[test]
fn a_limit_that_was_moved_or_taken_away_is_told() {
    // The FAIL goes away because the limit was moved, and not because the part is better.
    let (code, text) = again("again-looser", STACK, &with(STACK, &[("limit most", "1.2 mm")]), &[]);
    assert!(code == 0 && line(&text, "largest gap, worst case").ends_with("The limit asks for less than before."), "{code}: {text}");
    assert!(line(&text, "[changed]").contains("limit: largest gap allowed: from \"0.9 mm\" to \"1.2 mm\""), "{text}");
    // Taken away: what is left holds, and that is still not a pass.
    let (code, text) = again("again-gone", STACK, &with(STACK, &[("limit most", "")]), &[]);
    assert!(code == 5 && line(&text, "largest gap, worst case").starts_with("[gone]") && text.contains("not in this run"), "{code}: {text}");
    // The whole calculation taken out of a sheet with two.
    let two = CASES.replace("\nend of the sheet", &format!("\n{}", &STACK[STACK.find("[Tolerance").unwrap()..]));
    let (code, text) = again("again-out", &two, CASES, &[]);
    assert!(code == 3 && text.contains("The calculation \"2 End play\" is no longer in the sheet") && line(&text, "2 End play, End play, largest").starts_with("[gone]"), "{code}: {text}");
    // The first one taken out: the other one is found under its new number.
    let only = with(STACK, &[]);
    let (_, text) = again("again-first", &two, &only, &[]);
    assert!(line(&text, "1 End play, End play, largest").starts_with("[same verdict]"), "{text}");
    assert!(line(&text, "Shelf beam, welded left, resting right, Largest deflection").starts_with("[gone]"), "{text}");
}

#[test]
fn the_same_sheet_and_a_bad_one() {
    let (code, text) = again("again-same", STACK, STACK, &[]);
    assert!(code == 3 && text.starts_with("Nothing was changed") && !text.contains("[changed]"), "{code}: {text}");
    for (n, bad) in ["", "PK\u{3}\u{4}", &STACK[..STACK.len() / 2]].iter().enumerate() {
        for (a, b) in [(*bad, STACK), (STACK, *bad)] {
            let (code, text) = again(&format!("again-bad-{n}"), a, b, &[]);
            assert!(code == 2 && text.starts_with("refused: ") && !text.contains("PASS"), "{n}, {code}: {text}");
        }
    }
    // A size that cannot be read any more: from FAIL to Not checked, and never quietly the same.
    let (code, text) = again("again-nan", STACK, &STACK.replace("| 9.5 |", "| NaN |"), &[]);
    assert!(code == 5 && text.contains("Not checked"), "{code}: {text}");
    // Two sizes of one name stay two.
    let twins = STACK.replace("Bearing A, width", "Bearing").replace("Bearing B, width", "Bearing");
    let (_, text) = again("again-twins", &twins, &twins.replacen("Bearing | 10 | 0 | 0.12", "Bearing | 10 | 0 | 0.05", 1), &[]);
    assert_eq!(text.matches("[changed]").count(), 1, "{text}");
    assert_eq!(statics(&["again", "one.check"]).0, 2);
}
