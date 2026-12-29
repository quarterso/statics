//! Row 151: `statics gap TABLE.csv --tolerance "5 percent"`. All numbers are made up. By hand (the allowed gap is the larger of the percentage of the hand value and the absolute limit):
//!   bracket peak stress: solver 128 MPa, hand 120 MPa: gap 8, allowed 5 percent of 120 = 6: FAIL, margin -2 MPa (the gap is 6.667 percent).
//!   hinge force: solver -3.1 kN, hand 3.0 kN: the signs differ: FAIL whatever the tolerance.
//!   tip deflection: solver 0.0012 m, hand 1.1 mm, absolute limit 0.2 mm: gap 0.1 mm, allowed max(0.055, 0.2) = 0.2 mm: PASS, margin 0.1 mm.
//!   105 against 100 at 5 percent: gap 5, allowed 5: PASS, margin 0. 105.01: margin -0.01.
//!   Solver 0.0125 GPa against hand 12 MPa: 12.5 against 12, gap 0.5 of 0.6 allowed: PASS, margin 0.1 MPa.

mod common;
use common::{check, close, js, st, TempDir};

const TABLE: &str = "name,solver (MPa),hand (MPa),abs limit\nbracket peak stress,128,120,\nhinge force,-3.1 kN,3.0 kN,\ntip deflection,0.0012 m,1.1 mm,0.2 mm\nend of the table\n";

fn go(t: &TempDir, text: &str, more: &[&str]) -> (i32, serde_json::Value) {
    let f = t.write("g.csv", text);
    let mut a = vec!["gap", f.to_str().unwrap()];
    a.extend_from_slice(more);
    js(t, &a)
}

#[test]
fn a_gap_over_the_percentage_fails_a_wrong_sign_always_fails_and_an_absolute_limit_helps_near_zero() {
    let t = TempDir::new("gap-hand");
    let (code, j) = go(&t, "name,solver,hand,abs limit\nbracket peak stress,128 MPa,120 MPa,\nhinge force,-3.1 kN,3.0 kN,\ntip deflection,0.0012 m,1.1 mm,0.2 mm\nend of the table\n", &["--tolerance", "5 percent"]);
    assert_eq!(code, 3, "{j}");
    let s = check(&j, "bracket peak stress");
    assert_eq!(s["result"], "FAIL");
    close(s["margin"].as_f64().unwrap(), -2.);
    assert_eq!(s["margin_unit"], "MPa");
    assert!(s["detail"].as_str().unwrap().contains("6.667 percent of the hand value"), "{s}");
    let f = check(&j, "hinge force");
    assert_eq!(f["result"], "FAIL");
    assert!(f["detail"].as_str().unwrap().contains("the signs differ"), "{f}");
    let (code, j) = go(&t, "name,solver,hand\nhinge force,-3.1 kN,3.0 kN\nend of the table\n", &["--tolerance", "1000 percent"]);
    assert_eq!(code, 3, "{j}");
}

#[test]
fn the_deflection_with_an_absolute_limit_passes_in_the_unit_of_the_hand_value() {
    let t = TempDir::new("gap-abs");
    let (code, j) = go(&t, "name,solver,hand,abs limit\ntip deflection,0.0012 m,1.1 mm,0.2 mm\nend of the table\n", &["--tolerance", "5 percent"]);
    assert_eq!(code, 0, "{j}");
    let d = check(&j, "tip deflection");
    close(d["margin"].as_f64().unwrap(), 0.1);
    assert_eq!(d["margin_unit"], "mm");
    // Without the absolute limit the percentage alone is 0.055 mm: the gap of 0.1 mm fails.
    let (code, j) = go(&t, "name,solver,hand\ntip deflection,0.0012 m,1.1 mm\nend of the table\n", &["--tolerance", "5 percent"]);
    assert_eq!(code, 3, "{j}");
    close(check(&j, "tip deflection")["margin"].as_f64().unwrap(), 0.055 - 0.1);
}

