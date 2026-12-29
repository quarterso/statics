//! The drawing as the window makes it, held against the command: the same model, the same callouts and the same title give the
//! same bytes. And what a person can choose on it. The plate is made up, and its numbers are those it was made with.

mod common;
use common::TempDir;
use statics::margins::Say;
use statics::partdrawing::{cli, Model, SCALES};
use statics::titleblock::{self, GAP};

const TITLE: &str = "statics title block 1\npart number = BR-10\ntitle = Plate\nrevision = B\nmaterial = 6061-T6\nscale = 1:1\nprojection = third\nsheet = A3\ngeneral tolerance = ISO 2768-m\ndrafter = Ann Poe, 2026-12-20\nchecker = Bo Lund, 2026-12-21\napprover = Cy Dent, 2026-12-22\nchange = A: first issue, 2026-12-01, Ann Poe\nchange = B: hole 8 to 6 mm, 2026-12-20, Ann Poe\nend of the title block\n";
const CALLS: &str = "statics callouts 1\ndatum = A: on face z 0\ntolerance = T1: kind position, zone 0.2 mm, at MMC, datum A, on holes z 4.5\nend of the callouts\n";

fn swap(text: &str, old: &str, new: &str) -> String {
    assert!(text.contains(old), "{old}");
    text.replace(old, new)
}

/// 60 x 40 x 6 mm, with four holes of 4.5 mm, 8 mm from its sides.
fn plate(wide: f32) -> Vec<u8> {
    use quarter_solid::make::{one, sheet, stl};
    let hole = |x: f32, y: f32| -> Vec<(f32, f32)> { (0..48).map(|k| { let a = k as f32 / 48. * std::f32::consts::TAU; (x + 2.25 * a.cos(), y + 2.25 * a.sin()) }).collect() };
    let holes = [hole(8., 8.), hole(wide - 8., 8.), hole(8., 32.), hole(wide - 8., 32.)];
    stl(&one("plate", sheet(&[(0., 0.), (wide, 0.), (wide, 40.), (0., 40.)], &holes, [0., 0., 3.], [1., 0., 0.], [0., 1., 0.], 6.)), "plate")
}

fn say(checks: &[statics::verdict::Check], name: &str) -> Option<Say> {
    checks.iter().find(|c| c.name == name).map(|c| c.say)
}

#[test]
fn the_window_and_the_command_draw_the_same_bytes() {
    let t = TempDir::new("same-bytes");
    let bytes = plate(60.);
    let at = |n: &str| t.0.join(n).to_string_lossy().into_owned();
    std::fs::write(at("plate.stl"), &bytes).expect("written");
    std::fs::write(at("a.title"), TITLE).expect("written");
    std::fs::write(at("a.callouts"), CALLS).expect("written");
    let model = Model::read("plate.stl", &bytes).expect("a part");
    let title = titleblock::read(TITLE).expect("a title");
    for calls in [None, Some(CALLS)] {
        let made = model.sheet(&title, &model.place(calls).expect("callouts")).expect("a sheet");
        for ending in ["svg", "dxf", "pdf"] {
            let to = at(&format!("{}.{ending}", calls.is_some()));
            let mut args: Vec<String> = vec![at("plate.stl"), "--title".into(), at("a.title"), "--to".into(), to.clone()];
            if calls.is_some() {
                args.extend(["--callouts".to_string(), at("a.callouts")]);
            }
            let (_, err, code) = cli(&args);
            assert_ne!(code, 2, "{err}");
            assert!(std::fs::read(&to).expect("the drawing") == made.bytes(ending).expect("bytes"), "{ending} differs from that of the command");
        }
        assert_eq!(say(&made.checks, "every face has its size"), Some(Say::Pass));
    }
    assert!(model.sheet(&title, &model.place(None).expect("none")).expect("a sheet").bytes("docx").is_err());
}

#[test]
fn what_can_be_chosen_is_named_as_a_callout_names_it() {
    let model = Model::read("plate.stl", &plate(60.)).expect("a part");
    let all = model.features();
    let words: Vec<&str> = all.iter().filter_map(|f| f.words.as_deref()).collect();
    for w in ["face z 0", "face z 6", "face x 0", "face x 60", "face y 40", "holes z 4.5", "hole z 8 8", "hole z 52 32"] {
        assert!(words.contains(&w), "{w}: {words:?}");
    }
    let four = all.iter().find(|f| f.words.as_deref() == Some("holes z 4.5")).expect("the pattern");
    assert_eq!((four.label.as_str(), four.marks.len()), ("4 holes Ø4.5 THRU along z", 4));
    // Every one that has words is taken by the engine under these words. A pattern is no datum, and that is said.
    for w in words {
        let no = model.refuses(&format!("statics callouts 1\ndatum = A: on {w}\nend of the callouts\n"), None);
        assert_eq!(no.is_some(), w.starts_with("holes"), "{w}: {no:?}");
    }
    // The ring stands on the hole: third angle, 1:1 on A3, the top view over the front one. 40 + 8 across; 88 + 6 + 30 + 8 up.
    let title = titleblock::read(TITLE).expect("a title");
    let made = model.sheet(&title, &model.place(None).expect("none")).expect("a sheet");
    let one = all.iter().find(|f| f.words.as_deref() == Some("hole z 8 8")).expect("a hole");
    let (x, y) = made.on(one.look, one.marks[0].0);
    assert!((x - 48.).abs() < 0.05 && (y - 132.).abs() < 0.05, "{x} {y}");
}

