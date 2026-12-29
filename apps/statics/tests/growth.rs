//! Row 231: `statics growth ESTIMATES.csv --growth ... --target ... --reserve ...`. All examples are made up. By hand, and again with python3:
//!   Allowance (typed): estimated 10 percent, calculated 5 percent, weighed 1 percent.
//!   2026-01-10: wing 400 estimated, fuselage 600 estimated, engine 300 calculated: 440 + 660 + 315 = 1415 kg with growth (1300 without).
//!   2026-03-05: wing 420 calc., fuselage 610 calc., engine 310 weighed, gear 90 est.: 441 + 640.5 + 313.1 + 99 = 1493.6 kg (1430 without).
//!   2026-06-01: wing 430 weighed, engine 312 weighed, gear 95 calc.: 434.3 + 315.12 + 99.75 = 849.17 kg; the fuselage has no estimate: it is told,
//!   and with its last estimate (610 · 1.05 = 640.5) the total would be 1489.67 kg. The 849.17 is not the total.
//!   With a fuselage of 605 weighed on that date (611.05) the total is 1460.22 kg (1442 without growth).
//!   Target 1500, reserve 50: against the target margin 39.78; with the reserve held back the limit is 1450: margin -10.22, FAIL.

use std::process::Command;

mod common;
use common::{check, close, js, st, TempDir};

const ROWS: &str = "date,item,maturity,mass (kg)\n2026-01-10,wing,estimated,400\n2026-01-10,fuselage,estimated,600\n2026-01-10,engine,calculated,300\n\
2026-03-05,wing,calculated,420\n2026-03-05,fuselage,calculated,610\n2026-03-05,engine,weighed,310\n2026-03-05,gear,estimated,90\n\
2026-06-01,wing,weighed,430\n2026-06-01,engine,weighed,312\n2026-06-01,gear,calculated,95\n";
const G: &str = "estimated=10 percent,calculated=5 percent,weighed=1 percent";

fn file(t: &TempDir, rows: &str) -> String {
    t.write("g.csv", &format!("{rows}end of the estimates\n")).to_str().unwrap().to_string()
}

fn run(t: &TempDir, rows: &str, target: &str, reserve: &str, extra: &[&str]) -> (i32, String, String) {
    let f = file(t, rows);
    let mut a = vec!["growth", f.as_str(), "--growth", G, "--target", target, "--reserve", reserve];
    a.extend_from_slice(extra);
    st(t, &a)
}

fn runj(t: &TempDir, rows: &str, target: &str, reserve: &str, extra: &[&str]) -> (i32, serde_json::Value) {
    let f = file(t, rows);
    let mut a = vec!["growth", f.as_str(), "--growth", G, "--target", target, "--reserve", reserve];
    a.extend_from_slice(extra);
    js(t, &a)
}

#[test]
fn the_trend_by_date_by_hand_and_a_missing_item_is_told_and_not_counted_as_0() {
    let t = TempDir::new("gr-trend");
    let (code, j) = runj(&t, ROWS, "1500 kg", "20 kg", &[]);
    assert_eq!(code, 5, "{j}");
    let tr = j["trend"].as_array().unwrap();
    assert_eq!(tr.len(), 3);
    close(tr[0]["total_with_growth"].as_f64().unwrap(), 1415.);
    close(tr[0]["mass_without_growth"].as_f64().unwrap(), 1300.);
    close(tr[1]["total_with_growth"].as_f64().unwrap(), 1493.6);
    close(tr[2]["total_with_growth"].as_f64().unwrap(), 849.17);
    close(tr[2]["total_with_missing_carried"].as_f64().unwrap(), 1489.67);
    assert!(tr[2]["missing"][0].as_str().unwrap().starts_with("fuselage (last estimate 2026-03-05"), "{}", tr[2]);
    assert!(tr[0]["missing"].as_array().unwrap().is_empty() && tr[1]["missing"].as_array().unwrap().is_empty());
    for c in j["checks"].as_array().unwrap() {
        assert_eq!(c["result"], "Not checked", "{c}");
        assert!(c["detail"].as_str().unwrap().contains("1490"), "{c}");
    }
}

#[test]
fn what_is_there_already_over_the_target_fails_even_when_an_item_is_missing() {
    let t = TempDir::new("gr-lower");
    let (code, j) = runj(&t, ROWS, "800 kg", "0 kg", &[]);
    assert_eq!(code, 3, "{j}");
    let c = check(&j, "against the target, on 2026-06-01");
    assert_eq!(c["result"], "FAIL");
    close(c["margin"].as_f64().unwrap(), -49.17);
    assert!(c["detail"].as_str().unwrap().contains("1 item is missing"), "{c}");
}

