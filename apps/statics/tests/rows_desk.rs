//! Rows 12, 22, 23, 38, 39, 49, 52, 69, 90, 108, 110, 111 and 113 of the job list, each through the command itself.
//! The inputs in samples/desk are made up. The expected numbers were worked out apart from the program, by python3
//! scripts (closed form geometry, brute force, finite differences) or by hand, as said at each test.

use std::path::{Path, PathBuf};
use std::process::Command;

use quarter_solid::step::boxes::{Group, Piece, Put, boxes};

use serde_json::Value;

fn sample(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/desk").join(name).to_string_lossy().into_owned()
}

fn text(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_statics")).args(args).output().expect("statics runs");
    let t = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    println!("$ statics {}\n{t}exit {:?}", args.join(" "), out.status.code());
    (out.status.code().unwrap_or(-1), t)
}

fn run(args: &[&str]) -> (i32, Value) {
    let mut a = args.to_vec();
    a.push("--json");
    let (code, t) = text(&a);
    (code, serde_json::from_str(&t).unwrap_or(Value::Null))
}

fn value(v: &Value, name: &str) -> f64 {
    v["values"].as_array().and_then(|a| a.iter().find(|x| x["name"] == name)).unwrap_or_else(|| panic!("no value {name}"))["value"].as_f64().expect("a number")
}

fn near(v: &Value, name: &str, want: f64, tol: f64) {
    let got = value(v, name);
    assert!((got - want).abs() <= tol, "{name}: {got}, expected {want}");
}

fn result<'a>(v: &'a Value, name: &str) -> &'a str {
    v["checks"].as_array().and_then(|a| a.iter().find(|x| x["check"] == name)).unwrap_or_else(|| panic!("no check {name}"))["result"].as_str().expect("a word")
}

/// A folder of this test's own.
fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("statics-desk-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("a folder");
    d
}

fn file(dir: &Path, name: &str, body: &str) -> String {
    let p = dir.join(name);
    std::fs::write(&p, body).expect("written");
    p.to_string_lossy().into_owned()
}

fn edited(sample_name: &str, dir: &Path, from: &str, to: &str) -> String {
    let t = std::fs::read_to_string(sample(sample_name)).expect("the sample");
    assert!(t.contains(from), "{from}");
    file(dir, sample_name, &t.replace(from, to))
}

/// Row 12. T 2, R 3, K 0.44: a 90 deg allowance is (pi/2)(3 + 0.88) = 6.0947, the deduction 2*5 - 6.0947 = 3.9053.
/// X = 25 + 100 + 25 - 2 x 3.9053 = 142.189. Y = 60 + 30 + 15 - 2 x 3.9053 = 97.189.
#[test]
fn row_12_flat_pattern_and_dxf() {
    let d = folder("flat");
    let dxf = d.join("tray.dxf");
    let (code, v) = run(&["flat", &sample("tray.flat"), "--dxf", &dxf.to_string_lossy()]);
    assert_eq!(code, 0);
    near(&v, "flat pattern, X", 142.1894, 1e-3);
    near(&v, "flat pattern, Y", 97.1894, 1e-3);
    near(&v, "bend allowance of a 90 deg bend", 6.0947, 1e-3);
    let t = std::fs::read_to_string(&dxf).expect("a drawing");
    assert!(t.starts_with("0\nSECTION") && t.ends_with("EOF\n"));
    assert_eq!(t.matches("\nBEND_UP\n").count(), 3);
    assert_eq!(t.matches("\nBEND_DOWN\n").count(), 1);
    assert_eq!(t.matches("0\nCIRCLE\n").count(), 2);
    // A drawing is never written over.
    assert_eq!(text(&["flat", &sample("tray.flat"), "--dxf", &dxf.to_string_lossy()]).0, 2);
    // A hole that reaches into a bend fails, and no drawing is written.
    let bad = edited("tray.flat", &d, "hole = east 1; 14 mm", "hole = east 1; 6 mm");
    let other = d.join("bad.dxf");
    assert_eq!(text(&["flat", &bad, "--dxf", &other.to_string_lossy()]).0, 2);
    assert!(!other.exists());
    assert_eq!(run(&["flat", &bad]).0, 3);
    // No least hole distance: not checked, never passed.
    assert_eq!(run(&["flat", &edited("tray.flat", &d, "min hole to bend = 4 mm\n", "")]).0, 5);
}

/// Row 22. A four bar 30, 80, 70 on a base of 100. By circle intersection in python3, one degree of drive at a time:
/// C runs over x 38.00 to 86.00 and y 32.50 to 68.59; under 100 N down at C the drive torque is largest, 2.0564 N m, at
/// 318.5 deg, by the slope of C's height. At 0 deg joint equilibrium at C by hand gives -42.28 N in BC and -69.63 N in
/// DC, and so a drive torque of 1.041 N m.
#[test]
fn row_22_four_bar() {
    let d = folder("linkage");
    let (code, v) = run(&["linkage", &sample("fourbar.linkage")]);
    assert_eq!(code, 0);
    near(&v, "C: least X", 38.00, 0.01);
    near(&v, "C: greatest X", 86.00, 0.01);
    near(&v, "C: least Y", 32.496, 0.01);
    near(&v, "C: greatest Y", 68.586, 0.01);
    near(&v, "greatest drive torque", 2.0564, 0.001);
    near(&v, "at drive angle", 318.5, 0.3);
    assert_eq!(result(&v, "travel of C"), "PASS");
    let lines = v["lines"].to_string();
    assert!(lines.contains("[drive 0 deg]") && lines.contains("drive torque 1.041 N"), "{lines}");
    // Loads and no limit: the forces are not judged, so not a pass.
    let none = edited("fourbar.linkage", &d, "torque limit = 10 N*m\nlink force limit = 500 N\n", "");
    assert_eq!(run(&["linkage", &none]).0, 5);
    // A crank of 60 cannot go round (60 + 100 > 80 + 70): it locks, and that fails.
    let long = edited("fourbar.linkage", &d, "point = B; 0 mm; 30 mm", "point = B; 0 mm; 60 mm");
    let long = file(&d, "long.linkage", &std::fs::read_to_string(long).expect("read").replace("link = A; B; 30 mm", "link = A; B; 60 mm"));
    let (code, v) = run(&["linkage", &long]);
    assert_eq!(code, 3);
    assert_eq!(result(&v, "moves through the whole sweep"), "FAIL");
}

