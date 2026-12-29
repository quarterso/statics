//! Rows 196, 197 and 198: `statics vn FILE.vn`. An invented aircraft: wing loading 700 Pa, sea level density 1.225 kg/m3, CLmax 1.6 up and 1.0 down,
//! limit load factors 3.8 and -1.5, manoeuvre speed 55 m/s, cruise 70, dive 90, gust density 1.0 kg/m3, mean chord 1.5 m, lift curve slope 5.0, gust speeds 12 and 6 m/s.
//! Worked by hand and again with python3 (the 12 digits are python's):
//!   Vs up = sqrt(2 · 700 / (1.225 · 1.6)) = 26.7261241912 m/s, Vs down = sqrt(2 · 700 / 1.225) = 33.8061701891 m/s.
//!   Stall line meets 3.8 at 26.7261241912 · sqrt(3.8) = 52.0988072252 m/s; and -1.5 at 33.8061701891 · sqrt(1.5) = 41.4039335605 m/s.
//!   Gust: mu = 2 · 700 / (1.0 · 1.5 · 5 · 9.80665) = 19.0347026423, K = 0.88 mu / (5.3 + mu) = 0.688339552426.
//!   dn at 70 m/s and 12 m/s = K · 1.225 · 12 · 70 · 5 / 1400 = 2.52964785516; at 90 m/s and 6 m/s = 1.62620219261.
//!   So n up at cruise 3.52964785516 (limit 3.8: margin 0.27035214484), down -1.52964785516 (limit -1.5: margin -0.02964785516).
//!   Points: (60 m/s, 2.5) inside, margin 1.3 g. (95, 1.0) above the dive speed by 5 m/s. (30, 2.0): the stall line allows 1.26 there: -0.74 g, it needs 37.8 m/s.
//!   (70, 4.0) -0.2 g past 3.8. (70, 3.8) on the line: margin 0. (70, -1.6) -0.1 g. (30, -1.0): the negative stall line allows -0.7875: -0.2125 g.

mod common;
use common::{check, close, js, st, TempDir};

const BODY: &str = "title = invented light aircraft\nwing loading = 700 Pa\nsea level density = 1.225 kg/m3\nclmax up = 1.6\nclmax down = 1.0\nlimit load factor up = 3.8\nlimit load factor down = -1.5\nmanoeuvre speed = 55 m/s\ncruise speed = 70 m/s\ndive speed = 90 m/s\n";
const GUST: &str = "density = 1.0 kg/m3\nmean chord = 1.5 m\nlift curve slope = 5.0\ngust speed at cruise = 12 m/s\ngust speed at dive = 6 m/s\n";

fn file(extra: &[&str]) -> String {
    format!("Statics vn 1\n{BODY}{}end of the vn\n", extra.concat())
}

fn go(t: &TempDir, text: &str, more: &[&str]) -> (i32, serde_json::Value) {
    let f = t.write("a.vn", text);
    let mut a = vec!["vn", f.to_str().unwrap()];
    a.extend_from_slice(more);
    js(t, &a)
}

#[test]
fn the_stall_speeds_and_the_manoeuvre_speed_by_hand() {
    let t = TempDir::new("vn-hand");
    let (code, j) = go(&t, &file(&[GUST, "point = 60 m/s at 2.5\n"]), &[]);
    assert_eq!(code, 3, "{j}");
    close(j["stall_speed_up"].as_f64().unwrap(), 26.726124191242437);
    close(j["stall_speed_down"].as_f64().unwrap(), 33.80617018914066);
    close(j["manoeuvre_speed_from_stall_up"].as_f64().unwrap(), 52.09880722517276);
    close(j["manoeuvre_speed_from_stall_down"].as_f64().unwrap(), 41.40393356054124);
    assert_eq!(j["units"]["speed"], "m/s");
    let m = check(&j, "manoeuvre speed against the stall line at the limit load factor up");
    assert_eq!(m["result"], "PASS");
    close(m["margin"].as_f64().unwrap(), 55. - 52.09880722517276);
    // A typed manoeuvre speed that is too low fails.
    let (code, j) = go(&t, &file(&[GUST]).replace("manoeuvre speed = 55 m/s", "manoeuvre speed = 50 m/s"), &[]);
    assert_eq!(code, 3);
    close(check(&j, "manoeuvre speed against the stall line at the limit load factor up")["margin"].as_f64().unwrap(), 50. - 52.09880722517276);
}

