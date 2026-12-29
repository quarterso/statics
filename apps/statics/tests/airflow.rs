//! Row 152: `statics airflow --power ... --rise ... --density|--altitude ... [--flow | --fan --system]`. All numbers are made up. By hand, and again with python3:
//!   60 W, an allowed air rise of 10 K, air of 1.2 kg/m3, cp 1005 J/(kg K): needed airflow Q = 60 / (1.2 · 1005 · 10) = 0.004975124378 m3/s (17.9104 m3/h, 4.9751 L/s).
//!   At 0.005 m3/s the rise is 60 / (1.2 · 1005 · 0.005) = 9.950248756 K: margin 0.049751 K, and 0.005 - 0.004975124 = 2.4876e-5 m3/s.
//!   At 0.004 m3/s the rise is 12.4378 K: margin -2.4378 K, FAIL.
//!   At 1500 m the standard atmosphere has 1.0581 kg/m3 (the usual table says 1.0581): Q = 0.0056424 m3/s.
//!   Fan curve (m3/h, Pa): (0, 120) (20, 100) (40, 60) (60, 0), the enclosure loses 50 Pa at 40 m3/h, so 50 (Q / 40)^2: they meet at 41.7998 m3/h = 0.011611049 m3/s,
//!   54.6 Pa; the air rise there is 4.2848 K, margin 5.7152 K.

mod common;
use common::{check, close, js, st, TempDir};

static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

const BASE: [&str; 8] = ["airflow", "--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--json"];