/// Row 23. Runs of 200, 150 and 100 with two bends of radius 25: straights 175, 100, 75, and
/// 450 - 4 x 25 + 2 x 25 x pi / 2 = 428.54. The second bend plane is turned +90 deg. The bracket is 30 mm from the
/// centre lines, so 25 mm from the tube's skin.
#[test]
fn row_23_route() {
    let d = folder("route");
    let (code, v) = run(&["route", &sample("fuel.route")]);
    assert_eq!(code, 0);
    near(&v, "cut length", 428.54, 0.01);
    let lines = v["lines"].to_string();
    assert!(lines.contains("straight 175 mm") && lines.contains("straight 100 mm") && lines.contains("straight 75 mm"), "{lines}");
    assert!(lines.contains("turn the plane 90 deg"), "{lines}");
    assert_eq!(result(&v, "clearance to bracket"), "PASS");
    let c = v["checks"].as_array().and_then(|a| a.iter().find(|x| x["check"] == "clearance to bracket")).expect("there");
    assert!(c["detail"].as_str().expect("words").starts_with("25 mm"), "{c}");
    // A box on the second run is hit; a bend too tight for the run fails.
    let hit = edited("fuel.route", &d, "120 mm; 30 mm; -20 mm; 170 mm", "120 mm; 30 mm; -20 mm; 198 mm");
    assert_eq!(run(&["route", &hit]).0, 3);
    let tight = edited("fuel.route", &d, "bend radius = 25 mm\nmin", "bend radius = 80 mm\nmin");
    assert_eq!(run(&["route", &tight]).0, 3);
}

const HOSE: &str = "statics route 1\nhose length = 1000 mm\noutside diameter = 20 mm\nmin bend radius = 120 mm\nbend radius at = inside\nmin slack = 100 mm\n\
fixed end = 0 mm; 0 mm; 0 mm; 1 0 0\nmoving end = home; 0 mm; 0 mm; -300 mm; 1 0 0\nmoving end = out; 400 mm; 0 mm; -300 mm; 1 0 0\nend of the route\n";

/// Row 23, a hose driven by an end that moves. The radius of 120 at the inside is 130 at the center line. Length needed, by
/// hand: half a turn of 130, 408.407, and the line between the centers of the arcs: 40 at home, hypot(400, 40) = 401.995 out.
/// Tightest radius: tests/hose.py (python3, shooting with Runge-Kutta, where the program solves all steps at once) gives 141.899 and
/// 160.605 at the center line, so 131.899 and 150.605 at the inside.
#[test]
fn row_23_a_hose_whose_end_moves() {
    let d = folder("hose");
    let ask = |t: &str| run(&["route", &file(&d, "a.route", t)]);
    let swap = |from: &str, to: &str| {
        assert!(HOSE.contains(from), "{from}");
        ask(&HOSE.replace(from, to))
    };
    let detail = |v: &Value, name: &str| v["checks"].as_array().and_then(|a| a.iter().find(|x| x["check"] == name)).unwrap_or_else(|| panic!("no check {name}"))["detail"].as_str().expect("words").to_string();
    let way = "on the way from home to out";
    let (code, v) = ask(HOSE);
    assert_eq!(code, 0, "{v}");
    near(&v, "length needed at home", 448.407, 0.001);
    near(&v, "slack at home", 551.593, 0.001);
    near(&v, "bend radius at home", 131.899, 0.01);
    near(&v, "length needed at out", 810.402, 0.001);
    near(&v, "slack at out", 189.598, 0.001);
    near(&v, "bend radius at out", 150.605, 0.01);
    // The last of the nine points on the way is 360 out: 1000 - 408.407 - hypot(360, 40) = 229.378. The first, 40 out, has the tightest bend: 142.218 - 10.
    assert_eq!(result(&v, way), "PASS");
    assert!(detail(&v, way).contains("least slack 229.4 mm") && detail(&v, way).contains("132.2"), "{v}");
    // More slack or a larger radius is asked for than there is, or less slack.
    let (code, v) = swap("min slack = 100 mm", "min slack = 200 mm");
    assert!(code == 3 && result(&v, "slack at out") == "FAIL" && result(&v, "slack at home") == "PASS" && result(&v, way) == "PASS", "{v}");
    let (code, v) = swap("min bend radius = 120 mm", "min bend radius = 135 mm");
    assert!(code == 3 && result(&v, "bend radius at home") == "FAIL" && result(&v, "bend radius at out") == "PASS" && result(&v, way) == "FAIL", "{v}");
    let (code, v) = swap("min slack = 100 mm", "max slack = 500 mm");
    assert!(code == 3 && result(&v, "not too much slack at home") == "FAIL" && result(&v, "not too much slack at out") == "PASS", "{v}");
    // The same 135 at the center line is met: there the hose has 141.899.
    assert_eq!(ask(&HOSE.replace("min bend radius = 120 mm", "min bend radius = 135 mm").replace("= inside", "= center line")).0, 0);
    // 600 mm are 210.402 too short out there, and 490 mm do not span the 500 between the ends.
    let (code, v) = swap("hose length = 1000 mm", "hose length = 600 mm");
    assert!(code == 3 && result(&v, "slack at out") == "FAIL", "{v}");
    near(&v, "slack at out", -210.402, 0.001);
    let (code, v) = swap("hose length = 1000 mm", "hose length = 490 mm");
    assert!(code == 3 && detail(&v, "slack at out").contains("10 mm further apart"), "{v}");
}

/// Row 23. Two shapes that are known exactly. Half a circle: a hose of pi x 100 between ends 200 apart has the radius 100
/// all along. And the buckled strip with both ends held (Euler), with K = 1.685750355 and E = 1.467462209 of the modulus 0.5: the ends
/// are L (2 E / K - 1) = 741.0196 apart, and the tightest radius is L / (4 K) = 148.302 for L = 1000.
#[test]
fn row_23_a_hose_against_shapes_known_exactly() {
    let d = folder("hose-exact");
    let ask = |t: &str| run(&["route", &file(&d, "a.route", t)]);
    let one = |length: &str, limit: &str, end: &str| format!("statics route 1\nhose length = {length}\noutside diameter = 20 mm\nmin bend radius = {limit}\nbend radius at = center line\nfixed end = 0 mm; 0 mm; 0 mm; 1 0 0\nmoving end = there; {end}\nend of the route\n");
    let half = |limit: &str| ask(&one("314.159265358979 mm", limit, "0 mm; 200 mm; 0 mm; 1 0 0"));
    let (code, v) = half("99 mm");
    assert_eq!(code, 0, "{v}");
    near(&v, "bend radius at there", 100., 0.01);
    // pi x 99 and 2 straight.
    near(&v, "length needed at there", 313.0177, 0.001);
    let (code, v) = half("101 mm");
    assert!(code == 3 && result(&v, "bend radius at there") == "FAIL" && result(&v, "slack at there") == "FAIL", "{v}");
    // Just at the limit nothing is decided about the bend.
    let (code, v) = half("100 mm");
    assert!(code == 5 && result(&v, "bend radius at there") == "Not checked" && result(&v, "slack at there") == "PASS", "{v}");
    let (code, v) = ask(&one("1000 mm", "140 mm", "741.0196 mm; 0 mm; 0 mm; -1 0 0"));
    assert_eq!(code, 0, "{v}");
    near(&v, "bend radius at there", 148.302, 0.03);
    near(&v, "length needed at there", 741.0196, 1e-4);
    assert_eq!(ask(&one("1000 mm", "150 mm", "741.0196 mm; 0 mm; 0 mm; -1 0 0")).0, 3);
    // A quarter turn, by tests/hose.py: 158.133. The length by hand: a quarter of 130 is 204.204, and hypot(370, 170) = 407.185.
    let (code, v) = ask(&one("1000 mm", "130 mm", "500 mm; 0 mm; -300 mm; 0 0 1"));
    assert_eq!(code, 0, "{v}");
    near(&v, "bend radius at there", 158.133, 0.01);
    near(&v, "length needed at there", 611.389, 0.001);
}