#[test]
fn the_gust_load_factors_by_the_pratt_formula_by_hand() {
    let t = TempDir::new("vn-gust");
    let (code, j) = go(&t, &file(&[GUST]), &[]);
    assert_eq!(code, 3, "{j}");
    close(j["gust"]["mass_ratio"].as_f64().unwrap(), 19.03470264225466);
    close(j["gust"]["alleviation_factor"].as_f64().unwrap(), 0.6883395524257834);
    close(j["gust"]["delta_n_at_cruise"].as_f64().unwrap(), 2.529647855164754);
    close(j["gust"]["delta_n_at_dive"].as_f64().unwrap(), 1.6262021926059131);
    let up = check(&j, "gust at the cruise speed, up");
    assert_eq!(up["result"], "PASS");
    close(up["margin"].as_f64().unwrap(), 3.8 - 3.529647855164754);
    let down = check(&j, "gust at the cruise speed, down");
    assert_eq!(down["result"], "FAIL");
    close(down["margin"].as_f64().unwrap(), -1.5296478551647539 + 1.5);
    close(check(&j, "gust at the dive speed, up")["margin"].as_f64().unwrap(), 3.8 - 2.626202192605913);
    close(check(&j, "gust at the dive speed, down")["margin"].as_f64().unwrap(), -0.6262021926059131 + 1.5);
    assert_eq!(check(&j, "gust at the dive speed, down")["margin_unit"], "g");
}

#[test]
fn points_are_inside_or_outside_and_say_why_with_the_edges_passing() {
    let t = TempDir::new("vn-points");
    let pts = "point = 60 m/s at 2.5\npoint = 95 m/s at 1.0\npoint = 30 m/s at 2.0\npoint = 70 m/s at 4.0\npoint = 70 m/s at 3.8\npoint = 70 m/s at -1.6\npoint = 30 m/s at -1.0\npoint = 70 m/s at -1.5\n";
    let (code, j) = go(&t, &file(&[GUST, pts]), &[]);
    assert_eq!(code, 3, "{j}");
    let c = check(&j, "point 1, 60 m/s at n 2.5");
    assert_eq!(c["result"], "PASS");
    close(c["margin"].as_f64().unwrap(), 1.3);
    let c = check(&j, "point 2, 95 m/s at n 1");
    assert_eq!(c["result"], "FAIL");
    close(c["margin"].as_f64().unwrap(), -5.);
    assert_eq!(c["margin_unit"], "m/s");
    assert!(c["detail"].as_str().unwrap().contains("above the dive speed"), "{c}");
    let c = check(&j, "point 3, 30 m/s at n 2");
    assert_eq!(c["result"], "FAIL");
    close(c["margin"].as_f64().unwrap(), 1.26 - 2.0 + 0.0 * 1.0);
    assert!(c["detail"].as_str().unwrap().contains("below the stall speed for this load factor: it needs 37.8 m/s"), "{c}");
    let c = check(&j, "point 4, 70 m/s at n 4");
    close(c["margin"].as_f64().unwrap(), -0.2);
    assert!(c["detail"].as_str().unwrap().contains("above the limit load factor 3.8"), "{c}");
    let c = check(&j, "point 5, 70 m/s at n 3.8");
    assert_eq!(c["result"], "PASS");
    assert_eq!(c["margin"].as_f64().unwrap(), 0.);
    let c = check(&j, "point 6, 70 m/s at n -1.6");
    close(c["margin"].as_f64().unwrap(), -0.1);
    assert!(c["detail"].as_str().unwrap().contains("below the limit load factor down -1.5"), "{c}");
    let c = check(&j, "point 7, 30 m/s at n -1");
    close(c["margin"].as_f64().unwrap(), -1.0 + 0.7875);
    assert!(c["detail"].as_str().unwrap().contains("below the negative stall line"), "{c}");
    assert_eq!(check(&j, "point 8, 70 m/s at n -1.5")["result"], "PASS");
    // A point exactly on the stall line passes (speed 26.7261241912 m/s x sqrt 3).
    let (_, j) = go(&t, &file(&[GUST, "point = 46.29100498862757 m/s at 3.0\n"]), &[]);
    assert_eq!(check(&j, "point 1, 46.29 m/s at n 3")["result"], "PASS");
    // Exactly at the dive speed passes.
    let (_, j) = go(&t, &file(&[GUST, "point = 90 m/s at 1.0\n"]), &[]);
    assert_eq!(check(&j, "point 1, 90 m/s at n 1")["result"], "PASS");
}

