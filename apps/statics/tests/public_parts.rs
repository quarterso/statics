//! What stood in the way when eighteen public parts of as many makers were checked, on 16 December 2026. The parts
//! themselves are not here: our own notes, not part of this tree names them.

use std::process::Command;

use quarter_report::limits::Answer;
use statics::sheet::{look, Check, Made, Now, Sheet};

fn sheet(kind: &'static str, given: &[(&'static str, &str)], limit: (&'static str, &str)) -> Sheet {
    let mut c = Check::new(kind);
    given.iter().for_each(|(k, v)| _ = c.given.insert(k, v.to_string()));
    c.limits.insert(limit.0, limit.1.into());
    let made = Made { source: "Certificate 1".into(), ..Made::known(0) };
    Sheet { title: "Part".into(), made, checks: vec![c], ..Sheet::default() }
}

/// A slot extrusion is none of the five sections. Its maker gives its area and second moment: 183 mm², 0.742 cm⁴ for
/// 20 x 20 mm.
#[test]
fn public_01_a_profile_is_taken_by_the_numbers_of_its_maker() {
    let slot = [("how", "2"), ("section", "5"), ("sa", "183"), ("si", "0.742 cm4"), ("sw", "0.742 cm4"), ("sc", "10"), ("l", "500"), ("f", "100"), ("weight", "1")];
    let s = sheet("beam", &slot, ("bend", "1"));
    let j = s.judge(0);
    // δ = 100·500³ / (48·210 000·7420) = 0.1671 mm, σ = 12 500·10/7420 = 16.85 MPa.
    let get = |n: &str| j.outs.iter().find(|o| o.id == n).unwrap_or_else(|| panic!("{:?}", j.refused)).value;
    assert!((get("bend") - 1.6712e-4).abs() < 1e-7 && (get("stress") - 16.846e6).abs() < 1e3, "{}", get("bend"));
    assert_eq!(j.verdicts[0].answer, Answer::Held);
    let page = quarter_report::page::page(&s.report(&Now::None, None));
    assert!(page.contains("Other (enter section properties)") && page.contains("Local buckling of a thin wall was not checked"), "{page}");
    assert!(Sheet::read(s.to_text().as_bytes()).unwrap().judge(0).verdicts[0].value == j.verdicts[0].value);
    // A column gives way over the weaker of its two.
    let c = sheet("column", &[("section", "5"), ("sa", "183"), ("si", "0.742 cm4"), ("sw", "0.5 cm4"), ("sc", "10"), ("l", "1 m"), ("ends", "0"), ("f", "1 kN")], ("buckle", "2")).judge(0);
    let at = c.outs.iter().find(|o| o.id == "load").unwrap().value;
    assert!((at / (std::f64::consts::PI.powi(2) * 210e9 * 0.5e-8) - 1.).abs() < 1e-6, "{at}");
    // A high one can tip over, and nothing is taken for granted.
    let high = sheet("beam", &[("how", "2"), ("section", "5"), ("sa", "764"), ("si", "80.1 cm4"), ("sw", "8.49 cm4"), ("sc", "40"), ("l", "3 m"), ("f", "100")], ("yield", "2")).judge(0);
    assert!(matches!(&high.verdicts[0].answer, Answer::NotChecked(w) if w.contains("lateral-torsional buckling")), "{:?}", high.verdicts);
    let empty = sheet("beam", &[("how", "2"), ("section", "5"), ("l", "500"), ("f", "100")], ("bend", "1")).judge(0);
    assert!(matches!(&empty.verdicts[0].answer, Answer::NotChecked(_)) && empty.outs.is_empty());
}

#[test]
fn public_02_a_vacuum_is_no_pressure_inside() {
    let s = sheet("tube", &[], ("yield", "2"));
    assert!(s.checks[0].sum().leaves_out.iter().any(|l| l.contains("vacuum") && l.contains("buckles")), "{:?}", s.checks[0].sum().leaves_out);
}

#[test]
fn public_03_the_sheet_tells_the_outside_diameters_of_a_part() {
    let s = look("stands.step", statics::sample::STANDS).unwrap();
    assert!(s.facts.iter().any(|f| f.0 == "Round outsides"), "{:?}", s.facts);
}

/// A disc of 21 mm, 0.5 mm thick: drawn with 25 sides: 20.92 and 20.96 mm wide from two sides, and 0.171 cm³ has too few digits.
#[test]
fn public_05_a_round_part_is_as_wide_as_its_diameter() {
    let disc = quarter_solid::make::one("Disc", quarter_solid::make::tube(0., 0.5, 10.5, 0., 25));
    let s = look("disc.stl", &quarter_solid::make::stl(&disc, "disc")).unwrap();
    let fact = |n: &str| s.facts.iter().find(|f| f.0 == n).unwrap().1.clone();
    assert_eq!(fact("Overall dimensions"), "0.5 mm × 21 mm × 21 mm");
    assert!(fact("Volume").starts_with("171.4 mm³"), "{}", fact("Volume"));
}

#[test]
fn public_04_a_command_tells_the_sizes_of_a_part() {
    let dir = std::env::temp_dir().join(format!("statics-look-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("bracket.step");
    std::fs::write(&file, statics::sample::BRACKET).unwrap();
    let run = |a: &[&str]| { let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(a).output().unwrap(); (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned()) };
    let (code, out, _) = run(&["look", file.to_str().unwrap()]);
    assert!(code == Some(0) && out.contains("Overall dimensions") && out.contains("Round holes") && out.contains(&quarter_report::sha256(statics::sample::BRACKET)), "{out}");
    std::fs::write(&file, "ISO-10303-21;").unwrap();
    let (code, _, err) = run(&["look", file.to_str().unwrap()]);
    assert!(code == Some(2) && err.contains("refused"), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A part of two bodies, one closed and one a lone face: the volume of the closed one is not the volume of the part, so
/// none is told, and the command does not end as if all of it was read.
#[test]
fn a_part_with_a_gap_tells_no_volume_and_its_command_says_not_all_was_read() {
    let facet = |[a, b, c]: [[f32; 3]; 3]| format!(" facet normal 0 0 0\n  outer loop\n{}  endloop\n endfacet\n", [a, b, c].iter().map(|p| format!("   vertex {} {} {}\n", p[0], p[1], p[2])).collect::<String>());
    let (o, x, y, z) = ([0., 0., 0.], [10., 0., 0.], [0., 10., 0.], [0., 0., 10.]);
    let closed: String = [[o, y, x], [o, x, z], [o, z, y], [x, y, z]].into_iter().map(facet).collect();
    let lone = facet([[20., 0., 0.], [30., 0., 0.], [20., 10., 0.]]);
    let stl = format!("solid closed\n{closed}endsolid closed\nsolid lone\n{lone}endsolid lone\n");
    let s = look("two.stl", stl.as_bytes()).unwrap();
    assert!(!s.facts.iter().any(|f| f.0 == "Volume"), "{:?}", s.facts);
    assert!(s.notes.iter().any(|n| n.contains("gaps")), "{:?}", s.notes);

    let whole = look("closed.stl", format!("solid closed\n{closed}endsolid closed\n").as_bytes()).unwrap();
    assert!(whole.facts.iter().any(|f| f.0 == "Volume"), "{:?}", whole);

    let dir = std::env::temp_dir().join(format!("statics-look-gap-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("two.stl");
    std::fs::write(&file, &stl).unwrap();
    let code = Command::new(env!("CARGO_BIN_EXE_statics")).args(["look", file.to_str().unwrap()]).output().unwrap().status.code();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(code, Some(5), "a part read only in part ends as not checked");
}