/// Row 23. An end that goes past the fixed one has the most slack between its two places. By hand, with a radius of 50 mm at the center line: straight
/// across, 500 mm are needed and 500 of the 1000 are slack. At 500 up or down it is two arcs and a straight, root(500² + 400² - 100²) = 632.456 and
/// 2 x 50 x (atan(400 / 500) + asin(100 / 640.312)) = 83.156, so 284.389 of slack.
#[test]
fn row_23_the_largest_slack_on_the_way_is_held_against_its_limit() {
    let d = folder("hose-slack");
    let way = "on the way from low to high";
    let ask = |most: &str, low: &str, high: &str| {
        let text = format!("statics route 1\nhose length = 1000 mm\noutside diameter = 20 mm\nmin bend radius = 50 mm\nbend radius at = center line\nmax slack = {most}\nfixed end = 0 mm; 0 mm; 0 mm; 1 0 0\nmoving end = low; 500 mm; 0 mm; {low}; -1 0 0\nmoving end = high; 500 mm; 0 mm; {high}; -1 0 0\nend of the route\n");
        let (code, v) = run(&["route", &file(&d, "a.route", &text)]);
        let told = v["checks"].as_array().and_then(|a| a.iter().find(|x| x["check"] == way)).unwrap_or_else(|| panic!("no way: {v}"))["detail"].as_str().expect("words").to_string();
        (code, v, told)
    };
    let (code, v, told) = ask("300 mm", "-500 mm", "500 mm");
    near(&v, "slack at low", 284.389, 0.001);
    near(&v, "slack at high", 284.389, 0.001);
    assert!(result(&v, "not too much slack at low") == "PASS" && result(&v, "not too much slack at high") == "PASS", "{v}");
    assert!(code == 3 && result(&v, way) == "FAIL" && told.contains("largest slack 500 mm against at most 300 mm"), "{v}");
    // Just as much as there is, and a little more, is met.
    for most in ["500 mm", "510 mm"] {
        let (code, v, told) = ask(most, "-500 mm", "500 mm");
        assert!(code == 0 && result(&v, way) == "PASS" && told.contains("largest 500 mm"), "{most}: {v}");
    }
    // Here the end is straight across at 0.45 of the way. The tenths beside it lie 50 mm off, with a slack of 497.5.
    let (code, v, told) = ask("499 mm", "-450 mm", "550 mm");
    assert!(code == 3 && result(&v, way) == "FAIL" && told.contains("largest slack 500 mm"), "{v}");
}

/// Row 23. What cannot be said is not said: an end that is turned out of the plane twists the hose, an end that turns straight round
/// can do so to either side. An end that goes through the fixed one fails, though both of its places are fine.
#[test]
fn row_23_a_hose_that_twists_is_not_checked() {
    let d = folder("hose-twist");
    let swap = |from: &str, to: &str| {
        assert!(HOSE.contains(from), "{from}");
        run(&["route", &file(&d, "a.route", &HOSE.replace(from, to))])
    };
    let way = "on the way from home to out";
    let (code, v) = swap("400 mm; 0 mm; -300 mm; 1 0 0", "0 mm; 0 mm; -310 mm; 0 1 0");
    assert_eq!(code, 5, "{v}");
    for c in ["slack at out", "bend radius at out", way] {
        assert_eq!(result(&v, c), "Not checked", "{c}: {v}");
    }
    let (_, v) = swap("400 mm; 0 mm; -300 mm; 1 0 0", "400 mm; 0 mm; -300 mm; -1 0 0");
    assert_eq!(result(&v, way), "Not checked", "{v}");
    let (code, v) = swap("400 mm; 0 mm; -300 mm; 1 0 0", "0 mm; 0 mm; 300 mm; 1 0 0");
    assert!(code == 3 && result(&v, "slack at out") == "PASS" && result(&v, "bend radius at out") == "PASS" && result(&v, way) == "FAIL", "{v}");
    for (from, to) in [("bend radius at = inside\n", ""), ("= inside", "= outside"), ("moving end = out", "moving end = home"), ("-300 mm; 1 0 0", "-300 mm; 0 0 0"), ("-300 mm; 1 0 0", "-300 mm"), ("min slack", "mini slack")] {
        assert_eq!(swap(from, to).0, 2, "{to}");
    }
}

