//! Rows 140 and 141: `statics temps EXPORT --margin "10 K" --limits LIMITS.csv`: the peak temperature of each part in a solver export
//! against the limit of that part, with a typed margin. All examples are made up.
//! By hand (checked with a second small script, not with the code under test):
//!   board: values 85.5, 92.25 (at 10 s) and 101 (at 20 s) in C, peak 101 C at node 1, 20 s. Limit 105 C, margin 10 K: 101 + 10 = 111 > 105, FAIL, margin -6 K.
//!   chip: 112.5 and 114 C, peak 114. Limit 125 C: 114 + 10 = 124, PASS, margin 1 K.
//!   case: 60 C in the export and no limit: Not checked. housing: limit 80 C and nothing in the export: Not checked.
//!   Exactly at the limit: peak 95 C, margin 10 K, limit 105 C: PASS with margin 0. Peak 95.001 C: FAIL (-0.001 K).
//!   Units: 221 F is (221 - 32) · 5 / 9 = 105.0 C. 358.15 K is 85.0 C. 185 F is 85 C. A margin of 18 F is 10 K, of 10 C is 10 K.

use std::process::Command;

mod common;
use common::TempDir;

const EXPORT: &str = "part,node,time,Temperature (C)\nboard,1,10 s,85.5\nboard,2,10 s,92.25\nboard,1,20 s,101\nchip,1,10 s,112.5\nchip,2,10 s,114\ncase,1,10 s,60\nend of the export\n";
const LIMITS: &str = "part,limit (C)\nboard,105\nchip,125\nhousing,80\nend of the limits\n";

fn run(t: &TempDir, args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("temps").args(args).current_dir(&t.0).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn json(t: &TempDir, args: &[&str]) -> (i32, serde_json::Value) {
    let mut a = args.to_vec();
    a.push("--json");
    let (c, o, e) = run(t, &a);
    (c, serde_json::from_str(&o).unwrap_or_else(|x| panic!("{x}: {o}{e}")))
}

fn part<'a>(j: &'a serde_json::Value, name: &str) -> &'a serde_json::Value {
    j["parts"].as_array().unwrap().iter().find(|p| p["part"] == name).unwrap_or_else(|| panic!("{name} is not there: {j}"))
}

fn near(a: f64, b: f64) { assert!((a - b).abs() <= 1e-9, "{a} is not {b}") }

