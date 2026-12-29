//! Row 144: `statics heatsink SINKS.csv --power "20 W" --ambient "40 C" --limit "125 C" --other "1.5 K/W" --airflow "2 m/s"`: which heat sinks of a
//! typed table hold. All examples are made up. By hand (and again with a one-line script):
//!   Allowed rise 125 - 40 = 85 K. Largest total resistance 85 / 20 = 4.25 K/W. Other resistances in the row 1.5, so the sink may have 2.75 K/W.
//!   ribbed-A 2.5 K/W: the part at 40 + 20 · (1.5 + 2.5) = 120 C, PASS, margin 5 K.
//!   ribbed-B 2.75 K/W: 40 + 20 · 4.25 = 125 C, exactly at the limit: PASS, margin 0.
//!   flat-C 3.0 K/W: 40 + 20 · 4.5 = 130 C, FAIL, margin -5 K.
//!   tall-D 1.2 K/W at 3 m/s: another air flow than the 2 m/s that was asked for: Not checked. bare-E: no air flow: Not checked.

use std::process::Command;

mod common;
use common::TempDir;

const TABLE: &str = "name,Rth (K/W),airflow (m/s)\nribbed-A,2.5,2\nribbed-B,2.75,2\nflat-C,3.0,2\ntall-D,1.2,3\nbare-E,5.0,\nend of the sinks\n";
const BASE: [&str; 10] = ["--power", "20 W", "--ambient", "40 C", "--limit", "125 C", "--other", "1.5 K/W", "--airflow", "2 m/s"];

fn run(t: &TempDir, args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("heatsink").args(args).current_dir(&t.0).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn with(file: &str, extra: &[&str]) -> Vec<String> {
    let mut v = vec![file.to_string()];
    v.extend(BASE.iter().map(|s| s.to_string()));
    v.extend(extra.iter().map(|s| s.to_string()));
    v
}

fn go(t: &TempDir, args: Vec<String>) -> (i32, String, String) {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    run(t, &a)
}

fn json(t: &TempDir, args: Vec<String>) -> (i32, serde_json::Value) {
    let mut a = args;
    a.push("--json".into());
    let (c, o, e) = go(t, a);
    (c, serde_json::from_str(&o).unwrap_or_else(|x| panic!("{x}: {o}{e}")))
}

fn sink<'a>(j: &'a serde_json::Value, name: &str) -> &'a serde_json::Value {
    j["sinks"].as_array().unwrap().iter().find(|s| s["sink"] == name).unwrap_or_else(|| panic!("{name} is not there: {j}"))
}

fn near(a: f64, b: f64) { assert!((a - b).abs() <= 1e-9, "{a} is not {b}") }

#[test]
fn the_largest_resistance_and_each_sink_by_hand() {
    let t = TempDir::new("sink-hand");
    t.write("s.csv", TABLE);
    let (c, j) = json(&t, with("s.csv", &[]));
    assert_eq!(c, 3, "{j}");
    near(j["allowed_rise_k"].as_f64().unwrap(), 85.);
    near(j["largest_total_resistance_k_per_w"].as_f64().unwrap(), 4.25);
    near(j["largest_sink_resistance_k_per_w"].as_f64().unwrap(), 2.75);
    let a = sink(&j, "ribbed-A");
    assert_eq!(a["result"], "PASS");
    near(a["margin_k"].as_f64().unwrap(), 5.);
    near(a["part_temperature_c"].as_f64().unwrap(), 120.);
    let b = sink(&j, "ribbed-B");
    assert_eq!(b["result"], "PASS");
    near(b["margin_k"].as_f64().unwrap(), 0.);
    let f = sink(&j, "flat-C");
    assert_eq!(f["result"], "FAIL");
    near(f["margin_k"].as_f64().unwrap(), -5.);
    assert_eq!(sink(&j, "tall-D")["result"], "Not checked");
    assert!(sink(&j, "tall-D")["not_checked"].as_str().unwrap().contains("not for the 2 m/s"));
    assert_eq!(sink(&j, "bare-E")["result"], "Not checked");
    assert!(sink(&j, "bare-E")["not_checked"].as_str().unwrap().contains("air flow is blank"));
    assert_eq!(j["sinks_that_pass"], 2);
    let (c, out, _) = go(&t, with("s.csv", &[]));
    assert_eq!(c, 3);
    assert!(out.contains("at most 2.75 K/W") && out.contains("5 sinks: 2 pass, 1 fail, 2 not checked"), "{out}");
    // The sinks that can be chosen come first, the best margin on top.
    assert!(out.find("[PASS] ribbed-A").unwrap() < out.find("[PASS] ribbed-B").unwrap() && out.find("[PASS] ribbed-B").unwrap() < out.find("[FAIL] flat-C").unwrap(), "{out}");
}