#[test]
fn exactly_at_the_allowed_gap_passes_and_a_hair_past_it_fails() {
    let t = TempDir::new("gap-edge");
    let (code, j) = go(&t, "name,solver (MPa),hand (MPa)\na,105,100\nend of the table\n", &["--tolerance", "5 percent"]);
    assert_eq!(code, 0, "{j}");
    assert!(check(&j, "a")["margin"].as_f64().unwrap().abs() < 1e-9);
    let (code, j) = go(&t, "name,solver (MPa),hand (MPa)\na,105.01,100\nend of the table\n", &["--tolerance", "5 percent"]);
    assert_eq!(code, 3, "{j}");
    close(check(&j, "a")["margin"].as_f64().unwrap(), -0.01);
    let (code, _) = go(&t, "name,solver (MPa),hand (MPa)\na,95,100\nend of the table\n", &["--tolerance", "5 percent"]);
    assert_eq!(code, 0);
    let (code, _) = go(&t, "name,solver (MPa),hand (MPa)\na,94.9,100\nend of the table\n", &["--tolerance", "5 percent"]);
    assert_eq!(code, 3);
}

#[test]
fn a_hand_value_of_zero_needs_an_absolute_limit_and_with_one_it_is_judged_by_it() {
    let t = TempDir::new("gap-zero");
    let (code, j) = go(&t, "name,solver (MPa),hand (MPa),abs limit (MPa)\nz,0.4,0,\nend of the table\n", &["--tolerance", "5 percent"]);
    assert_eq!(code, 5, "{j}");
    assert!(check(&j, "z")["detail"].as_str().unwrap().contains("the hand value is 0"));
    let (code, j) = go(&t, "name,solver (MPa),hand (MPa),abs limit (MPa)\nz,0.4,0,0.5\nend of the table\n", &["--tolerance", "5 percent"]);
    assert_eq!(code, 0, "{j}");
    close(check(&j, "z")["margin"].as_f64().unwrap(), 0.1);
    let (code, j) = go(&t, "name,solver (MPa),hand (MPa),abs limit (MPa)\nz,0.6,0,0.5\nend of the table\n", &["--tolerance", "5 percent"]);
    assert_eq!(code, 3, "{j}");
    close(check(&j, "z")["margin"].as_f64().unwrap(), -0.1);
    // A hand value that is only small is judged by the percentage: 50 percent is over 5.
    let (code, _) = go(&t, "name,solver (MPa),hand (MPa)\nz,0.0015,0.001\nend of the table\n", &["--tolerance", "5 percent"]);
    assert_eq!(code, 3);
}

#[test]
fn units_in_the_heading_or_the_cells_of_other_sizes_and_other_kinds_are_told() {
    let t = TempDir::new("gap-units");
    let (code, j) = go(&t, "name,solver,hand\na,0.0125 GPa,12 MPa\nend of the table\n", &["--tolerance", "5 percent"]);
    assert_eq!(code, 0, "{j}");
    close(check(&j, "a")["margin"].as_f64().unwrap(), 0.1);
    let (code, j) = go(&t, "name,solver (psi),hand (psi)\na,14500,14000\nend of the table\n", &["--tolerance", "5 percent"]);
    assert_eq!(code, 0, "{j}");
    close(check(&j, "a")["margin"].as_f64().unwrap(), 200.);
    assert_eq!(check(&j, "a")["margin_unit"], "psi");
    let (code, j) = go(&t, "name,solver,hand\na,12 MPa,3 kN\nb,12 MPa,12 MPa\nend of the table\n", &["--tolerance", "5 percent"]);
    assert_eq!(code, 5, "{j}");
    assert!(check(&j, "a")["detail"].as_str().unwrap().contains("a pressure or stress (MPa) and the hand value is a force (kN)"), "{j}");
    assert_eq!(check(&j, "b")["result"], "PASS");
    // No unit anywhere, and a blank cell: that row only is Not checked.
    let (code, j) = go(&t, "name,solver,hand\na,12,12 MPa\nb,,12 MPa\nc,12 MPa,12 MPa\nend of the table\n", &["--tolerance", "5 percent"]);
    assert_eq!(code, 5, "{j}");
    assert!(check(&j, "a")["detail"].as_str().unwrap().contains("has no unit"));
    assert!(check(&j, "b")["detail"].as_str().unwrap().contains("blank"));
    assert_eq!(check(&j, "c")["result"], "PASS");
}

