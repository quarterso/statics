//! Row 149: `statics operating FILE.duty`, a pump or fan operating point. Worked a second way by a small Python script that walks the curves in steps
//! of 1e-4 flow units and bisects each sign change of (device - system) 80 times (no quadratic formulas):
//!   Device (m3/h, m): (0,42) (10,40) (20,36) (30,30) (40,21) (50,9). System 10 m + 8 m (Q / 20 m3/h)^2.
//!     One crossing, at Q = 30.943895816 m3/h, head 29.150493765 m; the device slope there is -0.9, the system slope 2 · 0.02 · 30.94 = 1.2378: stable.
//!     NPSH required (10, 1.5) (30, 2.5) (50, 5.0): at that flow 2.617986977 m.
//!   Device (0,20) (10,16) (20,19) (30,12) (40,2) against a flat 18 m: three crossings, 5, 16.6666667 (on a rising part: not stable), 21.4285714.
//!   Device (0,6) (10,14) (20,12) (30,10) against a flat 9 m: one crossing inside, at 3.75, on the rising part (not stable); the last line goes on
//!     with the slope -0.2 and meets 9 m at 35 m3/h, outside the measured curve.
//!   The first device against 6 m + 1 m (Q / 50)^2: no crossing up to 50; continued past 50 with the slope -1.2 it meets the system at 51.612064918.
//!   System points (0,5) (20,12) (40,30): one crossing at 35 m3/h, head 25.5 m.
//!   A fan, in L/s and Pa: (0,800) (100,700) (200,400) (300,0) against 100 Pa + 200 Pa (Q / 100 L/s)^2: 0.02 Q^2 + 3 Q - 900 = 0, Q = 150 L/s, 550 Pa.

mod common;
use common::{check_of, cmd_json, cmd_run, near, num, refused, TempDir};

const DEVICE: &str = "device point = 0 m3/h, 42 m\ndevice point = 10 m3/h, 40 m\ndevice point = 20 m3/h, 36 m\ndevice point = 30 m3/h, 30 m\ndevice point = 40 m3/h, 21 m\ndevice point = 50 m3/h, 9 m\n";
const SYS: &str = "system static head = 10 m\nsystem loss = 8 m at 20 m3/h\n";

fn duty(device: &str, rest: &str) -> String {
    format!("Statics operating 1\ntitle = invented pump, made-up numbers\n{device}{rest}end of the duty\n")
}

fn quad() -> String {
    duty(DEVICE, SYS)
}

fn run(t: &TempDir, text: &str) -> (i32, serde_json::Value) {
    cmd_json(t, "operating", "d.duty", text, &[])
}

#[test]
fn one_stable_crossing_is_the_operating_point() {
    let t = TempDir::new("op-one");
    let (c, j) = run(&t, &quad());
    assert_eq!(c, 0, "{j}");
    let p = &j["operating_point"];
    near(num(&p["flow"]), 30.943_895_816_079_873, 1e-9);
    near(num(&p["head"]), 29.150_493_765_528_115, 1e-9);
    assert_eq!(j["crossings_inside"].as_array().unwrap().len(), 1);
    assert_eq!(j["crossings_inside"][0]["stable"], true);
    assert!(j["crossings_outside"].as_array().unwrap().is_empty());
    assert_eq!(j["flow_unit"], "m3/h");
    assert_eq!(j["head_unit"], "m");
    let (c, text, _) = cmd_run(&t, "operating", "d.duty", &quad(), &[]);
    assert_eq!(c, 0);
    assert!(text.contains("crossing: flow 30.94 m3/h, head 29.15 m, stable") && text.contains("1 crossing inside it"), "{text}");
}