/// Rows 38 and 39. 20, then basic 40, and 100 from the left edge: every feature located once; the reference 40 is
/// 100 - 60. Left to hole 1 is 20 +/- 0.1; left to right is 100.1 +/- 0.1 (from 100 +0.2 -0).
#[test]
fn rows_38_39_dimension_scheme() {
    let d = folder("dims");
    let (code, v) = run(&["dimensions", &sample("plate.dims")]);
    assert_eq!(code, 0);
    let lines = v["lines"].to_string();
    assert!(lines.contains("limits 19.9 to 20.1 mm; bilateral 20 +/- 0.1 mm; unilateral 19.9 +0.2 -0 mm or 20.1 +0 -0.2 mm"), "{lines}");
    assert!(lines.contains("left edge to right edge: 100.1 +/- 0.1 mm"), "{lines}");
    // Toleranced twice: the reference made a real one closes a loop.
    let twice = edited("plate.dims", &d, "40 mm reference", "40 mm +/- 0.1 mm");
    let (code, v) = run(&["dimensions", &twice]);
    assert_eq!((code, result(&v, "x: nothing is dimensioned twice")), (3, "FAIL"));
    // A dimension left out: hole 1 and hole 2 are not tied to anything else.
    let gone = edited("plate.dims", &d, "dimension = a; x; left edge; hole 1; 20 mm +/- 0.1 mm\n", "");
    let (code, v) = run(&["dimensions", &gone]);
    assert_eq!((code, result(&v, "x: every feature is located")), (3, "FAIL"));
    // Only the datum has a geometric tolerance: the hole that the basic size places is not controlled.
    let datum_only = edited("plate.dims", &d, "geometric = hole 2; position 0.1 to A B", "geometric = hole 1; flatness 0.05");
    let (code, v) = run(&["dimensions", &datum_only]);
    assert_eq!((code, result(&v, "b has a tolerance")), (3, "FAIL"));
    // A second datum does not take the place of the position tolerance.
    let two = edited("plate.dims", &d, "geometric = hole 2; position 0.1 to A B", "datum = hole 2");
    assert_eq!(result(&run(&["dimensions", &two]).1, "b has a tolerance"), "FAIL");
    let flat_only = edited("plate.dims", &d, "geometric = hole 2; position 0.1 to A B", "geometric = hole 2; flatness 0.05");
    assert_eq!(run(&["dimensions", &flat_only]).0, 3, "flatness does not say where a hole is");
    // A wrong reference value, and a size with no tolerance.
    assert_eq!(run(&["dimensions", &edited("plate.dims", &d, "40 mm reference", "41 mm reference")]).0, 3);
    assert_eq!(run(&["dimensions", &edited("plate.dims", &d, "6 mm to 6.1 mm", "6 mm")]).0, 3);
}

/// Row 49. H7/g6 at 25 mm: hole 25.000 to 25.021, shaft 24.980 to 24.993, clearance 0.007 to 0.041.
#[test]
fn row_49_fit_from_function() {
    let (code, t) = text(&["fit-for", "25", "sliding", "--least", "0.005", "--most", "0.05"]);
    assert_eq!(code, 0);
    assert!(t.contains("H7/g6") && t.contains("25.0000 to 25.0210") && t.contains("24.9800 to 24.9930") && t.contains("from 0.0070 to 0.0410"), "{t}");
    assert_eq!(text(&["fit-for", "25", "sliding", "--most", "0.03"]).0, 3);
    assert_eq!(text(&["fit-for", "25", "sliding"]).0, 5);
    assert_eq!(text(&["fit-for", "900", "sliding"]).0, 5);
    assert_eq!(text(&["fit-for", "25", "tight"]).0, 2);
}

/// Row 52. All 3 x 2 x 3 x 2 = 36 combinations by itertools in python3: the cheapest that keeps 0.5 mm nominal between
/// 0.1 and 0.9 costs 17 (0.15, 0.1, 0.1, 0.05: a spread of 0.4).
#[test]
fn row_52_cheapest_tolerances() {
    let d = folder("tolcost");
    let (code, v) = run(&["tolcost", &sample("spacer.tolcost")]);
    assert_eq!(code, 0);
    near(&v, "nominal gap", 0.5, 1e-9);
    near(&v, "combinations tried", 36.0, 0.0);
    near(&v, "cheapest cost", 17.0, 1e-9);
    near(&v, "gap, least", 0.1, 1e-9);
    let lines = v["lines"].to_string();
    assert!(lines.contains("housing: +/- 0.15 mm at 7") && lines.contains("washer: +/- 0.05 mm at 2"), "{lines}");
    // A gap that nothing holds.
    let none = edited("spacer.tolcost", &d, "least gap = 0.1 mm", "least gap = 0.45 mm");
    assert_eq!(run(&["tolcost", &none]).0, 3);
}

/// Row 69. Single lap, by python3: Goland-Reissner shear with k = 1 is 30.428 MPa; the peel of the beam on its adhesive,
/// by their closed form (R1, R2, Delta, with the edge shear V = k' P t / c), 49.316 MPa at 3000 N and 24.114 MPa at
/// 1500 N, and by finite differences with both edge loads added, 49.30; direct plus bending stress 258 MPa. Double lap, by finite differences of the shear
/// lag equation: 24.055 and 11.277 MPa at the two ends.
#[test]
fn row_69_lap_joints() {
    let d = folder("adhesive");
    let (code, v) = run(&["adhesive", &sample("tab.adhesive")]);
    assert_eq!(code, 3);
    near(&v, "Goland-Reissner peak shear, upper figure", 30.428, 0.001);
    near(&v, "peak peel, upper figure", 49.316, 0.01);
    near(&v, "greatest adherend stress", 258.0, 0.001);
    let (code, v) = run(&["adhesive", &edited("tab.adhesive", &d, "load = 3000 N", "load = 1500 N")]);
    assert_eq!(code, 0, "{v}");
    near(&v, "peak peel, upper figure", 24.114, 0.01);
    // 48 MPa of peel allowed: the joint's 49.3 fails it.
    let at48 = edited("tab.adhesive", &d, "allowable peel = 30 MPa", "allowable peel = 48 MPa");
    assert_eq!(result(&run(&["adhesive", &at48]).1, "peel"), "FAIL");
    let (code, v) = run(&["adhesive", &sample("strap.adhesive")]);
    near(&v, "shear lag, peak at the loaded end of part 1", 24.055, 0.005);
    near(&v, "shear lag, peak at the loaded end of part 2", 11.277, 0.005);
    // 24.06 is over 25 / 1.5, and the peel of a double lap is not worked, so never a PASS.
    assert_eq!((code, result(&v, "peak shear"), result(&v, "peel")), (3, "FAIL", "Not checked"));
}

/// Row 90, quality. Node 1-4 make a corner tetrahedron (scaled Jacobian 0.7071, edge ratio 1.414) and 2-5 a regular
/// one (1.0, 1.0), by python3.
#[test]
fn row_90_mesh_quality() {
    let d = folder("mesh");
    let (code, v) = run(&["mesh", "quality", &sample("bracket.inp"), "--max-aspect", "3", "--min-jacobian", "0.5"]);
    assert_eq!(code, 0);
    near(&v, "least scaled Jacobian", 0.7071, 1e-4);
    near(&v, "greatest edge ratio", 1.4142, 1e-4);
    assert_eq!(run(&["mesh", "quality", &sample("bracket.inp")]).0, 5);
    assert_eq!(run(&["mesh", "quality", &sample("bracket.inp"), "--max-aspect", "1.2", "--min-jacobian", "0.5"]).0, 3);
    // Two nodes of an element swapped turn it inside out.
    let turned = edited("bracket.inp", &d, "1, 1, 2, 3, 4", "1, 2, 1, 3, 4");
    assert_eq!(run(&["mesh", "quality", &turned]).0, 3);
    // Elements of a type that is not read are named, not skipped.
    let beam = file(&d, "beam.inp", &(std::fs::read_to_string(sample("bracket.inp")).expect("read") + "*ELEMENT, TYPE=B31\n9, 1, 2\n"));
    assert_eq!(run(&["mesh", "quality", &beam, "--max-aspect", "3", "--min-jacobian", "0.5"]).0, 5);
    // A second node on the place of node 4, used by element 2: not joined.
    let crack = edited("bracket.inp", &d, "5, 10, 10, 10\n", "5, 10, 10, 10\n6, 0, 0, 10\n");
    let crack = file(&d, "crack.inp", &std::fs::read_to_string(crack).expect("read").replace("2, 2, 3, 4, 5", "2, 2, 3, 6, 5"));
    let (code, v) = run(&["mesh", "quality", &crack]);
    assert_eq!((code, result(&v, "no doubled nodes")), (3, "FAIL"));
}

