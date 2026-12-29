//! The bracket that comes with Statics: its STEP file is the part that its sheet speaks of, and the sheet says nothing that nobody
//! asked for. The numbers are by hand: M = 1500 N · 65 mm = 97.5 N·m, W = 60 · 8² / 6 = 640 mm³, σ = 152.34 MPa.

use quarter_report::Answer;
use quarter_solid::Shape;
use quarter_solid::measure::Whole;
use statics::sample::{WALL_BRACKET, WALL_BRACKET_SHEET};
use statics::sheet::{Made, Now, Sheet, look};

fn answer(s: &Sheet, what: &str) -> (Option<f64>, Answer) {
    let v = s.judge(0).verdicts.into_iter().find(|v| v.what == what).unwrap_or_else(|| panic!("no verdict {what}"));
    (v.value, v.answer)
}

/// 60 mm wide, a wall plate of 100 mm and an arm of 88 mm from the wall, both 8 mm thick, with five holes of 9 mm.
#[test]
fn the_part_is_closed_and_has_the_sizes_of_the_sheet() {
    let m = quarter_solid::read("wall-bracket.step", WALL_BRACKET).unwrap();
    assert_eq!((m.missing, m.bodies.len()), (0, 1));
    let shape = Shape::new(m);
    assert_eq!(shape.loose, 0, "the surface has gaps");
    let want = 60. * (88. * 8. + 92. * 8.) - 5. * std::f64::consts::PI * 4.5 * 4.5 * 8.;
    let volume = Whole::of(&shape).volume.unwrap();
    assert!((volume - want).abs() < want * 1e-3, "{volume} against {want}");
    let mut sides = shape.sides();
    sides.sort_by(f32::total_cmp);
    assert!(sides.iter().zip([60_f32, 88., 100.]).all(|(a, b)| (a - b).abs() < 1e-2), "{sides:?}");
    let seen = look("wall-bracket.step", WALL_BRACKET).unwrap();
    assert!(!seen.partial && seen.notes.is_empty(), "{:?}", seen.notes);
    let holes = seen.facts.iter().find(|f| f.0 == "Round holes").expect("the holes are found");
    assert_eq!(holes.1, "5 × 9 mm, 8 mm deep");
}

/// Without a load or a material nothing passes. S235 fails, S355 holds, and the sheet as a whole still does not pass.
#[test]
fn the_sheet_goes_from_not_checked_to_fail_to_pass() {
    let mut s = Sheet::read(WALL_BRACKET_SHEET.as_bytes()).unwrap();
    let open = |s: &Sheet| s.judge(0).verdicts.iter().all(|v| matches!(v.answer, Answer::NotChecked(_)));
    assert!(open(&s), "nothing was entered yet");
    s.checks[0].given.insert("f", "1500 N".into());
    assert!(open(&s), "there is no material yet");
    s.made = Made::known(0);
    let (n, a) = answer(&s, "Safety factor, yield");
    assert!(a == Answer::Crossed && (n.unwrap() - 235. / 152.34375).abs() < 1e-3, "{n:?} {a:?}");
    s.made = Made::known(7);
    assert_eq!(s.made.name, "Steel S355, up to 16 mm thick");
    let (n, a) = answer(&s, "Safety factor, yield");
    assert!(a == Answer::Held && (n.unwrap() - 355. / 152.34375).abs() < 1e-3, "{n:?} {a:?}");
    // F·L³ / (3·E·I) = 1500 · 65³ / (3 · 210000 · 2560) = 0.2554 mm.
    let (mm, a) = answer(&s, "Deflection");
    assert!(a == Answer::Held && (mm.unwrap() - 0.2554).abs() < 1e-3, "{mm:?} {a:?}");
    let r = s.report(&Now::None, None);
    assert_eq!(r.exit_code(), 5, "the screws in the wall were not checked: {}", r.headline());
    let page = quarter_report::page::page(&r);
    for want in ["σ = M·c / I", "δ = F·L³ / (3·E·I)", "Source of the method:", "EN 10025-2", "Supports and attachment"] {
        assert!(page.contains(want), "{want} is not on the page");
    }
}
