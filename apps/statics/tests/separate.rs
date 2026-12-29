//! Row 205: `statics separate MODES.csv --excitation EXCITATION.csv --separation "10 percent" --complete-to "700 Hz"`. All numbers are made up.
//! By hand, and again with python3 (the zone of a band, for an order o: from lo·o·(1 - 0.1) to hi·o·(1 + 0.1); the margin is the distance beyond the nearest edge):
//!   engine: 3000 to 6000 rpm = 50 to 100 Hz, orders 1x, 2x and 5x (the blade pass of 5 blades): zones 45..110, 90..220, 225..550 Hz.   launch: 20 to 40 Hz, order 1: 18..44.
//!   bracket 150 Hz: 1x +40, 2x inside the band 100..200: -min(150 - 90, 220 - 150) = -60, 5x +75: worst -60 at order 2. Against launch: 150 - 44 = +106.
//!   cover 47 Hz: 1x zone 45..110, below the band 50..100 but inside the margin: -2 (FAIL). cover 45 Hz: on the edge of the zone: 0 (PASS). cover 44.9 Hz: +0.1.
//!   housing 600 Hz: 5x +50 (PASS); housing 300 Hz: inside the 5x band 250..500: -min(300 - 225, 550 - 300) = -75 (FAIL).
//!   With the modes listed only up to 500 Hz the zone of the engine reaches 550 Hz: Not checked.

mod common;
use common::{check, close, js, st, TempDir};

const MODES: &str = "part,mode,frequency (Hz)\nbracket,1,150\ncover,1,47\ncover,2,45\ncover,3,44.9\nhousing,1,600\nhousing,2,300\nend of the modes\n";
const EXC: &str = "name,from,to,orders\nengine,3000 rpm,6000 rpm,1x|2x|5x\nlaunch,20 Hz,40 Hz,1\nend of the excitation\n";

fn args(t: &TempDir, modes: &str, exc: &str, extra: &[&str]) -> Vec<String> {
    let (m, e) = (t.write("m.csv", modes), t.write("e.csv", exc));
    let mut v: Vec<String> = vec!["separate".into(), m.to_str().unwrap().into(), "--excitation".into(), e.to_str().unwrap().into()];
    v.extend(extra.iter().map(|s| s.to_string()));
    v
}

fn go(t: &TempDir, modes: &str, exc: &str, extra: &[&str]) -> (i32, serde_json::Value) {
    let a = args(t, modes, exc, extra);
    js(t, &a.iter().map(String::as_str).collect::<Vec<_>>())
}

const BASE: [&str; 4] = ["--separation", "10 percent", "--complete-to", "700 Hz"];

#[test]
fn each_mode_against_each_excitation_by_hand_with_the_worst_order_named() {
    let t = TempDir::new("sep-hand");
    let (code, j) = go(&t, MODES, EXC, &BASE);
    assert_eq!(code, 3, "{j}");
    let c = check(&j, "bracket mode 1 (150 Hz) against engine");
    assert_eq!(c["result"], "FAIL");
    close(c["margin"].as_f64().unwrap(), -60.);
    assert_eq!(c["margin_unit"], "Hz");
    assert!(c["detail"].as_str().unwrap().contains("worst at order 2: inside the band 100 Hz..200 Hz itself"), "{c}");
    close(check(&j, "bracket mode 1 (150 Hz) against launch")["margin"].as_f64().unwrap(), 106.);
    let c = check(&j, "cover mode 1 (47 Hz) against engine");
    close(c["margin"].as_f64().unwrap(), -2.);
    assert!(c["detail"].as_str().unwrap().contains("outside the band 50 Hz..100 Hz but inside its separation margin"), "{c}");
    close(check(&j, "cover mode 1 (47 Hz) against launch")["margin"].as_f64().unwrap(), 3.);
    close(check(&j, "housing mode 1 (600 Hz) against engine")["margin"].as_f64().unwrap(), 50.);
    close(check(&j, "housing mode 2 (300 Hz) against engine")["margin"].as_f64().unwrap(), -75.);
    assert_eq!(check(&j, "housing mode 2 (300 Hz) against launch")["result"], "PASS");
    assert_eq!(j["frequency_unit"], "Hz");
}