/// Row 90, convergence. 92.8, 98.2, 99.55 at sizes 4, 2, 1: the changes fall by 4, so the order is 2, the limit
/// (4 x 99.55 - 98.2) / 3 = 100, and the index 1.25 x (1.35 / 99.55) / 3 = 0.565 percent.
#[test]
fn row_90_convergence() {
    let d = folder("converge");
    let (code, v) = run(&["mesh", "converge", &sample("peak.converge")]);
    assert_eq!(code, 0);
    near(&v, "observed order", 2.0, 1e-6);
    near(&v, "extrapolated value", 100.0, 1e-6);
    near(&v, "grid convergence index of the finest", 0.565, 0.001);
    // A stress that keeps rising faster, as at a sharp corner.
    assert_eq!(run(&["mesh", "converge", &edited("peak.converge", &d, "mesh = 1; 99.55", "mesh = 1; 110")]).0, 3);
    // Up and down: no rate, so not checked.
    assert_eq!(run(&["mesh", "converge", &edited("peak.converge", &d, "mesh = 1; 99.55", "mesh = 1; 97")]).0, 5);
}

#[test]
fn row_108_versions_and_back() {
    let d = folder("versions");
    let f = d.to_string_lossy().into_owned();
    file(&d, "pin.part", "first");
    let (code, t) = text(&["versions", "save", &f, "as drawn", "--who", "AB"]);
    assert_eq!(code, 0);
    let id = t.split_whitespace().nth(2).expect("an id").to_string();
    file(&d, "pin.part", "second, longer");
    assert_eq!(text(&["versions", "changes", &f, &id]).0, 1);
    assert_eq!(text(&["versions", "back", &f, &id, "pin.part", "--who", "AB"]).0, 0);
    assert_eq!(std::fs::read_to_string(d.join("pin.part")).expect("there"), "first");
    // What stood there was kept, so it can be had again.
    let (_, t) = text(&["versions", "list", &f]);
    assert!(t.contains("made by itself"), "{t}");
    let second = t.lines().find(|l| l.contains("made by itself")).and_then(|l| l.split_whitespace().next()).expect("its id").to_string();
    assert_eq!(text(&["versions", "back", &f, &second, "--who", "AB"]).0, 0);
    assert_eq!(std::fs::read_to_string(d.join("pin.part")).expect("there"), "second, longer");
    assert_eq!(text(&["versions", "verify", &f]).0, 0);
    assert_eq!(text(&["versions", "back", &f, &id, "other.part", "--who", "AB"]).0, 2);
    // A list cut short is told, not skipped.
    let list = d.join(".quarter/versions/list").join(&id);
    let whole = std::fs::read(&list).expect("the list");
    std::fs::write(&list, &whole[..whole.len() - 8]).expect("cut");
    let (code, t) = text(&["versions", "verify", &f]);
    assert_eq!(code, 3, "{t}");
    assert!(t.contains(&id), "{t}");
    assert_eq!(text(&["versions", "list", &f]).0, 3);
}

#[test]
fn row_110_newest_revision() {
    let d = folder("find");
    std::fs::create_dir_all(d.join("old")).expect("a folder");
    let f = d.to_string_lossy().into_owned();
    file(&d, "AB-100_revA.pdf", "a");
    file(&d, "AB-100_revC.pdf", "c");
    file(&d.join("old"), "AB-100 rev B.pdf", "b");
    // Other parts.
    file(&d, "AB-1000_revF.pdf", "x");
    file(&d, "XAB-100_revF.pdf", "x");
    let (code, v) = run(&["find", &f, "AB-100"]);
    assert_eq!((code, result(&v, ".pdf file")), (0, "PASS"));
    let t = v.to_string();
    assert!(t.contains("take AB-100_revC.pdf: revision C") && !t.contains("AB-1000") && !t.contains("XAB"), "{t}");
    // Two different files that both say C.
    file(&d.join("old"), "AB-100_revC.pdf", "another c");
    assert_eq!(run(&["find", &f, "AB-100"]).0, 3);
    std::fs::remove_file(d.join("old/AB-100_revC.pdf")).expect("gone");
    // A file that may be newer and does not say: not checked.
    file(&d, "AB-100.pdf", "no rev");
    assert_eq!(run(&["find", &f, "AB-100"]).0, 5);
    std::fs::remove_file(d.join("AB-100.pdf")).expect("gone");
    file(&d, "AB-100-2_revD.pdf", "d");
    assert_eq!(run(&["find", &f, "AB-100"]).0, 5);
    assert_eq!(run(&["find", &f, "ZZ-9"]).0, 5);
    // Revisions written without a space are read.
    let g = folder("find-glued");
    let gs = g.to_string_lossy().into_owned();
    file(&g, "AB-100_revA.pdf", "a");
    file(&g, "AB-100revC.pdf", "c");
    let (code, v) = run(&["find", &gs, "AB-100"]);
    assert_eq!(code, 0);
    assert!(v.to_string().contains("take AB-100revC.pdf: revision C"), "{v}");
    // A file marked void is never chosen, and nothing older is passed while it stands there.
    std::fs::remove_file(g.join("AB-100revC.pdf")).expect("gone");
    file(&g, "AB-100_revC_VOID.pdf", "c");
    let (code, v) = run(&["find", &gs, "AB-100"]);
    assert_eq!((code, result(&v, ".pdf file")), (5, "Not checked"));
    assert!(!v.to_string().contains("take "), "{v}");
}

