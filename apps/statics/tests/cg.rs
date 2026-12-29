//! Row 229: `statics cg CASES.csv --envelope ENVELOPE.csv`. All examples are made up. By hand, and again with a separate script (python3):
//!   Envelope corners (weight kg, CG mm): (800, 2000) (800, 2400) (1200, 2500) (1200, 2100): a slanted band, 400 kg high and 500 mm wide.
//!   The chart is drawn so that 400 kg is as long as 500 mm: 1 kg is 1.25 mm.
//!   ramp 1000 kg at 2250 mm: the nearest edge is the left slanted one; distance 196.116135 mm, inside.
//!   high 1250 kg at 2300 mm: above the largest weight (1200) by 50 kg; the top edge is 50 · 1.25 = 62.5 mm away; outside, margin -62.5.
//!   edge 800 kg at 2200 mm: on the bottom edge: margin 0, inside. under 799 kg at 2200 mm: 1 kg below: margin -1.25.
//!   Way from 1100 kg at 2400 mm to 850 kg at 2450 mm, 10 steps, weight and moment linear: the CG at a step is moment over weight; step 7
//!   (925 kg, 2432.162 mm) is the first outside (-0.894 mm), step 10 is the lowest, -36.7718 mm; 4 of 11 points are outside.
//!   Way from 1100 kg at 2400 mm to 850 kg at 2200 mm: all 11 inside, the lowest margin 62.5 mm at the last step.
//!   Parts (balance, x in mm, kg): frame 600 at 2200, pilot 80 at 2000, bag 40 at 2800 in full and reserve, fuel 150 at 2500 in full, 30 in reserve:
//!   full 870 kg, moment 1967 kg·m, CG 2260.92 mm: margin 87.5 mm. reserve 750 kg, moment 1667, CG 2222.67 mm: below the least weight, margin -62.5.

use std::process::Command;

mod common;
use common::{check, close, js, st, TempDir};

const ENV: &str = "weight (kg),cg (mm)\n800,2000\n800,2400\n1200,2500\n1200,2100\nend of the envelope\n";
const CASES: &str = "case,weight (kg),cg (mm)\nramp,1000,2250\nhigh,1250,2300\nedge,800,2200\nunder,799,2200\nfull,1100,2400\nlight,850,2450\nlight-in,850,2200\nend of the cases\n";

fn go(t: &TempDir, cases: &str, env: &str, extra: &[&str]) -> (i32, String, String) {
    let (c, e) = (t.write("c.csv", cases), t.write("e.csv", env));
    let mut a = vec!["cg", c.to_str().unwrap(), "--envelope", e.to_str().unwrap()];
    a.extend_from_slice(extra);
    st(t, &a)
}

fn gj(t: &TempDir, cases: &str, env: &str, extra: &[&str]) -> (i32, serde_json::Value) {
    let (c, e) = (t.write("c.csv", cases), t.write("e.csv", env));
    let mut a = vec!["cg", c.to_str().unwrap(), "--envelope", e.to_str().unwrap()];
    a.extend_from_slice(extra);
    js(t, &a)
}

#[test]
fn each_case_inside_or_outside_with_the_distance_to_the_nearest_edge_by_hand() {
    let t = TempDir::new("cg-hand");
    let (code, j) = gj(&t, CASES, ENV, &[]);
    assert_eq!(code, 3, "{j}");
    let ramp = check(&j, "case ramp");
    assert_eq!(ramp["result"], "PASS");
    close(ramp["margin"].as_f64().unwrap(), 196.11613513818412);
    assert_eq!(ramp["margin_unit"], "mm");
    let high = check(&j, "case high");
    assert_eq!(high["result"], "FAIL");
    close(high["margin"].as_f64().unwrap(), -62.5);
    assert!(high["detail"].as_str().unwrap().contains("above the largest weight of the envelope (1200 kg) by 50 kg"), "{high}");
    assert_eq!(j["result"], "fail");
}