#[test]
fn flow_limits_and_the_suction_margin_are_judged_at_the_operating_point() {
    let t = TempDir::new("op-limits");
    let (c, j) = run(&t, &duty(DEVICE, &format!("{SYS}flow at least = 30 m3/h\nflow at most = 35 m3/h\n")));
    assert_eq!(c, 0, "{j}");
    near(num(&check_of(&j, "flow at least")["margin"]), 30.943_895_816_079_873 - 30., 1e-6);
    near(num(&check_of(&j, "flow at most")["margin"]), 35. - 30.943_895_816_079_873, 1e-6);
    let (c, j) = run(&t, &duty(DEVICE, &format!("{SYS}flow at least = 31 m3/h\n")));
    assert_eq!(c, 3, "{j}");
    assert_eq!(check_of(&j, "flow at least")["result"], "FAIL");
    assert!(num(&check_of(&j, "flow at least")["margin"]) < 0.);
    let (c, j) = run(&t, &duty(DEVICE, &format!("{SYS}flow at most = 30.9 m3/h\n")));
    assert_eq!(c, 3, "{j}");
    // Suction: NPSH available 6 m, required 2.617986977 m at the operating flow, margin asked 0.5 m: 3.382 m, 2.882 m over the ask.
    let npsh = "npsh available = 6 m\nnpsh required point = 10 m3/h, 1.5 m\nnpsh required point = 30 m3/h, 2.5 m\nnpsh required point = 50 m3/h, 5.0 m\nnpsh margin = 0.5 m\n";
    let (c, j) = run(&t, &duty(DEVICE, &format!("{SYS}{npsh}")));
    assert_eq!(c, 0, "{j}");
    near(num(&check_of(&j, "suction")["margin"]), 6. - 2.617_986_977_009_984 - 0.5, 1e-6);
    // An available NPSH of 3 m leaves 0.382 m, under the 0.5 m that was asked.
    let (c, j) = run(&t, &duty(DEVICE, &format!("{SYS}{}", npsh.replace("= 6 m", "= 3 m"))));
    assert_eq!(c, 3, "{j}");
    near(num(&check_of(&j, "suction")["margin"]), 3. - 2.617_986_977_009_984 - 0.5, 1e-6);
    // The operating flow outside the NPSH curve: Not checked, the curve is not continued.
    let short = "npsh available = 6 m\nnpsh required point = 10 m3/h, 1.5 m\nnpsh required point = 20 m3/h, 2.0 m\nnpsh margin = 0.5 m\n";
    let (c, j) = run(&t, &duty(DEVICE, &format!("{SYS}{short}")));
    assert_eq!(c, 5, "{j}");
    assert!(check_of(&j, "suction")["detail"].as_str().unwrap().contains("outside the NPSH required curve"), "{j}");
}

#[test]
fn more_than_one_crossing_is_told_and_not_judged() {
    let t = TempDir::new("op-three");
    let dev = "device point = 0 m3/h, 20 m\ndevice point = 10 m3/h, 16 m\ndevice point = 20 m3/h, 19 m\ndevice point = 30 m3/h, 12 m\ndevice point = 40 m3/h, 2 m\n";
    let (c, j) = run(&t, &duty(dev, "system static head = 18 m\nsystem loss = 0 m at 10 m3/h\nflow at least = 1 m3/h\n"));
    assert_eq!(c, 5, "{j}");
    let cs = j["crossings_inside"].as_array().unwrap();
    assert_eq!(cs.len(), 3, "{j}");
    for (k, (q, stable)) in [(5.0, true), (16.666_666_666_666_66, false), (21.428_571_428_571_42, true)].iter().enumerate() {
        near(num(&cs[k]["flow"]), *q, 1e-9);
        assert_eq!(cs[k]["stable"], *stable);
        near(num(&cs[k]["head"]), 18., 1e-9);
    }
    assert!(j["operating_point"].is_null());
    assert!(check_of(&j, "operating point")["detail"].as_str().unwrap().contains("3 crossings"), "{j}");
    // The limits are not judged without an operating point.
    assert_eq!(check_of(&j, "limits")["result"], "Not checked");
}

