//! A sheet is tied to its part by the SHA-256 of the file. A STEP file that is exported again has another time stamp in its
//! header, so its hash is another one though nothing moved. When something moved, the sheet says what.
//!
//! The part is a block of 40 x 24 x 30 mm, by hand: volume 28 800 mm³, surface 2·(40·24 + 40·30 + 24·30) = 5760 mm², 6 faces.
//! With 32 mm of height: 30 720 mm³ and 2·(40·24 + 40·32 + 24·32) = 6016 mm².
//! The sheet is samples/stack.check, whose first size is the 30 mm of the housing. Its gap is 0.45 to 0.99 mm: PASS below 1.2 mm
//! and FAIL below 0.9 mm.

mod on_paper;

use on_paper::*;
use quarter_solid::make;
use quarter_solid::step::boxes::{boxes, Group, Piece, Put};
use statics::sample::STACK;
use statics::samepart::{compare, without_header, Measures};
use statics::sheet::{look, Now, Seen, Sheet};

fn block(high: f64) -> String {
    let pieces = [Piece { name: "HOUSING", size: [40., 24., high], density: None }];
    boxes(&pieces, &[Group { name: "TOP", puts: vec![Put { piece: 0, at: [0.; 3], z: [0., 0., 1.], x: [1., 0., 0.] }] }])
}

/// The same block, written by the same program two days later.
fn exported_again(step: &str) -> String {
    let t = step.replace("2026-12-22T00:00:00", "2026-12-24T09:30:00");
    assert_ne!(t, step);
    t
}

/// The sheet of the block of 30 mm, with this largest gap allowed, as a version without the sizes wrote it.
fn sheet(most: &str) -> String {
    let tied = format!("\npart = housing.step\npart sha256 = {}\ncompany =", quarter_report::sha256(block(30.).as_bytes()));
    with(&STACK.replacen("\ncompany =", &tied, 1), &[("limit most", most)])
}

/// A folder with the block and its sheet, which has the sizes in it.
fn kept(room: &str, most: &str) -> (Room, String) {
    let d = Room::new(room);
    d.write("housing.step", block(30.));
    let f = d.write("housing.step.check", sheet(most));
    let (code, text) = statics(&["check", &f, "--keep-sizes"]);
    assert_eq!(code, if most == "1.2 mm" { 0 } else { 3 }, "{text}");
    (d, f)
}

fn json(f: &str) -> (i32, serde_json::Value) {
    let (code, text) = statics(&["check", f, "--json"]);
    (code, serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}")))
}

#[test]
fn the_sizes_of_the_part_go_into_the_sheet() {
    let (d, f) = kept("same-kept", "1.2 mm");
    let text = std::fs::read_to_string(&f).unwrap();
    assert!(line(&text, "[part sides]").ends_with("= 40 | 24 | 30"), "{text}");
    assert!(line(&text, "[part volume]").ends_with("= 28800") && line(&text, "[part area]").ends_with("= 5760"), "{text}");
    assert!(line(&text, "[part faces]").ends_with("= 6") && line(&text, "[part bodies]").ends_with("= 1") && line(&text, "[part rounds]").ends_with("= yes"), "{text}");
    assert_eq!(Sheet::read(text.as_bytes()).unwrap().to_text(), text);
    // Once more changes nothing, and it is said that they are there.
    let (code, said) = statics(&["check", &f, "--keep-sizes"]);
    assert!(code == 0 && said.contains("[part] The sizes of housing.step are in the sheet."), "{code}: {said}");
    assert_eq!(std::fs::read_to_string(&f).unwrap(), text);
    // Not from a part that is another one by now. The sheet stays as it was.
    d.write("housing.step", block(32.));
    let (code, said) = statics(&["check", &f, "--keep-sizes"]);
    assert!(code == 2 && said.contains("its sizes were not kept"), "{code}: {said}");
    assert_eq!(std::fs::read_to_string(&f).unwrap(), text);
}

#[test]
fn a_part_that_was_only_exported_again_keeps_its_verdicts() {
    let (d, f) = kept("same-again", "1.2 mm");
    d.write("housing.step", exported_again(&block(30.)));
    let page = d.0.join("page.html").to_string_lossy().into_owned();
    let (code, text) = statics(&["check", &f, "--to", &page]);
    assert_eq!(code, 0, "{text}");
    assert!(line(&text, "[part]").contains("The same part, exported again.") && !text.contains("[not read]"), "{text}");
    assert!(line(&text, "largest gap, worst case").starts_with("[pass]"), "{text}");
    assert!(std::fs::read_to_string(&page).unwrap().contains("The same part, exported again."));
    let (code, j) = json(&f);
    assert_eq!((code, j["exit_code"].as_i64(), j["part"]["state"].as_str()), (0, Some(0), Some("exported again")), "{j}");
    // Line ends of Windows and a comment are no other part either.
    d.write("housing.step", exported_again(&block(30.)).replace("DATA;\n", "DATA;\n/* written by hand; ENDSEC; */\n").replace('\n', "\r\n"));
    assert_eq!(statics(&["check", &f]).0, 0);
    // A limit that was crossed stays crossed.
    let (d, f) = kept("same-fail", "0.9 mm");
    d.write("housing.step", exported_again(&block(30.)));
    let (code, text) = statics(&["check", &f]);
    assert!(code == 3 && line(&text, "largest gap, worst case").starts_with("[fail]"), "{code}: {text}");
}