#[test]
fn a_whole_last_date_is_held_against_the_target_and_the_reserve() {
    let t = TempDir::new("gr-whole");
    let rows = format!("{ROWS}2026-06-01,fuselage,weighed,605\n");
    let (code, j) = runj(&t, &rows, "1500 kg", "50 kg", &[]);
    assert_eq!(code, 3, "{j}");
    let a = check(&j, "against the target, on 2026-06-01");
    assert_eq!(a["result"], "PASS");
    close(a["margin"].as_f64().unwrap(), 39.78);
    let r = check(&j, "with the reserve held back, on 2026-06-01");
    assert_eq!(r["result"], "FAIL");
    close(r["margin"].as_f64().unwrap(), -10.22);
    assert_eq!(j["trend"][2]["missing"].as_array().unwrap().len(), 0);
    close(j["trend"][2]["total_with_growth"].as_f64().unwrap(), 1460.22);
    let (code, _) = runj(&t, &rows, "1500 kg", "20 kg", &[]);
    assert_eq!(code, 0);
}

#[test]
fn exactly_at_the_limit_passes_and_a_hundredth_of_a_kilogram_past_it_fails() {
    let t = TempDir::new("gr-edge");
    let rows = format!("{ROWS}2026-06-01,fuselage,weighed,605\n");
    let (code, j) = runj(&t, &rows, "1460.22 kg", "0 kg", &[]);
    assert_eq!(code, 0, "{j}");
    assert!(check(&j, "against the target, on 2026-06-01")["margin"].as_f64().unwrap().abs() < 1e-9);
    let (code, j) = runj(&t, &rows, "1460.2 kg", "0 kg", &[]);
    assert_eq!(code, 3, "{j}");
    close(check(&j, "against the target, on 2026-06-01")["margin"].as_f64().unwrap(), -0.02);
}

#[test]
fn pounds_in_the_heading_or_the_option_are_told_back_in_kilograms() {
    let t = TempDir::new("gr-lb");
    // 220.462262185 lb is 100 kg; weighed, 1 percent: 101 kg.
    let f = t.write("lb.csv", "date,item,maturity,mass (lb)\n2026-02-01,box,weighed,220.462262185\nend of the estimates\n");
    let (code, j) = js(&t, &["growth", f.to_str().unwrap(), "--growth", G, "--target", "150 kg", "--reserve", "0 kg"]);
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["mass_unit"], "kg");
    close(j["trend"][0]["total_with_growth"].as_f64().unwrap(), 101.);
    close(check(&j, "against the target, on 2026-02-01")["margin"].as_f64().unwrap(), 49.);
    let f = t.write("opt.csv", "date,item,maturity,mass\n2026-02-01,box,weighed,220.462262185 lb\n2026-02-01,lid,weighed,1 kg\nend of the estimates\n");
    let (code, j) = js(&t, &["growth", f.to_str().unwrap(), "--growth", G, "--target", "150 kg", "--reserve", "0 kg"]);
    assert_eq!(code, 0, "{j}");
    close(j["trend"][0]["total_with_growth"].as_f64().unwrap(), 102.01);
    let f = t.write("opt2.csv", "date,item,maturity,mass\n2026-02-01,box,weighed,220.462262185\nend of the estimates\n");
    let (code, j) = js(&t, &["growth", f.to_str().unwrap(), "--growth", G, "--target", "150 kg", "--reserve", "0 kg", "--mass-unit", "lb"]);
    assert_eq!(code, 0, "{j}");
    close(j["trend"][0]["total_with_growth"].as_f64().unwrap(), 101.);
}

#[test]
fn a_maturity_that_goes_back_is_told_and_the_text_names_the_missing_item() {
    let t = TempDir::new("gr-text");
    let rows = "date,item,maturity,mass (kg)\n2026-01-10,wing,weighed,400\n2026-01-10,tail,weighed,50\n2026-02-10,wing,estimated,410\nend of the estimates\n";
    let (code, out, _) = {
        let f = t.write("g.csv", rows);
        st(&t, &["growth", f.to_str().unwrap(), "--growth", G, "--target", "600 kg", "--reserve", "10 kg"])
    };
    assert_eq!(code, 5, "{out}");
    assert!(out.contains("Note: wing: the maturity goes back from weighed (2026-01-10) to estimated (2026-02-10)"), "{out}");
    assert!(out.contains("missing on 2026-02-10: tail (last estimate 2026-01-10, 50 kg)"), "{out}");
    assert!(out.contains("Result: not checked"), "{out}");
}

