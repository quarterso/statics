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

fn with(lines: &str) -> String {
    format!("statics callouts 1\n{lines}\nend of the callouts\n")
}

#[test]
fn a_placed_size_takes_the_place_of_the_automatic_one() {
    let model = Model::read("plate.stl", &plate(60.)).expect("a part");
    let title = titleblock::read(TITLE).expect("a title");
    let sheet = |lines: &str| model.sheet(&title, &model.place(Some(&with(lines))).expect("callouts")).expect("a sheet");
    let told = |m: &statics::partdrawing::Made, w: &str| m.told.iter().any(|l| l == w);
    let has = |m: &statics::partdrawing::Made, w: &str| m.sheet.words.iter().any(|x| x.3 == w);
    let one = "size = S1: from hole z 8 8, to hole z 52 8, along x, above 8 mm, tolerance ±0.1";
    let m = sheet(one);
    // 52 - 8 = 44. The place of the first hole stays, that of the second one is given by the size.
    assert!(has(&m, "44 ±0.1") && told(&m, "[size] S1: top view, x 44 ±0.1 from hole z 8 8 to hole z 52 8"), "{:?}", m.told);
    assert!(told(&m, "[size] top view, x 8") && !told(&m, "[size] top view, x 52"), "{:?}", m.told);
    assert!(told(&m, "[size] front view, x 60"), "the overall width stays");
    // The way back closes a chain: for reference.
    let m = sheet(&format!("{one}\nsize = S2: from hole z 52 8, to hole z 8 8, along x, above 16 mm"));
    assert!(has(&m, "(44)"));
    // The overall width is kept as long as another place can go.
    let m = sheet("size = S1: from hole z 52 8, to face x 60, along x, above 8 mm");
    assert!(has(&m, "8") && told(&m, "[size] front view, x 60") && !told(&m, "[size] top view, x 52"), "{:?}", m.told);
    // The line stands 8 mm over the top view, which ends 40 mm over its lower edge.
    let top = m.on(2, [52., 40., 0.]);
    assert!(m.sheet.lines.iter().any(|l| (l.0[1] - top.1 - 8.).abs() < 0.01 && (l.0[3] - top.1 - 8.).abs() < 0.01));
    assert_eq!(m.line_at(2, &[0, 1], (top.0, top.1 + 12.)).map(|l| (l.0, l.1, (l.2 * 100.).round())), Some((0, "above", 1200.)));
    assert_eq!(m.line_at(2, &[0, 1], (top.0 + 30., top.1 - 20.)).map(|l| (l.0, l.1)), Some((1, "right")));
}

#[test]
fn a_width_has_its_tolerance_and_a_fine_one_is_not_checked() {
    let model = Model::read("plate.stl", &plate(60.)).expect("a part");
    let title = titleblock::read(TITLE).expect("a title");
    let m = model.sheet(&title, &model.place(Some(&with("size = S1: of holes z 4.5, tolerance +0.1/0"))).expect("callouts")).expect("a sheet");
    assert_eq!(m.sheet.words.iter().filter(|w| w.3 == "Ø4.5 +0.1/0 THRU").count(), 4);
    let fine = model.place(Some(&with("size = S1: of holes z 4.5, tolerance +0.012/0"))).expect("callouts");
    assert_eq!(say(&fine.checks, "S1, nominal size"), Some(Say::NotChecked));
    let dxf = String::from_utf8(model.sheet(&title, &model.place(Some(&with("size = S1: of holes z 4.5, tolerance ±0.1"))).expect("callouts")).expect("a sheet").bytes("dxf").expect("bytes")).expect("text");
    assert!(dxf.contains("%%c4.5 %%p0.1 THRU"));
}

#[test]
fn a_size_that_means_nothing_is_refused_with_the_reason() {
    let model = Model::read("plate.stl", &plate(60.)).expect("a part");
    for (line, why) in [
        ("size = S1: from face x 0, to face y 0, along x, above 8 mm", "square to each other"),
        ("size = S1: from holes z 4.5, to face x 0, along x, above 8 mm", "A size goes to one of them"),
        ("size = S1: from hole z 8 8, to hole z 52 8, along y, right 8 mm", "no distance along y"),
        ("size = S1: from hole z 8 8, to hole z 52 8, along x, right 8 mm", "cannot stand right"),
        ("size = S1: from hole z 8 8, to hole z 52 8, along x", "one of above, below, left or right"),
        ("size = S1: from hole z 8 8, to hole z 52 8, along x, above 8 mm, tolerance H7", "is not a tolerance"),
        ("size = S1: of face x 0, tolerance 0.1", "has no width"),
        ("size = S1: from hole z 9 9, to face x 0, along x, above 8 mm", "the model has no hole z 9 9"),
        // The position makes the place basic, and a basic size has no tolerance.
        ("datum = A: on face z 0\ndatum = B: on face x 0\ndatum = C: on face y 0\ntolerance = T1: kind position, zone 0.2 mm, datum A+B+C, on holes z 4.5\nsize = S1: from face x 0, to hole z 8 8, along x, above 8 mm, tolerance 0.1", "makes basic along x"),
    ] {
        let no = model.refuses(&with(line), None);
        assert!(no.as_ref().is_some_and(|w| w.contains(why)), "{line}: {no:?}");
    }
    use statics::callouts::limits;
    assert_eq!((limits("±0.1"), limits("0.1 mm"), limits("+/-0.1")), (Ok((0.1, -0.1)), Ok((0.1, -0.1)), Ok((0.1, -0.1))));
    assert_eq!((limits("+0.1/-0.05"), limits("-0.02/-0.05"), limits("0/-0.1")), (Ok((0.1, -0.05)), Ok((-0.02, -0.05)), Ok((0., -0.1))));
    for no in ["", "0", "-0.1", "0.1/0.2", "+0.1/+0.1", "0.1 in", "1e-3", "h6"] {
        assert!(limits(no).is_err(), "{no}");
    }
    // Far off the sheet: no drawing, and the reason.
    let title = titleblock::read(TITLE).expect("a title");
    let far = model.place(Some(&with("size = S1: from hole z 8 8, to hole z 52 8, along x, above 500 mm"))).expect("callouts");
    assert!(model.sheet(&title, &far).is_err_and(|e| e.contains("runs off the sheet")));
}