#[test]
fn exactly_on_the_edge_of_the_zone_passes_and_a_hair_inside_fails() {
    let t = TempDir::new("sep-edge");
    let (_, j) = go(&t, MODES, EXC, &BASE);
    let c = check(&j, "cover mode 2 (45 Hz) against engine");
    assert_eq!(c["result"], "PASS");
    assert!(c["margin"].as_f64().unwrap().abs() < 1e-9);
    let c = check(&j, "cover mode 3 (44.9 Hz) against engine");
    assert_eq!(c["result"], "PASS");
    close(c["margin"].as_f64().unwrap(), 0.1);
    let modes = "part,frequency (Hz)\ncover,45.01\nend of the modes\n";
    let (code, j) = go(&t, modes, EXC, &BASE);
    assert_eq!(code, 3, "{j}");
    close(check(&j, "cover mode 1 (45.01 Hz) against engine")["margin"].as_f64().unwrap(), -0.01);
}

#[test]
fn a_zone_above_the_listed_modes_is_not_checked_and_a_mode_in_it_still_fails() {
    let t = TempDir::new("sep-complete");
    let modes = "part,mode,frequency (Hz)\nhousing,1,600\nend of the modes\n";
    let (code, j) = go(&t, modes, EXC, &["--separation", "10 percent", "--complete-to", "500 Hz"]);
    assert_eq!(code, 5, "{j}");
    let c = check(&j, "modes above 500 Hz against engine");
    assert_eq!(c["result"], "Not checked");
    assert!(c["detail"].as_str().unwrap().contains("reaches 550 Hz"), "{c}");
    let modes = "part,mode,frequency (Hz)\nhousing,1,300\nend of the modes\n";
    let (code, _) = go(&t, modes, EXC, &["--separation", "10 percent", "--complete-to", "500 Hz"]);
    assert_eq!(code, 3);
    // A zone that fits under the listed range is judged.
    let (code, j) = go(&t, "part,mode,frequency (Hz)\nhousing,1,600\nend of the modes\n", EXC, &BASE);
    assert_eq!(code, 0, "{j}");
}

#[test]
fn units_of_rpm_khz_and_a_separation_of_zero_give_the_same_zones() {
    let t = TempDir::new("sep-units");
    let exc = "name,from,to,orders\nengine,50 Hz,100 Hz,1|2|5\nlaunch,0.02 kHz,0.04 kHz,1x\nend of the excitation\n";
    let modes = "part,mode,frequency (rpm)\nbracket,1,9000\ncover,1,2820\nend of the modes\n";
    let (code, j) = go(&t, modes, exc, &BASE);
    assert_eq!(code, 3, "{j}");
    close(check(&j, "bracket mode 1 (150 Hz) against engine")["margin"].as_f64().unwrap(), -60.);
    close(check(&j, "cover mode 1 (47 Hz) against engine")["margin"].as_f64().unwrap(), -2.);
    // With a separation of 0 the zone is the band: 47 Hz is out of the 50..100 Hz band, 150 Hz is still in the 2x band.
    let (_, j) = go(&t, modes, exc, &["--separation", "0 percent", "--complete-to", "700 Hz"]);
    close(check(&j, "cover mode 1 (47 Hz) against engine")["margin"].as_f64().unwrap(), 3.);
    close(check(&j, "bracket mode 1 (150 Hz) against engine")["margin"].as_f64().unwrap(), -50.);
}

#[test]
fn a_part_with_no_mode_number_gets_one_in_order_and_the_text_answer_is_plain() {
    let t = TempDir::new("sep-text");
    let a = args(&t, "part,frequency (Hz)\ncover,300\ncover,610\nend of the modes\n", EXC, &BASE);
    let (code, out, _) = st(&t, &a.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("[FAIL] cover mode 1 (300 Hz) against engine") && out.contains("[PASS] cover mode 2 (610 Hz) against engine"), "{out}");
    assert!(out.contains("Result: fail"), "{out}");
}