#[test]
fn bad_input_is_refused_with_a_reason_and_exit_2() {
    let t = TempDir::new("gr-bad");
    let one = "date,item,maturity,mass (kg)\n2026-01-10,wing,weighed,400\n";
    let many: [(&str, String, &str); 14] = [
        ("an impossible day", one.replace("2026-01-10", "2026-02-30"), "calendar"),
        ("a month 13", one.replace("2026-01-10", "2026-13-01"), "calendar"),
        ("a date in another form", one.replace("2026-01-10", "10/01/2026"), "not a date"),
        ("a maturity that is not known", one.replace("weighed", "guessed"), "maturity"),
        ("a blank mass", one.replace("400", ""), "blank"),
        ("a negative mass", one.replace("400", "-400"), "negative"),
        ("NaN as the mass", one.replace("400", "NaN"), "line 2"),
        ("text as the mass", one.replace("400", "heavy"), "line 2"),
        ("a decimal comma", one.replace("400", "400,5"), "comma"),
        ("no unit anywhere", one.replace(" (kg)", ""), "no unit"),
        ("a length as the mass", one.replace("400", "400 mm"), "line 2"),
        ("the same item twice on a date", format!("{one}2026-01-10,Wing,weighed,401\n"), "line 2"),
        ("an unknown column", one.replace("mass (kg)", "mass (kg),colour").replace("400", "400,red"), "colour"),
        ("a blank item", one.replace("wing", ""), "blank"),
    ];
    for (what, rows, needle) in many {
        let (code, out, err) = run(&t, &rows, "1500 kg", "10 kg", &[]);
        assert_eq!(code, 2, "{what}: {out}{err}");
        assert!(err.contains("refused:") && err.contains(needle), "{what}: {err}");
    }
    // A cut file, and an empty file.
    let f = t.write("cut.csv", one);
    let (c, _, e) = st(&t, &["growth", f.to_str().unwrap(), "--growth", G, "--target", "1 kg", "--reserve", "0 kg"]);
    assert!(c == 2 && e.contains("may be cut"), "{e}");
    let f = t.write("empty.csv", "");
    let (c, _, e) = st(&t, &["growth", f.to_str().unwrap(), "--growth", G, "--target", "1 kg", "--reserve", "0 kg"]);
    assert!(c == 2 && e.contains("empty"), "{e}");
    let f = file(&t, one);
    for (what, args, needle) in [
        ("no growth", vec!["growth", f.as_str(), "--target", "1500 kg", "--reserve", "0 kg"], "--growth is needed"),
        ("a class without an allowance", vec!["growth", f.as_str(), "--growth", "estimated=10 percent,calculated=5 percent", "--target", "1500 kg", "--reserve", "0 kg"], "weighed"),
        ("an allowance without the word percent", vec!["growth", f.as_str(), "--growth", "estimated=10,calculated=5 percent,weighed=1 percent", "--target", "1500 kg", "--reserve", "0 kg"], "percent"),
        ("a negative allowance", vec!["growth", f.as_str(), "--growth", "estimated=-10 percent,calculated=5 percent,weighed=1 percent", "--target", "1500 kg", "--reserve", "0 kg"], "from 0"),
        ("an unknown class", vec!["growth", f.as_str(), "--growth", "guessed=10 percent,calculated=5 percent,weighed=1 percent", "--target", "1500 kg", "--reserve", "0 kg"], "guessed"),
        ("no target", vec!["growth", f.as_str(), "--growth", G, "--reserve", "0 kg"], "--target"),
        ("no reserve", vec!["growth", f.as_str(), "--growth", G, "--target", "1500 kg"], "--reserve"),
        ("a target without a unit", vec!["growth", f.as_str(), "--growth", G, "--target", "1500", "--reserve", "0 kg"], "no unit"),
        ("a reserve as large as the target", vec!["growth", f.as_str(), "--growth", G, "--target", "100 kg", "--reserve", "100 kg"], "reserve"),
        ("a target that is a length", vec!["growth", f.as_str(), "--growth", G, "--target", "100 mm", "--reserve", "0 kg"], "--target"),
    ] {
        let (code, _, err) = st(&t, &args);
        assert_eq!(code, 2, "{what}: {err}");
        assert!(err.contains(needle), "{what}: {err}");
    }
    let _ = Command::new("true");
}
