//! Row 142: `statics thermal FILE.thermal`: a thermal resistance chain, junction to case to sink to ambient, parallel paths, each part
//! against its own limit. All examples are made up. Worked by hand and again with a small numpy script (a separate heat balance, not this code):
//!   Chain, 5 W at the junction, R_jc 1.5, R_cs 0.5, R_sa 2.0 K/W, air 40 C: junction 40 + 5·4 = 60 C, case 40 + 5·2.5 = 52.5 C, sink 40 + 5·2 = 50 C.
//!   Limits 125, 100, 90 C: margins 65, 47.5, 40 K. The powers may be multiplied by min(85/20, 60/12.5, 50/10) = 4.25. The junction alone: 4 K/W.
//!   Parallel path case to air 10 K/W: case to air is 1 / (1/2.5 + 1/10) = 2.0, junction 40 + 5·3.5 = 57.5, case 50, sink 40 + (10/2.5)·2 = 48 C.
//!   A second part d, 3 W, 1.0 K/W to the same sink: the sink carries 8 W, 40 + 16 = 56 C; junction 56 + 5·2 = 66; case 56 + 5·0.5 = 58.5; d 56 + 3 = 59 C.
//!   d alone: 3.0 K/W. 10 W at the junction: 40 + 40 = 80 C; with a limit of 75 C: FAIL by 5 K. Air of 104 F is 40 C.

use std::process::Command;

mod common;
use common::TempDir;

const CHAIN: &str = "Statics thermal 1\ntitle: made-up power part\nambient: 40 C\npower: junction | 5 W\nlink: junction | case | 1.5 K/W\nlink: case | sink | 0.5 K/W\nlink: sink | ambient | 2.0 K/W\nlimit: junction | 125 C\nlimit: case | 100 C\nlimit: sink | 90 C\nend of the thermal\n";

fn run(t: &TempDir, args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("thermal").args(args).current_dir(&t.0).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn json(t: &TempDir, text: &str) -> (i32, serde_json::Value) {
    t.write("t.thermal", text);
    let (c, o, e) = run(t, &["t.thermal", "--json"]);
    (c, serde_json::from_str(&o).unwrap_or_else(|x| panic!("{x}: {o}{e}")))
}

fn node<'a>(j: &'a serde_json::Value, name: &str) -> &'a serde_json::Value {
    j["nodes"].as_array().unwrap().iter().find(|n| n["node"] == name).unwrap_or_else(|| panic!("{name} is not there: {j}"))
}

fn near(a: f64, b: f64) { assert!((a - b).abs() <= 1e-9, "{a} is not {b}") }

#[test]
fn the_chain_gives_each_temperature_and_margin_by_hand() {
    let t = TempDir::new("thermal-chain");
    let (c, j) = json(&t, CHAIN);
    assert_eq!(c, 0, "{j}");
    near(node(&j, "junction")["temperature_c"].as_f64().unwrap(), 60.);
    near(node(&j, "case")["temperature_c"].as_f64().unwrap(), 52.5);
    near(node(&j, "sink")["temperature_c"].as_f64().unwrap(), 50.);
    near(node(&j, "junction")["margin_k"].as_f64().unwrap(), 65.);
    near(node(&j, "case")["margin_k"].as_f64().unwrap(), 47.5);
    near(node(&j, "sink")["margin_k"].as_f64().unwrap(), 40.);
    near(node(&j, "junction")["resistance_to_ambient_alone_k_per_w"].as_f64().unwrap(), 4.);
    near(j["powers_may_be_multiplied_by"].as_f64().unwrap(), 4.25);
    near(j["ambient_c"].as_f64().unwrap(), 40.);
    let (c, out, _) = run(&t, &["t.thermal"]);
    assert_eq!(c, 0);
    assert!(out.contains("[PASS] junction") && out.contains("margin 65 K") && out.contains("multiplied by 4.25") && out.contains("4 K/W"), "{out}");
}