#[test]
fn row_111_release() {
    let d = folder("release");
    file(&d, "pin.step", "shape");
    file(&d, "pin.pdf", "drawing");
    let r = d.join("pin-B.release").to_string_lossy().into_owned();
    assert_eq!(text(&["release", "new", &r, "--revision", "B", "--by", "Ann Poe", "pin.step", "pin.pdf"]).0, 0);
    assert_eq!(text(&["release", "status", &r]).0, 5);
    assert_eq!(text(&["release", "approve", &r, "--by", "Cy"]).0, 2, "not checked off yet");
    assert_eq!(text(&["release", "check-off", &r, "--by", "ann  poe"]).0, 2, "the author");
    assert_eq!(text(&["release", "check-off", &r, "--by", "Bo"]).0, 0);
    assert_eq!(text(&["release", "approve", &r, "--by", "Bo"]).0, 2, "one person twice");
    assert_eq!(text(&["release", "approve", &r, "--by", "Cy"]).0, 0);
    assert_eq!(text(&["release", "status", &r]).0, 0);
    assert_eq!(text(&["release", "new", &r, "--revision", "B", "--by", "Ann", "pin.step"]).0, 2, "never written over");
    assert!(text(&["release", "status", &r]).1.contains("proves no identity"));
    // A line sealed by the book but out of order, or by the wrong actor, is not taken: the seal has no key.
    let forge = |name: &str, steps: &[(&str, &str)]| {
        let p = d.join(name).to_string_lossy().into_owned();
        assert_eq!(text(&["release", "new", &p, "--revision", "C", "--by", "Ann", "pin.step"]).0, 0);
        let mut body = std::fs::read_to_string(&p).expect("read");
        for (word, who) in steps {
            let line = format!("{word}\t{who}\t2026-12-23");
            let seal = quarter_report::sha256(format!("{body}{line}").as_bytes());
            body += &format!("{line}\t{seal}\n");
        }
        std::fs::write(&p, body).expect("written");
        p
    };
    for (name, steps) in [("skip.release", &[("approved", "Cy")][..]), ("self.release", &[("checked", "Ann"), ("approved", "Cy")][..]), ("twice.release", &[("checked", "Bo"), ("approved", "Bo")][..])] {
        let (code, t) = text(&["release", "status", &forge(name, steps)]);
        assert_eq!(code, 2, "{t}");
        assert!(t.contains("cannot stand here"), "{t}");
    }
    // The same lines in the right order are read, which shows the forged ones are refused for their order and actor.
    assert_eq!(text(&["release", "status", &forge("good.release", &[("checked", "Bo"), ("approved", "Cy")])]).0, 0);
    file(&d, "pin.pdf", "drawing, changed");
    let (code, t) = text(&["release", "status", &r]);
    assert_eq!(code, 3);
    assert!(t.contains("pin.pdf was changed"), "{t}");
    let body = std::fs::read_to_string(&r).expect("read");
    std::fs::write(&r, body.replace("approved\tCy", "approved\tDi")).expect("written");
    assert_eq!(text(&["release", "status", &r]).0, 2);
    assert_eq!(text(&["release", "new", &d.join("x.release").to_string_lossy(), "--revision", "A", "--by", "Ann", "../pin.step"]).0, 2);
}

#[test]
fn row_113_bom_into_another_layout() {
    let d = folder("convert");
    let out = d.join("arena.csv").to_string_lossy().into_owned();
    let (src, like) = (sample("bom-cad.csv"), sample("arena-header.csv"));
    // A column with no place is named, and nothing is written.
    let (code, t) = text(&["bom-convert", &src, "--like", &like, "--to", &out]);
    assert_eq!(code, 2);
    assert!(t.contains("ITEM NO., Vendor note") && !Path::new(&out).exists(), "{t}");
    let args = ["bom-convert", &src, "--like", &like, "--to", &out, "--drop", "ITEM NO.", "--drop", "Vendor note"];
    // Unit of Measure has no source: said, and exit 5.
    assert_eq!(text(&args).0, 5);
    assert_eq!(
        std::fs::read_to_string(&out).expect("there"),
        "Item Number,Item Revision,Quantity,Description,Material,Unit of Measure\r\n00-4512,B,2,\"Bracket, left\",6061-T6,\r\n00-4600,A,4,Pin,1.4301,\r\n"
    );
    assert_eq!(text(&args).0, 2, "never written over");
    for (name, between) in [("semi", ";"), ("tab", "\t")] {
        let like = file(&d, &format!("{name}-header.csv"), &format!("Item Number{between}Quantity{between}Description{between}Material{between}Item Revision\n"));
        let to = d.join(format!("{name}.csv")).to_string_lossy().into_owned();
        assert_eq!(text(&["bom-convert", &src, "--like", &like, "--to", &to, "--drop", "ITEM NO.", "--drop", "Vendor note"]).0, 0);
        let got = std::fs::read_to_string(&to).expect("there");
        assert!(got.contains(&format!("00-4600{between}4{between}Pin{between}1.4301{between}A\r\n")), "{got:?}");
    }
    let full = d.join("full.csv").to_string_lossy().into_owned();
    assert_eq!(text(&["bom-convert", &src, "--like", &like, "--to", &full, "--drop", "ITEM NO.", "--drop", "Vendor note", "--fixed", "Unit of Measure=ea"]).0, 0);
}

/// Boxes as a STEP assembly: each with its size and the place of its corner, mm.
fn assembly(dir: &Path, name: &str, parts: &[(&str, [f64; 3], [f64; 3])]) -> String {
    let pieces: Vec<Piece> = parts.iter().map(|p| Piece { name: p.0, size: p.1, density: None }).collect();
    let puts = parts.iter().enumerate().map(|(i, p)| Put { piece: i, at: p.2, z: [0., 0., 1.], x: [1., 0., 0.] }).collect();
    file(dir, name, &boxes(&pieces, &[Group { name: "top", puts }]))
}

/// Row 20. Boxes whose overlaps are plain from their corners.
#[test]
fn row_20_clash_in_an_assembly() {
    let d = folder("clash");
    let base = ("base", [50., 30., 10.], [0., 0., 0.]);
    let code = |name: &str, other: (&str, [f64; 3], [f64; 3])| run(&["clash", &assembly(&d, name, &[base, other])]);
    let (c, v) = code("over.step", ("pin", [10., 10., 20.], [5., 5., 8.]));
    assert_eq!((c, result(&v, "base and pin")), (3, "FAIL"));
    assert_eq!(code("touch.step", ("pin", [10., 10., 20.], [5., 5., 10.])).0, 0);
    assert_eq!(code("apart.step", ("pin", [10., 10., 20.], [5., 5., 30.])).0, 0);
    assert_eq!(code("inside.step", ("pin", [2., 2., 2.], [20., 10., 4.])).0, 3);
    assert_eq!(code("same.step", ("pin", [50., 30., 10.], [0., 0., 0.])).0, 3);
    assert_eq!(code("flush.step", ("pin", [50., 30., 10.], [40., 0., 0.])).0, 3);
    // Two bars through each other, no corner of either inside the other.
    let cross = assembly(&d, "cross.step", &[("a", [100., 4., 4.], [0., 48., 0.]), ("b", [4., 100., 4.], [48., 0., 2.])]);
    assert_eq!(run(&["clash", &cross]).0, 3);
    let one = assembly(&d, "one.step", &[base]);
    assert_eq!(run(&["clash", &one]).0, 5);
}

