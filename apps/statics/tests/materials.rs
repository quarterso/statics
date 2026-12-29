//! Row 85: `statics materials TABLE.csv --shape .. --limited-by ..`, a comparison of materials by performance index. Worked a second way by a small Python script:
//!   Table: alloy A (70 GPa, 275 MPa, 2700 kg/m3, 3.1 per kg), alloy B (205, 350, 7850, 1.2), alloy C (110, 880, 4430, 28.0), alloy D (3.5, 70, 1200, 2.5).
//!   Beam, stiffness: M = sqrt(E) / rho = 97.9907893 (A), 57.6776123 (B), 74.8673768 (C), 49.3006649 (D) in SI. Relative mass (best / M): A 1, B 1.698940, C 1.308858,
//!     D 1.987616. Relative cost ((cost / M) over the smallest): A 1.520556, B 1, C 17.975933, D 2.437324. The order by M: A, C, B, D.
//!   Tie, stiffness E / rho: relative mass A 1.007279, B 1, C 1.051708, D 8.953594. Tie, strength: A 1.950339, B 4.455337, C 1, D 3.405353.
//!   Beam, strength strength^(2/3) / rho: A 1.323508, B 3.276491, C 1, D 1.464538 (relative cost A 1.120593, B 1.073865, C 7.647464, D 1).
//!   Plate, stiffness E^(1/3) / rho: A 1, B 2.032142, C 1.411264, D 1.206408. Plate, strength strength^(1/2) / rho: A 1.135181, B 2.925522, C 1.04119, D 1.

mod common;
use common::{cmd_json, cmd_run, near, num, refused, TempDir};

const TABLE: &str = "material,modulus (GPa),strength (MPa),density (kg/m3),cost per kg\nalloy A,70,275,2700,3.1\nalloy B,205,350,7850,1.2\nalloy C,110,880,4430,28.0\nalloy D,3.5,70,1200,2.5\nend of the materials\n";

fn run(t: &TempDir, text: &str, more: &[&str]) -> (i32, serde_json::Value) {
    cmd_json(t, "materials", "m.csv", text, more)
}

fn mat<'a>(j: &'a serde_json::Value, name: &str) -> &'a serde_json::Value {
    j["materials"].as_array().unwrap().iter().find(|m| m["material"] == name).unwrap_or_else(|| panic!("no material {name}: {j}"))
}

#[test]
fn the_index_of_each_shape_and_goal_gives_the_relative_mass_and_cost() {
    let t = TempDir::new("mat-index");
    let want: [(&str, &str, [(f64, f64); 4]); 6] = [
        ("tie", "stiffness", [(1.007_279, 2.602_138), (1.0, 1.0), (1.051_708, 24.539_857), (8.953_594, 18.653_321)]),
        ("tie", "strength", [(1.950_339, 1.130_863), (4.455_337, 1.0), (1.0, 5.237_165), (3.405_353, 1.592_357)]),
        ("beam", "stiffness", [(1.0, 1.520_556), (1.698_940, 1.0), (1.308_858, 17.975_933), (1.987_616, 2.437_324)]),
        ("beam", "strength", [(1.323_508, 1.120_593), (3.276_491, 1.073_865), (1.0, 7.647_464), (1.464_538, 1.0)]),
        ("plate", "stiffness", [(1.0, 1.271_237), (2.032_142, 1.0), (1.411_264, 16.204_336), (1.206_408, 1.236_799)]),
        ("plate", "strength", [(1.135_181, 1.407_625), (2.925_522, 1.404_251), (1.041_19, 11.661_333), (1.0, 1.0)]),
    ];
    for (shape, goal, rows) in want {
        let (c, j) = run(&t, TABLE, &["--shape", shape, "--limited-by", goal, "--cost-unit", "EUR/kg"]);
        assert_eq!(c, 0, "{shape} {goal}: {j}");
        for (name, (mass, cost)) in ["alloy A", "alloy B", "alloy C", "alloy D"].iter().zip(rows) {
            near(num(&mat(&j, name)["relative_mass"]), mass, 2e-6);
            near(num(&mat(&j, name)["relative_cost"]), cost, 2e-6);
        }
    }
    // The raw index in SI units: beam, stiffness, sqrt(E) / rho.
    let (_, j) = run(&t, TABLE, &["--shape", "beam", "--limited-by", "stiffness", "--cost-unit", "EUR/kg"]);
    near(num(&mat(&j, "alloy A")["index"]), 97.990_789_298_688_54, 1e-12);
    near(num(&mat(&j, "alloy D")["index"]), 49.300_664_856_168_56, 1e-6);
    // Ranked by the index: A, C, B, D; the first is the lightest.
    let order: Vec<&str> = j["materials"].as_array().unwrap().iter().map(|m| m["material"].as_str().unwrap()).collect();
    assert_eq!(order, ["alloy A", "alloy C", "alloy B", "alloy D"]);
    assert_eq!(mat(&j, "alloy C")["rank"], 2);
    assert_eq!(j["cost_unit"], "EUR/kg");
    let (c, text, _) = cmd_run(&t, "materials", "m.csv", TABLE, &["--shape", "beam", "--limited-by", "stiffness", "--cost-unit", "EUR/kg"]);
    assert_eq!(c, 0);
    assert!(text.contains("1. [ranked] alloy A: relative mass 1, relative cost 1.521") && text.contains("No limit was typed"), "{text}");
    assert!(text.find("alloy C").unwrap() < text.find("alloy B").unwrap(), "{text}");
}

