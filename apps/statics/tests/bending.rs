//! Row 156: `statics bending FILE.section --mx .. --my .. --tension-limit .. --compression-limit ..`, two-axis bending of an unsymmetric section.
//! Worked a second way by a small Python script: the section by rectangles and the parallel axis theorem, the stress plane found by solving
//! Mx = integral(sigma y dA), My = -integral(sigma x dA) as a 2 by 2 system (not by the closed formula), and checked by summing sigma y and
//! sigma x over 40 000 little pieces of the walls (100 000 N·mm came back as 99 998, 50 000 as 50 000.3: the mesh).
//!   L section, mm: walls (0,0)-(60,0) and (0,0)-(0,40), both 4 thick. A = 400 mm², centroid (18, 8), Ixx = 60 053.333 mm⁴, Iyy = 158 613.333 mm⁴,
//!   Ixy = -57 600 mm⁴. Mx = 100 N·m, My = 50 N·m: stress = 0.444194 x + 2.091234 y (MPa, x and y from the centroid in mm).
//!     Nodes (0,0): -24.725362, (60,0): +1.926272, (0,40): +58.923996 MPa. Corners: highest tension 59.812383 MPa at (2, 40); highest compression
//!     -28.907829 MPa at (0, -2). Neutral axis -11.991832 degrees. Margins against 200 and 150 MPa: +2.343742 and +4.188977.
//!   Mx = 100 N·m alone: stress = 0.927910 x + 2.555189 y; highest 66.919486 MPa at (2, 40), lowest -42.254267 at (0, -2), neutral axis -19.958353 degrees.
//!   One wall (0,0)-(0,40), 4 thick: Ixx = 21 333.333, Iyy = 213.333 mm⁴. Mx = 100 N·m gives +93.75 MPa at the top (y = 40) and -93.75 at the bottom.
//!     My = 50 N·m gives +468.75 MPa where x is -2 (the corners at x = -2) and -468.75 where x is +2: a positive My puts tension at negative x.

use std::process::Command;

mod common;
use common::TempDir;

const L: &str = "Statics section 1\ntitle = invented L\nunit = mm\nwall: 0 | 0 | 60 | 0 | 4\nwall: 0 | 0 | 0 | 40 | 4\nend of the section\n";
const WALL: &str = "Statics section 1\ntitle = invented wall\nunit = mm\nwall: 0 | 0 | 0 | 40 | 4\nend of the section\n";

fn run(t: &TempDir, section: &str, args: &[&str]) -> (i32, String, String) {
    let f = t.write("s.section", section);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("bending").arg(&f).args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn args<'a>(mx: &'a str, my: &'a str, t: &'a str, c: &'a str) -> Vec<&'a str> {
    vec!["--mx", mx, "--my", my, "--tension-limit", t, "--compression-limit", c, "--json"]
}

fn json(t: &TempDir, section: &str, a: &[&str]) -> (i32, serde_json::Value) {
    let (c, out, err) = run(t, section, a);
    (c, serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}")))
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1e-300), "{a} is not {b}");
}

fn f(v: &serde_json::Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"))
}