#[test]
fn a_tolerance_that_does_not_belong_is_refused_with_the_reason() {
    let model = Model::read("plate.stl", &plate(60.)).expect("a part");
    assert_eq!(model.refuses(CALLS, Some("T1")), None);
    let flat = swap(CALLS, "kind position, zone 0.2 mm, at MMC, datum A, on holes z 4.5", "kind flatness, zone 0.05 mm, on holes z 4.5");
    assert!(model.refuses(&flat, Some("T1")).is_some_and(|w| w.contains("flatness stands on a flat face") && w.contains("not on the drawing")));
    let gone = swap(CALLS, "holes z 4.5", "holes z 9");
    assert!(model.refuses(&gone, Some("T1")).is_some_and(|w| w.contains("the model has no holes z 9")));
}

#[test]
fn a_feature_that_a_changed_dimension_took_away_is_known() {
    let (old, new) = (Model::read("plate.stl", &plate(60.)).expect("a part"), Model::read("plate.stl", &plate(70.)).expect("a part"));
    // Every one that can be chosen is there, whatever a flatness on it would be worth.
    assert!(old.features().iter().filter_map(|f| f.words.as_deref()).all(|w| !old.lacks(w)));
    for w in ["hole z 52 8", "face x 60"] {
        assert!(!old.lacks(w) && new.lacks(w), "{w}");
    }
    for w in ["hole z 8 8", "holes z 4.5", "face z 6"] {
        assert!(!new.lacks(w), "{w}");
    }
    // Words that name nothing are another fault, and the engine says it by itself.
    assert!(!new.lacks("edge z 1"));
}

#[test]
fn the_largest_scale_that_has_room_is_taken() {
    let model = Model::read("plate.stl", &plate(60.)).expect("a part");
    let none = model.place(None).expect("none");
    // A3 has 400 x 229 mm for the views. At 2:1 they need 120 + 80 + 90 = 290 by 12 + 80 + 90 = 182 mm; at 5:1 590 mm.
    assert_eq!(model.fitting((420., 297.), true, &none), Some("2:1"));
    // A4 has 277 x 142 mm: at 1:1 they need 190 x 136 mm, at 2:1 290 mm.
    assert_eq!(model.fitting((297., 210.), true, &none), Some("1:1"));
    assert!(SCALES.iter().all(|s| titleblock::scale_of(s).is_some()));
    assert!(SCALES.windows(2).all(|w| titleblock::scale_of(w[0]) > titleblock::scale_of(w[1])), "the largest first");
}

#[test]
fn what_nobody_entered_is_said_on_the_sheet_and_in_the_checks() {
    let model = Model::read("plate.stl", &plate(60.)).expect("a part");
    let sheet = |text: &str| model.sheet(&titleblock::read(text).expect("a title"), &model.place(None).expect("none")).expect("a sheet");
    let full = sheet(TITLE);
    let on = |m: &statics::partdrawing::Made, w: &str| m.sheet.words.iter().any(|x| x.3.contains(w));
    assert!(!on(&full, GAP) && !on(&full, "DRAFT") && say(&full.checks, "the title block is filled in").is_none());
    let gap = sheet(&swap(TITLE, "part number = BR-10", "part number = NOT ENTERED"));
    assert!(on(&gap, "PART NO. NOT ENTERED"));
    assert_eq!(say(&gap.checks, "the title block is filled in"), Some(Say::NotChecked));
    let draft = sheet(&swap(TITLE, "checker = Bo Lund, 2026-12-21\n", ""));
    assert!(on(&draft, "DRAFT"));
    assert_eq!(say(&draft.checks, "drawn, checked and approved"), Some(Say::NotChecked));
}

#[test]
fn a_part_that_changed_after_its_export_asks_for_a_new_revision() {
    let (old, new) = (Model::read("plate.stl", &plate(60.)).expect("a part"), Model::read("plate.stl", &plate(70.)).expect("a part"));
    let text = swap(TITLE, "end of the title block", &format!("exported = B: plate.stl, {}\nend of the title block", old.source.1));
    let has = |m: &Model, text: &str| {
        let made = m.sheet(&titleblock::read(text).expect("a title"), &m.place(None).expect("none")).expect("a sheet");
        made.checks.iter().find(|c| c.name == "the revision and the part").map(|c| (c.say, c.detail.clone()))
    };
    assert_eq!(has(&old, &text), None);
    assert!(has(&new, &text).is_some_and(|c| c.0 == Say::NotChecked && c.1.contains("since revision B was exported. Enter a new revision")));
    // With the next revision it is another issue.
    assert_eq!(has(&new, &swap(&text, "revision = B", "revision = C")), None);
    assert!(titleblock::read(&swap(&text, &old.source.1, "12ab")).is_err_and(|e| e.contains("SHA-256")));
}
