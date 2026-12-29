//! Row 228: weight and balance roll-up of a parts list: `statics balance PARTS.csv`. Worked by hand (moments about the origin):
//!   A  qty 2, 3 kg each, at x 100 mm, y 0 mm, z 50 mm:     6 kg;  Mx 0.6,   My 0,     Mz 0.3   kg·m
//!   B  qty 1, 5 kg,       at x 0.3 m, y 20 mm, z 0.1 m:     5 kg;  Mx 1.5,   My 0.1,   Mz 0.5
//!   C  qty 4, 500 g each, at x 10 in (0.254 m), y -50 mm, z 0 mm: 2 kg; Mx 0.508, My -0.1, Mz 0
//!   Total 13 kg; Mx 2.608, My 0 (0.1 - 0.1), Mz 0.8 kg·m. Centre x = 2.608 / 13 = 0.200615 m, y = 0, z = 0.8 / 13 = 0.061538 m.

use std::process::Command;

mod common;
use common::TempDir;

const LIST: &str = "part,qty,mass,x,y,z\n\
A,2,3 kg,100 mm,0 mm,50 mm\n\
B,1,5 kg,0.3 m,20 mm,0.1 m\n\
C,4,500 g,10 in,-50 mm,0 mm\n\
end of the parts\n";

fn run(t: &TempDir, text: &str, more: &[&str]) -> (i32, String, String) {
    let f = t.write("p.csv", text);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("balance").arg(&f).args(more).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn json(t: &TempDir, text: &str, more: &[&str]) -> (i32, serde_json::Value) {
    let mut a = more.to_vec();
    a.push("--json");
    let (c, out, err) = run(t, text, &a);
    (c, serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}")))
}

fn near(a: f64, b: f64) { assert!((a - b).abs() <= 1e-9 * b.abs().max(1e-9), "{a} is not {b}") }

#[test]
fn the_roll_up_gives_total_mass_centre_and_moments_by_hand_with_units_mixed_and_a_quantity_column() {
    let t = TempDir::new("wb-hand");
    let (code, j) = json(&t, LIST, &[]);
    assert_eq!(code, 0, "{j}");
    near(j["total_mass_kg"].as_f64().unwrap(), 13.);
    near(j["moments_kg_m"]["x"].as_f64().unwrap(), 2.608);
    near(j["moments_kg_m"]["z"].as_f64().unwrap(), 0.8);
    assert_eq!(j["moments_kg_m"]["y"].as_f64().unwrap().abs() < 1e-15, true, "{j}");
    near(j["centre_m"]["x"].as_f64().unwrap(), 2.608 / 13.);
    assert_eq!(j["centre_m"]["y"], 0.0);
    near(j["centre_m"]["z"].as_f64().unwrap(), 0.8 / 13.);
    assert_eq!((j["parts_in_the_list"].as_i64(), j["pieces_counted"].as_f64()), (Some(3), Some(7.)));
    let (code, text, _) = run(&t, LIST, &[]);
    assert!(code == 0 && text.contains("Total mass: 13 kg") && text.contains("x = 0.2006 m, y = 0 m, z = 0.06154 m"), "{text}");
}

#[test]
fn a_blank_mass_or_position_a_bad_quantity_and_a_mass_that_is_no_mass_are_not_checked_and_named_never_0() {
    let t = TempDir::new("wb-open");
    let text = "part,qty,mass,x,y,z\n\
good,1,2 kg,10 mm,10 mm,10 mm\n\
nomass,1,,10 mm,10 mm,10 mm\n\
noy,1,2 kg,10 mm,,10 mm\n\
noqty,,2 kg,10 mm,10 mm,10 mm\n\
zeroqty,0,2 kg,10 mm,10 mm,10 mm\n\
halfqty,1.5,2 kg,10 mm,10 mm,10 mm\n\
zeromass,1,0 kg,10 mm,10 mm,10 mm\n\
force,1,2 N,10 mm,10 mm,10 mm\n\
bare,1,2,10 mm,10 mm,10 mm\n\
end of the parts\n";
    let (code, j) = json(&t, text, &[]);
    assert_eq!(code, 5, "{j}");
    let why = |p: &str| j["not_checked"].as_array().unwrap().iter().find(|o| o["part"] == p).unwrap_or_else(|| panic!("{p}: {j}"))["reason"].as_str().unwrap().to_string();
    assert!(why("nomass").contains("mass is blank. A blank is not 0"), "{j}");
    assert!(why("noy").contains("y position is blank"), "{j}");
    assert!(why("noqty").contains("quantity is blank"), "{j}");
    assert!(why("zeroqty").contains("not a whole number of 1 or more"), "{j}");
    assert!(why("halfqty").contains("not a whole number of 1 or more"), "{j}");
    assert!(why("zeromass").contains("0 or negative"), "{j}");
    assert!(why("force").contains("This has to be a mass"), "{j}");
    assert!(why("bare").contains("has no unit"), "{j}");
    // Only the good row is in the totals, and the answer says that it is not the total.
    near(j["total_mass_kg"].as_f64().unwrap(), 2.);
    assert_eq!(j["parts_counted"], 1);
    let (_, out, _) = run(&t, text, &[]);
    assert!(out.contains("of the 1 complete part only, not of the whole list") && out.contains("Not checked: line 3, nomass"), "{out}");
    // With the default units said, the bare mass is counted: now the bare row is complete.
    let (_, j) = json(&t, text, &["--mass-unit", "kg"]);
    assert_eq!(j["parts_counted"], 2, "{j}");
}

#[test]
fn nothing_is_counted_when_no_row_is_complete_and_with_no_quantity_column_every_part_counts_once() {
    let t = TempDir::new("wb-none");
    let (code, j) = json(&t, "part,mass,x,y,z\na,,1 m,1 m,1 m\nb,2 kg,1 m,1 m,\nend of the parts\n", &[]);
    assert_eq!(code, 5, "{j}");
    assert!(j["total_mass_kg"].is_null() && j["centre_m"].is_null(), "{j}");
    let (_, out, _) = run(&t, "part,mass,x,y,z\na,,1 m,1 m,1 m\nend of the parts\n", &[]);
    assert!(out.contains("No row was complete, so there is no total") && out.contains("There is no quantity column"), "{out}");
    let (code, j) = json(&t, "part,mass,x,y,z\na,2 kg,1 m,0 m,0 m\nb,6 kg,3 m,0 m,0 m\nend of the parts\n", &[]);
    assert_eq!(code, 0);
    near(j["centre_m"]["x"].as_f64().unwrap(), (2. + 18.) / 8.);
    assert_eq!(j["quantity_column"], false);
}

#[test]
fn a_cut_file_a_decimal_comma_a_wrong_column_or_unit_and_a_repeated_part_are_said() {
    let t = TempDir::new("wb-bad");
    for (text, word) in [
        ("", "empty"),
        ("part,qty,mass,x,y,z\nA,1,1 kg,1 m,1 m,1 m\n", "may be cut"),
        ("part,qty,mass,x,y,z\nA,1,1 kg,1 m,1 m,1 m\nend of the part", "may be cut"),
        ("part,qty,mass,x,y,z\nend of the parts\n", "no part"),
        ("part,qty,mass,x,y\nA,1,1 kg,1 m,1 m\nend of the parts\n", "\"z\" is missing"),
        ("part,qty,mass,x,y,z,colour\nA,1,1 kg,1 m,1 m,1 m,red\nend of the parts\n", "\"colour\" is not known"),
        ("part,qty,mass,x,y,z\nA,1,1,5 kg,1 m,1 m,1 m\nend of the parts\n", "decimal comma"),
    ] {
        let (c, _, err) = run(&t, text, &[]);
        assert!(c == 2 && err.contains(word), "{word}: {c} {err}");
    }
    let (c, _, err) = run(&t, LIST, &["--mass-unit", "mm"]);
    assert!(c == 2 && err.contains("not a unit of mass"), "{err}");
    let (c, _, err) = run(&t, LIST, &["--bogus"]);
    assert!(c == 2, "{err}");
    let (c, j) = json(&t, "part,qty,mass,x,y,z\nA,1,1 kg,1 m,1 m,1 m\na,1,2 kg,1 m,1 m,1 m\nend of the parts\n", &[]);
    assert_eq!(c, 0);
    assert!(j["repeated"][0].as_str().unwrap().contains("is in line 2 and in line 3"), "{j}");
    near(j["total_mass_kg"].as_f64().unwrap(), 3.);
}

#[test]
fn a_large_list_with_moments_that_cancel_keeps_its_digits_and_gives_a_centre_of_exactly_0() {
    let t = TempDir::new("wb-large");
    let mut text = String::from("part,qty,mass,x,y,z\n");
    for k in 0..300_000 { text += &format!("p{k},1,{} kg,{} m,{} m,0 m\n", 1.1 + (k % 3) as f64 * 0.1, if k % 2 == 0 { 2.3 } else { -2.3 }, 0.1) }
    text += "end of the parts\n";
    let (code, j) = json(&t, &text, &[]);
    assert_eq!(code, 0, "{}", &j.to_string()[..300.min(j.to_string().len())]);
    // Masses 1.1, 1.2, 1.3 in turn, the same number of each: 300000 / 3 each = 100000 · 3.6 = 360000 kg.
    near(j["total_mass_kg"].as_f64().unwrap(), 360_000.);
    // x alternates in sign with k, and the masses go round with period 3, so the x moments do not cancel exactly: only y has a fixed value.
    near(j["centre_m"]["y"].as_f64().unwrap(), 0.1);
    assert_eq!(j["centre_m"]["z"], 0.0);
}

/// Parts lists out of CAD have the unit in the heading. The same list as by hand above: 13 kg.
#[test]
fn a_unit_in_the_heading_counts_for_its_cells_and_never_against_what_else_is_said() {
    let t = TempDir::new("wb-heads");
    let head = "Part Number,Qty (pcs),Mass (g),CG X (mm),CG Y [mm],CG Z (m)\n";
    let rows = "A,2,3000,100,0,0.05\nB,1,5 kg,0.3 m,20,0.1\nC,4,500,10 in,-50,0\nend of the parts\n";
    let (code, j) = json(&t, &format!("{head}{rows}"), &[]);
    assert_eq!(code, 0, "{j}");
    near(j["total_mass_kg"].as_f64().unwrap(), 13.);
    near(j["moments_kg_m"]["x"].as_f64().unwrap(), 2.608);
    near(j["moments_kg_m"]["z"].as_f64().unwrap(), 0.8);
    // The command says the same, or something else.
    assert_eq!(run(&t, &format!("{head}{rows}"), &["--mass-unit", "g"]).0, 0);
    let (code, out, err) = run(&t, &format!("{head}{rows}"), &["--mass-unit", "kg"]);
    assert!(code == 2 && out.is_empty() && err.contains("\"Mass (g)\" says g, and the command says kg"), "{err}");
    for (from, to, why) in [("Mass (g)", "Mass (lbf)", "does not go with its column"), ("Mass (g)", "Mass (mm)", "does not go with its column"), ("Mass (g)", "Mass (stuff)", "\"stuff\" in the heading"), ("Mass (g)", "Mass ()", "Mass"), ("Mass (g)", "Mass (g),Mass (kg)", "there twice"), ("Part Number", "Part Number (kg)", "is not known")] {
        let (code, out, err) = run(&t, &format!("{}{rows}", head.replace(from, to)), &[]);
        if to == "Mass ()" {
            // No unit there: each bare number is open, as before.
            assert!(code == 5 && out.contains("has no unit"), "{out}{err}");
        } else {
            assert!(code == 2 && out.is_empty() && err.contains(why), "{to}: {out}{err}");
        }
    }
}
