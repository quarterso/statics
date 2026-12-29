//! Row 125: `statics requirements REQUIREMENTS.csv`. All numbers and names are made up. By hand:
//!   R-1 tip deflection at most 5 mm, the check says 4.2 mm: PASS, margin 0.8 mm.   R-2 first mode at least 40 Hz, the check says 38 Hz: FAIL, margin -2 Hz.
//!   R-3 mass at most 15 kg, the number is 12.5 kg but the check behind it failed: FAIL.   R-4 typed 180 MPa against at most 250 MPa: PASS, margin 70 MPa.
//!   R-10 typed 12 mm against at most 0.5 in (12.7 mm): margin 0.7 / 25.4 = 0.0275591 in.   R-11 exactly 5 mm against 5 mm: PASS, margin 0.
//!   R-12 5.01 mm against 5 mm: FAIL, margin -0.01 mm.   A mass against a length, a file that is not there, a pointer to nothing, a typed value with no source
//!   and a row with nothing tied to it: Not checked. A real output of `statics balance --json` is traced too: 13 kg against at most 15 kg, margin 2 kg.

mod common;
use common::{check, check_of, close, js, st, TempDir};
use statics::sheet::{Check, Made, Sheet};

const HEAD: &str = "id,requirement,type,limit,file,pointer,result unit,typed value,source\n";

fn setup(t: &TempDir, rows: &str) -> String {
    t.write("beam.json", "{\"result\":\"pass\",\"exit\":0,\"max_deflection_mm\":4.2,\"kg\":7.5,\"text\":\"abc\"}");
    t.write("modal.json", "{\"result\":\"pass\",\"exit\":0,\"first_mode_hz\":38.0}");
    t.write("mass.json", "{\"result\":\"fail\",\"exit\":3,\"total_mass_kg\":12.5}");
    t.write("open.json", "{\"result\":\"not checked\",\"exit\":5,\"total_mass_kg\":12.5}");
    t.write("ok.csv", &format!("{HEAD}{rows}end of the requirements\n")).to_str().unwrap().to_string()
}

fn go(t: &TempDir, rows: &str) -> (i32, serde_json::Value) {
    let f = setup(t, rows);
    js(t, &["requirements", f.as_str()])
}

#[test]
fn each_requirement_is_held_against_the_result_it_is_traced_to_by_hand() {
    let t = TempDir::new("rq-hand");
    let rows = "R-1,tip deflection,max,5 mm,beam.json,/max_deflection_mm,mm,,\nR-2,first mode,min,40 Hz,modal.json,/first_mode_hz,Hz,,\nR-3,mass,max,15 kg,mass.json,/total_mass_kg,kg,,\n\
R-4,stress,max,250 MPa,,,,180 MPa,hand sum on page 4 of the notebook\nR-10,length,max,0.5 in,,,,12 mm,drawing 7\nR-11,at the limit,max,5 mm,,,,5 mm,drawing 7\nR-12,past the limit,max,5 mm,,,,5.01 mm,drawing 7\n";
    let (code, j) = go(&t, rows);
    assert_eq!(code, 3, "{j}");
    let r1 = check(&j, "requirement R-1 tip deflection");
    assert_eq!(r1["result"], "PASS");
    close(r1["margin"].as_f64().unwrap(), 0.8);
    assert_eq!(r1["margin_unit"], "mm");
    let r2 = check(&j, "requirement R-2 first mode");
    assert_eq!(r2["result"], "FAIL");
    close(r2["margin"].as_f64().unwrap(), -2.);
    assert_eq!(r2["margin_unit"], "Hz");
    let r3 = check(&j, "requirement R-3 mass");
    assert_eq!(r3["result"], "FAIL");
    assert!(r3["detail"].as_str().unwrap().contains("the check behind it (mass.json/total_mass_kg) failed"), "{r3}");
    close(check(&j, "requirement R-4 stress")["margin"].as_f64().unwrap(), 70.);
    let r10 = check(&j, "requirement R-10 length");
    assert_eq!(r10["margin_unit"], "in");
    assert!((r10["margin"].as_f64().unwrap() - 0.7 / 25.4).abs() < 1e-9, "{r10}");
    assert_eq!(check_of(&j, "requirement R-11")["result"], "PASS");
    assert_eq!(check_of(&j, "requirement R-11")["margin"].as_f64().unwrap(), 0.);
    let r12 = check_of(&j, "requirement R-12");
    assert_eq!(r12["result"], "FAIL");
    close(r12["margin"].as_f64().unwrap(), -0.01);
    assert_eq!(j["trace"][0]["via"], "beam.json/max_deflection_mm");
}