#[test]
fn limits_pass_or_fail_each_material_and_the_exit_code_follows() {
    let t = TempDir::new("mat-limits");
    let base = ["--shape", "beam", "--limited-by", "stiffness", "--cost-unit", "EUR/kg"];
    let go = |extra: &[&str]| run(&t, TABLE, &[&base[..], extra].concat());
    // Strength at least 300 MPa and density at most 5000: only alloy C meets both.
    let (c, j) = go(&["--min-strength", "300 MPa", "--max-density", "5000 kg/m3"]);
    assert_eq!(c, 0, "{j}");
    assert_eq!(mat(&j, "alloy A")["result"], "FAIL");
    assert_eq!(mat(&j, "alloy B")["result"], "FAIL");
    assert_eq!(mat(&j, "alloy C")["result"], "PASS");
    assert_eq!(mat(&j, "alloy D")["result"], "FAIL");
    near(num(&mat(&j, "alloy C")["margin"]), 1. - 4430. / 5000., 1e-9);
    assert!(mat(&j, "alloy B")["detail"].as_str().unwrap().contains("density 7850 kg/m3 against at most 5000 kg/m3"), "{j}");
    assert_eq!((j["pass"].as_u64(), j["fail"].as_u64()), (Some(1), Some(3)));
    // Nobody meets 1000 MPa: 3.
    let (c, j) = go(&["--min-strength", "1000 MPa"]);
    assert_eq!(c, 3, "{j}");
    // The cost limit, and the stiffness limit in other units: 70 GPa is 70 000 MPa, and exactly at the limit passes.
    let (c, j) = go(&["--max-cost", "3"]);
    assert_eq!(c, 0, "{j}");
    assert_eq!(mat(&j, "alloy A")["result"], "FAIL");
    assert_eq!(mat(&j, "alloy B")["result"], "PASS");
    assert_eq!(mat(&j, "alloy D")["result"], "PASS");
    let (_, j) = go(&["--min-stiffness", "70000 MPa", "--min-strength", "275 MPa"]);
    assert_eq!(mat(&j, "alloy A")["result"], "PASS");
    near(num(&mat(&j, "alloy A")["margin"]), 0., 1e-9);
    let (_, j) = go(&["--min-strength", "275.01 MPa"]);
    assert_eq!(mat(&j, "alloy A")["result"], "FAIL");
    let (_, j) = go(&["--min-stiffness", "70.0001 GPa"]);
    assert_eq!(mat(&j, "alloy A")["result"], "FAIL");
    let (_, j) = go(&["--max-density", "2699.9 kg/m3"]);
    assert_eq!(mat(&j, "alloy A")["result"], "FAIL");
    let (_, j) = go(&["--max-density", "2700 kg/m3"]);
    assert_eq!(mat(&j, "alloy A")["result"], "PASS");
}

