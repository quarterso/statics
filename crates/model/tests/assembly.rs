//! The example assembly, a shaft support of five parts, held against sums that were done by hand.
//!
//! - Base, 80 x 40 x 8 with two holes of 5.5: 25600 - 2 x 190.066 = 25219.87 mm³, of aluminum at 2.70 g/cm³: 68.094 g.
//! - Block, 80 x 30 x 40, a bore of 20.5 through its 30 and two holes of 5.5, 12 deep: 96000 - 9901.91 - 570.20 =
//!   85527.89 mm³: 230.925 g. Its middle is (96000 x 20 - 9901.91 x 22 - 570.20 x 6) / 85527.89 = 19.862 mm up.
//! - Shaft, 20 across and 100 long: 31415.93 mm³ of steel at 7.85 g/cm³: 246.615 g.
//! - Screw M5 x 16: shank 314.16, head 283.73, key 34.64 off: 563.24 mm³: 4.421 g, twice.
//!
//! Together 554.477 g, and it balances 25.49 mm above the ground.

use std::path::{Path, PathBuf};

use quarter_model::assembly::{Loaded, Shelf, Stand, beside, csv, density, rows, stand, step, weight};
use quarter_model::{Doc, Engine};
use quarter_part::assembly::{Assembly, How};
use quarter_part::mates::Move;
use quarter_solid::measure::Whole;

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/statics-ui/samples/support")
}

fn text() -> String {
    std::fs::read_to_string(folder().join("shaft-support.assy")).unwrap()
}

fn shelf(doc: &Assembly) -> Shelf {
    let mut s = Shelf::default();
    s.fill(doc, &|f| std::fs::read(folder().join(f)).map_err(|e| e.to_string()));
    s
}

/// The example with its parts thrown about, so that nothing is right before it is solved.
fn thrown() -> (Assembly, Shelf, Stand) {
    let mut doc = Assembly::read(&text()).unwrap();
    for (i, p) in doc.parts.iter_mut().enumerate().skip(1) {
        let k = i as f64;
        (p.at, p.turn) = ([90. * k, 15. - 11. * k, 20. + 7. * k], [25. * k, -14., 40. - 9. * k]);
    }
    let shelf = shelf(&doc);
    let s = stand(&mut doc, &shelf, None);
    (doc, shelf, s)
}

#[track_caller]
fn near(a: [f64; 3], b: [f64; 3], by: f64) {
    assert!((0..3).all(|k| (a[k] - b[k]).abs() < by), "{a:?} is not {b:?}");
}

#[test]
fn the_mates_put_every_part_where_it_was_worked_out_by_hand() {
    let (doc, shelf, s) = thrown();
    assert!(s.whole(), "{:?}, {:?}", s.mates, doc.parts.iter().map(|p| shelf.get(&p.file).err()).collect::<Vec<_>>());
    let at = |n: &str| { let i = doc.parts.iter().position(|p| p.name == n).unwrap(); (&s.poses[i], s.free[i], s.moves[i]) };
    // The block stands on the base, square to it, and is held whole. The screws come from below.
    let (block, free, _) = at("Block");
    near(block.at, [0., 0., 8.], 1e-3);
    near(block.way([1., 0., 0.]), [1., 0., 0.], 1e-4);
    assert_eq!(free, 0);
    for (n, x) in [("Screw", -30.), ("Screw 2", 30.)] {
        let (p, free, m) = at(n);
        near(p.at, [x, 0., 16.], 1e-3);
        near(p.way([0., 0., 1.]), [0., 0., -1.], 1e-4);
        assert!(free == 1 && matches!(m, Some(Move::Turn(v)) if v[2].abs() > 0.999), "{free} {m:?}");
    }
    // The bore is 8 + 22 = 30 up, and the end of the shaft is 15 + 35 = 50 out.
    let (shaft, free, m) = at("Shaft");
    near(shaft.put([0., 0., 100.]), [0., 50., 30.], 2e-3);
    near(shaft.put([0., 0., 0.]), [0., -50., 30.], 2e-3);
    assert!(free == 1 && matches!(m, Some(Move::Turn(v)) if v[1].abs() > 0.999), "{free} {m:?}");
    assert_eq!(s.total, 3);
    assert_eq!((s.words(0, true), s.words(1, false)), ("fixed".to_string(), "fully placed".to_string()));
    // Solved again it stays, and the file says the same.
    let mut again = Assembly::read(&doc.write()).unwrap();
    assert!(stand(&mut again, &shelf, None).whole());
    for (a, b) in again.parts.iter().zip(&doc.parts) {
        near(a.at, b.at, 1e-4);
    }
}

