//! Row 172: `statics envelope CASES.csv --limits LIMITS.csv`, the critical load case at each location. Sums by hand (checked with python3 `min` and `max`):
//!   beam 1, kN: dead 12.5, wind -30.2, live 28.0: smallest -30.2 (wind), largest 28.0 (live). Limits -40 to 30: margins 9.8 and 2.0, so 2.0 PASS.
//!   beam 2, kN: dead 5.0, wind 8.0, live 41.0: largest 41.0 (live) against 40: margin -1.0, FAIL.
//!   beam 3, kN: dead 1.0, wind 2.0 and no live row: Not checked (it lacks live), unless the values that are there already fail.
//! A limit in N (60000 N against 41 kN) is converted: 60 kN, margin 19.0.

mod common;
use common::{cmd_json, cmd_run, near, num, refused, TempDir};

const CASES: &str = "location,case,value (kN)\nbeam 1,dead,12.5\nbeam 1,wind,-30.2\nbeam 1,live,28.0\nbeam 2,dead,5.0\nbeam 2,wind,8.0\nbeam 2,live,41.0\nend of the cases\n";
const LIMITS: &str = "location,minimum (kN),maximum (kN)\nbeam 1,-40,30\nbeam 2,0,40\nend of the limits\n";

fn run(t: &TempDir, cases: &str, limits: Option<&str>, more: &[&str]) -> (i32, serde_json::Value) {
    let mut a: Vec<String> = vec![];
    if let Some(l) = limits {
        let p = t.write("limits.csv", l);
        a.push("--limits".into());
        a.push(p.to_string_lossy().into_owned());
    }
    a.extend(more.iter().map(|s| s.to_string()));
    let r: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    cmd_json(t, "envelope", "cases.csv", cases, &r)
}

fn place<'a>(j: &'a serde_json::Value, name: &str) -> &'a serde_json::Value {
    j["locations"].as_array().unwrap().iter().find(|p| p["location"] == name).unwrap_or_else(|| panic!("no location {name}: {j}"))
}

#[test]
fn the_critical_case_and_the_margin_at_each_location() {
    let t = TempDir::new("env-basic");
    let (c, j) = run(&t, CASES, Some(LIMITS), &[]);
    assert_eq!(c, 3, "{j}");
    let b1 = place(&j, "beam 1");
    near(num(&b1["smallest"]), -30.2, 1e-12);
    assert_eq!(b1["smallest_case"], "wind");
    near(num(&b1["largest"]), 28.0, 1e-12);
    assert_eq!(b1["largest_case"], "live");
    assert_eq!(b1["result"], "PASS");
    near(num(&b1["margin"]), 2.0, 1e-9);
    let b2 = place(&j, "beam 2");
    assert_eq!(b2["result"], "FAIL");
    near(num(&b2["margin"]), -1.0, 1e-9);
    assert_eq!(b2["largest_case"], "live");
    assert_eq!(j["unit"], "kN");
    let (c, text, _) = cmd_run(&t, "envelope", "cases.csv", CASES, &["--limits", t.0.join("limits.csv").to_str().unwrap()]);
    assert_eq!(c, 3);
    assert!(text.contains("[FAIL] location beam 2") && text.contains("[PASS] location beam 1") && text.contains("(margin 2 kN)"), "{text}");
    // The worst comes first.
    assert!(text.find("beam 2").unwrap() < text.find("beam 1").unwrap(), "{text}");
}

#[test]
fn a_location_that_lacks_a_case_is_not_checked_and_never_left_out() {
    let t = TempDir::new("env-missing");
    let cases = CASES.replace("end of the cases", "beam 3,dead,1.0\nbeam 3,wind,2.0\nend of the cases");
    let limits = LIMITS.replace("end of the limits", "beam 3,-5,5\nend of the limits");
    let (c, j) = run(&t, &cases, Some(&limits), &[]);
    assert_eq!(c, 3, "{j}");
    let b3 = place(&j, "beam 3");
    assert_eq!(b3["result"], "Not checked");
    assert_eq!(b3["cases_missing"][0], "live");
    assert!(b3["not_checked"].as_str().unwrap().contains("live"), "{b3}");
    // Without the failing beam 2 the answer is 5, not 0.
    let ok = cases.replace("beam 2,live,41.0", "beam 2,live,31.0");
    let (c, j) = run(&t, &ok, Some(&limits), &[]);
    assert_eq!(c, 5, "{j}");
    // A location that fails on the values that are there fails all the same.
    let bad = cases.replace("beam 3,wind,2.0", "beam 3,wind,9.0");
    let (c, j) = run(&t, &bad, Some(&limits), &[]);
    assert_eq!(c, 3, "{j}");
    let b3 = place(&j, "beam 3");
    assert_eq!(b3["result"], "FAIL");
    assert!(b3["detail"].as_str().unwrap().contains("no value in case live"), "{b3}");
}