#[test]
fn missing_results_and_a_unit_of_another_kind_are_not_checked_with_the_reason() {
    let t = TempDir::new("rq-missing");
    let rows = "R-5,wrong kind,max,10 mm,beam.json,/kg,kg,,\nR-6,no file,max,5 mm,nowhere.json,/x,mm,,\nR-7,no pointer target,max,5 mm,beam.json,/nothing,mm,,\nR-8,no source,max,5 mm,,,,4 mm,\n\
R-9,nothing at all,max,5 mm,,,,,\nR-13,text,max,5 mm,beam.json,/text,mm,,\nR-14,two ways,max,5 mm,beam.json,/max_deflection_mm,mm,4 mm,x\nR-15,check not checked,max,15 kg,open.json,/total_mass_kg,kg,,\n";
    let (code, j) = go(&t, rows);
    assert_eq!(code, 5, "{j}");
    for (id, needle) in [("R-5", "a mass"), ("R-6", "nowhere.json is not there"), ("R-7", "/nothing in beam.json is not a number, or is not there"), ("R-8", "name its source"), ("R-9", "no result is tied to it"), ("R-13", "not a number"), ("R-14", "the one or the other"), ("R-15", "was not checked itself")] {
        let c = j["checks"].as_array().unwrap().iter().find(|c| c["check"].as_str().unwrap().starts_with(&format!("requirement {id} "))).unwrap();
        assert_eq!(c["result"], "Not checked", "{id}: {c}");
        assert!(c["detail"].as_str().unwrap().contains(needle), "{id}: {c}");
    }
    // The wrong kind says so in both words.
    let c = check(&j, "requirement R-5 wrong kind");
    assert!(c["detail"].as_str().unwrap().contains("the limit is a length (mm) and the result is a mass (kg)"), "{c}");
}

#[test]
fn a_failure_beats_a_requirement_that_is_not_checked() {
    let t = TempDir::new("rq-order");
    let (code, _) = go(&t, "R-1,a,max,5 mm,beam.json,/max_deflection_mm,mm,,\nR-9,b,max,5 mm,,,,,\n");
    assert_eq!(code, 5);
    let (code, _) = go(&t, "R-2,a,min,40 Hz,modal.json,/first_mode_hz,Hz,,\nR-9,b,max,5 mm,,,,,\n");
    assert_eq!(code, 3);
    let (code, _) = go(&t, "R-1,a,max,5 mm,beam.json,/max_deflection_mm,mm,,\n");
    assert_eq!(code, 0);
}

#[test]
fn temperatures_are_only_held_against_a_limit_in_the_same_unit() {
    let t = TempDir::new("rq-temp");
    let (code, j) = go(&t, "R-1,wall,max,125 C,,,,100 C,test sheet 3\nR-2,wall,max,125 C,,,,400 K,test sheet 3\n");
    assert_eq!(code, 5, "{j}");
    close(check(&j, "requirement R-1 wall")["margin"].as_f64().unwrap(), 25.);
    assert!(check(&j, "requirement R-2 wall")["detail"].as_str().unwrap().contains("write both in one unit"));
}