/// Row 24. A 50 x 30 x 10 plate with a 10 x 10 x 20 post on it at x 45: 55 x 30 x 30 in all.
#[test]
fn row_24_fit_in_the_envelope() {
    let d = folder("within");
    let step = assembly(&d, "layout.step", &[("base", [50., 30., 10.], [0., 0., 0.]), ("post", [10., 10., 20.], [45., 0., 10.])]);
    let (code, v) = run(&["within", &step, "--envelope", "60 mm; 40 mm; 35 mm"]);
    assert_eq!(code, 0, "{v}");
    near(&v, "extent X", 55.0, 1e-4);
    near(&v, "extent Z", 30.0, 1e-4);
    let (code, v) = run(&["within", &step, "--envelope", "50 mm; 40 mm; 35 mm"]);
    assert_eq!((code, result(&v, "inside the envelope along X")), (3, "FAIL"));
    // Large enough, but placed: the post reaches 5 mm past a wall that starts at 0.
    let (code, v) = run(&["within", &step, "--envelope", "50 mm; 40 mm; 35 mm", "--corner", "5 mm; 0 mm; 0 mm"]);
    assert_eq!(code, 3, "{v}");
    let (_, v) = run(&["within", &step, "--envelope", "60 mm; 40 mm; 35 mm", "--corner", "1 mm; 0 mm; 0 mm"]);
    assert_eq!(result(&v, "inside the envelope along X"), "FAIL", "the plate starts at 0");
    // No room at all is inside what the triangles can be trusted to.
    assert_eq!(run(&["within", &step, "--envelope", "55 mm; 40 mm; 35 mm"]).0, 5);
    // An STL says no unit.
    let stl = file(&d, "t.stl", "solid t\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid t\n");
    assert_eq!(run(&["within", &stl, "--envelope", "50 mm; 50 mm; 50 mm"]).0, 2);
}

/// Row 95. 2 x 0.125 kg of 6061 and 4 x 0.030 kg of 1.4301: 2 x 0.125 x 8.2 + 4 x 0.030 x 6.1 = 2.782 kg CO2e and
/// 0.25 x 150 + 0.12 x 80 = 47.1 MJ; 5 W for 8760 h at 0.4 adds 43.8 x 0.4 = 17.52.
#[test]
fn row_95_footprint_from_a_bom() {
    let d = folder("footprint");
    let (bom, factors) = (sample("bom-mass.csv"), sample("factors.csv"));
    let (code, v) = run(&["footprint", &bom, "--factors", &factors, "--limit", "25", "--power", "5 W", "--hours", "8760", "--grid", "0.4"]);
    assert_eq!(code, 0, "{v}");
    near(&v, "material carbon", 2.782, 1e-9);
    near(&v, "material energy", 47.1, 1e-9);
    near(&v, "total carbon of what was worked", 20.302, 1e-9);
    assert_eq!(run(&["footprint", &bom, "--factors", &factors, "--limit", "2"]).0, 3);
    // A material with no factor: no pass on a part of the total.
    let other = file(&d, "o.csv", "Part Number,Qty,Material,Mass (g)\nP1,1,6061-T6,10\nP2,1,PEEK,10\n");
    assert_eq!(run(&["footprint", &other, "--factors", &factors, "--limit", "25"]).0, 5);
    let blank = file(&d, "b.csv", "Part Number,Qty,Material,Mass\nP1,1,6061-T6,10\n");
    assert_eq!(run(&["footprint", &blank, "--factors", &factors, "--limit", "25"]).0, 5, "no unit");
}

/// A column named only "Unit". By hand: 2 lb and 8 oz are 2.5 lb, 1.133980925 kg, and at 8.2 kg CO2e per kg that is 9.298643585.
/// A quantity of 5 lb is not five pieces: before, it was worked as five and passed.
#[test]
fn a_unit_column_in_the_footprint_is_read_for_each_row() {
    let d = folder("footprint-unit");
    let factors = sample("factors.csv");
    let ask = |text: &str| run(&["footprint", &file(&d, "u.csv", text), "--factors", &factors, "--limit", "1000"]);
    let (code, v) = ask("Part Number,Qty,Mass,Unit,Material\nP1,1,2,LB,6061-T6\nP2,1,8,oz,6061-T6\n");
    assert_eq!(code, 0, "{v}");
    near(&v, "mass of the lines worked", 1.133980925, 1e-9);
    near(&v, "material carbon", 9.298643585, 1e-9);
    let (code, v) = ask("Part Number,Qty,Unit,Mass (kg),Material\nP1,2,EA,0.1,6061-T6\nP2,5,LB,0.1,6061-T6\n");
    assert_eq!(code, 5, "{v}");
    assert!(v.to_string().contains("can be that of the quantity"), "{v}");
    near(&v, "mass of the lines worked", 0.2, 1e-9);
    // The heading says grams and the row says pounds.
    assert_eq!(ask("Part Number,Qty,Mass (g),Unit,Material\nP1,1,2,lb,6061-T6\n").0, 5);
    // The heading says pounds with another word for them, and the row says grams. Before, it was worked as 2 g without a word.
    let (code, v) = ask("Part Number,Qty,Mass (lbs),Unit,Material\nP1,1,2,g,6061-T6\n");
    assert!(code == 5 && v.to_string().contains("not the unit of the heading or the command, lbs"), "{v}");
    // Both say pounds: 2 lb are 0.90718474 kg. And "each" is no unit that could differ.
    let (code, v) = ask("Part Number,Qty,Mass (lbs),Unit,Material\nP1,1,2,LB,6061-T6\n");
    assert_eq!(code, 0, "{v}");
    near(&v, "mass of the lines worked", 0.90718474, 1e-9);
    let (code, v) = ask("Part Number,Qty,Mass (each),Unit,Material\nP1,3,2,g,6061-T6\n");
    assert_eq!(code, 0, "{v}");
    near(&v, "mass of the lines worked", 0.006, 1e-12);
}