#[test]
fn a_blank_value_is_not_checked_where_it_is_needed_and_nowhere_else() {
    let t = TempDir::new("mat-blank");
    let blank_density = TABLE.replace("alloy C,110,880,4430,28.0", "alloy C,110,880,,28.0");
    let (c, j) = run(&t, &blank_density, &["--shape", "beam", "--limited-by", "stiffness", "--cost-unit", "EUR/kg"]);
    assert_eq!(c, 5, "{j}");
    assert_eq!(mat(&j, "alloy C")["result"], "Not checked");
    assert!(mat(&j, "alloy C")["index"].is_null() && mat(&j, "alloy C")["rank"].is_null());
    assert!(mat(&j, "alloy C")["not_checked"].as_str().unwrap().contains("density"), "{j}");
    // It does not take part in the best: the others are ranked without it, and it comes last in the list.
    assert_eq!(j["materials"].as_array().unwrap().last().unwrap()["material"], "alloy C");
    near(num(&mat(&j, "alloy A")["relative_mass"]), 1., 1e-12);
    // A blank strength is no matter when the goal is stiffness and no strength limit is typed; with the limit it is Not checked.
    let blank_strength = TABLE.replace("alloy B,205,350,7850,1.2", "alloy B,205,,7850,1.2");
    let (c, _) = run(&t, &blank_strength, &["--shape", "beam", "--limited-by", "stiffness", "--cost-unit", "EUR/kg"]);
    assert_eq!(c, 0);
    let (c, j) = run(&t, &blank_strength, &["--shape", "beam", "--limited-by", "stiffness", "--cost-unit", "EUR/kg", "--min-strength", "200 MPa"]);
    assert_eq!(c, 5, "{j}");
    assert_eq!(mat(&j, "alloy B")["result"], "Not checked");
    // A failing material does not hide the Not checked one: 5, the better one may be there.
    let (c, j) = run(&t, &blank_strength, &["--shape", "beam", "--limited-by", "stiffness", "--cost-unit", "EUR/kg", "--min-strength", "1000 MPa"]);
    assert_eq!(c, 5, "{j}");
    // A blank cost: the cost of that material is not told, and it is Not checked only when --max-cost is typed.
    let blank_cost = TABLE.replace("28.0\n", "\n");
    let (c, j) = run(&t, &blank_cost, &["--shape", "beam", "--limited-by", "stiffness", "--cost-unit", "EUR/kg"]);
    assert_eq!(c, 0, "{j}");
    assert!(mat(&j, "alloy C")["relative_cost"].is_null());
    let (c, j) = run(&t, &blank_cost, &["--shape", "beam", "--limited-by", "stiffness", "--cost-unit", "EUR/kg", "--max-cost", "5"]);
    assert_eq!(c, 5, "{j}");
}

#[test]
fn cells_may_carry_their_units_and_no_cost_column_is_needed() {
    let t = TempDir::new("mat-units");
    let own = "material,modulus,strength,density\nalloy A,70 GPa,275 MPa,2.7 g/cm3\nalloy B,29700 ksi,50763 psi,0.2836 lb/in3\nend of the materials\n";
    let (c, j) = run(&t, own, &["--shape", "tie", "--limited-by", "strength"]);
    assert_eq!(c, 0, "{j}");
    near(num(&mat(&j, "alloy A")["density_kg_m3"]), 2700., 1e-9);
    near(num(&mat(&j, "alloy A")["modulus_pa"]), 70e9, 1e-9);
    // 29700 ksi = 204.7 GPa, 50763 psi = 350.0 MPa, 0.2836 lb/in3 = 7849.6 kg/m3: alloy B of the other table, to 4 digits.
    near(num(&mat(&j, "alloy B")["strength_pa"]), 350e6, 2e-4);
    assert!(mat(&j, "alloy A")["relative_cost"].is_null());
}