#[test]
fn a_real_json_output_of_balance_is_traced_and_a_failed_real_output_fails_the_requirement() {
    let t = TempDir::new("rq-real");
    let parts = t.write("p.csv", "part,qty,mass,x,y,z\nA,2,3 kg,100 mm,0 mm,50 mm\nB,1,5 kg,0.3 m,20 mm,0.1 m\nC,4,500 g,10 in,-50 mm,0 mm\nend of the parts\n");
    let (c, out, _) = st(&t, &["balance", parts.to_str().unwrap(), "--json"]);
    assert_eq!(c, 0);
    t.write("bal.json", &out);
    // A centre of gravity answer that failed: a case outside the envelope.
    let env = t.write("e.csv", "weight (kg),cg (mm)\n800,2000\n800,2400\n1200,2500\n1200,2100\nend of the envelope\n");
    let cases = t.write("c.csv", "case,weight (kg),cg (mm)\nhigh,1250,2300\nend of the cases\n");
    let (c, out, _) = st(&t, &["cg", cases.to_str().unwrap(), "--envelope", env.to_str().unwrap(), "--json"]);
    assert_eq!(c, 3);
    t.write("cg.json", &out);
    let (code, j) = go(&t, "R-1,mass,max,15 kg,bal.json,/total_mass_kg,kg,,\nR-2,margin,min,0 mm,cg.json,/checks/0/margin,mm,,\n");
    assert_eq!(code, 3, "{j}");
    let r1 = check(&j, "requirement R-1 mass");
    assert_eq!(r1["result"], "PASS");
    close(r1["margin"].as_f64().unwrap(), 2.);
    let r2 = check(&j, "requirement R-2 margin");
    assert_eq!(r2["result"], "FAIL");
    assert!(r2["detail"].as_str().unwrap().contains("result fail, exit 3"), "{r2}");
}

/// A number inside one check stands or falls with that check, and not with another check of the same file.
#[test]
fn a_number_of_one_check_follows_that_check_only() {
    let t = TempDir::new("rq-one-check");
    let tab = t.write("g.csv", "name,solver (MPa),hand (MPa)\nstress,122,120\nover,140,120\nzero,0.001,0\nend of the table\n");
    let (c, out, _) = st(&t, &["gap", tab.to_str().unwrap(), "--tolerance", "5 percent", "--json"]);
    assert_eq!(c, 3);
    t.write("gap.json", &out);
    let (code, j) = go(&t, "R-1,own check passed,min,1 MPa,gap.json,/checks/0/margin,MPa,,\nR-2,own check failed,min,-100 MPa,gap.json,/checks/1/margin,MPa,,\nR-3,own check open,max,5 MPa,gap.json,/checks/2/margin,MPa,,\nR-4,no check of its own,max,5 MPa,gap.json,/exit,MPa,,\n");
    assert_eq!(code, 3, "{j}");
    for (id, want) in [("R-1", "PASS"), ("R-2", "FAIL"), ("R-3", "Not checked"), ("R-4", "FAIL")] {
        let c = j["checks"].as_array().unwrap().iter().find(|c| c["check"].as_str().unwrap().starts_with(&format!("requirement {id} "))).unwrap();
        assert_eq!(c["result"], want, "{id}: {c}");
    }
}