/// Cut along x 8 through two holes of 4.5 mm: the section of the plate is 40 x 6 mm less two strips of 4.5 mm.
#[test]
fn a_section_stands_in_place_of_the_right_view() {
    let model = Model::read("plate.stl", &plate(60.)).expect("a part");
    let title = titleblock::read(TITLE).expect("a title");
    let sheet = |lines: Option<&str>| model.sheet(&title, &model.place(lines.map(with).as_deref()).expect("callouts")).expect("a sheet");
    let m = sheet(Some("section = A: through hole z 8 8"));
    assert!(m.sheet.words.iter().any(|w| w.3 == "SECTION A-A") && m.told.iter().any(|l| l.contains("in place of the right view")));
    // The right view begins 60 + 30 mm right of the front one, at 40 + 60 + 30 = 130, and ends at 170.
    let (low, high) = (m.on(0, [0., 0., 0.]), m.on(0, [0., 40., 6.]));
    let inside = |l: &[f64; 4]| [(l[0], l[1]), (l[2], l[3])].iter().all(|p| p.0 > low.0 - 0.01 && p.0 < high.0 + 0.01 && p.1 > low.1 - 0.01 && p.1 < high.1 + 0.01);
    let thin: Vec<&[f64; 4]> = m.sheet.lines.iter().filter(|l| l.1 == statics::partdrawing::Ink::Size && inside(&l.0)).map(|l| &l.0).collect();
    assert!(thin.len() > 5, "it is hatched: {}", thin.len());
    // None of the hatching goes through a hole: from 5.75 to 10.25 mm and from 29.75 to 34.25 mm.
    for l in &thin {
        let y = (l[0] + l[2]) / 2. - low.0;
        assert!(!(5.8..10.2).contains(&y) && !(29.8..34.2).contains(&y), "{l:?}");
    }
    assert!(!m.sheet.lines.iter().any(|l| l.1 == statics::partdrawing::Ink::Hidden && inside(&l.0)), "no hidden lines in a section");
    assert!(sheet(None).sheet.lines.iter().any(|l| l.1 == statics::partdrawing::Ink::Hidden && inside(&l.0)), "and there are some without it");
    for (line, why) in [("section = A: through holes z 4.5", "one hole or one round"), ("section = A: through face x 0", "one hole or one round"), ("section = A: through hole z 8 8\nsection = B: through hole z 52 8", "one already")] {
        assert!(model.refuses(&with(line), None).is_some_and(|w| w.contains(why)), "{line}");
    }
}

/// The outline of the plate for a laser: four lines and four circles of 2.25 mm. A step in it, or a hole that does not go through, is no flat part.
#[test]
fn a_flat_part_has_a_cut_file_at_full_size() {
    use statics::cutfile::Cut;
    let model = Model::read("plate.stl", &plate(60.)).expect("a part");
    let o = model.outline().expect("an outline");
    assert_eq!((o.axis, o.cuts.len()), (2, 8), "{:?}", o.cuts);
    assert!((o.thick - 6.).abs() < 1e-3 && (o.size[0] - 60.).abs() < 1e-3 && (o.size[1] - 40.).abs() < 1e-3);
    let long: f64 = o.cuts.iter().map(|c| if let Cut::Line(a, b) = c { (a[0] - b[0]).hypot(a[1] - b[1]) } else { 0. }).sum();
    assert!((long - 200.).abs() < 1e-3, "{long}");
    let round: Vec<_> = o.cuts.iter().filter_map(|c| if let Cut::Circle(m, r) = c { Some((*m, *r)) } else { None }).collect();
    assert!(round.len() == 4 && round.iter().all(|c| (c.1 - 2.25).abs() < 0.01) && round.iter().any(|c| (c.0[0] - 8.).abs() < 0.01 && (c.0[1] - 32.).abs() < 0.01), "{round:?}");
    let dxf = o.dxf();
    assert_eq!((dxf.matches("\nLINE\n").count(), dxf.matches("\nCIRCLE\n").count()), (4, 4));
    assert!(o.about().starts_with("1:1 in mm, 60 x 40 mm, 6 thick, 4 circles"));
}

/// A shaft with a shoulder, about x: no way through it has one outline.
#[test]
fn a_part_that_is_not_flat_has_no_cut_file() {
    use quarter_solid::make::{one, stl, turn};
    let shaft = stl(&one("part", turn(&[(0., 0.), (0., 10.), (30., 10.), (30., 15.), (50., 15.), (50., 0.)], 72)), "part");
    let model = Model::read("shaft.stl", &shaft).expect("a part");
    assert!(model.outline().is_err_and(|e| e.contains("outline is not the same")), "{:?}", model.outline().err());
}