#[test]
fn the_named_cases_must_all_be_there_and_no_other_case_may_be() {
    let t = TempDir::new("env-cases");
    let ok = CASES.replace("beam 2,live,41.0", "beam 2,live,31.0");
    let (c, j) = run(&t, &ok, Some(LIMITS), &[]);
    assert_eq!(c, 0, "{j}");
    // A case that no row has: every location lacks it.
    let (c, j) = run(&t, &ok, Some(LIMITS), &["--cases", "dead,wind,live,seismic"]);
    assert_eq!(c, 5, "{j}");
    assert_eq!(place(&j, "beam 1")["result"], "Not checked");
    assert_eq!(place(&j, "beam 1")["cases_missing"][0], "seismic");
    // A case in the file that is not in the list is refused, with its line.
    let (c, _, err) = cmd_run(&t, "envelope", "cases.csv", &ok, &["--limits", t.0.join("limits.csv").to_str().unwrap(), "--cases", "dead,wind"]);
    assert_eq!(c, 2);
    assert!(err.contains("line 4") && err.contains("not in --cases"), "{err}");
    // Capital letters do not matter.
    let (c, j) = run(&t, &ok, Some(LIMITS), &["--cases", "DEAD, Wind, live"]);
    assert_eq!(c, 0, "{j}");
}

#[test]
fn exactly_at_the_limit_passes_and_just_past_it_fails() {
    let t = TempDir::new("env-edge");
    let one = "location,case,value (kN)\nA,c1,28.0\nA,c2,-3.0\nend of the cases\n";
    let (c, j) = run(&t, one, Some("location,minimum (kN),maximum (kN)\nA,-3.0,28.0\nend of the limits\n"), &[]);
    assert_eq!(c, 0, "{j}");
    assert_eq!(place(&j, "A")["margin"], 0.0);
    let (c, j) = run(&t, one, Some("location,minimum (kN),maximum (kN)\nA,-3.0,27.999999\nend of the limits\n"), &[]);
    assert_eq!(c, 3, "{j}");
    let (c, j) = run(&t, one, Some("location,minimum (kN),maximum (kN)\nA,-2.999999,28.0\nend of the limits\n"), &[]);
    assert_eq!(c, 3, "{j}");
    // Only a maximum: a column of the limits may be left out.
    let (c, j) = run(&t, one, Some("location,maximum (kN)\nA,28.0\nend of the limits\n"), &[]);
    assert_eq!(c, 0, "{j}");
}

#[test]
fn a_location_without_a_limit_and_a_limit_without_a_location_are_not_checked() {
    let t = TempDir::new("env-nolimit");
    let ok = CASES.replace("beam 2,live,41.0", "beam 2,live,31.0");
    let (c, j) = run(&t, &ok, Some("location,minimum (kN),maximum (kN)\nbeam 1,-40,30\nend of the limits\n"), &[]);
    assert_eq!(c, 5, "{j}");
    assert_eq!(place(&j, "beam 2")["result"], "Not checked");
    assert!(place(&j, "beam 2")["not_checked"].as_str().unwrap().contains("no row in the limits"), "{j}");
    let (c, j) = run(&t, &ok, Some("location,minimum (kN),maximum (kN)\nbeam 1,-40,30\nbeam 2,0,40\nbeam 9,0,1\nend of the limits\n"), &[]);
    assert_eq!(c, 5, "{j}");
    assert_eq!(j["limits_without_location"][0]["line"], 4);
    // No limits file at all: every location is Not checked, the values are told.
    let (c, j) = run(&t, &ok, None, &[]);
    assert_eq!(c, 5, "{j}");
    near(num(&place(&j, "beam 1")["smallest"]), -30.2, 1e-12);
}

#[test]
fn units_are_converted_and_never_guessed() {
    let t = TempDir::new("env-units");
    // 41 kN against 60 000 N: margin 19 kN.
    let (c, j) = run(&t, CASES, Some("location,minimum (N),maximum (N)\nbeam 1,-40000,30000\nbeam 2,-100000,60000\nend of the limits\n"), &[]);
    assert_eq!(c, 0, "{j}");
    near(num(&place(&j, "beam 2")["margin"]), 19.0, 1e-9);
    // The unit may come from --unit for both files.
    let plain = "location,case,value\nA,x,1\nA,y,2\nend of the cases\n";
    let (c, j) = run(&t, plain, Some("location,maximum\nA,3\nend of the limits\n"), &["--unit", "kN"]);
    assert_eq!(c, 0, "{j}");
    assert_eq!(j["unit"], "kN");
    // A pound-force against newtons works the same way.
    let (c, j) = run(&t, "location,case,value (lbf)\nA,x,100\nend of the cases\n", Some("location,maximum (N)\nA,444.82216\nend of the limits\n"), &[]);
    assert_eq!(c, 3, "{j}");
    let (c, j) = run(&t, "location,case,value (lbf)\nA,x,100\nend of the cases\n", Some("location,maximum (N)\nA,444.8222\nend of the limits\n"), &[]);
    assert_eq!(c, 0, "{j}");
}

