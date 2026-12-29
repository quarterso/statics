//! Rows 168 and 171: `statics margins TABLE.csv`: the margin of safety of every check, and the lowest margin of each part and load case.
//! MS = allowable / (FS · applied) - 1, pass at 0 or more. Worked by hand (no outside source; the formula is in the job):
//!   bracket / crash   120 MPa against 200 MPa, FS 1.5:  200 / 180 - 1 = +0.1111, PASS
//!   bracket / pull    150 MPa against 200 MPa, FS 1.5:  200 / 225 - 1 = -0.1111, FAIL
//!   hinge / crash     10 kN against 3000 lbf (13 344.665 N), FS 1.25:  13344.665 / 12500 - 1 = +0.06757, PASS (units converted)
//!   hinge / fatigue   factor blank: Not checked, a blank is not 1
//!   pin / crash       applied 0: Not checked
//!   pin / pull        50 MPa against 7 ksi (48.2633 MPa), FS 1:  48.2633 / 50 - 1 = -0.03473, FAIL
//!   cover / crash     100 N against 50 MPa: a force is not a stress, Not checked
//!   rib / side        2.3 against 2.53, FS 1.1: 2.3 · 1.1 is 2.5300000000000002 in the computer and the margin is -1e-16: it holds
//! By part: bracket FAIL -0.1111 (pull), pin FAIL -0.0347 (pull), hinge Not checked (0.0676 of the rows that were checked), cover Not
//! checked, rib PASS. By load case: pull FAIL -0.1111 (bracket), crash Not checked, fatigue Not checked, side PASS.

use std::process::Command;

mod common;
use common::TempDir;

const TABLE: &str = "part,load case,applied,allowable,unit,factor\n\
bracket,crash,120,200,MPa,1.5\n\
bracket,pull,150,200,MPa,1.5\n\
hinge,crash,10 kN,3000 lbf,,1.25\n\
hinge,fatigue,100,80,MPa,\n\
pin,crash,0,80,MPa,1.5\n\
pin,pull,50,7 ksi,MPa,1\n\
cover,crash,100 N,50 MPa,,1.5\n\
rib,side,2.3,2.53,,1.1\n\
end of the table\n";

fn run(t: &TempDir, text: &str, more: &[&str]) -> (i32, String, String) {
    let f = t.write("t.csv", text);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("margins").arg(&f).args(more).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn json(t: &TempDir, text: &str) -> (i32, serde_json::Value) {
    let (c, out, err) = run(t, text, &["--json"]);
    (c, serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}")))
}

fn near(a: f64, b: f64) { assert!((a - b).abs() <= 1e-9 * b.abs().max(1e-9), "{a} is not {b}") }

fn check<'a>(j: &'a serde_json::Value, part: &str, case: &str) -> &'a serde_json::Value {
    j["checks"].as_array().unwrap().iter().find(|c| c["part"] == part && c["load_case"] == case).unwrap_or_else(|| panic!("{part} / {case} is not there: {j}"))
}

#[test]
fn every_row_is_judged_with_its_margin_by_hand() {
    let t = TempDir::new("ms-rows");
    let (code, j) = json(&t, TABLE);
    assert_eq!(code, 3, "{j}");
    assert_eq!((j["rows"].as_i64(), j["fail"].as_i64(), j["not_checked"].as_i64(), j["pass"].as_i64()), (Some(8), Some(2), Some(3), Some(3)));
    let (c, p) = (check(&j, "bracket", "crash"), check(&j, "bracket", "pull"));
    assert_eq!((c["result"].as_str(), p["result"].as_str()), (Some("PASS"), Some("FAIL")));
    near(c["margin"].as_f64().unwrap(), 200. / 180. - 1.);
    near(p["margin"].as_f64().unwrap(), 200. / 225. - 1.);
    // Units differ and are converted: 3000 lbf is 13 344.665 N.
    let h = check(&j, "hinge", "crash");
    assert_eq!(h["result"], "PASS");
    near(h["margin"].as_f64().unwrap(), 3000. * 4.448_221_615_260_5 / 12500. - 1.);
    assert!((h["margin"].as_f64().unwrap() - 0.06757).abs() < 1e-4);
    let pin = check(&j, "pin", "pull");
    assert_eq!(pin["result"], "FAIL");
    near(pin["margin"].as_f64().unwrap(), 7. * 6_894_757.293_168 / 50e6 - 1.);
    // Exactly at the limit, with a sum that is off in the 16th digit, it holds.
    let rib = check(&j, "rib", "side");
    assert_eq!(rib["result"], "PASS", "{rib}");
}