#[test]
fn a_size_that_moved_is_named_and_the_sheet_is_open() {
    let (d, f) = kept("same-moved", "1.2 mm");
    d.write("housing.step", block(32.));
    let page = d.0.join("page.html").to_string_lossy().into_owned();
    let (code, text) = statics(&["check", &f, "--to", &page]);
    assert_eq!(code, 5, "{text}");
    let said = line(&text, "[not read]");
    assert!(said.contains("housing.step has changed since the dimensions were taken"), "{said}");
    let housing = STACK.lines().find(|l| l.contains("[size 1]")).unwrap().rsplit_once(" = ").unwrap().1.split('|').next().unwrap().trim().to_string();
    assert!(said.contains(&format!("Outer size along z from 30 mm to 32 mm (the old value is an input of calculation 1 End play, size \"{housing}\")")), "{said}");
    assert!(said.contains("Volume from 28800 mm³ to 30720 mm³") && said.contains("Surface area from 5760 mm² to 6016 mm²"), "{said}");
    assert!(!said.contains("along x") && !said.contains("along y") && !said.contains("Number of"), "{said}");
    assert!(std::fs::read_to_string(&page).unwrap().contains("What moved in the part"));
    let (code, j) = json(&f);
    assert_eq!((code, j["part"]["state"].as_str(), j["part"]["moved"].as_array().map(Vec::len)), (5, Some("changed"), Some(3)), "{j}");
    let first = &j["part"]["moved"][0];
    assert_eq!((first["before"].as_str(), first["after"].as_str(), first["entered_in"].as_array().map(Vec::len)), (Some("30 mm"), Some("32 mm"), Some(1)), "{j}");
}