#[test]
fn bad_input_is_refused_with_a_reason_and_exit_2() {
    let t = TempDir::new("rq-bad");
    let ok = "R-1,a,max,5 mm,beam.json,/max_deflection_mm,mm,,\n";
    for (what, rows, needle) in [
        ("the same number twice", format!("{ok}r-1,b,max,5 mm,beam.json,/max_deflection_mm,mm,,\n"), "is in line 2 too"),
        ("a type that is not max or min", ok.replace(",max,", ",about,"), "about"),
        ("a limit without a unit", ok.replace("5 mm", "5"), "no unit"),
        ("a limit with a unit that is not known", ok.replace("5 mm", "5 parsecs"), "parsecs"),
        ("a limit that is text", ok.replace("5 mm", "big"), "does not begin with a number"),
        ("a limit with a comma", ok.replace("5 mm", "5,5 mm"), "comma"),
        ("NaN as the limit", ok.replace("5 mm", "NaN mm"), "number"),
        ("a blank number", ok.replace("R-1", ""), "blank"),
        ("a file with a path out of the folder", ok.replace("beam.json", "../beam.json"), "beside the requirements file"),
        ("an absolute file", ok.replace("beam.json", "/etc/hosts"), "beside the requirements file"),
        ("a blank type", ok.replace(",max,", ",,"), "not max or min"),
    ] {
        let f = setup(&t, &rows);
        let (code, out, err) = st(&t, &["requirements", f.as_str()]);
        assert_eq!(code, 2, "{what}: {out}{err}");
        assert!(err.contains("refused:") && err.contains(needle), "{what}: {err}");
    }
    let f = t.write("cut.csv", &format!("{HEAD}{ok}"));
    let (c, _, e) = st(&t, &["requirements", f.to_str().unwrap()]);
    assert!(c == 2 && e.contains("may be cut"), "{e}");
    let f = t.write("empty.csv", "");
    let (c, _, e) = st(&t, &["requirements", f.to_str().unwrap()]);
    assert!(c == 2 && e.contains("empty"), "{e}");
    let f = t.write("cols.csv", "id,type\nR-1,max\nend of the requirements\n");
    let (c, _, e) = st(&t, &["requirements", f.to_str().unwrap()]);
    assert!(c == 2 && e.contains("needs the columns"), "{e}");
    let f = t.write("unk.csv", "id,type,limit,colour\nR-1,max,5 mm,red\nend of the requirements\n");
    let (c, _, e) = st(&t, &["requirements", f.to_str().unwrap()]);
    assert!(c == 2 && e.contains("colour"), "{e}");
    let (c, _, e) = st(&t, &["requirements", "nowhere.csv"]);
    assert!(c == 2 && e.contains("nowhere.csv"), "{e}");
}

/// A cantilever of S235, a square bar of 16 mm, with 16.86 N at its end, by hand: I = 16⁴/12 = 5461 mm⁴, δ = F·L³/(3·E·I) = 4.900 mm. Its own
/// weight, 19.7 N spread over the length, bends it 2.15 mm more, so 7.05 mm: a limit of 5 mm is not checked on the sheet.
fn beam_json(t: &TempDir, name: &str, l: &str, limit: &str) -> serde_json::Value {
    let mut c = Check::new("beam");
    for (k, v) in [("how", "0"), ("l", l), ("section", "0"), ("b", "16 mm"), ("h", "16 mm"), ("f", "16.86 N")] {
        c.given.insert(k, v.into());
    }
    c.limits.insert("bend", limit.into());
    let sheet = Sheet { made: Made::known(0), checks: vec![c], ..Sheet::default() };
    let f = t.write(&format!("{name}.check"), &sheet.to_text());
    let (code, out, err) = st(t, &["check", f.to_str().unwrap(), "--json"]);
    t.write(&format!("{name}.json"), &out);
    serde_json::from_str(&out).unwrap_or_else(|x| panic!("{x} (exit {code}): {out}{err}"))
}

fn place(sheet: &serde_json::Value, id: &str) -> usize {
    sheet["checks"][0]["results"].as_array().unwrap().iter().position(|r| r["id"] == id).unwrap()
}

fn traced(t: &TempDir, rows: &str) -> (i32, serde_json::Value) {
    let f = t.write("req.csv", &format!("{HEAD}{rows}end of the requirements\n"));
    js(t, &["requirements", f.to_str().unwrap()])
}

#[test]
fn a_sheet_value_that_was_not_checked_is_not_traced_as_a_pass() {
    let t = TempDir::new("rq-sheet-open");
    let s = beam_json(&t, "open", "1 m", "5 mm");
    assert_eq!(s["limits"][0]["verdict"], "Not checked", "{s}");
    let bend = place(&s, "bend");
    assert!((s["checks"][0]["results"][bend]["value"].as_f64().unwrap() - 0.0049).abs() < 1e-6, "{s}");
    let (code, j) = traced(&t, &format!("R-1,deflection,max,5 mm,open.json,/limits/0/value,mm,,\nR-2,deflection,max,5 mm,open.json,/checks/0/results/{bend}/value,m,,\n"));
    assert_eq!(code, 5, "{j}");
    for id in ["R-1", "R-2"] {
        assert_eq!(check_of(&j, id)["result"], "Not checked", "{j}");
    }
}