#[test]
fn the_parts_list_and_the_mass_are_those_of_the_sums() {
    let (doc, shelf, _) = thrown();
    let list = rows(&doc, &shelf);
    let got: Vec<(&str, usize, f64)> = list.iter().map(|r| (r.number.as_str(), r.count, (r.each.unwrap() * 1000.).round() / 1000.)).collect();
    assert_eq!(got, [("QS-101", 1, 68.094), ("QS-102", 1, 230.925), ("QS-103", 1, 246.615), ("ISO 4762 M5 x 16", 2, 4.421)]);
    let w = weight(&doc, &shelf);
    assert!((w.total.unwrap() - 554.477).abs() < 0.01, "{w:?}");
    near(w.centre.unwrap(), [0., 0., 25.493], 0.01);
    let t = csv(&list);
    assert!(t.starts_with("Item,Part Number,Description,Qty,Material,Mass each (g),Mass (g)\n1,QS-101,Base,1,Aluminum 6061-T6,68.09,68.09\n"), "{t}");
    assert!(t.contains("4,ISO 4762 M5 x 16,M5 x 16 ISO 4762,2,Steel S235,4.42,8.84\n"), "{t}");
    // A material nobody has a density for leaves the total open, and never short.
    let mut open = doc.clone();
    open.parts[2].material = "Unobtainium".into();
    let w = weight(&open, &shelf);
    assert_eq!((w.total, w.centre, w.open), (None, None, vec!["Shaft".to_string()]));
    assert_eq!((density("Aluminium 6061-T6"), density("PLA")), (Some(2.70), None));
}

/// Written as STEP and read again: five solids, each with its own volume, where the mates put them.
#[test]
fn the_step_file_holds_every_part_in_its_place() {
    let (doc, shelf, _) = thrown();
    let text = step(&doc, &shelf).unwrap();
    let (model, uses) = quarter_solid::read_step(text.as_bytes());
    let (look, uses) = (quarter_solid::Shape::new(model.unwrap()), uses.unwrap());
    assert_eq!((look.model.bodies.len(), look.model.missing, uses.uses.len()), (5, 0, 5));
    assert!(uses.uses.iter().all(|u| u.doubt.is_empty()));
    // Each part is in the file once, however often it is used.
    assert_eq!(text.matches("=PRODUCT('M5 x 16 ISO 4762'").count(), 1);
    let sum: f64 = (0..5).map(|i| Whole::of_body(&look, i).volume.unwrap()).sum();
    let hand = 25219.87 + 85527.89 + 31415.93 + 2. * 563.24;
    assert!((sum / hand - 1.).abs() < 2e-3, "{sum} is not {hand}");
    // The box: 80 along, the shaft 100 across, from the heads of the screws at -5 to the top of the block at 48.
    near(look.low.map(f64::from), [-40., -50., -5.], 0.01);
    near(look.high.map(f64::from), [40., 50., 48.], 0.01);
}

/// A face keeps its name when a size changes, so the mates hold the new part: a base of 12 lifts the block by 4.
#[test]
fn a_part_that_changes_is_followed() {
    let (mut doc, mut shelf, _) = thrown();
    let base = std::fs::read_to_string(folder().join("base.part")).unwrap().replace("thick = \"8 mm\"", "thick = \"12 mm\"");
    shelf.forget("base.part");
    shelf.fill(&doc, &|f| { assert_eq!(f, "base.part", "only what changed is read again"); Ok(base.clone().into_bytes()) });
    let s = stand(&mut doc, &shelf, None);
    assert!(s.whole(), "{:?}", s.mates);
    near(doc.parts[1].at, [0., 0., 12.], 1e-3);
    // Without its holes the mates of the holes say so, and the others hold.
    shelf.forget("base.part");
    let bare = base.split("[[step]]\nname = \"Screw holes\"").next().unwrap().to_string();
    shelf.fill(&doc, &|_| Ok(bare.clone().into_bytes()));
    let s = stand(&mut doc, &shelf, None);
    let lost: Vec<usize> = s.mates.iter().enumerate().filter(|(_, m)| m.as_ref().is_err_and(|e| e.contains("no face \"Screw holes.wall") && e.contains("Pick it again"))).map(|(i, _)| i).collect();
    assert_eq!(lost, [1, 2, 5, 7]);
    assert!(s.mates[0].is_ok() && !s.whole());
}