#[test]
fn a_crossing_on_a_rising_part_is_not_stable_and_one_outside_the_curve_is_only_told() {
    let t = TempDir::new("op-unstable");
    let dev = "device point = 0 m3/h, 6 m\ndevice point = 10 m3/h, 14 m\ndevice point = 20 m3/h, 12 m\ndevice point = 30 m3/h, 10 m\n";
    let (c, j) = run(&t, &duty(dev, "system static head = 9 m\nsystem loss = 0 m at 10 m3/h\n"));
    assert_eq!(c, 5, "{j}");
    let cs = j["crossings_inside"].as_array().unwrap();
    assert_eq!(cs.len(), 1, "{j}");
    near(num(&cs[0]["flow"]), 3.75, 1e-9);
    assert_eq!(cs[0]["stable"], false);
    let outside = j["crossings_outside"].as_array().unwrap();
    assert_eq!(outside.len(), 1, "{j}");
    near(num(&outside[0]["flow"]), 35., 1e-9);
    assert!(check_of(&j, "operating point")["detail"].as_str().unwrap().contains("not stable"), "{j}");
    assert!(check_of(&j, "operating point")["detail"].as_str().unwrap().contains("outside the measured curve"), "{j}");
}

#[test]
fn no_crossing_and_a_crossing_only_outside_the_measured_curve_are_not_checked() {
    let t = TempDir::new("op-none");
    // The system wants more than the pump gives at any flow.
    let (c, j) = run(&t, &duty(DEVICE, "system static head = 50 m\nsystem loss = 10 m at 20 m3/h\n"));
    assert_eq!(c, 5, "{j}");
    assert!(j["operating_point"].is_null());
    assert!(check_of(&j, "operating point")["detail"].as_str().unwrap().contains("system curve is above the device curve"), "{j}");
    // The pump is above the system over the whole curve: the crossing is only on the continued last line.
    let (c, j) = run(&t, &duty(DEVICE, "system static head = 6 m\nsystem loss = 1 m at 50 m3/h\n"));
    assert_eq!(c, 5, "{j}");
    assert!(j["crossings_inside"].as_array().unwrap().is_empty(), "{j}");
    let outside = j["crossings_outside"].as_array().unwrap();
    assert_eq!(outside.len(), 1, "{j}");
    near(num(&outside[0]["flow"]), 51.612_064_918_29, 1e-9);
    let d = check_of(&j, "operating point")["detail"].as_str().unwrap();
    assert!(d.contains("device curve is above the system curve") && d.contains("outside the measured curve") && d.contains("51.61"), "{d}");
    // A curve that starts at 10 m3/h, continued down to 0 on the left: the crossing at 4 m3/h is outside.
    let left = "device point = 10 m3/h, 30 m\ndevice point = 20 m3/h, 25 m\ndevice point = 30 m3/h, 15 m\n";
    let (c, j) = run(&t, &duty(left, "system static head = 33 m\nsystem loss = 0 m at 10 m3/h\n"));
    assert_eq!(c, 5, "{j}");
    near(num(&j["crossings_outside"][0]["flow"]), 4., 1e-9);
}

#[test]
fn a_system_curve_of_points_and_a_range_that_is_shorter_than_the_device() {
    let t = TempDir::new("op-points");
    let sys = "system point = 0 m3/h, 5 m\nsystem point = 20 m3/h, 12 m\nsystem point = 40 m3/h, 30 m\n";
    let (c, j) = run(&t, &duty(DEVICE, sys));
    assert_eq!(c, 0, "{j}");
    near(num(&j["operating_point"]["flow"]), 35., 1e-9);
    near(num(&j["operating_point"]["head"]), 25.5, 1e-9);
    near(num(&j["measured_range"]["to"]), 40., 1e-12);
    // Both ways in one file, and a system of one point: refused.
    refused(&t, "operating", &duty(DEVICE, &format!("{sys}{SYS}")), &[], &["both as points"]);
    refused(&t, "operating", &duty(DEVICE, "system point = 0 m3/h, 5 m\n"), &[], &["two points"]);
}