/// Row 47. 40 measured bores and slots (made up). By python3's statistics module, |mean - nominal| + 3 x 1.33 x s is
/// 0.03342 mm for the bore and 0.07843 mm for the slot; the guide gives 0.05.
#[test]
fn row_47_tolerance_from_measurements() {
    let d = folder("capability");
    let (cmm, guide) = (sample("cmm.csv"), sample("guide.csv"));
    let (code, v) = run(&["capability", &cmm, "--cpk", "1.33", "--guide", &guide, "--process", "milling"]);
    assert_eq!(code, 3);
    near(&v, "bore: smallest tolerance that keeps the Cpk", 0.03342, 1e-5);
    near(&v, "slot: smallest tolerance that keeps the Cpk", 0.07843, 1e-5);
    assert_eq!((result(&v, "bore"), result(&v, "slot")), ("PASS", "FAIL"));
    assert_eq!(run(&["capability", &cmm, "--cpk", "1.33"]).0, 5);
    let few = file(&d, "few.csv", "Feature,Nominal (mm),Actual (mm)\nbore,20,20.001\nbore,20,20.002\n");
    assert_eq!(run(&["capability", &few, "--cpk", "1.33", "--guide", &guide, "--process", "milling"]).0, 5);
    assert_eq!(run(&["capability", &cmm, "--cpk", "1.33", "--guide", &guide, "--process", "casting"]).0, 2);
}

/// Rows 20 and 24: a part used twice at one place is never clear, and a file with a solid missing never passes.
#[test]
fn rows_20_24_nothing_left_out_passes() {
    let d = folder("leftout");
    let pieces = [Piece { name: "base", size: [50., 30., 10.], density: None }, Piece { name: "pin", size: [5., 5., 5.], density: None }];
    let put = |piece: usize, at: [f64; 3]| Put { piece, at, z: [0., 0., 1.], x: [1., 0., 0.] };
    let twice = file(&d, "twice.step", &boxes(&pieces, &[Group { name: "top", puts: vec![put(0, [0.; 3]), put(1, [60., 0., 0.]), put(1, [60., 0., 0.])] }]));
    let (code, v) = run(&["clash", &twice]);
    assert_eq!((code, result(&v, "no two parts at one place")), (5, "Not checked"), "{v}");
    // The second solid's line is taken out: the post is still named and is gone.
    let step = assembly(&d, "whole.step", &[("base", [50., 30., 10.], [0., 0., 0.]), ("post", [10., 10., 90.], [20., 0., 20.])]);
    let envelope = "60 mm; 40 mm; 35 mm";
    assert_eq!(run(&["within", &step, "--envelope", envelope]).0, 3);
    let text = std::fs::read_to_string(&step).expect("read");
    let last = text.lines().filter(|l| l.contains("MANIFOLD_SOLID_BREP(")).last().expect("a solid").to_string();
    let cut = file(&d, "cut.step", &text.replace(&format!("{last}\n"), ""));
    let (code, v) = run(&["within", &cut, "--envelope", envelope]);
    assert_eq!(code, 5, "{v}");
    assert!(v["checks"].as_array().expect("checks").iter().all(|c| c["result"] != "PASS"), "{v}");
    assert_eq!(run(&["clash", &cut]).0, 5);
}

/// Row 24. A round part of diameter 200 given as 32 flats, turned so that no corner lies on X: the corners span 199.04,
/// and an envelope of 199.5 must not pass.
#[test]
fn row_24_round_faces_reach_past_their_corners() {
    let d = folder("round");
    let at = |i: usize, z: f64| {
        let a = std::f64::consts::TAU * (i as f64 + 0.5) / 32.;
        format!("{} {} {z}", 100. * a.cos(), 100. * a.sin())
    };
    let mut stl = String::from("solid c\n");
    for i in 0..32 {
        for t in [[at(i, 0.), at(i + 1, 0.), at(i + 1, 10.)], [at(i, 0.), at(i + 1, 10.), at(i, 10.)], ["0 0 10".into(), at(i, 10.), at(i + 1, 10.)], ["0 0 0".into(), at(i + 1, 0.), at(i, 0.)]] {
            stl += &format!("facet normal 0 0 0\nouter loop\nvertex {}\nvertex {}\nvertex {}\nendloop\nendfacet\n", t[0], t[1], t[2]);
        }
    }
    stl += "endsolid c\n";
    let f = file(&d, "round.stl", &stl);
    let (code, v) = run(&["within", &f, "--stl-unit", "mm", "--envelope", "199.5 mm; 199.5 mm; 20 mm"]);
    assert_eq!((code, result(&v, "inside the envelope along X")), (5, "Not checked"), "{v}");
    assert_eq!(run(&["within", &f, "--stl-unit", "mm", "--envelope", "202 mm; 202 mm; 20 mm"]).0, 0);
}

/// Row 47. A nominal of 9 takes the guide's row "up to 9" and not the next one.
#[test]
fn row_47_a_nominal_on_the_guide_step() {
    let d = folder("step");
    let guide = file(&d, "g.csv", "process,up to mm,tolerance mm\nmilling,9,0.001\nmilling,30,1\nend of the guide\n");
    let mut cmm = String::from("Feature,Nominal (mm),Actual (mm)\n");
    for i in 0..30 {
        cmm += &format!("web,9,{}\n", if i % 2 == 0 { 9.01 } else { 8.99 });
    }
    let cmm = file(&d, "m.csv", &cmm);
    let (code, v) = run(&["capability", &cmm, "--cpk", "1", "--guide", &guide, "--process", "milling"]);
    assert_eq!((code, result(&v, "web")), (3, "FAIL"), "{v}");
}

/// A STEP file that leaves out its unit of length: its size is not known, so it is held against no envelope. Two boxes that are in each other are so in any unit.
#[test]
fn a_step_file_without_a_unit_has_no_size_and_still_a_clash() {
    let d = folder("no-unit");
    let step = assembly(&d, "over.step", &[("base", [50., 30., 10.], [0., 0., 0.]), ("pin", [10., 10., 20.], [5., 5., 8.])]);
    let text = std::fs::read_to_string(&step).expect("the file");
    let bare = text.replacen("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))", "(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())", 1);
    assert_ne!(text, bare);
    let bare = file(&d, "bare.step", &bare);
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_statics")).args(["within", &bare, "--envelope", "60 mm; 40 mm; 35 mm"]).output().expect("statics runs");
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.code() == Some(2) && err.contains("does not say its unit of length") && !err.contains("--stl-unit"), "{err}");
    let (code, v) = run(&["clash", &bare]);
    assert_eq!((code, result(&v, "base and pin")), (3, "FAIL"), "{v}");
}