#[test]
fn an_l_section_in_two_axis_bending_by_hand() {
    let t = TempDir::new("bend-l");
    let (c, j) = json(&t, L, &args("100 N*m", "50 N*m", "200 MPa", "150 MPa"));
    assert_eq!(c, 0, "{j}");
    near(f(&j["ixx_m4"]), 60_053.333_333_333_33e-12);
    near(f(&j["iyy_m4"]), 158_613.333_333_333_34e-12);
    near(f(&j["ixy_m4"]), -57_600e-12);
    near(f(&j["highest_tension"]["stress_pa"]), 59.812_383_495_759_576e6);
    near(f(&j["highest_tension"]["x"]), 2.);
    near(f(&j["highest_tension"]["y"]), 40.);
    near(f(&j["highest_compression"]["stress_pa"]), -28.907_829_451_538_824e6);
    near(f(&j["highest_compression"]["x"]), 0.);
    near(f(&j["highest_compression"]["y"]), -2.);
    near(f(&j["neutral_axis_angle_deg"]), -11.991_831_600_704_016);
    near(f(&j["highest_tension"]["margin"]), 200. / 59.812_383_495_759_576 - 1.);
    near(f(&j["highest_compression"]["margin"]), 150. / 28.907_829_451_538_824 - 1.);
    let nodes = j["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 3);
    near(f(&nodes[0]["stress_pa"]), -24.725_361_587_005_416e6);
    near(f(&nodes[1]["stress_pa"]), 1.926_272_175_900_553_7e6);
    near(f(&nodes[2]["stress_pa"]), 58.923_995_703_662_66e6);
    near(f(&j["stress_plane_pa_per_m"]["b_x"]), 0.444_193_896_048_432_85e9);
    near(f(&j["stress_plane_pa_per_m"]["c_y"]), 2.091_233_932_266_702_7e9);
    let mut a = args("100 N*m", "50 N*m", "200 MPa", "150 MPa");
    a.pop();
    let (c, text, _) = run(&t, L, &a);
    assert!(c == 0 && text.contains("Highest tension 59.81 MPa at (2, 40) mm, limit 200 MPa: PASS, margin 2.344") && text.contains("Neutral axis at -11.99 degrees"), "{text}");
    // Mx alone.
    let (_, j) = json(&t, L, &args("100 N*m", "0 N*m", "200 MPa", "150 MPa"));
    near(f(&j["highest_tension"]["stress_pa"]), 66.919_485_832_534_5e6);
    near(f(&j["highest_compression"]["stress_pa"]), -42.254_266_552_537_58e6);
    near(f(&j["neutral_axis_angle_deg"]), -19.958_352_716_878_323);
}

#[test]
fn the_signs_of_the_moments_follow_the_right_hand_rule() {
    let t = TempDir::new("bend-sign");
    let (_, j) = json(&t, WALL, &args("100 N*m", "0 N*m", "200 MPa", "200 MPa"));
    near(f(&j["highest_tension"]["stress_pa"]), 93.75e6);
    near(f(&j["highest_tension"]["y"]), 40.);
    near(f(&j["highest_compression"]["stress_pa"]), -93.75e6);
    near(f(&j["highest_compression"]["y"]), 0.);
    assert!(f(&j["neutral_axis_angle_deg"]).abs() < 1e-9, "{j}");
    let (c, j) = json(&t, WALL, &args("0 N*m", "50 N*m", "1000 MPa", "1000 MPa"));
    assert_eq!(c, 0, "{j}");
    near(f(&j["highest_tension"]["stress_pa"]), 468.75e6);
    near(f(&j["highest_tension"]["x"]), -2.);
    near(f(&j["highest_compression"]["x"]), 2.);
    near(f(&j["neutral_axis_angle_deg"]), 90.);
    // Other ways to write the unit.
    for m in ["100 Nm", "100 N·m", "100000 N*mm", "0.1 kNm"] {
        let (_, j) = json(&t, WALL, &args(m, "0 N*m", "200 MPa", "200 MPa"));
        near(f(&j["highest_tension"]["stress_pa"]), 93.75e6);
    }
}

#[test]
fn exactly_at_the_limit_passes_and_just_past_it_fails() {
    let t = TempDir::new("bend-edge");
    let (c, j) = json(&t, L, &args("100 N*m", "50 N*m", "59.812383495759576 MPa", "28.907829451538824 MPa"));
    assert_eq!(c, 0, "{j}");
    assert!(f(&j["highest_tension"]["margin"]).abs() < 1e-9 && f(&j["highest_compression"]["margin"]).abs() < 1e-9, "{j}");
    let (c, j) = json(&t, L, &args("100 N*m", "50 N*m", "59.81 MPa", "150 MPa"));
    assert_eq!(c, 3, "{j}");
    assert!(f(&j["highest_tension"]["margin"]) < 0. && f(&j["highest_tension"]["margin"]) > -1e-4);
    let (c, j) = json(&t, L, &args("100 N*m", "50 N*m", "200 MPa", "28.9 MPa"));
    assert_eq!(c, 3, "{j}");
    let (c, text, _) = run(&t, L, &["--mx", "100 N*m", "--my", "50 N*m", "--tension-limit", "59.81 MPa", "--compression-limit", "150 MPa"]);
    assert!(c == 3 && text.contains("limit 59.81 MPa: FAIL, margin -"), "{text}");
}

#[test]
fn a_section_that_is_not_whole_is_not_checked_but_a_failure_still_fails() {
    let t = TempDir::new("bend-open");
    let thick = L.replace("0 | 40 | 4", "0 | 40 | 8");
    let (c, j) = json(&t, &thick, &args("100 N*m", "50 N*m", "2000 MPa", "2000 MPa"));
    assert_eq!(c, 5, "{j}");
    assert!(j["not_checked"][0].as_str().unwrap().contains("is not thin"), "{j}");
    let (c, _) = json(&t, &thick, &args("100 N*m", "50 N*m", "20 MPa", "2000 MPa"));
    assert_eq!(c, 3);
    let apart = "Statics section 1\nunit = mm\nwall: 0 | 0 | 60 | 0 | 4\nwall: 0 | 20 | 60 | 20 | 4\nend of the section\n";
    let (c, j) = json(&t, apart, &args("100 N*m", "0 N*m", "2000 MPa", "2000 MPa"));
    assert_eq!(c, 5, "{j}");
    assert!(j["not_checked"][0].as_str().unwrap().contains("2 parts that do not touch"), "{j}");
    // The text says FAIL for a limit that is crossed.
    let (_, text, _) = run(&t, WALL, &["--mx", "100 N*m", "--my", "0 N*m", "--tension-limit", "1 MPa", "--compression-limit", "200 MPa"]);
    assert!(text.contains("FAIL"), "{text}");
}

#[test]
fn bad_input_is_refused_and_never_dropped() {
    let t = TempDir::new("bend-bad");
    let ok = ["--mx", "100 N*m", "--my", "50 N*m", "--tension-limit", "200 MPa", "--compression-limit", "150 MPa"];
    assert_eq!(run(&t, L, &ok).0, 0);
    let without = |name: &str| -> Vec<&str> {
        let mut v = vec![];
        let mut i = 0;
        while i < ok.len() {
            if ok[i] == name { i += 2 } else { v.push(ok[i]); i += 1 }
        }
        v
    };
    for name in ["--mx", "--my", "--tension-limit", "--compression-limit"] {
        let (c, out, err) = run(&t, L, &without(name));
        assert!(c == 2 && out.is_empty() && err.contains(&format!("{name} is missing")), "{name}: {err}");
    }
    let with = |name: &str, val: &str| -> Vec<String> { ok.iter().enumerate().map(|(i, x)| if i > 0 && ok[i - 1] == name { val.to_string() } else { x.to_string() }).collect() };
    let cases: Vec<(Vec<String>, &str)> = vec![
        (with("--mx", "100"), "has no unit"),
        (with("--mx", "100 mm"), "torque"),
        (with("--mx", "1,5 N*m"), "comma"),
        (with("--mx", "nan N*m"), "number"),
        (with("--my", "50 MPa"), "torque"),
        (with("--tension-limit", "200 N*m"), "pressure"),
        (with("--tension-limit", "0 MPa"), "more than 0"),
        (with("--compression-limit", "-150 MPa"), "more than 0"),
        (with("--compression-limit", "150"), "has no unit"),
    ];
    for (a, why) in cases {
        let refs: Vec<&str> = a.iter().map(String::as_str).collect();
        let (c, out, err) = run(&t, L, &refs);
        assert!(c == 2 && out.is_empty() && err.starts_with("refused:") && err.contains(why), "{why}: exit {c}, {err}");
    }
    let (c, _, err) = run(&t, L, &["--mx", "0 N*m", "--my", "0 N*m", "--tension-limit", "200 MPa", "--compression-limit", "150 MPa"]);
    assert!(c == 2 && err.contains("nothing to check"), "{err}");
    let mut twice = ok.to_vec();
    twice.extend(["--mx", "1 N*m"]);
    let (c, _, err) = run(&t, L, &twice);
    assert!(c == 2 && err.contains("twice"), "{err}");
    let mut unknown = ok.to_vec();
    unknown.extend(["--speed", "1"]);
    let (c, _, err) = run(&t, L, &unknown);
    assert!(c == 2 && err.contains("is not known"), "{err}");
    let (c, _, err) = run(&t, L, &["--mx"]);
    assert!(c == 2 && err.contains("needs a value"), "{err}");
    let (c, _, err) = run(&t, &L.replace("Statics section 1", "Statics plate 1"), &ok);
    assert!(c == 2 && err.contains("not a section file"), "{err}");
    let (c, _, err) = run(&t, &L.replace("end of the section\n", ""), &ok);
    assert!(c == 2 && err.contains("may be cut"), "{err}");
    let (c, _, err) = run(&t, &L.replace("| 4\nwall: 0 | 0 | 0", "| x\nwall: 0 | 0 | 0"), &ok);
    assert!(c == 2 && err.contains("not a number"), "{err}");
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(["bending", "/nonexistent/x.section"]).args(ok).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).args(["bending"]).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
}