/// The headline said Not checked, and under it each calculation still said PASS. A FAIL is not hidden by a part that changed.
#[test]
fn no_calculation_passes_on_a_part_that_changed_or_is_gone() {
    let words = |j: &serde_json::Value| j["limits"].as_array().unwrap().iter().map(|l| l["verdict"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let (d, f) = kept("same-cards", "1.2 mm");
    assert!(words(&json(&f).1).iter().all(|w| w == "PASS"), "the part of the sheet is there");
    let page = d.0.join("page.html").to_string_lossy().into_owned();
    d.write("housing.step", block(32.));
    let (code, text) = statics(&["check", &f, "--to", &page]);
    assert!(code == 5 && !text.contains("[pass]") && !text.contains("PASS"), "{code}: {text}");
    let gap = line(&text, "largest gap, worst case");
    assert!(gap.starts_with("[not checked]") && gap.contains("0.99") && gap.ends_with("housing.step has changed since the dimensions were taken."), "{gap}");
    assert!(!std::fs::read_to_string(&page).unwrap().contains(">PASS<"));
    let (code, j) = json(&f);
    assert!(code == 5 && words(&j).iter().all(|w| w == "Not checked"), "{j}");
    std::fs::remove_file(d.0.join("housing.step")).unwrap();
    let (code, text) = statics(&["check", &f]);
    assert!(code == 5 && !text.contains("[pass]") && line(&text, "largest gap, worst case").contains("It is not beside the sheet."), "{code}: {text}");
    // The part comes back as it was, and so does the answer.
    d.write("housing.step", block(30.));
    assert_eq!(statics(&["check", &f]).0, 0);
    let (d, f) = kept("same-cards-fail", "0.9 mm");
    d.write("housing.step", block(32.));
    let (code, text) = statics(&["check", &f]);
    assert!(code == 3 && line(&text, "largest gap, worst case").starts_with("[fail]"), "{code}: {text}");
}

/// Another name in the DATA section. No size is another one, and nobody is told that it is the same part.
#[test]
fn sizes_that_agree_with_other_data_are_not_a_pass() {
    let (d, f) = kept("same-data", "1.2 mm");
    let other = block(30.).replace("'HOUSING'", "'HOUSING 2'");
    assert_ne!(other, block(30.));
    d.write("housing.step", other);
    let (code, text) = statics(&["check", &f]);
    let said = line(&text, "[not read]");
    assert_eq!(code, 5, "{text}");
    assert!(said.contains("agree within its reading accuracy of 0.005 mm") && said.contains("the DATA section of the file is not the same") && said.contains("A person has to look at the part."), "{said}");
    assert!(!said.contains("What moved") && !text.contains("exported again"), "{text}");
}

#[test]
fn an_older_sheet_has_only_its_hash() {
    let d = Room::new("same-old");
    let f = d.write("housing.step.check", sheet("1.2 mm"));
    d.write("housing.step", block(30.));
    assert_eq!(statics(&["check", &f]).0, 0);
    // Nothing is known of the old file but its hash, so also a new time stamp leaves the sheet open.
    d.write("housing.step", exported_again(&block(30.)));
    let (code, text) = statics(&["check", &f]);
    assert!(code == 5 && line(&text, "[not read]").ends_with("The dimensions have not been confirmed for the new file."), "{code}: {text}");
    assert!(!Sheet::read(sheet("1.2 mm").as_bytes()).unwrap().to_text().contains("[part "));
}

/// A person confirmed the dimensions for another file since. The sizes of the file before say nothing of that one, also when the
/// file before comes back with a new time stamp.
#[test]
fn sizes_of_an_earlier_file_are_not_used() {
    let old = look("housing.step", block(30.).as_bytes()).unwrap();
    let back = look("housing.step", exported_again(&block(30.)).as_bytes()).unwrap();
    let mut s = Sheet::read(sheet("1.2 mm").as_bytes()).unwrap();
    s.keep_sizes(&Now::Same(old)).unwrap();
    assert!(matches!(s.stand(back.clone()), Now::Same(_)));
    s.part.as_mut().unwrap().sha256 = quarter_report::sha256(block(32.).as_bytes());
    let now = s.stand(back);
    assert!(matches!(now, Now::Changed(_)) && s.sizes().is_none() && s.part_change(&now).is_none());
    assert!(!s.to_text().contains("[part "), "{}", s.to_text());
    // What could not be read is never the same.
    assert!(matches!(s.stand(Seen::default()), Now::Changed(_)));
}

#[test]
fn only_the_header_comments_and_spaces_are_left_out() {
    let t = "ISO-10303-21;\nHEADER;\nFILE_NAME('a; ENDSEC;','2026');\nENDSEC;\nDATA;\n#1 = A('it''s 1', 2. , 3);\n#2=ADVANCED_FACE('',(#3),#4,.T.);\nENDSEC;\nEND-ISO-10303-21;\n";
    let base = without_header(t.as_bytes()).unwrap();
    assert_eq!(base.1, 1);
    for (from, to) in [("'2026'", "'2027'"), ("a; ENDSEC;", "b"), ("#1 = A(", "#1=A ("), ("DATA;", "DATA; /* 'x */"), ("HEADER;", "HEADER; /* part #3 */"), ("\n", "\r\n")] {
        assert_eq!(without_header(t.replace(from, to).as_bytes()), Some(base.clone()), "{to}");
    }
    for (from, to) in [("2. ,", "2.5,"), ("s 1'", "s  1'"), ("3)", "3 1)"), ("#4", "#5"), ("''s", "' 's"), ("DATA;", "DATA; /* #3=B(1); */")] {
        let other = without_header(t.replace(from, to).as_bytes());
        assert!(other.is_some() && other != Some(base.clone()), "{to}");
    }
    assert_ne!(without_header(t.replace("3)", "3 1)").as_bytes()), without_header(t.replace("3)", "31)").as_bytes()));
    for bad in ["", "solid x", &t[..t.len() - 5], &t.replace("HEADER;", ""), &format!("{t} more"), &t.replace("'2026'", "'2026")] {
        assert_eq!(without_header(bad.as_bytes()), None, "{bad}");
    }
}

/// A file whose HEADER section does not end is still read as a part. Its data is not taken for a header: else a block of 32 mm
/// would be "the same part" as one of 30 mm.
#[test]
fn a_header_without_its_end_hides_no_change() {
    let open = |high: f64| {
        let t = block(high).replacen("ENDSEC;\nDATA;", "DATA;", 1);
        assert_ne!(t, block(high));
        t
    };
    assert_eq!(without_header(open(30.).as_bytes()), None);
    let mut s = Sheet::read(sheet("1.2 mm").as_bytes()).unwrap();
    s.part.as_mut().unwrap().sha256 = quarter_report::sha256(open(30.).as_bytes());
    s.keep_sizes(&Now::Same(look("housing.step", open(30.).as_bytes()).unwrap())).unwrap();
    let now = s.stand(look("housing.step", open(32.).as_bytes()).unwrap());
    assert!(matches!(now, Now::Changed(_)), "{now:?}");
    // The height, the volume and the surface, as for the whole file.
    let moved: Vec<String> = s.part_change(&now).unwrap().moved.into_iter().map(|m| format!("{}: {} > {}", m.what, m.before, m.after)).collect();
    assert_eq!(moved, ["Outer size along z: 30 mm > 32 mm", "Volume: 28800 mm³ > 30720 mm³", "Surface area: 5760 mm² > 6016 mm²"]);
}

/// A plate of 60 x 20 x 4 mm with round holes: the middle along x, and the diameter. All lie 10 mm along y.
fn plate(holes: &[(f32, f32)]) -> Measures {
    let holes: Vec<_> = holes.iter().map(|h| make::circle(h.0, 10., h.1, 48)).collect();
    let shape = make::one("Plate", make::sheet(&[(0., 0.), (60., 0.), (60., 20.), (0., 20.)], &holes, [0., 0., 2.], [1., 0., 0.], [0., 1., 0.], 4.));
    look("plate.stl", &make::stl(&shape, "plate")).unwrap().measures.unwrap()
}

#[test]
fn a_hole_that_moved_grew_or_went_is_named() {
    let told = |a: &Measures, b: &Measures| compare(a, b).moved.into_iter().map(|m| format!("{}: {} > {}", m.what, m.before, m.after)).collect::<Vec<_>>();
    let old = plate(&[(10., 5.), (30., 5.)]);
    assert!(told(&old, &old).is_empty());
    // Moved by 2 mm: neither the outer sizes nor the volume are other ones.
    assert_eq!(told(&old, &plate(&[(12., 5.), (30., 5.)])), ["Round hole 5 mm, middle: (10, 10, 2) mm > (12, 10, 2) mm"]);
    // 5 to 6 mm. The volume and the surface go with it.
    let grew = told(&old, &plate(&[(10., 6.), (30., 5.)]));
    assert!(grew.len() == 3 && grew[0] == "Round hole at (10, 10, 2) mm, diameter: 5 mm > 6 mm" && grew[1].starts_with("Volume") && grew[2].starts_with("Surface area"), "{grew:?}");
    assert_eq!(told(&old, &plate(&[(10., 5.)]))[0], "Round hole 5 mm at (30, 10, 2) mm: there > gone");
    assert_eq!(told(&plate(&[(10., 5.)]), &old)[0], "Round hole 5 mm at (30, 10, 2) mm: not there > there");
    // A mesh names no faces, and that is said.
    assert!(compare(&old, &old).open == ["number of faces"] && compare(&old, &old).told().contains("Not compared: number of faces."));
}

/// 0.12345 mm³ with four digits in the sheet would be 0.04 % beside itself, and "moved" though nothing did.
#[test]
fn a_very_small_part_agrees_with_its_own_sheet() {
    let small = Measures { volume: Some(0.12345), area: Some(1.51234), ..Measures::default() };
    let mut back = Measures::default();
    for (name, v) in small.lines() {
        back.take(name.rsplit_once('[').unwrap().1.trim_end_matches(']'), &v).unwrap();
    }
    let c = compare(&back, &small);
    assert!(c.moved.is_empty() && c.compared == ["volume", "surface area"], "{c:?}");
}

#[test]
fn a_line_of_sizes_that_is_wrong_is_refused() {
    let mut s = Sheet::read(sheet("1.2 mm").as_bytes()).unwrap();
    let mut seen = look("housing.step", block(30.).as_bytes()).unwrap();
    seen.measures.as_mut().unwrap().rounds = plate(&[(10., 5.), (30., 6.)]).rounds;
    s.keep_sizes(&Now::Same(seen)).unwrap();
    let t = s.to_text();
    let again = Sheet::read(t.as_bytes()).unwrap();
    assert_eq!((again.to_text(), again.sizes().and_then(|m| m.rounds.as_ref()).map(Vec::len)), (t.clone(), Some(2)));
    for (from, to, why) in [
        ("= 40 | 24 | 30", "= 40 | 24", "three numbers"),
        ("= 40 | 24 | 30", "= 40 | 24 | high", "enter numbers"),
        ("= 28800", "= 28800 | 1", "one number"),
        ("[part faces] = 6", "[part faces] = six", "whole number"),
        ("[part rounds] = yes", "[part rounds] = no", "no round holes are listed"),
        ("[part round 2]", "[part round 3]", "in order"),
        ("[part bodies]", "[part legs]", "not recognized"),
        ("part = housing.step\n", "", "no part is named"),
    ] {
        assert!(t.contains(from), "{from} in {t}");
        let e = Sheet::read(t.replacen(from, to, 1).as_bytes()).err().unwrap_or_else(|| panic!("{to} was read"));
        assert!(e.contains(why), "{to}: {e}");
    }
}