#[test]
fn exactly_on_the_edge_passes_and_a_kilogram_past_it_fails() {
    let t = TempDir::new("cg-edge");
    let (_, j) = gj(&t, CASES, ENV, &[]);
    let edge = check(&j, "case edge");
    assert_eq!(edge["result"], "PASS");
    assert_eq!(edge["margin"].as_f64().unwrap(), 0.);
    let under = check(&j, "case under");
    assert_eq!(under["result"], "FAIL");
    close(under["margin"].as_f64().unwrap(), -1.25);
    assert!(under["detail"].as_str().unwrap().contains("below the least weight"), "{under}");
}

#[test]
fn units_of_pounds_and_inches_in_the_cases_give_the_same_margin_in_the_unit_of_the_envelope() {
    let t = TempDir::new("cg-units");
    // 1000 kg is 2204.62262185 lb and 2250 mm is 88.5826771654 in.
    let cases = "case,weight (lb),cg (in)\nramp,2204.62262184878,88.5826771653543\nend of the cases\n";
    let (code, j) = gj(&t, cases, ENV, &[]);
    assert_eq!(code, 0, "{j}");
    let c = check(&j, "case ramp");
    assert_eq!(c["margin_unit"], "mm");
    assert!((c["margin"].as_f64().unwrap() - 196.116135138).abs() < 1e-6, "{c}");
    // The same in a cell that carries its own units, with the units given for the table by the command.
    let cases = "case,weight,cg\nramp,1000 kg,2.25 m\nend of the cases\n";
    let (code, j) = gj(&t, cases, ENV, &[]);
    assert_eq!(code, 0, "{j}");
    close(check(&j, "case ramp")["margin"].as_f64().unwrap(), 196.11613513818412);
    // An envelope in pounds and inches, cases in kilograms and metres: the margin is told in inches.
    let env = "weight (lb),cg (in)\n1763.69809748,78.7401574803\n1763.69809748,94.4881889764\n2645.54714622,98.4251968504\n2645.54714622,82.6771653543\nend of the envelope\n";
    let (code, j) = gj(&t, cases, env, &[]);
    assert_eq!(code, 0, "{j}");
    let c = check(&j, "case ramp");
    assert_eq!(c["margin_unit"], "in");
    assert!((c["margin"].as_f64().unwrap() - 196.116135138 / 25.4).abs() < 1e-6, "{c}");
}

#[test]
fn the_way_between_two_cases_is_held_step_by_step_and_a_way_that_leaves_the_envelope_fails() {
    let t = TempDir::new("cg-way");
    let (code, j) = gj(&t, CASES, ENV, &["--way", "full,light"]);
    assert_eq!(code, 3, "{j}");
    let w = check(&j, "way from full to light");
    assert_eq!(w["result"], "FAIL");
    close(w["margin"].as_f64().unwrap(), -36.7717753384096);
    let d = w["detail"].as_str().unwrap();
    assert!(d.contains("4 of 11 points outside") && d.contains("closest step is 10"), "{d}");
    // A way that stays inside: the lowest margin is at the end.
    let (code, j) = gj(&t, "case,weight (kg),cg (mm)\nfull,1100,2400\nlight,850,2200\nend of the cases\n", ENV, &["--way", "full,light"]);
    assert_eq!(code, 0, "{j}");
    close(check(&j, "way from full to light")["margin"].as_f64().unwrap(), 62.5);
    // Three cases make two legs.
    let (_, j) = gj(&t, "case,weight (kg),cg (mm)\na,1100,2400\nb,950,2300\nc,850,2200\nend of the cases\n", ENV, &["--way", "a,b,c", "--steps", "4"]);
    assert_eq!(j["checks"].as_array().unwrap().iter().filter(|c| c["check"].as_str().unwrap().starts_with("way from")).count(), 2);
}