fn go(more: &[&str]) -> (i32, serde_json::Value) {
    let t = TempDir::new(&format!("air-{}", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    let mut a: Vec<&str> = BASE[..7].to_vec();
    a.extend_from_slice(more);
    js(&t, &a)
}

#[test]
fn the_needed_airflow_and_the_air_rise_at_a_given_airflow_by_hand() {
    let (code, j) = go(&["--flow", "0.005 m3/s"]);
    assert_eq!(code, 0, "{j}");
    close(j["needed_airflow"].as_f64().unwrap(), 0.004975124378109453);
    assert_eq!(j["units"]["airflow"], "m3/s");
    let r = check(&j, "air rise at the airflow on hand");
    assert_eq!(r["result"], "PASS");
    close(r["margin"].as_f64().unwrap(), 10. - 9.950248756218905);
    assert_eq!(r["margin_unit"], "K");
    let q = check(&j, "airflow on hand against the needed airflow");
    close(q["margin"].as_f64().unwrap(), 0.005 - 0.004975124378109453);
    assert_eq!(q["margin_unit"], "m3/s");
    let (code, j) = go(&["--flow", "0.004 m3/s"]);
    assert_eq!(code, 3, "{j}");
    let r = check(&j, "air rise at the airflow on hand");
    assert_eq!(r["result"], "FAIL");
    close(r["margin"].as_f64().unwrap(), 10. - 12.437810945273633);
    close(j["air_rise_at_airflow_on_hand"].as_f64().unwrap(), 12.437810945273633);
}

#[test]
fn exactly_the_needed_airflow_passes_and_a_little_less_fails() {
    let (code, j) = go(&["--flow", "0.004975124378109453 m3/s"]);
    assert_eq!(code, 0, "{j}");
    assert!(check(&j, "air rise at the airflow on hand")["margin"].as_f64().unwrap().abs() < 1e-9);
    let (code, j) = go(&["--flow", "0.004975 m3/s"]);
    assert_eq!(code, 3, "{j}");
    assert!(check(&j, "air rise at the airflow on hand")["margin"].as_f64().unwrap() < 0.);
}

#[test]
fn units_of_flow_power_rise_and_specific_heat_give_the_same_answer() {
    let t = TempDir::new("air-units");
    for flow in ["17.91044776119403 m3/h", "4.975124378109452 L/s", "10.54169155865331 cfm"] {
        let (code, j) = js(&t, &["airflow", "--power", "0.06 kW", "--rise", "18 °F", "--density", "1.2 kg/m3", "--cp", "1.005 kJ/kg/K", "--flow", flow]);
        assert_eq!(code, 0, "{flow}: {j}");
        close(j["needed_airflow"].as_f64().unwrap(), 0.004975124378109453);
        assert!(check(&j, "air rise at the airflow on hand")["margin"].as_f64().unwrap().abs() < 1e-6, "{flow}: {j}");
    }
    let (_, j) = js(&t, &["airflow", "--power", "60 W", "--rise", "10 C", "--density", "0.0012 g/cm3", "--flow", "0.005 m3/s"]);
    close(j["needed_airflow"].as_f64().unwrap(), 0.004975124378109453);
}

#[test]
fn the_density_from_an_altitude_follows_the_standard_atmosphere() {
    let t = TempDir::new("air-isa");
    let (_, j) = js(&t, &["airflow", "--power", "60 W", "--rise", "10 K", "--altitude", "1500 m", "--flow", "0.006 m3/s"]);
    assert!((j["density"].as_f64().unwrap() - 1.0581).abs() < 1e-4, "{j}");
    assert!((j["needed_airflow"].as_f64().unwrap() - 0.0056424).abs() < 1e-6, "{j}");
    // Sea level is 1.225 kg/m3, and 11000 m is 0.3639 in the usual table.
    let (_, j) = js(&t, &["airflow", "--power", "60 W", "--rise", "10 K", "--altitude", "0 m", "--flow", "0.006 m3/s"]);
    assert!((j["density"].as_f64().unwrap() - 1.225).abs() < 1e-3, "{j}");
    let (_, j) = js(&t, &["airflow", "--power", "60 W", "--rise", "10 K", "--altitude", "11000 m", "--flow", "0.006 m3/s"]);
    assert!((j["density"].as_f64().unwrap() - 0.3639).abs() < 2e-4, "{j}");
    // Above the range of the formula nothing is worked out.
    for h in ["12000 m", "-100 m"] {
        let (code, out, _) = st(&t, &["airflow", "--power", "60 W", "--rise", "10 K", "--altitude", h, "--flow", "0.006 m3/s"]);
        assert_eq!(code, 5, "{h}: {out}");
        assert!(out.contains("outside 0 to 11000 m"), "{out}");
    }
}

#[test]
fn the_operating_point_of_a_fan_curve_and_the_system_curve_gives_the_airflow() {
    let t = TempDir::new("air-fan");
    let fan = t.write("fan.csv", "flow (m3/h),pressure (Pa)\n0,120\n20,100\n40,60\n60,0\nend of the fan curve\n");
    let (code, j) = js(&t, &["airflow", "--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--fan", fan.to_str().unwrap(), "--system", "50 Pa at 40 m3/h"]);
    assert_eq!(code, 0, "{j}");
    close(j["airflow_on_hand"].as_f64().unwrap(), 0.011611049245159608);
    close(check(&j, "air rise at the airflow on hand")["margin"].as_f64().unwrap(), 5.715181054646312);
    // The same curve in other units: litres a second and millibar (20 m3/h is 5.5556 L/s, 60 Pa is 0.06 kPa).
    let fan2 = t.write("fan2.csv", "flow (L/s),pressure (kPa)\n0,0.12\n5.555555555555555,0.10\n11.11111111111111,0.06\n16.666666666666668,0\nend of the fan curve\n");
    let (_, j2) = js(&t, &["airflow", "--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--fan", fan2.to_str().unwrap(), "--system", "0.05 kPa at 11.11111111111111 L/s"]);
    assert!((j2["airflow_on_hand"].as_f64().unwrap() - 0.011611049245159608).abs() < 1e-8, "{j2}");
    // A fan that is too weak for the air rise fails.
    let (code, j) = js(&t, &["airflow", "--power", "600 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--fan", fan.to_str().unwrap(), "--system", "50 Pa at 40 m3/h"]);
    assert_eq!(code, 3, "{j}");
    assert_eq!(check(&j, "air rise at the airflow on hand")["result"], "FAIL");
}

#[test]
fn a_fan_curve_that_does_not_meet_the_system_inside_its_points_is_not_checked() {
    let t = TempDir::new("air-nofan");
    let fan = t.write("fan.csv", "flow (m3/h),pressure (Pa)\n0,120\n20,100\n40,60\n60,10\nend of the fan curve\n");
    let (code, out, _) = st(&t, &["airflow", "--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--fan", fan.to_str().unwrap(), "--system", "1 Pa at 40 m3/h"]);
    assert_eq!(code, 5, "{out}");
    assert!(out.contains("stable point inside the measured curve") && out.contains("no operating point was taken"), "{out}");
    assert!(out.contains("Needed airflow: 0.004975 m3/s"), "{out}");
}

#[test]
fn without_an_airflow_the_needed_one_is_told_and_nothing_passes() {
    let t = TempDir::new("air-none");
    let (code, out, _) = st(&t, &["airflow", "--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3"]);
    assert_eq!(code, 5, "{out}");
    assert!(out.contains("Needed airflow: 0.004975 m3/s (17.91 m3/h, 4.975 L/s)") && out.contains("[Not checked] air rise at the airflow on hand"), "{out}");
    assert!(out.contains("cp 1005 J/(kg K) (air, taken here: --cp says another)"), "{out}");
}

#[test]
fn bad_input_is_refused_with_a_reason_and_exit_2() {
    let t = TempDir::new("air-bad");
    let fan = t.write("fan.csv", "flow (m3/h),pressure (Pa)\n0,120\n20,100\n40,60\n60,0\nend of the fan curve\n");
    let f = fan.to_str().unwrap();
    let cut = t.write("cut.csv", "flow (m3/h),pressure (Pa)\n0,120\n20,100\n").to_str().unwrap().to_string();
    let back = t.write("back.csv", "flow (m3/h),pressure (Pa)\n20,100\n10,120\nend of the fan curve\n").to_str().unwrap().to_string();
    let nounit = t.write("nounit.csv", "flow,pressure\n0,120\n20,100\nend of the fan curve\n").to_str().unwrap().to_string();
    let nan = t.write("nan.csv", "flow (m3/h),pressure (Pa)\n0,NaN\n20,100\nend of the fan curve\n").to_str().unwrap().to_string();
    let one = t.write("one.csv", "flow (m3/h),pressure (Pa)\n0,120\nend of the fan curve\n").to_str().unwrap().to_string();
    for (what, args, needle) in [
        ("no power", vec!["--rise", "10 K", "--density", "1.2 kg/m3"], "--power"),
        ("no rise", vec!["--power", "60 W", "--density", "1.2 kg/m3"], "--rise"),
        ("no density and no altitude", vec!["--power", "60 W", "--rise", "10 K"], "--density or --altitude"),
        ("both density and altitude", vec!["--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--altitude", "100 m"], "both"),
        ("a power of 0", vec!["--power", "0 W", "--rise", "10 K", "--density", "1.2 kg/m3"], "more than 0"),
        ("a rise below 0", vec!["--power", "60 W", "--rise", "-3 K", "--density", "1.2 kg/m3"], "more than 0"),
        ("a rise without a unit", vec!["--power", "60 W", "--rise", "10", "--density", "1.2 kg/m3"], "no unit"),
        ("a density that is a length", vec!["--power", "60 W", "--rise", "10 K", "--density", "1.2 m"], "--density"),
        ("a density of 0", vec!["--power", "60 W", "--rise", "10 K", "--density", "0 kg/m3"], "--density"),
        ("a cp without a unit", vec!["--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--cp", "1005"], "no unit"),
        ("a flow of 0", vec!["--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--flow", "0 m3/s"], "more than 0"),
        ("a flow that is text", vec!["--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--flow", "lots cfm"], "--flow"),
        ("a decimal comma", vec!["--power", "60,5 W", "--rise", "10 K", "--density", "1.2 kg/m3"], "comma"),
        ("a flow and a fan", vec!["--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--flow", "0.005 m3/s", "--fan", f, "--system", "50 Pa at 40 m3/h"], "both"),
        ("a fan with no system", vec!["--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--fan", f], "--system"),
        ("a system with no fan", vec!["--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--system", "50 Pa at 40 m3/h"], "--fan"),
        ("a system that is no pressure at a flow", vec!["--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--fan", f, "--system", "50 Pa"], "the word at"),
        ("a cut fan curve", vec!["--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--fan", cut.as_str(), "--system", "50 Pa at 40 m3/h"], "may be cut"),
        ("flows that go back", vec!["--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--fan", back.as_str(), "--system", "50 Pa at 40 m3/h"], "go up"),
        ("a fan curve with no unit", vec!["--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--fan", nounit.as_str(), "--system", "50 Pa at 40 m3/h"], "no unit"),
        ("a fan curve with NaN", vec!["--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--fan", nan.as_str(), "--system", "50 Pa at 40 m3/h"], "line 2"),
        ("a fan curve of one point", vec!["--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--fan", one.as_str(), "--system", "50 Pa at 40 m3/h"], "two points"),
        ("an option that is not known", vec!["--power", "60 W", "--rise", "10 K", "--density", "1.2 kg/m3", "--colour", "red"], "not known"),
    ] {
        let mut a = vec!["airflow"];
        a.extend(args);
        let (code, out, err) = st(&t, &a);
        assert_eq!(code, 2, "{what}: {out}{err}");
        assert!(err.contains("refused:") && err.contains(needle), "{what}: {err}");
    }
}