#[test]
fn a_parallel_path_lowers_the_temperatures_as_by_hand() {
    let t = TempDir::new("thermal-par");
    let (c, j) = json(&t, &CHAIN.replace("limit: junction", "link: case | ambient | 10 K/W\nlimit: junction"));
    assert_eq!(c, 0, "{j}");
    near(node(&j, "junction")["temperature_c"].as_f64().unwrap(), 57.5);
    near(node(&j, "case")["temperature_c"].as_f64().unwrap(), 50.);
    near(node(&j, "sink")["temperature_c"].as_f64().unwrap(), 48.);
    assert!(j["parallel"].as_array().unwrap().iter().any(|p| p.as_str().unwrap().starts_with("case has 3 links")), "{j}");
    // Two links between the same two nodes: 2.0 K/W and 2.0 K/W make 1.0 K/W.
    let two = "Statics thermal 1\nambient: 20 C\npower: chip | 10 W\nlink: chip | ambient | 2.0 K/W\nlink: ambient | chip | 2.0 K/W\nlimit: chip | 31 C\nend of the thermal\n";
    let (c, j) = json(&t, two);
    // 20 + 10·1 = 30 C against 31: pass, margin 1.
    assert_eq!(c, 0, "{j}");
    near(node(&j, "chip")["temperature_c"].as_f64().unwrap(), 30.);
    assert!(j["parallel"].as_array().unwrap().iter().any(|p| p.as_str().unwrap().contains("more than one link")), "{j}");
}

#[test]
fn heat_of_another_part_on_the_same_sink_is_in_the_sum() {
    let t = TempDir::new("thermal-shared");
    let (c, j) = json(&t, &CHAIN.replace("limit: junction", "power: diode | 3 W\nlink: diode | sink | 1.0 K/W\nlimit: diode | 80 C\nlimit: junction"));
    assert_eq!(c, 0, "{j}");
    near(node(&j, "sink")["temperature_c"].as_f64().unwrap(), 56.);
    near(node(&j, "junction")["temperature_c"].as_f64().unwrap(), 66.);
    near(node(&j, "case")["temperature_c"].as_f64().unwrap(), 58.5);
    near(node(&j, "diode")["temperature_c"].as_f64().unwrap(), 59.);
    near(node(&j, "diode")["resistance_to_ambient_alone_k_per_w"].as_f64().unwrap(), 3.);
}

#[test]
fn a_limit_exactly_reached_passes_and_just_past_it_fails() {
    let t = TempDir::new("thermal-edge");
    let (c, j) = json(&t, &CHAIN.replace("limit: junction | 125 C", "limit: junction | 60 C"));
    assert_eq!(c, 0, "{j}");
    near(node(&j, "junction")["margin_k"].as_f64().unwrap(), 0.);
    let (c, j) = json(&t, &CHAIN.replace("limit: junction | 125 C", "limit: junction | 59.99 C"));
    assert_eq!(c, 3, "{j}");
    near(node(&j, "junction")["margin_k"].as_f64().unwrap(), -0.01);
    let (c, j) = json(&t, &CHAIN.replace("5 W", "10 W").replace("limit: junction | 125 C", "limit: junction | 75 C"));
    assert_eq!(c, 3, "{j}");
    near(node(&j, "junction")["margin_k"].as_f64().unwrap(), -5.);
    assert_eq!(j["result"], "fail");
}

#[test]
fn units_are_read_with_their_own_zero_and_a_part_with_heat_and_no_limit_is_not_checked() {
    let t = TempDir::new("thermal-units");
    // 104 F is 40 C; 5000 mW is 5 W; 4 C/W is 4 K/W in all.
    let f = "Statics thermal 1\nambient: 104 F\npower: junction | 5000 mW\nlink: junction | ambient | 4 C/W\nlimit: junction | 140 F\nend of the thermal\n";
    let (c, j) = json(&t, f);
    // 60 C is 140 F: exactly at the limit.
    assert_eq!(c, 0, "{j}");
    near(node(&j, "junction")["temperature_c"].as_f64().unwrap(), 60.);
    let (c, j) = json(&t, &CHAIN.replace("limit: junction | 125 C\n", ""));
    assert_eq!(c, 5, "{j}");
    assert!(node(&j, "junction")["not_checked"].as_str().unwrap().contains("no limit"));
    assert_eq!(node(&j, "case")["result"], "PASS");
    // A failure wins over what is not checked.
    let (c, _) = json(&t, &CHAIN.replace("limit: junction | 125 C", "limit: sink | 10 C").replace("limit: sink | 90 C\n", ""));
    assert_eq!(c, 3);
}