#[test]
fn a_fan_in_pascals_and_other_units_are_converted() {
    let t = TempDir::new("op-fan");
    let dev = "device point = 0 L/s, 800 Pa\ndevice point = 100 L/s, 700 Pa\ndevice point = 200 L/s, 400 Pa\ndevice point = 300 L/s, 0 Pa\n";
    let (c, j) = run(&t, &duty(dev, "system static head = 100 Pa\nsystem loss = 200 Pa at 100 L/s\nflow at least = 0.1 m3/s\n"));
    assert_eq!(c, 0, "{j}");
    near(num(&j["operating_point"]["flow"]), 150., 1e-9);
    near(num(&j["operating_point"]["head"]), 550., 1e-9);
    assert_eq!(j["head_unit"], "Pa");
    assert_eq!(j["flow_unit"], "L/s");
    near(num(&check_of(&j, "flow at least")["margin"]), 50., 1e-6);
}

#[test]
fn bad_input_is_refused_with_the_line() {
    let t = TempDir::new("op-bad");
    let go = |text: &str, words: &[&str]| refused(&t, "operating", text, &[], words);
    go("", &["empty"]);
    go(&format!("Statics operating 1\n{DEVICE}{SYS}"), &["cut"]);
    go("Statics operating 2\nend of the duty\n", &["not a duty"]);
    go(&duty("device point = 0 m3/h, 42 m\n", SYS), &["at least two"]);
    go(&duty(DEVICE, ""), &["system curve is missing"]);
    go(&duty(DEVICE, "system static head = 10 m\n"), &["system loss", "missing"]);
    go(&duty(DEVICE, "system loss = 8 m at 20 m3/h\n"), &["system curve is missing"]);
    go(&duty(DEVICE, "system static head = 10 m\nsystem loss = 8 m\n"), &["word at"]);
    go(&duty(DEVICE, "system static head = 10 m\nsystem loss = 8 m at 0 m3/h\n"), &["more than 0"]);
    go(&duty(DEVICE, "system static head = 10\nsystem loss = 8 m at 20 m3/h\n"), &["no unit"]);
    go(&duty(DEVICE, "system static head = 10 kg\nsystem loss = 8 m at 20 m3/h\n"), &["system static head"]);
    go(&duty(DEVICE, "system static head = -1 m\nsystem loss = 8 m at 20 m3/h\n"), &["0 or more"]);
    go(&duty(DEVICE, &format!("system static head = 11 m\n{SYS}")), &["twice"]);
    go(&duty(&DEVICE.replace("20 m3/h, 36 m", "5 m3/h, 36 m"), SYS), &["line 5", "go up"]);
    go(&duty(&DEVICE.replace("10 m3/h, 40 m", "10 m3/h; 40 m"), SYS), &["line 4", "flow and a head"]);
    go(&duty(&DEVICE.replace("10 m3/h, 40 m", "10,5 m3/h, 40 m"), SYS), &["line 4", "decimal comma"]);
    go(&duty(&DEVICE.replace("10 m3/h, 40 m", "ten m3/h, 40 m"), SYS), &["line 4", "flow"]);
    go(&duty(&DEVICE.replace("10 m3/h, 40 m", "10 m3/h, 40"), SYS), &["line 4", "head"]);
    go(&duty(&DEVICE.replace("10 m3/h, 40 m", "10 m3/h, -4 m"), SYS), &["line 4", "0 or more"]);
    go(&duty(&DEVICE.replace("10 m3/h, 40 m", "10 m, 40 m"), SYS), &["line 4", "flow"]);
    go(&duty(DEVICE, &format!("{SYS}colour = red\n")), &["colour", "not known"]);
    go(&duty(DEVICE, &format!("{SYS}npsh available = 6 m\n")), &["suction check needs all three"]);
    go(&duty(DEVICE, &format!("{SYS}flow at least = 40 m3/h\nflow at most = 30 m3/h\n")), &["above"]);
    go(&duty(DEVICE, &format!("{SYS}npsh available = 6 m\nnpsh required point = 10 m3/h, 1.5 m\nnpsh margin = 0.5 m\n")), &["two points"]);
    // A system curve that is a pressure against a device curve that is a length.
    go(&duty(DEVICE, "system static head = 100 Pa\nsystem loss = 8 Pa at 20 m3/h\n"), &["system static head"]);
}