#[test]
fn cases_that_are_rolled_up_by_balance_from_a_parts_list_with_a_case_column() {
    let t = TempDir::new("cg-parts");
    let parts = "part,qty,mass,x,y,z,case\nframe,1,600 kg,2200 mm,0 mm,0 mm,all\npilot,1,80 kg,2000 mm,0 mm,0 mm,all\nfuel,1,150 kg,2500 mm,0 mm,0 mm,full\nfuel-r,1,30 kg,2500 mm,0 mm,0 mm,reserve\nbag,1,40 kg,2800 mm,0 mm,0 mm,full|reserve\nend of the parts\n";
    let (code, j) = gj(&t, parts, ENV, &["--source", "parts"]);
    assert_eq!(code, 3, "{j}");
    close(check(&j, "case full")["margin"].as_f64().unwrap(), 87.5);
    let r = check(&j, "case reserve");
    assert_eq!(r["result"], "FAIL");
    assert!((r["margin"].as_f64().unwrap() + 62.5).abs() < 1e-9, "{r}");
    assert!(r["detail"].as_str().unwrap().contains("below the least weight"), "{r}");
    // The weight of the case is balance's own total: the same list through balance says 870 kg for the case.
    let f = t.write("p.csv", parts);
    let (c, out, _) = st(&t, &["balance", f.to_str().unwrap(), "--case", "full", "--json"]);
    assert_eq!(c, 0);
    let b: serde_json::Value = serde_json::from_str(&out).unwrap();
    close(b["total_mass_kg"].as_f64().unwrap(), 870.);
    close(b["moments_kg_m"]["x"].as_f64().unwrap(), 1967.);
}

#[test]
fn a_part_with_a_blank_case_makes_the_answer_not_checked_and_balance_refuses_a_list_with_cases_and_no_case() {
    let t = TempDir::new("cg-parts-open");
    let parts = "part,qty,mass,x,y,z,case\nframe,1,600 kg,2200 mm,0 mm,0 mm,all\nfuel,1,150 kg,2500 mm,0 mm,0 mm,\nbag,1,40 kg,2800 mm,0 mm,0 mm,full\nend of the parts\n";
    let (code, j) = gj(&t, parts, ENV, &["--source", "parts"]);
    assert_eq!(code, 5, "{j}");
    assert_eq!(check(&j, "case full")["result"], "Not checked");
    let f = t.write("p.csv", parts);
    let (c, _, e) = st(&t, &["balance", f.to_str().unwrap()]);
    assert_eq!(c, 2);
    assert!(e.contains("--case"), "{e}");
    // A parts list without a case column cannot be rolled up by case.
    let f2 = t.write("q.csv", "part,qty,mass,x,y,z\nframe,1,600 kg,2200 mm,0 mm,0 mm\nend of the parts\n");
    let (c, _, e) = st(&t, &["balance", f2.to_str().unwrap(), "--case", "full"]);
    assert_eq!(c, 2, "{e}");
}

#[test]
fn the_text_answer_names_the_method_the_units_and_the_result() {
    let t = TempDir::new("cg-text");
    let (code, out, _) = go(&t, "case,weight (kg),cg (mm)\nramp,1000,2250\nend of the cases\n", ENV, &[]);
    assert_eq!(code, 0);
    assert!(out.contains("[PASS] case ramp") && out.contains("margin 196.1 mm") && out.contains("Method:") && out.contains("Result: pass"), "{out}");
}