#[test]
fn bad_input_is_refused_with_the_line() {
    let t = TempDir::new("mat-bad");
    let opts = ["--shape", "beam", "--limited-by", "stiffness", "--cost-unit", "EUR/kg"];
    let go = |text: &str, words: &[&str]| refused(&t, "materials", text, &opts, words);
    let head = "material,modulus (GPa),strength (MPa),density (kg/m3),cost per kg\n";
    go("", &["empty"]);
    go(&TABLE.replace("end of the materials\n", ""), &["cut"]);
    go(&format!("{head}end of the materials\n"), &["no material"]);
    go(&TABLE.replace("alloy B,", "alloy a,"), &["line 3", "twice", "line 2"]);
    go(&TABLE.replace("alloy B,", ","), &["line 3", "name of the material is blank"]);
    go(&TABLE.replace("205,350", "abc,350"), &["line 3", "modulus", "abc"]);
    go(&TABLE.replace("205,350", "NaN,350"), &["line 3", "modulus"]);
    go(&TABLE.replace("205,350", "0,350"), &["line 3", "more than 0"]);
    go(&TABLE.replace("205,350", "-205,350"), &["line 3", "more than 0"]);
    go(&TABLE.replace("205,350,7850,1.2", "205,350,7850,0"), &["line 3", "cost", "more than 0"]);
    go(&TABLE.replace("205,350,7850,1.2", "205,350,7850,cheap"), &["line 3", "not a number"]);
    go(&TABLE.replace("7850", "7850 mm"), &["line 3", "density"]);
    go(&TABLE.replace("205,350", "205 lb,350"), &["line 3", "modulus"]);
    go("material;modulus (GPa);strength (MPa);density (kg/m3);cost per kg\nalloy A;70;275;2,7;3.1\nend of the materials\n", &["line 2", "comma"]);
    go(&TABLE.replace("alloy B,205,350,7850,1.2", "alloy B,205,350,7850"), &["line 3", "cells"]);
    go(&TABLE.replace("cost per kg", "colour"), &["colour", "not known"]);
    go(&TABLE.replace("material,", "name,").replace("name,", "colour,"), &["not known"]);
    go("material,modulus,strength,density,cost per kg\nalloy A,70,275,2700,3.1\nend of the materials\n", &["line 2", "no unit"]);
    go("material,strength (MPa),density (kg/m3),cost per kg\nalloy A,275,2700,3.1\nend of the materials\n", &["no column", "modulus"]);
    go("material,modulus (GPa),strength (MPa),cost per kg\nalloy A,70,275,3.1\nend of the materials\n", &["no column", "density"]);
    go("material,modulus (kg),strength (MPa),density (kg/m3)\nalloy A,70,275,2700\nend of the materials\n", &["modulus", "unit"]);
    // The options.
    refused(&t, "materials", TABLE, &["--limited-by", "stiffness", "--cost-unit", "EUR/kg"], &["--shape is needed"]);
    refused(&t, "materials", TABLE, &["--shape", "cube", "--limited-by", "stiffness", "--cost-unit", "EUR/kg"], &["--shape", "not known"]);
    refused(&t, "materials", TABLE, &["--shape", "beam", "--cost-unit", "EUR/kg"], &["--limited-by is needed"]);
    refused(&t, "materials", TABLE, &["--shape", "beam", "--limited-by", "weight", "--cost-unit", "EUR/kg"], &["--limited-by", "not known"]);
    refused(&t, "materials", TABLE, &["--shape", "beam", "--limited-by", "stiffness"], &["--cost-unit"]);
    refused(&t, "materials", &TABLE.replace(",cost per kg", "").replace(",3.1", "").replace(",1.2", "").replace(",28.0", "").replace(",2.5", ""), &["--shape", "beam", "--limited-by", "stiffness", "--max-cost", "5"], &["no cost column"]);
    refused(&t, "materials", TABLE, &[&opts[..], &["--min-strength", "300"]].concat(), &["no unit"]);
    refused(&t, "materials", TABLE, &[&opts[..], &["--min-strength", "300 kg"]].concat(), &["--min-strength"]);
    refused(&t, "materials", TABLE, &[&opts[..], &["--min-strength", "-300 MPa"]].concat(), &["more than 0"]);
    refused(&t, "materials", TABLE, &[&opts[..], &["--max-density", "0 kg/m3"]].concat(), &["more than 0"]);
    refused(&t, "materials", TABLE, &[&opts[..], &["--max-cost", "0"]].concat(), &["more than 0"]);
    refused(&t, "materials", TABLE, &[&opts[..], &["--max-cost", "x"]].concat(), &["not a number"]);
    refused(&t, "materials", TABLE, &[&opts[..], &["--colour", "x"]].concat(), &["not known"]);
}