#[test]
fn only_sinks_that_pass_give_exit_0_and_not_checked_ones_give_5() {
    let t = TempDir::new("sink-codes");
    t.write("a.csv", "name,Rth (K/W),airflow (m/s)\nribbed-A,2.5,2\nend of the sinks\n");
    assert_eq!(json(&t, with("a.csv", &[])).0, 0);
    t.write("b.csv", "name,Rth (K/W),airflow (m/s)\nribbed-A,2.5,2\ntall-D,1.2,3\nend of the sinks\n");
    assert_eq!(json(&t, with("b.csv", &[])).0, 5);
    t.write("c.csv", "name,Rth (K/W),airflow (m/s)\ntall-D,1.2,3\nend of the sinks\n");
    assert_eq!(json(&t, with("c.csv", &[])).0, 5);
    // Just past the limit: 2.7501 K/W gives 125.002 C.
    t.write("d.csv", "name,Rth (K/W),airflow (m/s)\nx,2.7501,2\nend of the sinks\n");
    let (c, j) = json(&t, with("d.csv", &[]));
    assert_eq!(c, 3, "{j}");
    near(sink(&j, "x")["margin_k"].as_f64().unwrap(), -0.002);
    // The part cannot be cooled at all: the other resistances alone are too high.
    let (c, out, _) = go(&t, vec!["d.csv".into(), "--power".into(), "20 W".into(), "--ambient".into(), "40 C".into(), "--limit".into(), "125 C".into(), "--other".into(), "5 K/W".into(), "--airflow".into(), "2 m/s".into()]);
    assert_eq!(c, 3);
    assert!(out.contains("no sink can do it"), "{out}");
}

#[test]
fn units_are_read_as_typed_and_air_flow_can_be_a_speed_or_a_volume_flow() {
    let t = TempDir::new("sink-units");
    // 104 F is 40 C, 257 F is 125 C, 1.5 C/W is 1.5 K/W, 20000 mW is 20 W.
    t.write("s.csv", "name,airflow,Rth\nribbed-A,10 L/s,2.5 K/W\nribbed-B,0.01 m3/s,2.75 C/W\nend of the sinks\n");
    let (c, j) = json(&t, vec!["s.csv".into(), "--power".into(), "20000 mW".into(), "--ambient".into(), "104 F".into(), "--limit".into(), "257 F".into(), "--other".into(), "1.5 C/W".into(), "--airflow".into(), "0.01 m3/s".into()]);
    assert_eq!(c, 0, "{j}");
    near(sink(&j, "ribbed-B")["margin_k"].as_f64().unwrap(), 0.);
    // A volume flow is not a speed: the two are not compared.
    let (c, j) = json(&t, with("s.csv", &[]));
    assert_eq!(c, 5, "{j}");
    assert!(sink(&j, "ribbed-A")["not_checked"].as_str().unwrap().contains("another kind"));
    // Natural convection is said as 0 m/s.
    t.write("n.csv", "name,Rth (K/W),airflow (m/s)\nbig,2.0,0\nend of the sinks\n");
    let mut a = with("n.csv", &[]);
    let at = a.iter().position(|x| x == "2 m/s").unwrap();
    a[at] = "0 m/s".into();
    let (c, j) = json(&t, a);
    assert_eq!(c, 0, "{j}");
}

#[test]
fn a_plain_text_table_and_a_row_count_are_read_and_a_cut_table_is_refused() {
    let t = TempDir::new("sink-plain");
    t.write("p.txt", "# made up\nname  Rth (K/W)  airflow (m/s)\nribbed-A 2.5 2\nflat-C 3.0 2\n");
    let (c, j) = json(&t, with("p.txt", &["--rows", "2"]));
    assert_eq!(c, 3, "{j}");
    assert_eq!(sink(&j, "ribbed-A")["result"], "PASS");
    let (c, _, e) = go(&t, with("p.txt", &["--rows", "3"]));
    assert!(c == 2 && e.contains("may be cut"), "{c} {e}");
    let (c, _, e) = go(&t, with("p.txt", &[]));
    assert!(c == 2 && e.contains("may be cut"), "{c} {e}");
    t.write("cut.csv", &TABLE.replace("end of the sinks\n", ""));
    let (c, _, e) = go(&t, with("cut.csv", &[]));
    assert!(c == 2 && e.contains("may be cut"), "{c} {e}");
}