#[test]
fn a_temperature_needs_an_absolute_limit_because_a_percentage_of_it_means_nothing() {
    let t = TempDir::new("gap-temp");
    let (code, j) = go(&t, "name,solver,hand,abs limit\nwall,92 C,90 C,3 K\nroof,92 C,90 C,\nend of the table\n", &["--tolerance", "5 percent"]);
    assert_eq!(code, 5, "{j}");
    close(check(&j, "wall")["margin"].as_f64().unwrap(), 1.);
    assert!(check(&j, "roof")["detail"].as_str().unwrap().contains("no zero of its own"));
}

#[test]
fn a_solver_export_with_other_columns_is_read_and_the_left_out_columns_are_told() {
    let t = TempDir::new("gap-export");
    let (code, out, _) = {
        let f = t.write("e.csv", "name;node;x;solver (MPa);hand (MPa)\nroot;1;0.5;100;99\ntip;2;0.9;50;52\n");
        st(&t, &["gap", f.to_str().unwrap(), "--tolerance", "5 percent", "--rows", "2"])
    };
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Columns left out, not wanted here: node, x"), "{out}");
    assert!(out.contains("[PASS] root") && out.contains("[PASS] tip") && out.contains("Result: pass"), "{out}");
}

#[test]
fn bad_input_is_refused_with_a_reason_and_exit_2() {
    let t = TempDir::new("gap-bad");
    let ok = "name,solver (MPa),hand (MPa)\na,10,10\nend of the table\n";
    for (what, text, more, needle) in [
        ("no tolerance", ok.to_string(), vec![], "--tolerance"),
        ("a tolerance without the word percent", ok.to_string(), vec!["--tolerance", "5"], "percent"),
        ("a negative tolerance", ok.to_string(), vec!["--tolerance", "-5 percent"], "below 0"),
        ("a cut table", ok.replace("end of the table\n", ""), vec!["--tolerance", "5 percent"], "may be cut"),
        ("a name twice", ok.replace("end of", "A,11,10\nend of"), vec!["--tolerance", "5 percent"], "is in line 2 too"),
        ("NaN as the solver value", ok.replace("a,10,10", "a,NaN,10"), vec!["--tolerance", "5 percent"], "not a finite number"),
        ("text as the hand value", ok.replace("a,10,10", "a,10,about ten"), vec!["--tolerance", "5 percent"], "line 2"),
        ("a unit that is not known", ok.replace("a,10,10", "a,10 parsecs,10"), vec!["--tolerance", "5 percent"], "parsecs"),
        ("a blank name", ok.replace("a,10,10", ",10,10"), vec!["--tolerance", "5 percent"], "blank"),
        ("no hand column", "name,solver (MPa)\na,10\nend of the table\n".to_string(), vec!["--tolerance", "5 percent"], "needs the columns"),
        ("a decimal comma", ok.replace("a,10,10", "a,1,5,10"), vec!["--tolerance", "5 percent"], "comma"),
        ("the same column twice", "name,solver (MPa),solver (MPa),hand (MPa)\na,1,2,3\nend of the table\n".to_string(), vec!["--tolerance", "5 percent"], "twice"),
        ("an empty table", String::new(), vec!["--tolerance", "5 percent"], "empty"),
        ("a row count that is wrong", ok.to_string(), vec!["--tolerance", "5 percent", "--rows", "3"], "3 rows were said"),
        ("a row count of 0", ok.to_string(), vec!["--tolerance", "5 percent", "--rows", "0"], "--rows"),
        ("a heading and no row", "name,solver (MPa),hand (MPa)\nend of the table\n".to_string(), vec!["--tolerance", "5 percent"], "no row"),
    ] {
        let f = t.write("b.csv", &text);
        let mut a = vec!["gap", f.to_str().unwrap()];
        a.extend(more);
        let (code, out, err) = st(&t, &a);
        assert_eq!(code, 2, "{what}: {out}{err}");
        assert!(err.contains("refused:") && err.contains(needle), "{what}: {err}");
    }
}