/// The base as a STEP file: its faces are called by where they are, and hold the block as the drawn ones do.
#[test]
fn a_step_file_stands_in_an_assembly_too() {
    let base = Doc::read(&std::fs::read_to_string(folder().join("base.part")).unwrap()).unwrap();
    let file = Engine::default().build(base, true).1.step_file.unwrap();
    let l = Loaded::read("base.step", file.as_bytes()).unwrap();
    let mut names: Vec<&str> = l.faces.iter().map(|f| f.0.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["flat -x -40", "flat -y -20", "flat -z 0", "flat x 40", "flat y 20", "flat z 8", "hole z 5.5 at -30 0", "hole z 5.5 at 30 0"]);
    assert!((l.volume.unwrap() - 25219.87).abs() < 5.);
    let swap = |t: String| t.replace("base.part", "base.step").replace("Plate.top", "flat z 8").replace("Plate.bottom", "flat -z 0").replace("Screw holes.wall 1", "hole z 5.5 at -30 0").replace("Screw holes.wall 2", "hole z 5.5 at 30 0");
    let mut doc = Assembly::read(&swap(text())).unwrap();
    doc.parts[1].at = [100., 30., 60.];
    let mut shelf = Shelf::default();
    shelf.fill(&doc, &|f| if f == "base.step" { Ok(file.clone().into_bytes()) } else { std::fs::read(folder().join(f)).map_err(|e| e.to_string()) });
    let s = stand(&mut doc, &shelf, None);
    assert!(s.whole() && s.total == 3, "{:?} {}", s.mates, s.total);
    near(doc.parts[1].at, [0., 0., 8.], 2e-3);
    // A STEP file without a density has no mass until a material is chosen.
    assert_eq!(weight(&doc, &shelf).open, ["Base"]);
    doc.parts[0].material = "Aluminum 6061-T6".into();
    assert!((weight(&doc, &shelf).total.unwrap() - 554.477).abs() < 0.05);
}

/// `statics-part FILE.assy OUT.step` with the name of one of its own parts as OUT writes nothing at all. Over another file it
/// writes as before.
#[test]
fn an_assembly_is_not_written_over_one_of_its_parts() {
    let dir = std::env::temp_dir().join(format!("statics-own-part-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let base = Doc::read(&std::fs::read_to_string(folder().join("base.part")).unwrap()).unwrap();
    let file = Engine::default().build(base, true).1.step_file.unwrap();
    std::fs::write(dir.join("base.step"), &file).unwrap();
    std::fs::write(dir.join("one.assy"), "name = \"One\"\n[[part]]\nname = \"Base\"\nfile = \"base.step\"\nfixed = true\n").unwrap();
    std::fs::write(dir.join("whole.step"), "old").unwrap();
    let run = |out: &[PathBuf]| std::process::Command::new(env!("CARGO_BIN_EXE_statics-part")).arg(dir.join("one.assy")).args(out).output().unwrap();
    let o = run(&[dir.join("list.csv"), dir.join(".").join("base.step")]);
    let told = String::from_utf8(o.stderr).unwrap();
    assert!(o.status.code() == Some(2) && told.contains("the file of a part of the assembly, base.step"), "{told}");
    assert_eq!(std::fs::read_to_string(dir.join("base.step")).unwrap(), file);
    assert!(!dir.join("list.csv").exists(), "nothing was written before it was seen");
    let o = run(&[dir.join("whole.step")]);
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(std::fs::read_to_string(dir.join("whole.step")).unwrap().starts_with("ISO-10303-21"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn what_cannot_be_is_said() {
    let (mut doc, shelf, _) = thrown();
    // 36 mm and 35 mm cannot both be: the second one is named.
    let mut other = doc.mates[4].clone();
    (other.name, other.by) = ("Mate 10".into(), "36 mm".into());
    doc.mates.push(other);
    let s = stand(&mut doc, &shelf, None);
    assert!(s.mates[..9].iter().all(Result::is_ok) && s.mates[9].as_ref().is_err_and(|e| e.contains("cannot hold together")), "{:?}", s.mates);
    // Turned off, it is not asked.
    doc.mates[9].off = true;
    assert!(stand(&mut doc, &shelf, None).whole());
    // A round face cannot lie flat on another one.
    doc.mates[0].how = How::Concentric;
    assert!(stand(&mut doc, &shelf, None).mates[0].as_ref().is_err_and(|e| e.contains("two round faces")));
    let broken = "name = \"X\"\n[[step]]\nname = \"A\"\ndo = \"cut\"\nby = \"5 mm\"\nshape = [{ circle = \"5 mm\" }]\n";
    assert!(Loaded::read("x.part", broken.as_bytes()).err().is_some_and(|e| e.starts_with("A: ")));
    assert!(Loaded::read("x.stl", b"solid").err().is_some_and(|e| e.contains("STEP")));
    // A new part stands beside the others: they reach to x = 40.
    let new = shelf.get("screw.part").unwrap();
    let at = beside(&doc, &shelf, new);
    assert!(at[0] >= 40. + 5. + 4.25 && at[2] == 0., "{at:?}");
}