#[test]
fn bad_files_are_refused_with_their_line_and_the_reason() {
    let t = TempDir::new("thermal-bad");
    let cases: Vec<(String, &str)> = vec![
        (CHAIN.replace("Statics thermal 1", "Statics heat 2"), "not a thermal file"),
        (CHAIN.replace("end of the thermal\n", ""), "may be cut"),
        (CHAIN.replace("ambient: 40 C\n", ""), "ambient"),
        (CHAIN.replace("ambient: 40 C", "ambient: 40"), "no unit"),
        (CHAIN.replace("ambient: 40 C", "ambient: 40 C\nambient: 30 C"), "twice"),
        (CHAIN.replace("1.5 K/W", "0 K/W"), "more than 0"),
        (CHAIN.replace("1.5 K/W", "-1 K/W"), "more than 0"),
        (CHAIN.replace("1.5 K/W", "1,5 K/W"), "comma"),
        (CHAIN.replace("1.5 K/W", "1.5"), "no unit"),
        (CHAIN.replace("1.5 K/W", "1.5 W"), "has to be"),
        (CHAIN.replace("1.5 K/W", "abc K/W"), "number"),
        (CHAIN.replace("1.5 K/W", ""), "line 5"),
        (CHAIN.replace("5 W", "0 W"), "more than 0"),
        (CHAIN.replace("5 W", "5 K"), "line 4"),
        (CHAIN.replace("5 W", "nan W"), "line 4"),
        (CHAIN.replace("limit: case | 100 C", "limit: case | 100 C\nlimit: Case | 90 C"), "two limits"),
        (CHAIN.replace("limit: case | 100 C", "limit: case | 100 C\nlimit: case | 100 C"), "same line"),
        (CHAIN.replace("limit: case | 100 C", "limit: lid | 100 C"), "no link"),
        (CHAIN.replace("power: junction | 5 W", "power: chip | 5 W"), "no link"),
        (CHAIN.replace("power: junction | 5 W", "power: junction | 5 W\npower: Junction | 2 W"), "twice"),
        (CHAIN.replace("power: junction | 5 W", "power: ambient | 5 W"), "ambient"),
        (CHAIN.replace("link: sink | ambient | 2.0 K/W", "link: sink | sink | 2.0 K/W"), "itself"),
        (CHAIN.replace("link: sink | ambient | 2.0 K/W", "link: sink | air | 2.0 K/W"), "no link goes to the ambient"),
        (CHAIN.replace("limit: sink | 90 C", "link: fin | rib | 1 K/W"), "no way to the ambient"),
        (CHAIN.replace("power: junction | 5 W\n", ""), "no power"),
        (CHAIN.replace("limit: sink | 90 C", "colour: red"), "not known"),
        (CHAIN.replace("limit: sink | 90 C", "limit sink 90 C"), "not understood"),
        (CHAIN.replace("limit: junction | 125 C", "limit: junction | 125"), "no unit"),
        (CHAIN.replace("limit: junction | 125 C", "limit: junction | -300 C"), "absolute zero"),
        (CHAIN.replace("link: case | sink | 0.5 K/W", "link: case | sink | 0.5 K/W | x"), "three fields"),
        (String::new(), "empty"),
    ];
    for (n, (text, want)) in cases.iter().enumerate() {
        t.write("bad.thermal", text);
        let (c, _, e) = run(&t, &["bad.thermal"]);
        assert!(c == 2 && e.contains(want), "case {n}: {c} {e} (wanted {want})");
    }
    let (c, _, e) = run(&t, &["nothing.thermal"]);
    assert!(c == 2 && e.contains("nothing.thermal"), "{e}");
    let (c, _, _) = run(&t, &["a", "b"]);
    assert_eq!(c, 2);
    let (c, _, _) = run(&t, &["bad.thermal", "--nope"]);
    assert_eq!(c, 2);
}

// The air alone is over the limit of the sink: no smaller power helps, so no factor may say that there is room.
#[test]
fn a_limit_below_the_air_leaves_no_room_for_any_power() {
    let t = TempDir::new("thermal-hot-air");
    let (c, j) = json(&t, &CHAIN.replace("limit: sink | 90 C", "limit: sink | 30 C"));
    assert_eq!(c, 3, "{j}");
    assert_eq!(j["powers_may_be_multiplied_by"], 0.0, "{j}");
    let (_, out, _) = run(&t, &["t.thermal"]);
    assert!(!out.contains("room left") && out.contains("no power at all"), "{out}");
}