#[test]
fn units_of_pounds_per_square_foot_knots_and_kilometres_per_hour_give_the_same_numbers() {
    let t = TempDir::new("vn-units");
    let text = file(&[GUST, "point = 216 km/h at 2.5\n"]).replace("700 Pa", "14.619803963205092 lbf/ft2").replace("cruise speed = 70 m/s", "cruise speed = 136.06911 kt").replace("dive speed = 90 m/s", "dive speed = 324 km/h");
    let (_, j) = go(&t, &text, &[]);
    close(j["stall_speed_up"].as_f64().unwrap(), 26.726124191242437);
    // 324 km/h is 90 m/s and 136.06911 kt is 70 m/s to 1e-3.
    assert!((j["corners"][3]["speed"].as_f64().unwrap() - 90.).abs() < 1e-9, "{}", j["corners"]);
    assert!((j["corners"][2]["speed"].as_f64().unwrap() - 70.).abs() < 1e-3);
    let c = check(&j, "point 1, 60 m/s at n 2.5");
    assert!((c["margin"].as_f64().unwrap() - 1.3).abs() < 1e-9, "{c}");
}

#[test]
fn points_from_a_csv_file_with_a_unit_in_the_heading_or_in_the_cell() {
    let t = TempDir::new("vn-csv");
    let f = t.write("p.csv", "name,speed (km/h),load factor\nclimb,216,2.5\nlow,108,2.0\nend of the points\n");
    let (code, j) = go(&t, &file(&[GUST]), &["--points", f.to_str().unwrap()]);
    assert_eq!(code, 3, "{j}");
    assert_eq!(check(&j, "climb, 60 m/s at n 2.5")["result"], "PASS");
    let low = check(&j, "low, 30 m/s at n 2");
    assert_eq!(low["result"], "FAIL");
    assert!(low["detail"].as_str().unwrap().contains("below the stall speed"));
    let f = t.write("q.csv", "speed,n\n60 m/s,2.5\n116.63066954643628 kt,2.5\nend of the points\n");
    let (_, j) = go(&t, &file(&[GUST]), &["--points", f.to_str().unwrap()]);
    assert_eq!(check(&j, "point 1, 60 m/s at n 2.5")["result"], "PASS");
    assert_eq!(check(&j, "point 2, 60 m/s at n 2.5")["result"], "PASS");
}

#[test]
fn without_the_gust_group_or_points_the_answer_is_not_checked_and_the_text_says_what_it_is() {
    let t = TempDir::new("vn-open");
    let f = t.write("a.vn", &file(&["point = 60 m/s at 2.5\n"]));
    let (code, out, _) = st(&t, &["vn", f.to_str().unwrap()]);
    assert_eq!(code, 5, "{out}");
    assert!(out.contains("[Not checked] gust at the cruise speed, up: no gust group was typed"), "{out}");
    assert!(out.contains("The formulas are from memory") && out.contains("Nothing here shows compliance with a regulation"), "{out}");
    assert!(out.contains("Stall speed up 26.73 m/s"), "{out}");
    let (code, j) = go(&t, &file(&[GUST]), &[]);
    assert_eq!(code, 3);
    assert_eq!(check(&j, "flight points")["result"], "Not checked");
}