#[test]
fn bad_input_is_refused_with_its_reason_and_nothing_is_taken_for_a_missing_value() {
    let t = TempDir::new("sink-bad");
    t.write("s.csv", TABLE);
    let drop = |name: &str| -> Vec<String> {
        let mut v = with("s.csv", &[]);
        let at = v.iter().position(|x| x == name).unwrap();
        v.drain(at..at + 2);
        v
    };
    for (opt, want) in [("--power", "--power is not given"), ("--ambient", "--ambient is not given"), ("--limit", "--limit is not given"), ("--other", "--other is not given"), ("--airflow", "--airflow is not given")] {
        let (c, _, e) = go(&t, drop(opt));
        assert!(c == 2 && e.contains(want), "{opt}: {c} {e}");
    }
    let swap = |from: &str, to: &str| -> Vec<String> { with("s.csv", &[]).into_iter().map(|x| if x == from { to.to_string() } else { x }).collect() };
    for (from, to, want) in [
        ("20 W", "20", "no unit"),
        ("20 W", "0 W", "more than 0"),
        ("20 W", "-3 W", "more than 0"),
        ("20 W", "20 K", "has to be"),
        ("20 W", "twenty W", "number"),
        ("20 W", "20,5 W", "comma"),
        ("40 C", "40", "no unit"),
        ("40 C", "130 C", "not above the air"),
        ("125 C", "-300 C", "absolute zero"),
        ("1.5 K/W", "1.5", "no unit"),
        ("1.5 K/W", "-1 K/W", "below 0"),
        ("1.5 K/W", "1.5 W", "has to be"),
        ("2 m/s", "2", "no unit"),
        ("2 m/s", "-2 m/s", "below 0"),
        ("2 m/s", "2 K", "has to be"),
    ] {
        let (c, _, e) = go(&t, swap(from, to));
        assert!(c == 2 && e.contains(want), "{from} -> {to}: {c} {e} (wanted {want})");
    }
    let head = "name,Rth (K/W),airflow (m/s)\n";
    for (text, want) in [
        (format!("{head}a,2,2\nA,3,2\nend of the sinks\n"), "twice"),
        (format!("{head}a,0,2\nend of the sinks\n"), "more than 0"),
        (format!("{head}a,fast,2\nend of the sinks\n"), "line 2"),
        (format!("{head}a,2,2,\nend of the sinks\n"), "line 2"),
        (format!("{head}a,2,-1\nend of the sinks\n"), "below 0"),
        (format!("{head},2,2\nend of the sinks\n"), "name of the sink is blank"),
        (format!("{head}a,2.5,2 K\nend of the sinks\n"), "line 2"),
        (format!("{head}a,2.5 W,2\nend of the sinks\n"), "line 2"),
        ("name,Rth (K/W)\na,2\nend of the sinks\n".to_string(), "airflow"),
        ("name,airflow (m/s)\na,2\nend of the sinks\n".to_string(), "resistance"),
        ("name,Rth (K/W),airflow (m/s),colour\na,2,2,red\nend of the sinks\n".to_string(), "not known"),
        (format!("{head}end of the sinks\n"), "no row"),
        (String::new(), "empty"),
    ] {
        t.write("b.csv", &text);
        let (c, _, e) = go(&t, with("b.csv", &[]));
        assert!(c == 2 && e.contains(want), "{text:?}: {c} {e} (wanted {want})");
    }
    // A blank resistance is Not checked, never a made-up value.
    t.write("blank.csv", &format!("{head}a,,2\nb,2.5,2\nend of the sinks\n"));
    let (c, j) = json(&t, with("blank.csv", &[]));
    assert_eq!(c, 5, "{j}");
    assert!(sink(&j, "a")["not_checked"].as_str().unwrap().contains("resistance is blank"));
    let (c, _, _) = go(&t, with("nofile.csv", &[]));
    assert_eq!(c, 2);
    let (c, _, _) = go(&t, with("s.csv", &["--rows", "0"]));
    assert_eq!(c, 2);
}