#[test]
fn bad_input_is_refused_with_the_line() {
    let t = TempDir::new("env-bad");
    let lim = t.write("limits.csv", LIMITS);
    let l = lim.to_str().unwrap().to_string();
    let go = |text: &str, words: &[&str]| refused(&t, "envelope", text, &["--limits", &l], words);
    go("", &["empty"]);
    go("location,case,value (kN)\nA,x,1\n", &["cut"]);
    go("location,case,value (kN)\nend of the cases\n", &["no row"]);
    go("location,case,value (kN)\nA,x,\nend of the cases\n", &["line 2", "blank"]);
    go("location,case,value (kN)\nA,x,abc\nend of the cases\n", &["line 2", "not a number"]);
    go("location,case,value (kN)\nA,x,NaN\nend of the cases\n", &["line 2", "not a number"]);
    go("location,case,value (kN)\nA,x,inf\nend of the cases\n", &["line 2", "not a number"]);
    go("location;case;value (kN)\nA;x;1,5\nend of the cases\n", &["line 2", "comma"]);
    go("location,case,value (kN)\nA,x,1\nA,x,2\nend of the cases\n", &["line 3", "twice", "line 2"]);
    go("location,case,value (kN)\nA,x,1\na,X,1\nend of the cases\n", &["twice"]);
    go("location,case,value (kN)\n,x,1\nend of the cases\n", &["line 2", "location is blank"]);
    go("location,case,value (kN)\nA,,1\nend of the cases\n", &["line 2", "case is blank"]);
    go("location,case,value (kN),colour\nA,x,1,red\nend of the cases\n", &["colour", "not known"]);
    go("location,value (kN)\nA,1\nend of the cases\n", &["case", "missing"]);
    go("location,case,value\nA,x,1\nend of the cases\n", &["unit", "not said"]);
    go("location,case,value (kN)\nA,x,1,2\nend of the cases\n", &["cells"]);
    go("location,case,value (furlong)\nA,x,1\nend of the cases\n", &["unit"]);
    // The limits.
    let c = "location,case,value (kN)\nA,x,1\nend of the cases\n";
    let lim_bad = |text: &str, words: &[&str]| {
        let p = t.write("l2.csv", text);
        refused(&t, "envelope", c, &["--limits", p.to_str().unwrap()], words)
    };
    lim_bad("location,minimum (kN),maximum (kN)\nA,5,1\nend of the limits\n", &["line 2", "above its maximum"]);
    lim_bad("location,minimum (kN),maximum (kN)\nA,,1\nend of the limits\n", &["line 2", "blank"]);
    lim_bad("location,minimum (kN),maximum (kN)\nA,0,1\nA,0,2\nend of the limits\n", &["line 3", "two limit rows"]);
    lim_bad("location,minimum (kN),maximum (kN)\nA,0,1\n", &["cut"]);
    lim_bad("location,maximum (mm)\nA,1\nend of the limits\n", &["do not match"]);
    lim_bad("location,minimum (kN),maximum (N)\nA,0,1\nend of the limits\n", &["different units"]);
    lim_bad("location\nA\nend of the limits\n", &["neither"]);
    // Both a heading unit and --unit; an option that is not known; two files; no file.
    refused(&t, "envelope", c, &["--unit", "kN", "--limits", &l], &["unit in the heading"]);
    refused(&t, "envelope", c, &["--colour"], &["not known"]);
    refused(&t, "envelope", c, &["--limits", "/nonexistent/limits.csv"], &["limits.csv"]);
    refused(&t, "envelope", c, &["--cases", "a,,b", "--limits", &l], &["empty name"]);
    refused(&t, "envelope", c, &["--cases", "x,X", "--limits", &l], &["twice"]);
    let (code, _, err) = cmd_run(&t, "envelope", "a.csv", c, &["extra.csv"]);
    assert_eq!(code, 2, "{err}");
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_statics")).arg("envelope").output().unwrap();
    assert_eq!(o.status.code(), Some(2));
}