#[test]
fn bad_input_is_refused_with_a_reason_and_exit_2() {
    let t = TempDir::new("sep-bad");
    for (what, modes, exc, extra, needle) in [
        ("no separation", MODES, EXC, vec!["--complete-to", "700 Hz"], "--separation"),
        ("a separation without the word percent", MODES, EXC, vec!["--separation", "10", "--complete-to", "700 Hz"], "percent"),
        ("a separation of 100 percent", MODES, EXC, vec!["--separation", "100 percent", "--complete-to", "700 Hz"], "from 0 up to 100"),
        ("a negative separation", MODES, EXC, vec!["--separation", "-5 percent", "--complete-to", "700 Hz"], "from 0 up to 100"),
        ("no complete-to", MODES, EXC, vec!["--separation", "10 percent"], "--complete-to"),
        ("complete-to without a unit", MODES, EXC, vec!["--separation", "10 percent", "--complete-to", "700"], "no unit"),
        ("complete-to that is a length", MODES, EXC, vec!["--separation", "10 percent", "--complete-to", "700 mm"], "--complete-to"),
    ] {
        let a = args(&t, modes, exc, &extra);
        let (code, out, err) = st(&t, &a.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(code, 2, "{what}: {out}{err}");
        assert!(err.contains("refused:") && err.contains(needle), "{what}: {err}");
    }
    for (what, modes, exc, needle) in [
        ("a cut modes file", MODES.replace("end of the modes\n", ""), EXC.to_string(), "may be cut"),
        ("a cut excitation file", MODES.to_string(), EXC.replace("end of the excitation\n", ""), "may be cut"),
        ("the same mode twice", MODES.replace("cover,2,45", "cover,1,45"), EXC.to_string(), "is there twice"),
        ("a frequency of 0", MODES.replace("150", "0"), EXC.to_string(), "0 or negative"),
        ("NaN as a frequency", MODES.replace("150", "NaN"), EXC.to_string(), "line 2"),
        ("text as a frequency", MODES.replace("150", "high"), EXC.to_string(), "line 2"),
        ("a frequency with a comma", MODES.replace("150", "150,5"), EXC.to_string(), "comma"),
        ("a frequency with no unit in the table", MODES.replace(" (Hz)", ""), EXC.to_string(), "no unit"),
        ("a blank frequency", MODES.replace("150", ""), EXC.to_string(), "blank"),
        ("a blank part", MODES.replace("bracket", ""), EXC.to_string(), "blank"),
        ("an excitation speed with no unit", MODES.to_string(), EXC.replace("3000 rpm", "3000"), "no unit"),
        ("from above to", MODES.to_string(), EXC.replace("20 Hz,40 Hz", "40 Hz,20 Hz"), "from is above to"),
        ("blank orders", MODES.to_string(), EXC.replace("launch,20 Hz,40 Hz,1", "launch,20 Hz,40 Hz,"), "blank"),
        ("an order of 0", MODES.to_string(), EXC.replace("1x|2x|5x", "0x|2x"), "0 or negative"),
        ("an order that is text", MODES.to_string(), EXC.replace("1x|2x|5x", "one|2x"), "order"),
        ("the same excitation twice", MODES.to_string(), EXC.replace("end of", "engine,10 Hz,20 Hz,1\nend of"), "twice"),
        ("an empty modes file", String::new(), EXC.to_string(), "empty"),
        ("an unknown column", MODES.replace("mode,", "colour,"), EXC.to_string(), "colour"),
    ] {
        let a = args(&t, &modes, &exc, &BASE);
        let (code, out, err) = st(&t, &a.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(code, 2, "{what}: {out}{err}");
        assert!(err.contains("refused:") && err.contains(needle), "{what}: {err}");
    }
}