fn setup(export: &str, limits: &str) -> TempDir {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let t = TempDir::new(&format!("temps-setup-{}", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    t.write("e.csv", export);
    t.write("l.csv", limits);
    t
}

#[test]
fn many_parts_are_held_each_against_its_own_limit_with_the_margin_by_hand() {
    let t = setup(EXPORT, LIMITS);
    let (c, j) = json(&t, &["e.csv", "--limits", "l.csv", "--margin", "10 K"]);
    assert_eq!(c, 3, "{j}");
    let b = part(&j, "board");
    assert_eq!(b["result"], "FAIL");
    near(b["margin_k"].as_f64().unwrap(), -6.);
    near(b["peak_c"].as_f64().unwrap(), 101.);
    assert_eq!((b["peak_node"].as_str(), b["peak_time"].as_str()), (Some("1"), Some("20 s")));
    near(b["limit_c"].as_f64().unwrap(), 105.);
    let ch = part(&j, "chip");
    assert_eq!(ch["result"], "PASS");
    near(ch["margin_k"].as_f64().unwrap(), 1.);
    assert_eq!(part(&j, "case")["result"], "Not checked");
    assert!(part(&j, "case")["not_checked"].as_str().unwrap().contains("no limit"));
    assert_eq!(part(&j, "housing")["result"], "Not checked");
    assert!(part(&j, "housing")["not_checked"].as_str().unwrap().contains("does not have"));
    near(j["margin_wanted_k"].as_f64().unwrap(), 10.);
    // The failing part comes first in the text, and the text says the margin.
    let (c, out, _) = run(&t, &["e.csv", "--limits", "l.csv", "--margin", "10 K"]);
    assert_eq!(c, 3);
    assert!(out.starts_with("Peak temperature of 4 parts, margin wanted 10 K: 1 fail, 2 not checked, 1 pass"), "{out}");
    assert!(out.contains("[FAIL] board") && out.contains("margin -6 K") && out.contains("[PASS] chip") && out.contains("margin 1 K"), "{out}");
    assert!(out.find("[FAIL] board").unwrap() < out.find("[Not checked]").unwrap() && out.find("[Not checked]").unwrap() < out.find("[PASS] chip").unwrap(), "{out}");
}

#[test]
fn one_part_with_one_limit_typed_passes_fails_and_edge_cases_are_exact() {
    let t = TempDir::new("temps-one");
    t.write("a.csv", "temperature (C)\n80\n95\n90\nend of the export\n");
    let (c, j) = json(&t, &["a.csv", "--limit", "105 C", "--margin", "10 K"]);
    assert_eq!(c, 0, "{j}");
    near(j["parts"][0]["margin_k"].as_f64().unwrap(), 0.);
    t.write("b.csv", "temperature (C)\n80\n95.001\n90\nend of the export\n");
    let (c, j) = json(&t, &["b.csv", "--limit", "105 C", "--margin", "10 K"]);
    assert_eq!(c, 3, "{j}");
    near(j["parts"][0]["margin_k"].as_f64().unwrap(), -0.001);
    // A margin of 0 is a margin that has to be typed.
    let (c, j) = json(&t, &["b.csv", "--limit", "105 C", "--margin", "0 K"]);
    assert_eq!(c, 0, "{j}");
    // Named, with a part column.
    t.write("c.csv", "part,temp [C]\nfin,70\nfin,71\nend of the export\n");
    let (c, j) = json(&t, &["c.csv", "--limit", "FIN=71 C", "--margin", "0 C"]);
    assert_eq!(c, 0, "{j}");
}

#[test]
fn kelvin_celsius_and_fahrenheit_each_with_their_own_zero() {
    let t = TempDir::new("temps-units");
    // 221 F is 105.0 C: exactly at the limit with no margin.
    t.write("f.csv", "part,Temp [F]\nplate,200\nplate,221\nend of the export\n");
    t.write("l.csv", "part,limit\nplate,105 C\nend of the limits\n");
    let (c, j) = json(&t, &["f.csv", "--limits", "l.csv", "--margin", "0 K"]);
    assert_eq!(c, 0, "{j}");
    near(j["parts"][0]["peak_c"].as_f64().unwrap(), 105.);
    // 358.15 K is 85 C. The unit is in each cell here.
    t.write("k.csv", "part,temperature\nplate,358.15 K\nplate,300 K\nend of the export\n");
    t.write("l2.csv", "part,limit\nplate,185 F\nend of the limits\n");
    let (c, j) = json(&t, &["k.csv", "--limits", "l2.csv", "--margin", "0 K"]);
    assert_eq!(c, 0, "{j}");
    near(j["parts"][0]["peak_c"].as_f64().unwrap(), 85.);
    // The same step in F and in C: 18 F is 10 K. 85 + 10 = 95 against 185 F = 85 C: FAIL by 10 K.
    let (c, j) = json(&t, &["k.csv", "--limits", "l2.csv", "--margin", "18 F"]);
    assert_eq!(c, 3, "{j}");
    near(j["parts"][0]["margin_k"].as_f64().unwrap(), -10.);
    let (c, j) = json(&t, &["k.csv", "--limits", "l2.csv", "--margin", "10 C"]);
    assert_eq!(c, 3, "{j}");
    near(j["parts"][0]["margin_k"].as_f64().unwrap(), -10.);
    // The unit may come from --unit: 85 in K is not 85 in C.
    t.write("p.csv", "part,temperature\nplate,358.15\nend of the export\n");
    let (c, j) = json(&t, &["p.csv", "--limits", "l2.csv", "--margin", "0 K", "--unit", "K"]);
    assert_eq!(c, 0, "{j}");
    let (c, j) = json(&t, &["p.csv", "--limits", "l2.csv", "--margin", "0 K", "--unit", "C"]);
    assert_eq!(c, 3, "{j}");
}

#[test]
fn a_plain_text_export_with_spaces_is_read_and_a_row_count_stands_for_the_end_line() {
    let t = TempDir::new("temps-plain");
    t.write("e.txt", "# solver export, made up\npart   Temperature (K)\nshaft 350.5\nshaft 360.25\nhub 340\n");
    t.write("l.csv", "part,limit (C)\nshaft,100\nhub,100\nend of the limits\n");
    let (c, j) = json(&t, &["e.txt", "--limits", "l.csv", "--margin", "5 K", "--rows", "3"]);
    // 360.25 K = 87.1 C; + 5 = 92.1 <= 100: pass with 7.9 K.
    assert_eq!(c, 0, "{j}");
    near(part(&j, "shaft")["margin_k"].as_f64().unwrap(), 100. - (360.25 - 273.15) - 5.);
    // The count is wrong: the file may be cut.
    let (c, _, e) = run(&t, &["e.txt", "--limits", "l.csv", "--margin", "5 K", "--rows", "4"]);
    assert!(c == 2 && e.contains("may be cut"), "{c} {e}");
    // Without an end line and without a count: refused.
    let (c, _, e) = run(&t, &["e.txt", "--limits", "l.csv", "--margin", "5 K"]);
    assert!(c == 2 && e.contains("may be cut") && e.contains("--rows"), "{c} {e}");
}

#[test]
fn a_cut_export_is_refused_and_a_cut_row_is_too() {
    let t = setup(EXPORT, LIMITS);
    t.write("cut.csv", &EXPORT.replace("end of the export\n", ""));
    let (c, _, e) = run(&t, &["cut.csv", "--limits", "l.csv", "--margin", "10 K"]);
    assert!(c == 2 && e.contains("may be cut"), "{c} {e}");
    t.write("cutrow.csv", "part,node,time,Temperature (C)\nboard,1,10 s,85.5\nboard,2,10 s\nend of the export\n");
    let (c, _, e) = run(&t, &["cutrow.csv", "--limits", "l.csv", "--margin", "10 K"]);
    assert!(c == 2 && e.contains("line 3"), "{c} {e}");
}

#[test]
fn twelve_kinds_of_bad_input_are_refused_with_their_line() {
    let t = setup(EXPORT, LIMITS);
    let head = "part,Temperature (C)\n";
    let cases: Vec<(String, &str)> = vec![
        (format!("{head}a,80\na,\nend of the export\n"), "line 3"),
        (format!("{head}a,nan\nend of the export\n"), "line 2"),
        (format!("{head}a,inf\nend of the export\n"), "line 2"),
        (format!("{head}a,hot\nend of the export\n"), "line 2"),
        (format!("{head}a,-300\nend of the export\n"), "absolute zero"),
        (format!("{head}a,80 R\nend of the export\n"), "not K, C or F"),
        ("part,temperature\na,80\nend of the export\n".to_string(), "no unit"),
        (format!("{head}a,85,5\nend of the export\n"), "line 2"),
        (format!("{head},80\nend of the export\n"), "the part is blank"),
        ("part,node,Temperature (C)\na,1,80\na,1,81\nend of the export\n".to_string(), "twice"),
        ("part,node,Temperature (C)\na,,80\nend of the export\n".to_string(), "node is blank"),
        ("part,Temperature (C),Temp (C)\na,80,3\nend of the export\n".to_string(), "there twice"),
        ("part,Temperature (C),Temp\na,80,3\nend of the export\n".to_string(), "twice"),
        (head.to_string() + "end of the export\n", "no row"),
        ("end of the export\n".to_string(), "no heading"),
        (String::new(), "empty"),
        ("part\na\nend of the export\n".to_string(), "temperature"),
    ];
    for (n, (text, want)) in cases.iter().enumerate() {
        t.write("bad.csv", text);
        let (c, _, e) = run(&t, &["bad.csv", "--limits", "l.csv", "--margin", "10 K"]);
        assert!(c == 2 && e.contains(want), "case {n}: {c} {e} (wanted {want})");
    }
}

#[test]
fn bad_limits_and_bad_options_are_refused_and_nothing_is_taken_for_a_missing_value() {
    let t = setup(EXPORT, LIMITS);
    for (text, want) in [
        ("part,limit (C)\nboard,\nend of the limits\n", "blank"),
        ("part,limit (C)\nboard,105\nBoard,110\nend of the limits\n", "two limits"),
        ("part,limit (C)\nboard,105\n", "may be cut"),
        ("part,limit\nboard,105\nend of the limits\n", "no unit"),
        ("part,limit (C)\nboard,hot\nend of the limits\n", "line 2"),
        ("part\nboard\nend of the limits\n", "limit"),
        ("part,limit (K)\nboard,-3\nend of the limits\n", "absolute zero"),
    ] {
        t.write("badl.csv", text);
        let (c, _, e) = run(&t, &["e.csv", "--limits", "badl.csv", "--margin", "10 K"]);
        assert!(c == 2 && e.contains(want), "{c} {e} (wanted {want})");
    }
    for (args, want) in [
        (vec!["e.csv", "--limits", "l.csv"], "margin is not given"),
        (vec!["e.csv", "--limits", "l.csv", "--margin", "10"], "no unit"),
        (vec!["e.csv", "--limits", "l.csv", "--margin", "-5 K"], "below 0"),
        (vec!["e.csv", "--limits", "l.csv", "--margin", "ten K"], "number"),
        (vec!["e.csv", "--margin", "10 K"], "no limit is given"),
        (vec!["e.csv", "--limits", "l.csv", "--limit", "100 C", "--margin", "10 K"], "both given"),
        (vec!["e.csv", "--limits", "l.csv", "--margin", "10 K", "--rows", "x"], "whole number"),
        (vec!["e.csv", "--limits", "l.csv", "--margin", "10 K", "--bogus"], "not known"),
        (vec!["e.csv", "--limit", "100 C", "--margin", "10 K"], "one part"),
        (vec!["e.csv", "--limits", "l.csv", "--margin", "10 K", "--unit", "C"], "--unit is given too"),
        (vec!["nofile.csv", "--limits", "l.csv", "--margin", "10 K"], "nofile.csv"),
        (vec!["--limits", "l.csv", "--margin", "10 K"], "one export file"),
    ] {
        let (c, _, e) = run(&t, &args);
        assert!(c == 2 && e.contains(want), "{args:?}: {c} {e} (wanted {want})");
    }
}

#[test]
fn a_part_that_the_export_has_without_a_limit_and_a_limit_without_a_part_are_never_fine() {
    let t = TempDir::new("temps-gaps");
    t.write("e.csv", "part,Temperature (C)\nonly,50\nend of the export\n");
    t.write("l.csv", "part,limit (C)\nother,100\nend of the limits\n");
    let (c, j) = json(&t, &["e.csv", "--limits", "l.csv", "--margin", "0 K"]);
    assert_eq!(c, 5, "{j}");
    assert_eq!(j["result"], "not checked");
    assert!(j["parts"].as_array().unwrap().iter().all(|p| p["result"] == "Not checked"));
    // A failure still wins over what is not checked.
    t.write("e2.csv", "part,Temperature (C)\nonly,150\nother,90\nthird,10\nend of the export\n");
    t.write("l2.csv", "part,limit (C)\nonly,100\nother,100\nend of the limits\n");
    let (c, _) = json(&t, &["e2.csv", "--limits", "l2.csv", "--margin", "0 K"]);
    assert_eq!(c, 3);
}

// A real solver writes more columns than these (coordinates, flux). They are left out and told; they do not refuse the file.
#[test]
fn other_columns_of_a_solver_are_left_out_and_told() {
    let t = setup("Node Number,X (m),Y (m),part,Temperature (C)\n1,0.1,0.2,board,81\n2,0.3,,board,85\nend of the export\n", "part,limit (C)\nboard,105\nend of the limits\n");
    let (c, out, err) = run(&t, &["e.csv", "--limits", "l.csv", "--margin", "10 K"]);
    assert_eq!(c, 0, "{out}{err}");
    assert!(out.contains("Columns not used: X (m), Y (m)"), "{out}");
    let (_, j) = json(&t, &["e.csv", "--limits", "l.csv", "--margin", "10 K"]);
    near(part(&j, "board")["peak_c"].as_f64().unwrap(), 85.);
    assert_eq!(j["columns_not_used"][1], "Y (m)");
}

// A solve that never ran leaves its start temperature at every node: that is no PASS.
#[test]
fn an_export_with_one_temperature_everywhere_is_not_checked() {
    let t = setup("part,node,Temperature (C)\nboard,1,20\nboard,2,20\nchip,3,20\nend of the export\n", "part,limit (C)\nboard,105\nchip,125\nend of the limits\n");
    let (c, out, _) = run(&t, &["e.csv", "--limits", "l.csv", "--margin", "10 K"]);
    assert_eq!(c, 5, "{out}");
    assert!(out.contains("every value of the export is the same"), "{out}");
    // Over the limit it still fails.
    let (c, out, _) = run(&t, &["e.csv", "--limit", "board=25 C", "--limit", "chip=125 C", "--margin", "10 K"]);
    assert_eq!(c, 3, "{out}");
}
