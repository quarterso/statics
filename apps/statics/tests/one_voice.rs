//! What three critics found when they read the windows of all apps together, on 16 December 2026.

use quarter_report::limits::Answer;
use statics::bom;
use statics::samepart::Measures;
use statics::sheet::{About, Check, Made, Now, Seen, Sheet};
use statics::steps::Steps;

fn check(kind: &'static str, given: &[(&'static str, &str)], limits: &[(&'static str, &str)]) -> Sheet {
    let mut c = Check::new(kind);
    given.iter().for_each(|(k, v)| _ = c.given.insert(k, v.to_string()));
    limits.iter().for_each(|(k, v)| _ = c.limits.insert(k, v.to_string()));
    let made = Made { source: "Certificate 1".into(), ..Made::known(0) };
    Sheet { title: "One voice".into(), made, checks: vec![c], ..Sheet::default() }
}

fn sample() -> Sheet {
    Sheet::read(statics::sample::SHEET.as_bytes()).unwrap()
}

/// One click on the x took a calculation with its inputs, limits and statements, and nothing brought it back.
#[test]
fn voice_8_a_removed_calculation_comes_back_with_all_of_it() {
    let (mut s, mut at, mut steps) = (sample(), Some(1), Steps::default());
    let whole = s.to_text();
    steps.before(&s, at);
    s.checks.remove(0);
    at = None;
    let without = s.to_text();
    assert!(steps.undo(&mut s, &mut at));
    assert_eq!((s.to_text(), at), (whole.clone(), Some(1)), "at its place, and shown");
    assert!(steps.redo(&mut s, &mut at) && s.to_text() == without && at.is_none());
    assert!(steps.undo(&mut s, &mut at) && s.to_text() == whole);
    assert!(!steps.undo(&mut s, &mut at) && s.to_text() == whole, "there is nothing before it");
}

#[test]
fn voice_8_every_change_of_a_sheet_can_be_undone() {
    let (mut s, mut at, mut steps) = (sample(), Some(0), Steps::default());
    let mut seen = vec![s.to_text()];
    // A word typed letter by letter is one step, and the next box is another one.
    for (key, text) in [("0 l", "7"), ("0 l", "70"), ("0 l", "700 mm"), ("0 f", "5"), ("0 f", "55 N")] {
        steps.typed(&s, at, key);
        s.checks[0].given.insert(if key == "0 l" { "l" } else { "f" }, text.into());
        if text.contains(' ') { seen.push(s.to_text()) }
    }
    // A choice, a limit, a statement, the material, the company, a calculation more.
    let changes: [fn(&mut Sheet); 6] = [
        |s| _ = s.checks[0].given.insert("change", "1".into()),
        |s| _ = s.checks[0].limits.insert("yield", "3".into()),
        |s| _ = s.checks[0].waived.insert("web", "the wall carries no local load".into()),
        |s| s.made = Made::known(5),
        |s| s.company = "Mill & Sons".into(),
        |s| s.checks.push(Check::new("bearing")),
    ];
    for f in changes {
        steps.before(&s, at);
        f(&mut s);
        seen.push(s.to_text());
    }
    let last = seen.pop().unwrap();
    for want in seen.iter().rev() {
        assert!(steps.undo(&mut s, &mut at));
        assert_eq!(&s.to_text(), want);
    }
    assert!(!steps.undo(&mut s, &mut at));
    while steps.redo(&mut s, &mut at) {}
    assert_eq!(s.to_text(), last);
    // After a new change there is nothing to redo.
    steps.undo(&mut s, &mut at);
    steps.before(&s, at);
    s.title = "Another".into();
    assert!(!steps.redo(&mut s, &mut at) && s.title == "Another");
    // Back in the same box after an undo is a step of its own.
    let before = s.to_text();
    steps.typed(&s, at, "title");
    s.title = "A".into();
    assert!(steps.undo(&mut s, &mut at) && s.to_text() == before);
    steps.typed(&s, at, "title");
    s.title = "B".into();
    assert!(steps.undo(&mut s, &mut at) && s.to_text() == before);
}

/// "I checked: the dimensions are still correct" is a change too. Taken back, the part is another one again.
#[test]
fn voice_8_an_undo_never_leaves_a_changed_part_as_checked() {
    let (mut s, mut at, mut steps) = (sample(), None, Steps::default());
    s.part = Some(About { file: "arm.step".into(), sha256: "aa".into() });
    let now = Now::Changed(Seen { sha256: "bb".into(), ..Seen::default() });
    steps.before(&s, at);
    s.part.as_mut().unwrap().sha256 = "bb".into();
    let now = now.again(&s);
    assert!(matches!(now, Now::Same(_)) && s.against(&now).is_none());
    steps.undo(&mut s, &mut at);
    let now = now.again(&s);
    assert!(matches!(now, Now::Changed(_)) && s.against(&now).is_some());
    // A new sheet that was changed before its part was read: the steps from then are of the same part.
    let (mut s, mut steps) = (sample(), Steps::default());
    s.part = Some(About { file: "arm.step".into(), sha256: String::new() });
    steps.before(&s, at);
    s.title = "New".into();
    s.part.as_mut().unwrap().sha256 = "bb".into();
    steps.part_read("bb");
    steps.undo(&mut s, &mut at);
    assert!(matches!(now.again(&s), Now::Same(_)) && s.title != "New");
}

const SHAFT: [(&str, &str); 6] = [("d", "14"), ("inner", "0"), ("torque", "2.5"), ("turns", "4000 rpm"), ("l", "160"), ("bend", "6")];

/// 4000 · 60 = 240 000 turns an hour, and each is one full cycle: tension, compression and back. That is two reversals.
#[test]
fn voice_3_a_turn_is_a_full_cycle() {
    let j = check("shaft", &SHAFT, &[]).judge(0);
    let w = &j.notes.missed.iter().find(|m| m.id == "fatigue").unwrap().why;
    assert!(w.contains("goes through 240\u{a0}000 full cycles an hour") && !w.contains("reverses"), "{w}");
}

/// 251.5 MPa in the warning and in the safety factor, and "not valid" for the same stress among the results.
#[test]
fn voice_5_an_elastic_stress_above_yield_is_called_one() {
    let shown = |s: &Sheet, id: &str| { let j = s.judge(0); let o = j.outs.iter().find(|o| o.id == id).unwrap().clone(); j.notes.shown(&o) };
    let hard = check("shaft", &[&SHAFT[..5], &[("bend", "80"), ("at", "1"), ("over", "160")]].concat(), &[("yield", "1.5")]);
    let j = hard.judge(0);
    assert_eq!(j.verdicts[0].answer, Answer::Crossed);
    for id in ["all", "bending", "shear"] {
        let o = j.outs.iter().find(|o| o.id == id).unwrap();
        assert_eq!(shown(&hard, id), format!("{} (elastic)", o.text()));
    }
    for id in ["twist", "slope"] {
        assert_eq!(shown(&hard, id), "not valid");
    }
    let page = quarter_report::page::page(&hard.report(&Now::None, None));
    assert!(page.contains("MPa (elastic)") && page.contains("not valid, see above"));
    assert_eq!(shown(&check("shaft", &SHAFT, &[]), "all"), check("shaft", &SHAFT, &[]).judge(0).outs.iter().find(|o| o.id == "all").unwrap().text());
    // A beam past its yield point is the same. One that is too short is not: there the stress itself is wrong.
    let beam = |l: &str, f: &str| check("beam", &[("how", "0"), ("section", "0"), ("b", "20"), ("h", "10"), ("l", l), ("f", f), ("weight", "1")], &[]);
    assert!(shown(&beam("60", "3 kN"), "stress").ends_with("MPa (elastic)") && shown(&beam("60", "3 kN"), "bend") == "not valid");
    assert_eq!(shown(&beam("40", "3 kN"), "stress"), "not valid");
    // Nor is a plate that bends by more than half of its thickness, above yield or not.
    assert_eq!(shown(&check("plate", &[("d", "1000"), ("t", "3"), ("p", "1"), ("edge", "0")], &[]), "stress"), "not valid");
}

/// The slope stood among the results below a sentence that said when it is listed.
#[test]
fn voice_6_the_sentence_on_the_slope_is_true_in_each_case() {
    let shaft = |at: &str, l: &str, bend: &str| check("shaft", &[&SHAFT[..4], &[("at", at), ("l", l), ("bend", bend)]].concat(), &[("yield", "1")]);
    let s = shaft("1", "80", "6");
    let said = s.checks[0].sum().leaves_out.iter().find(|l| l.starts_with("Deflection.")).unwrap();
    for say in ["Only the slope at the bearings is calculated", "if the position of the radial load is given", "not checked if it can exceed 0.0005 rad or if the stress is above yield"] {
        assert!(said.contains(say), "{said}");
    }
    let open = |s: &Sheet| s.judge(0).notes.missed.iter().any(|m| m.id == "bend");
    let has = |s: &Sheet| s.judge(0).outs.iter().any(|o| o.id == "slope");
    assert!(has(&s) && !open(&s), "small, and only among the results");
    assert!(!has(&shaft("0", "160", "6")) && open(&shaft("0", "160", "6")));
    // Above yield it is open, also where the size of the slope alone would not be, and where nobody said where the load is.
    for at in ["0", "1", "2"] {
        assert!(open(&shaft(at, "15", "80")), "{at}");
    }
}

/// "2 The same at three times the torque safety factor" read like a count.
#[test]
fn voice_2_the_headline_names_the_calculation_and_all_three_counts() {
    let mut s = check("shaft", &SHAFT, &[("yield", "2")]);
    let mut hard = check("shaft", &[&SHAFT[..5], &[("bend", "80")]].concat(), &[("yield", "1.5")]).checks.remove(0);
    hard.name = "The same at three times the torque".into();
    s.checks.push(hard);
    let judged: Vec<_> = (0..2).map(|n| s.judge(n)).collect();
    let r = s.result(&judged, &Now::None);
    let h = s.headline(&r);
    assert!(h.contains("Failed: calculation 2 (The same at three times the torque), safety factor, yield: 0.") && h.ends_with('.') && !h.ends_with(".."), "{h}");
    assert!(r.score().contains("1 passed, 1 failed"), "{}", r.score());
    // The table and the list keep the label, and the counts are those of the report.
    assert_eq!(r.verdicts.iter().find(|v| v.answer == Answer::Crossed).unwrap().place[0], "2 The same at three times the torque");
    assert_eq!(r.score(), s.report(&Now::None, None).score());
}

const OLD: &str = "Part Number,Quantity,Material\nA-1,2,6061\nA-2,1,S235\nA-3,4,S235\n";
const NEW: &str = "Part Number,Quantity,Material\nA-1,3,7075\nA-2,1,S235\nA-4,4,S235\n";

/// "{} changed" counted cells. A list without a part number column, and one from Excel, are sent to the app that reads them.
#[test]
fn voice_0_and_7_the_boms_say_what_was_counted_and_where_else_to_go() {
    let two = |a: &str, b: &str| bom::compare("old.csv", a, "new.csv", b, bom::Options { sum_duplicates: true });
    assert_eq!(two(OLD, NEW).headline(), "2 cells changed, 1 part added, 1 part removed");
    assert_eq!(two(OLD, OLD).headline(), "0 cells changed, 0 parts added, 0 parts removed");
    assert_eq!(two(OLD, &OLD.replace("A-1,2", "A-1,3")).headline(), "1 cell changed, 0 parts added, 0 parts removed");
    let r = two("Quantity,Designator\n2,C1\n", NEW);
    let e = r.report.error.unwrap();
    assert!(e.kind == "no_key" && e.message.contains("Compare two lists in Entropy"), "{}", e.message);
    for (name, reads) in [("a.csv", true), ("a.TSV", true), ("a.txt", true), ("a.xlsx", false), ("a.XLSM", false), ("a.xls", false)] {
        assert_eq!(bom::not_text(name).is_none(), reads, "{name}");
    }
    let e = bom::not_text("parts.xlsx").unwrap();
    assert!(e.contains("parts.xlsx") && e.contains(bom::ELSEWHERE), "{e}");
}

/// A part that changed was called "File not read", and the sentence was cut at the colon of its SHA-256.
#[test]
fn a_part_that_changed_is_not_called_a_file_that_was_not_read() {
    let mut s = sample();
    s.part = Some(About { file: "arm.step".into(), sha256: "aa".into() });
    let now = Now::Changed(Seen { sha256: "bb".into(), ..Seen::default() });
    let r = s.report(&now, None);
    let said: Vec<String> = r.not_checked().iter().map(|o| o.line()).collect();
    let want = "Not read or compared: arm.step has changed since the dimensions were taken (SHA-256 then aa). The dimensions have not been confirmed for the new file.";
    assert!(said.iter().any(|l| l == want), "{said:?}");
    // A reason with a colon in it is no file either.
    let gone = s.report(&Now::Not("Could not read arm.step. It says: no.".into()), None).not_checked();
    assert!(gone.iter().any(|o| o.line() == "Not read or compared: Could not read arm.step. It says: no.") && gone.iter().all(|o| o.kind != "File not read"), "{gone:?}");
}

/// With the sizes kept, the sentence has colons of its own after "Compared" and "What moved". It was cut there, and the line of
/// the result ended in the middle of the thought.
#[test]
fn a_changed_part_with_kept_sizes_is_said_to_the_end() {
    let mut s = sample();
    s.part = Some(About { file: "arm.step".into(), sha256: "aa".into() });
    let old = Measures { of: "aa".into(), data: Some("one".into()), sides: Some([40., 24., 30.]), volume: Some(28800.), area: Some(5760.), faces: Some(6), bodies: Some(1), rounds: Some(vec![]) };
    s.measures = Some(old.clone());
    for (high, end) in [(30., "A person has to look at the part."), (32., "What moved: Outer size along z from 30 mm to 32 mm")] {
        let new = Measures { of: "bb".into(), data: Some("two".into()), sides: Some([40., 24., high]), ..old.clone() };
        let now = Now::Changed(Seen { sha256: "bb".into(), measures: Some(new), ..Seen::default() });
        let said = s.against(&now).unwrap();
        let r = s.result(&[], &now);
        assert_eq!(r.not_checked().iter().map(|o| o.line()).collect::<Vec<_>>(), [format!("Not read or compared: {said}")]);
        assert_eq!(r.result(), format!("1 Not checked: {said}"));
        assert!(r.result().contains(end), "{}", r.result());
    }
}