#[test]
fn bad_input_is_refused_with_a_reason_and_exit_2() {
    let t = TempDir::new("vn-bad");
    let ok = file(&[GUST, "point = 60 m/s at 2.5\n"]);
    for (what, text, needle) in [
        ("another header", ok.replace("Statics vn 1", "Statics vn 2"), "begin with"),
        ("no wing loading", ok.replace("wing loading = 700 Pa\n", ""), "wing loading"),
        ("a wing loading that is a mass", ok.replace("700 Pa", "700 kg"), "line"),
        ("no unit on the speed", ok.replace("cruise speed = 70 m/s", "cruise speed = 70"), "no unit"),
        ("a load factor down that is above 0", ok.replace("= -1.5", "= 1.5"), "below 0"),
        ("a load factor up of 1", ok.replace("= 3.8", "= 1"), "more than 1"),
        ("a CLmax of 0", ok.replace("clmax up = 1.6", "clmax up = 0"), "more than 0"),
        ("NaN as the density", ok.replace("1.225 kg/m3", "NaN kg/m3"), "line"),
        ("a decimal comma", ok.replace("= 3.8", "= 3,8"), "comma"),
        ("a cruise speed above the dive speed", ok.replace("dive speed = 90 m/s", "dive speed = 60 m/s"), "above the dive speed"),
        ("half of the gust group", ok.replace("mean chord = 1.5 m\n", ""), "mean chord"),
        ("a line that is not known", ok.replace("end of the vn", "colour = red\nend of the vn"), "colour"),
        ("a cut file", ok.replace("end of the vn\n", ""), "cut"),
        ("a point with no at", ok.replace("60 m/s at 2.5", "60 m/s 2.5"), "60 m/s at 2.5"),
        ("a point with a load factor of text", ok.replace("at 2.5", "at lots"), "not a number"),
        ("a point with no unit", ok.replace("point = 60 m/s", "point = 60"), "no unit"),
        ("a line twice", ok.replace("end of the vn", "dive speed = 95 m/s\nend of the vn"), "twice"),
        ("an empty file", String::new(), "empty"),
    ] {
        let f = t.write("b.vn", &text);
        let (code, out, err) = st(&t, &["vn", f.to_str().unwrap()]);
        assert_eq!(code, 2, "{what}: {out}{err}");
        assert!(err.contains("refused:") && err.contains(needle), "{what}: {err}");
    }
    let f = t.write("ok.vn", &ok);
    for (what, body, needle) in [
        ("a cut points file", "name,speed (m/s),n\na,60,2.5\n", "may be cut"),
        ("a points file with no unit", "name,speed,n\na,60,2.5\nend of the points\n", "no unit"),
        ("a points file with no speed column", "name,n\na,2.5\nend of the points\n", "needs the columns"),
        ("a speed of 0", "name,speed (m/s),n\na,0,2.5\nend of the points\n", "0 or negative"),
        ("a point twice", "name,speed (m/s),n\na,60,2.5\nA,70,2\nend of the points\n", "twice"),
        ("a point named like one in the file", "name,speed (m/s),n\npoint 1,60,2.5\nend of the points\n", "also in the V-n file"),
        ("a load factor that is NaN", "name,speed (m/s),n\na,60,NaN\nend of the points\n", "not a number"),
    ] {
        let p = t.write("p.csv", body);
        let (code, _, err) = st(&t, &["vn", f.to_str().unwrap(), "--points", p.to_str().unwrap()]);
        assert_eq!(code, 2, "{what}: {err}");
        assert!(err.contains(needle), "{what}: {err}");
    }
}