#[test]
fn a_result_that_the_sheet_marks_as_not_valid_is_not_traced_as_a_pass() {
    let t = TempDir::new("rq-sheet-short");
    // 60 mm long and 16 mm high: under 5 heights, so beam theory does not hold and the sheet says why_not.
    let s = beam_json(&t, "short", "60 mm", "5 mm");
    let bend = place(&s, "bend");
    assert!(s["checks"][0]["results"][bend]["why_not"].is_string(), "{s}");
    let (code, j) = traced(&t, &format!("R-1,deflection,max,5 mm,short.json,/checks/0/results/{bend}/value,m,,\n"));
    assert_eq!(code, 5, "{j}");
    assert!(check_of(&j, "R-1")["detail"].as_str().unwrap().contains("at least 5 times"), "{j}");
}

#[test]
fn a_sheet_that_failed_fails_the_requirement() {
    let t = TempDir::new("rq-sheet-fail");
    let s = beam_json(&t, "fail", "1 m", "2 mm");
    assert_eq!(s["limits"][0]["verdict"], "FAIL", "{s}");
    let bend = place(&s, "bend");
    let (code, j) = traced(&t, &format!("R-1,deflection,max,10 mm,fail.json,/limits/0/value,mm,,\nR-2,deflection,max,10 mm,fail.json,/checks/0/results/{bend}/value,m,,\n"));
    assert_eq!(code, 3, "{j}");
    for id in ["R-1", "R-2"] {
        assert_eq!(check_of(&j, id)["result"], "FAIL", "{j}");
    }
}

/// The sheet holds its own limit of 10 mm. A requirement of 8 mm is met with the weight too (7.05 mm): PASS with 8 - 4.900 = 3.100 mm. One
/// of 5 mm is not: 4.900 is under it and 7.05 is over it. A result that the sheet held against nothing is not checked.
#[test]
fn a_sheet_that_passed_is_traced_with_what_it_left_out() {
    let t = TempDir::new("rq-sheet-pass");
    let s = beam_json(&t, "pass", "1 m", "10 mm");
    assert_eq!(s["limits"][0]["verdict"], "PASS", "{s}");
    let (bend, stress) = (place(&s, "bend"), place(&s, "stress"));
    let (_, j) = traced(&t, &format!("R-1,a,max,8 mm,pass.json,/limits/0/value,mm,,\nR-2,b,max,8 mm,pass.json,/checks/0/results/{bend}/value,m,,\nR-3,c,max,5 mm,pass.json,/limits/0/value,mm,,\n\
R-4,d,max,5 mm,pass.json,/checks/0/results/{bend}/value,m,,\nR-5,e,max,250 MPa,pass.json,/checks/0/results/{stress}/value,Pa,,\n"));
    for id in ["R-1", "R-2"] {
        let c = check_of(&j, id);
        assert_eq!(c["result"], "PASS", "{j}");
        assert!((c["margin"].as_f64().unwrap() - 3.1).abs() < 1e-3, "{c}");
    }
    for id in ["R-3", "R-4", "R-5"] {
        assert_eq!(check_of(&j, id)["result"], "Not checked", "{id}: {j}");
    }
}

/// Housing 10 ±0.1 less shaft 9 ±0.1 is a gap of 0.8 to 1.2 mm. The sheet holds at least 0.5 mm: both ways of pointing at it are a PASS.
#[test]
fn a_passing_tolerance_stack_is_traced_as_a_pass() {
    let t = TempDir::new("rq-stack");
    let mut c = Check::new(statics::sheet::STACK);
    let row = |name: &str, nominal: &str, dir: &str| statics::stack::Row { name: name.into(), nominal: nominal.into(), plus: "0.1".into(), minus: "0.1".into(), dir: dir.into(), ..Default::default() };
    c.chain = vec![row("housing", "10", "+1"), row("shaft", "9", "-1")];
    c.limits.insert("least", "0.5".into());
    let sheet = Sheet { made: Made::known(0), checks: vec![c], ..Sheet::default() };
    let f = t.write("s.check", &sheet.to_text());
    let (_, out, _) = st(&t, &["check", f.to_str().unwrap(), "--json"]);
    t.write("s.json", &out);
    let s: serde_json::Value = serde_json::from_str(&out).unwrap();
    let at = place(&s, "worst_least");
    let (_, j) = traced(&t, &format!("R-1,gap,min,0.6 mm,s.json,/limits/0/value,mm,,\nR-2,gap,min,0.6 mm,s.json,/checks/0/results/{at}/value,m,,\n"));
    for id in ["R-1", "R-2"] {
        assert_eq!(check_of(&j, id)["result"], "PASS", "{j}");
    }
}