#[test]
fn a_blank_factor_a_zero_load_and_units_that_do_not_match_are_not_checked_with_their_reason() {
    let t = TempDir::new("ms-open");
    let (_, j) = json(&t, TABLE);
    for (part, case, word) in [("hinge", "fatigue", "A blank is not 1"), ("pin", "crash", "0 or negative"), ("cover", "crash", "do not match")] {
        let c = check(&j, part, case);
        assert!(c["result"] == "Not checked" && c["margin"].is_null() && c["not_checked"].as_str().unwrap().contains(word), "{part}: {c}");
    }
    let (code, text, _) = run(&t, TABLE, &[]);
    assert_eq!(code, 3);
    assert!(text.contains("Not checked: the factor of safety is blank. A blank is not 1"), "{text}");
}

#[test]
fn the_lowest_margin_of_each_part_and_load_case_shows_negative_margins_first_and_never_calls_a_part_with_a_gap_fine() {
    let t = TempDir::new("ms-sum");
    let (_, j) = json(&t, TABLE);
    let names = |k: &str| j[k].as_array().unwrap().iter().map(|g| g["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    // FAIL first from the lowest, then Not checked, then PASS.
    assert_eq!(names("by_part"), ["bracket", "pin", "hinge", "cover", "rib"]);
    assert_eq!(names("by_load_case"), ["pull", "crash", "fatigue", "side"]);
    let part = |n: &str| j["by_part"].as_array().unwrap().iter().find(|g| g["name"] == n).unwrap().clone();
    near(part("bracket")["lowest_margin"].as_f64().unwrap(), 200. / 225. - 1.);
    assert_eq!(part("bracket")["at"], "pull");
    assert_eq!(part("pin")["result"], "FAIL");
    // The hinge has a good margin in one row and a row that is not checked: not fine.
    assert_eq!(part("hinge")["result"], "Not checked");
    assert!(part("hinge")["lowest_margin"].as_f64().unwrap() > 0.06);
    assert_eq!(part("cover")["result"], "Not checked");
    assert!(part("cover")["lowest_margin"].is_null());
    assert_eq!(part("rib")["result"], "PASS");
    let case = |n: &str| j["by_load_case"].as_array().unwrap().iter().find(|g| g["name"] == n).unwrap().clone();
    assert_eq!((case("pull")["result"].as_str(), case("pull")["at"].as_str()), (Some("FAIL"), Some("bracket")));
    assert_eq!(case("crash")["result"], "Not checked");
    let (_, text, _) = run(&t, TABLE, &[]);
    let parts = text.split("Lowest margin of each part").nth(1).unwrap();
    assert!(parts.find("FAIL  bracket").unwrap() < parts.find("Not checked  hinge").unwrap() && parts.find("Not checked  hinge").unwrap() < parts.find("PASS  rib").unwrap(), "{text}");
}

#[test]
fn exit_codes_are_0_for_all_good_5_for_a_gap_3_for_a_fail_and_2_for_a_bad_file() {
    let t = TempDir::new("ms-exit");
    let good = "part,load case,applied,allowable,unit,factor\na,x,10,20,MPa,1.5\nb,x,10,15,MPa,1.5\nend of the table\n";
    assert_eq!(run(&t, good, &[]).0, 0);
    // Exactly at the limit holds.
    assert_eq!(run(&t, "part,load case,applied,allowable,unit,factor\nb,x,10,15,MPa,1.5\nend of the table\n", &[]).0, 0);
    let gap = "part,load case,applied,allowable,unit,factor\na,x,10,20,MPa,1.5\nb,x,10,15,MPa,\nend of the table\n";
    let (c, out, _) = run(&t, gap, &[]);
    assert!(c == 5 && out.contains("Not checked  b"), "{c} {out}");
    assert_eq!(run(&t, "part,load case,applied,allowable,unit,factor\na,x,10,14,MPa,1.5\nend of the table\n", &[]).0, 3);
    // A fail and a gap together: the fail is said by the code.
    assert_eq!(run(&t, "part,load case,applied,allowable,unit,factor\na,x,10,14,MPa,1.5\nb,x,10,15,MPa,\nend of the table\n", &[]).0, 3);
    for (text, word) in [
        ("", "empty"),
        ("part,load case,applied,allowable,unit,factor\na,x,10,20,MPa,1.5\n", "may be cut"),
        ("part,load case,applied,allowable,unit,factor\nend of the table\n", "no check"),
        ("part,load case,applied,allowable,unit\na,x,10,20,MPa\nend of the table\n", "factor of safety\" is missing"),
        ("part,load case,applied,allowable,unit,factor,colour\na,x,10,20,MPa,1.5,red\nend of the table\n", "\"colour\" is not known"),
        ("part,part,applied,allowable,unit,factor\na,x,10,20,MPa,1.5\nend of the table\n", "there twice"),
        ("part;load case;applied;allowable;unit;factor\na;x;10,5;20;MPa;1,5\nend of the table\n", ""),
        ("part,load case,applied,allowable,unit,factor\na,x,10,5,20,MPa,1.5\nend of the table\n", "decimal comma"),
    ] {
        let (c, out, err) = run(&t, text, &[]);
        if word.is_empty() { assert_eq!(c, 0, "{out}{err}") } else { assert!(c == 2 && err.contains(word), "{word}: {c} {out}{err}") }
    }
}

#[test]
fn nan_huge_values_a_repeated_name_and_a_unit_that_is_not_known_are_said() {
    let t = TempDir::new("ms-harsh");
    let text = "part,load case,applied,allowable,unit,factor\n\
a,x,nan,20,MPa,1.5\n\
b,x,10,inf,MPa,1.5\n\
c,x,1e300,1e-300,MPa,1.5\n\
d,x,10,20,furlong,1.5\n\
e,x,10,20,MPa,-2\n\
f,x,10,20,MPa,abc\n\
g,x,10,-20,MPa,1.5\n\
h,,10,20,MPa,1.5\n\
a,y,10,20,MPa,1.5\n\
a,y,10,20,MPa,1.5\n\
end of the table\n";
    let (code, j) = json(&t, text);
    assert_eq!(code, 3, "{j}");
    for (part, word) in [("a", "does not begin with a number"), ("b", "does not begin with a number"), ("d", "not a unit"), ("e", "more than 0"), ("f", "does not begin"), ("g", "not an allowable"), ("h", "load case is blank")] {
        let c = j["checks"].as_array().unwrap().iter().find(|c| c["part"] == part).unwrap_or_else(|| panic!("{part}: {j}"));
        assert!(c["result"] == "Not checked" && c["not_checked"].as_str().unwrap().contains(word), "{part}: {c}");
    }
    // 1e300 against 1e-300 is a huge FAIL, not a crash.
    let c = j["checks"].as_array().unwrap().iter().find(|c| c["part"] == "c").unwrap();
    assert_eq!(c["result"], "FAIL", "{c}");
    assert!(j["repeated"][0].as_str().unwrap().contains("is in line 10 and in line 11"), "{j}");
}

#[test]
fn a_large_table_is_judged_row_by_row_and_summed() {
    let t = TempDir::new("ms-large");
    let mut text = String::from("part,load case,applied,allowable,unit,factor\n");
    for k in 0..300_000 { text += &format!("p{},c{},{},100,MPa,1.5\n", k % 1000, k % 7, 1 + k % 60) }
    text += "end of the table\n";
    let (code, out, err) = run(&t, &text, &[]);
    assert_eq!(code, 0, "{}{err}", &out[..out.len().min(500)]);
    assert!(out.contains("300000 checks: 0 fail, 0 not checked, 300000 pass") && out.contains("and 299800 more"), "{}", &out[..out.len().min(500)]);
    // One bad row among them is found.
    let text = text.replace("p7,c0,8,100", "p7,c0,80,100");
    let (code, out, _) = run(&t, &text, &[]);
    assert_eq!(code, 3, "{}", &out[..out.len().min(500)]);
}

#[test]
fn a_unit_in_the_heading_counts_for_its_cells() {
    let t = TempDir::new("ms-heads");
    // 120 MPa against 200 MPa, and 50 MPa against 7 ksi, each with its own heading.
    let (_, j) = json(&t, "part,load case,Applied (MPa),Allowable [ksi],factor\nbracket,crash,120,200 MPa,1.5\npin,pull,50,7,1\nend of the table\n");
    near(check(&j, "bracket", "crash")["margin"].as_f64().unwrap(), 200. / 180. - 1.);
    assert!((check(&j, "pin", "pull")["margin"].as_f64().unwrap() + 0.03473).abs() < 1e-5, "{j}");
    let refused = |text: &str, why: &str| {
        let (code, out, err) = run(&t, text, &[]);
        assert!(code == 2 && out.is_empty() && err.contains(why), "{out}{err}");
    };
    refused("part,load case,applied (MPa),allowable,unit,factor\na,x,10,20,ksi,1.5\nend of the table\n", "Which one counts is not known");
    refused("part,load case,applied (things),allowable,factor\na,x,10,20,1.5\nend of the table\n", "\"things\" in the heading");
    refused("part,load case,applied (MPa),allowable (MPa),factor (MPa)\na,x,10,20,1.5\nend of the table\n", "\"factor (MPa)\" is not known");
}

// Row 171, a part with no row for a load case: told always, and not fine when --cases names the cases that every part needs.
//   plate: crash 100 against 200 (FS 1) = +1.0; pull 100 against 200 = +1.0. clip: crash only, 100 against 200 = +1.0.
const GRID: &str = "part,load case,applied,allowable,unit,factor\nplate,crash,100,200,MPa,1\nplate,pull,100,200,MPa,1\nclip,crash,100,200,MPa,1\nend of the table\n";

#[test]
fn a_part_with_no_row_for_a_case_is_told_and_with_cases_it_is_not_checked() {
    let t = TempDir::new("ms-grid");
    let (c, out, _) = run(&t, GRID, &[]);
    assert_eq!(c, 0, "{out}");
    assert!(out.contains("clip") && out.contains("no row for load case pull") && out.contains("told only"), "{out}");
    let (c, out, _) = run(&t, GRID, &["--cases", "crash,pull"]);
    assert_eq!(c, 5, "{out}");
    assert!(out.contains("Not checked  clip") && out.contains("it was asked for"), "{out}");
    let (c, out, _) = run(&t, GRID, &["--cases", "crash"]);
    assert_eq!(c, 0, "{out}");
    let (c, out, _) = run(&t, GRID, &["--cases", "crash,pull,fatigue"]);
    assert_eq!(c, 5, "{out}");
    assert!(out.contains("fatigue was asked for"), "{out}");
    let (c, out, err) = run(&t, GRID, &["--cases", "crash,Crash"]);
    assert_eq!(c, 2, "{out}{err}");
    let (c, _, _) = run(&t, GRID, &["--cases"]);
    assert_eq!(c, 2);
    let (c, _, _) = run(&t, GRID, &["--cases", "crash,pull", "--cases", "crash"]);
    assert_eq!(c, 2);
    let (c, _, _) = run(&t, GRID, &["--cases", "crash,,pull"]);
    assert_eq!(c, 2);
    // A failing part still fails first.
    let (c, j) = { let (c, o, e) = run(&t, &GRID.replace("clip,crash,100", "clip,crash,300"), &["--cases", "crash,pull", "--json"]); (c, serde_json::from_str::<serde_json::Value>(&o).unwrap_or_else(|x| panic!("{x}{o}{e}"))) };
    assert_eq!(c, 3);
    assert_eq!(j["by_part"][0]["name"], "clip");
    assert_eq!(j["by_part"][0]["missing_cases"][0], "pull");
}