#[test]
fn bad_input_is_refused_with_a_reason_and_exit_2() {
    let t = TempDir::new("cg-bad");
    let ok = "case,weight (kg),cg (mm)\nramp,1000,2250\nend of the cases\n";
    let many: [(&str, &str, &str, &str); 17] = [
        ("cut cases", "case,weight (kg),cg (mm)\nramp,1000,2250\n", ENV, "may be cut"),
        ("cut envelope", ok, "weight (kg),cg (mm)\n800,2000\n800,2400\n1200,2500\n", "may be cut"),
        ("same case twice", "case,weight (kg),cg (mm)\nramp,1000,2250\nRamp,1100,2250\nend of the cases\n", ENV, "line 3"),
        ("nan weight", "case,weight (kg),cg (mm)\nramp,NaN,2250\nend of the cases\n", ENV, "line 2"),
        ("zero weight", "case,weight (kg),cg (mm)\nramp,0,2250\nend of the cases\n", ENV, "0 or negative"),
        ("text in a cell", "case,weight (kg),cg (mm)\nramp,heavy,2250\nend of the cases\n", ENV, "line 2"),
        ("decimal comma", "case;weight (kg);cg (mm)\nramp;1000,5;2250\nend of the cases\n", ENV, "comma"),
        ("no unit anywhere", "case,weight,cg\nramp,1000,2250\nend of the cases\n", ENV, "no unit"),
        ("a length as the weight", "case,weight (kg),cg (mm)\nramp,1000 mm,2250\nend of the cases\n", ENV, "line 2"),
        ("two corners", ok, "weight (kg),cg (mm)\n800,2000\n800,2400\nend of the envelope\n", "polygon needs 3"),
        ("corners out of order", ok, "weight (kg),cg (mm)\n800,2000\n800,2400\n1200,2100\n1200,2500\nend of the envelope\n", "may be out of order"),
        ("same corner twice in a row", ok, "weight (kg),cg (mm)\n800,2000\n800,2000\n800,2400\n1200,2500\n1200,2100\nend of the envelope\n", "same point"),
        ("a case column in the envelope", ok, "case,weight (kg),cg (mm)\na,800,2000\nb,800,2400\nc,1200,2500\nend of the envelope\n", "case column"),
        ("empty cases", "", ENV, "empty"),
        ("unknown column", "case,weight (kg),cg (mm),colour\nramp,1000,2250,red\nend of the cases\n", ENV, "colour"),
        ("blank weight", "case,weight (kg),cg (mm)\nramp,,2250\nend of the cases\n", ENV, "blank"),
        ("corners all in a line", ok, "weight (kg),cg (mm)\n800,2000\n900,2100\n1000,2200\nend of the envelope\n", "fold back"),
    ];
    for (what, cases, env, needle) in many {
        let (code, out, err) = go(&t, cases, env, &[]);
        assert_eq!(code, 2, "{what}: {out}{err}");
        assert!(err.contains("refused:") && err.contains(needle), "{what}: {err}");
    }
    for (what, extra, needle) in [
        ("steps 0", vec!["--steps", "0"], "--steps"),
        ("unknown way name", vec!["--way", "ramp,nowhere"], "nowhere"),
        ("one name in the way", vec!["--way", "ramp"], "two case names"),
        ("unknown option", vec!["--nothing", "1"], "not known"),
        ("a unit that is no mass", vec!["--weight-unit", "mm"], "--weight-unit"),
        ("axis with cases", vec!["--axis", "y"], "--source parts"),
    ] {
        let (code, _, err) = go(&t, ok, ENV, &extra);
        assert_eq!(code, 2, "{what}: {err}");
        assert!(err.contains(needle), "{what}: {err}");
    }
    // No envelope option, a missing file, and --json twice.
    let f = t.write("c.csv", ok);
    let (c, _, e) = st(&t, &["cg", f.to_str().unwrap()]);
    assert!(c == 2 && e.contains("--envelope"), "{e}");
    let (c, _, e) = st(&t, &["cg", "nowhere.csv", "--envelope", "nowhere2.csv"]);
    assert!(c == 2 && e.contains("nowhere"), "{e}");
    let (c, _, _) = st(&t, &["cg", f.to_str().unwrap(), "--envelope", f.to_str().unwrap(), "--json", "--json"]);
    assert_eq!(c, 2);
    let _ = Command::new("true");
}