/// QA 23 December: the file says 0.049 m beside the number, the row says mm. By hand: 0.049 m is 49 mm, past 5 mm by 44 mm and
/// inside 100 mm by 51 mm. A PASS needs the row and the file to say one unit, or the row to say none.
#[test]
fn the_unit_that_the_file_states_is_the_one_used() {
    let t = TempDir::new("rq-unit");
    t.write("s.json", "{\"result\":\"pass\",\"exit\":0,\"r\":[{\"value\":0.049,\"unit\":\"m\"}]}");
    let f = t.write("req.csv", &format!("{HEAD}R-1,a,max,5 mm,s.json,/r/0/value,mm,,\nR-2,b,max,5 mm,s.json,/r/0/value,,,\nR-3,c,max,100 mm,s.json,/r/0/value,mm,,\nR-4,d,max,100 mm,s.json,/r/0/value,m,,\nR-5,e,max,100 mm,s.json,/r/0/value,,,\nend of the requirements\n"));
    let (code, j) = js(&t, &["requirements", f.to_str().unwrap()]);
    assert_eq!(code, 3, "{j}");
    for (id, want, margin) in [("R-1", "FAIL", Some(-44.)), ("R-2", "FAIL", Some(-44.)), ("R-3", "Not checked", None), ("R-4", "PASS", Some(51.)), ("R-5", "PASS", Some(51.))] {
        let c = j["checks"].as_array().unwrap().iter().find(|c| c["check"].as_str().unwrap().starts_with(&format!("requirement {id} "))).unwrap();
        assert_eq!(c["result"], want, "{id}: {c}");
        if let Some(m) = margin {
            close(c["margin"].as_f64().unwrap(), m);
        }
    }
    assert!(check_of(&j, "R-3")["detail"].as_str().unwrap().contains("the row says the result is in mm, and s.json says m"), "{j}");
}

/// QA 23 December: a margins table has no "result" at the top. Its part with a row that could not be worked out says so beside
/// the margin, and a formula file says it with its exit code alone.
#[test]
fn a_number_from_a_partly_checked_file_is_no_pass() {
    let t = TempDir::new("rq-partly");
    t.write("m.json", "{\"by_part\":[{\"result\":\"Not checked\",\"lowest_margin\":0.333},{\"result\":\"PASS\",\"lowest_margin\":0.5}],\"exit\":5}");
    t.write("open.json", "{\"formulas\":[{\"value\":2.0}],\"exit\":5}");
    t.write("over.json", "{\"formulas\":[{\"value\":2.0}],\"exit\":3}");
    let f = t.write("req.csv", &format!("{HEAD}R-1,a,min,0.1 1,m.json,/by_part/0/lowest_margin,1,,\nR-2,b,min,0.1 1,m.json,/by_part/1/lowest_margin,1,,\nR-3,c,min,1 mm,open.json,/formulas/0/value,mm,,\nR-4,d,min,1 mm,over.json,/formulas/0/value,mm,,\nend of the requirements\n"));
    let (code, j) = js(&t, &["requirements", f.to_str().unwrap()]);
    assert_eq!(code, 3, "{j}");
    for (id, want) in [("R-1", "Not checked"), ("R-2", "PASS"), ("R-3", "Not checked"), ("R-4", "FAIL")] {
        let c = j["checks"].as_array().unwrap().iter().find(|c| c["check"].as_str().unwrap().starts_with(&format!("requirement {id} "))).unwrap();
        assert_eq!(c["result"], want, "{id}: {c}");
    }
}
