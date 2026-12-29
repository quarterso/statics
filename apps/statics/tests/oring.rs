//! Row 80: `statics oring FILE.oring`, an O-ring groove at the worst tolerances. Worked a second way by a small Python script that takes EVERY corner of the
//! tolerances (all combinations of the smallest and the largest cord, gland depth, groove width, inside diameter and diameter under the ring, with and without
//! the swell) and takes the smallest and the largest, where the program takes the worst side of each:
//!   Sizes (mm): cord 3.53 +0.08 -0.08 (3.45 to 3.61), gland depth 2.80 +0.05 -0.05 (2.75 to 2.85), groove width 4.80 +0.10 -0.00 (4.80 to 4.90), inside diameter
//!   40.00 +0.30 -0.30 (39.70 to 40.30), diameter under the ring 40.80 +0.00 -0.05 (40.75 to 40.80), hole 50.00 +0.03 -0.00, shaft 49.90 +0.00 -0.03.
//!   Without swell: squeeze 16.254670994 to 23.822714681 percent; fill 65.135458587 to 77.540813676 percent;
//!   stretch 1.116625310 to 2.770780856 percent ((40.75 - 40.30) / 40.30 and (40.80 - 39.70) / 39.70); gap 0.05 to 0.08 mm ((50 - 49.95)/2 ... (50.03 - 49.87)/2).
//!   With a swell of 8 percent in volume (every length x 1.0259855680): squeeze 16.254670994 to 25.752088827, fill 65.135458587 to 81.623057260,
//!   stretch -1.444397988 to 2.770780856 percent.
//!   A stretched ring gets thinner (its volume stays): the smallest cord is 3.45 / sqrt(1.02770780856) = 3.403173 mm, so the smallest squeeze is
//!   (3.403173 - 2.85) / 3.403173 = 16.2547 percent. The largest squeeze and fill are kept without the thinning, on the safe side.

mod common;
use common::{check_of, cmd_json, cmd_run, near, num, refused, TempDir};

fn file(sizes: &str, limits: &str) -> String {
    format!("Statics oring 1\ntitle = invented piston seal, made-up sizes\n{sizes}{limits}end of the oring\n")
}

const SIZES: &str = "cord diameter = 3.53 mm +0.08 -0.08\ngland depth = 2.80 mm +0.05 -0.05\ngroove width = 4.80 mm +0.10 -0.00\ninside diameter = 40.00 mm +0.30 -0.30\ndiameter under the ring = 40.80 mm +0.00 -0.05\nhole diameter = 50.00 mm +0.03 -0.00\nshaft diameter = 49.90 mm +0.00 -0.03\n";
const LIMITS: &str = "squeeze min = 15 percent\nsqueeze max = 30 percent\nstretch min = 0 percent\nstretch max = 5 percent\nfill max = 85 percent\nextrusion gap max = 0.10 mm\n";

fn run(t: &TempDir, text: &str) -> (i32, serde_json::Value) {
    cmd_json(t, "oring", "o.oring", text, &[])
}

fn q<'a>(j: &'a serde_json::Value, name: &str) -> &'a serde_json::Value {
    j["quantities"].as_array().unwrap().iter().find(|x| x["quantity"] == name).unwrap_or_else(|| panic!("no quantity {name}: {j}"))
}

#[test]
fn squeeze_stretch_fill_and_gap_at_the_worst_tolerances() {
    let t = TempDir::new("or-basic");
    let (c, j) = run(&t, &file(SIZES, LIMITS));
    assert_eq!(c, 0, "{j}");
    near(num(&q(&j, "squeeze")["smallest"]), 16.254_670_994_271_887, 1e-9);
    near(num(&q(&j, "squeeze")["largest"]), 23.822_714_681_440_44, 1e-12);
    near(num(&q(&j, "fill")["smallest"]), 65.135_458_587_219_76, 1e-9);
    near(num(&q(&j, "fill")["largest"]), 77.540_813_675_847_62, 1e-12);
    near(num(&q(&j, "stretch")["smallest"]), 1.116_625_310_173_704_3, 1e-9);
    near(num(&q(&j, "stretch")["largest"]), 2.770_780_856_423_159, 1e-9);
    near(num(&q(&j, "extrusion gap")["smallest"]), 0.05, 1e-9);
    near(num(&q(&j, "extrusion gap")["largest"]), 0.08, 1e-9);
    assert_eq!(q(&j, "squeeze")["unit"], "percent");
    assert_eq!(q(&j, "extrusion gap")["unit"], "mm");
    // The margins are in percentage points (a difference of two percents) or mm.
    near(num(&check_of(&j, "squeeze minimum")["margin"]), 16.254_670_994_271_887 - 15., 1e-9);
    near(num(&check_of(&j, "squeeze maximum")["margin"]), 30. - 23.822_714_681_440_44, 1e-9);
    near(num(&check_of(&j, "fill maximum")["margin"]), 85. - 77.540_813_675_847_62, 1e-9);
    near(num(&check_of(&j, "stretch minimum")["margin"]), 1.116_625_310_173_704_3, 1e-9);
    near(num(&check_of(&j, "extrusion gap maximum")["margin"]), 0.02, 1e-6);
    assert_eq!(check_of(&j, "squeeze minimum")["margin_unit"], "percentage points");
    let (c, text, _) = cmd_run(&t, "oring", "o.oring", &file(SIZES, LIMITS), &[]);
    assert_eq!(c, 0);
    assert!(text.contains("squeeze: 16.25 to 23.82 percent") && text.contains("[PASS] squeeze minimum") && text.contains("No swell was typed"), "{text}");
}

#[test]
fn a_swell_in_volume_changes_the_worst_sides() {
    let t = TempDir::new("or-swell");
    let (c, j) = run(&t, &file(&format!("{SIZES}swell = 8 percent\n"), LIMITS));
    // The stretch of the swollen ring at its worst is below 0: the minimum fails, the others hold.
    assert_eq!(c, 3, "{j}");
    near(num(&q(&j, "squeeze")["largest"]), 25.752_088_826_543_1, 1e-9);
    near(num(&q(&j, "squeeze")["smallest"]), 16.254_670_994_271_887, 1e-9);
    near(num(&q(&j, "fill")["largest"]), 81.623_057_264_509_38, 1e-9);
    near(num(&q(&j, "stretch")["smallest"]), -1.444_397_988_275_6, 1e-9);
    near(num(&q(&j, "stretch")["largest"]), 2.770_780_856_423_159, 1e-9);
    assert_eq!(check_of(&j, "stretch minimum")["result"], "FAIL");
    near(num(&check_of(&j, "stretch minimum")["margin"]), -1.444_397_988_275_6, 1e-9);
    assert_eq!(check_of(&j, "fill maximum")["result"], "PASS");
    assert_eq!(j["swell_percent"], 8.0);
    // A swell of 0 is the same as none; the gap does not swell.
    let (c, j) = run(&t, &file(&format!("{SIZES}swell = 0 percent\n"), LIMITS));
    assert_eq!(c, 0, "{j}");
    near(num(&q(&j, "extrusion gap")["largest"]), 0.08, 1e-9);
    // A swell that pushes the fill over its limit.
    let (c, j) = run(&t, &file(&format!("{SIZES}swell = 8 percent\n"), "fill max = 80 percent\n"));
    assert_eq!(c, 3, "{j}");
    near(num(&check_of(&j, "fill maximum")["margin"]), 80. - 81.623_057_264_509_38, 1e-9);
    let (_, text, _) = cmd_run(&t, "oring", "o.oring", &file(&format!("{SIZES}swell = 8 percent\n"), LIMITS), &[]);
    assert!(text.contains("grows by 2.599 percent"), "{text}");
}

#[test]
fn the_limit_exactly_passes_and_a_hair_past_it_fails() {
    let t = TempDir::new("or-edge");
    let sq = "cord diameter = 3.53 mm +0.08 -0.08\ngland depth = 2.80 mm +0.05 -0.05\n";
    let fi = format!("{sq}groove width = 4.80 mm +0.10 -0.00\n");
    let gap = "hole diameter = 50.00 mm +0.03 -0.00\nshaft diameter = 49.90 mm +0.00 -0.03\n";
    for (sizes, limit, name, code) in [
        (sq.to_string(), "squeeze min = 17.391304347826 percent", "squeeze minimum", 0),
        (sq.to_string(), "squeeze min = 17.4 percent", "squeeze minimum", 3),
        (sq.to_string(), "squeeze max = 23.822714681441 percent", "squeeze maximum", 0),
        (sq.to_string(), "squeeze max = 23.8 percent", "squeeze maximum", 3),
        (gap.to_string(), "extrusion gap max = 0.08 mm", "extrusion gap maximum", 0),
        (gap.to_string(), "extrusion gap max = 0.0799 mm", "extrusion gap maximum", 3),
        (fi.clone(), "fill max = 77.540813675848 percent", "fill maximum", 0),
        (fi, "fill max = 77.5 percent", "fill maximum", 3),
    ] {
        let (c, j) = run(&t, &file(&sizes, &format!("{limit}\n")));
        // The fill file also has a squeeze with no limit: Not checked, so a pass there is a 5.
        let want = if code == 0 && name.starts_with("fill") { 5 } else { code };
        assert_eq!(c, want, "{limit}: {j}");
        assert_eq!(check_of(&j, name)["result"], if code == 0 { "PASS" } else { "FAIL" }, "{limit}: {j}");
    }
    // One side only: the other side is not judged and is not Not checked.
    let (c, j) = run(&t, &file(sq, "squeeze min = 15 percent\n"));
    assert_eq!(c, 0, "{j}");
    assert_eq!(j["checks"].as_array().unwrap().iter().filter(|x| x["check"].as_str().unwrap().starts_with("squeeze")).count(), 1);
}

#[test]
fn a_result_without_a_limit_is_not_checked() {
    let t = TempDir::new("or-nolimit");
    let (c, j) = run(&t, &file(SIZES, "squeeze min = 15 percent\n"));
    assert_eq!(c, 5, "{}", j);
    // Fill, stretch and the gap have inputs and no limit.
    for name in ["fill", "stretch", "extrusion gap"] {
        let ch = check_of(&j, name);
        assert_eq!(ch["result"], "Not checked", "{name}");
        assert!(ch["detail"].as_str().unwrap().contains("No limit was typed"), "{ch}");
    }
    // A file with only the cord and the depth works out the squeeze and nothing else.
    let small = "cord diameter = 3.53 mm +0.08 -0.08\ngland depth = 2.80 mm +0.05 -0.05\n";
    let (c, j) = run(&t, &file(small, "squeeze min = 15 percent\n"));
    assert_eq!(c, 0, "{j}");
    assert_eq!(j["quantities"].as_array().unwrap().len(), 1);
}

#[test]
fn units_are_converted() {
    let t = TempDir::new("or-units");
    // The same sizes in inches: 3.53 mm = 0.138976 in. Written in mm and in in, the squeeze is the same.
    let inch = "cord diameter = 0.1 in +0.002 -0.002\ngland depth = 0.08 in +0.001 -0.001\n";
    let (_, a) = run(&t, &file(inch, "squeeze min = 1 percent\n"));
    let mm = "cord diameter = 2.54 mm +0.0508 -0.0508\ngland depth = 2.032 mm +0.0254 -0.0254\n";
    let (_, b) = run(&t, &file(mm, "squeeze min = 1 percent\n"));
    near(num(&q(&a, "squeeze")["smallest"]), num(&q(&b, "squeeze")["smallest"]), 1e-9);
    near(num(&q(&a, "squeeze")["largest"]), num(&q(&b, "squeeze")["largest"]), 1e-9);
    // (0.098 - 0.081) / 0.098 and (0.102 - 0.079) / 0.102.
    near(num(&q(&a, "squeeze")["smallest"]), 17. / 98. * 100., 1e-9);
    near(num(&q(&a, "squeeze")["largest"]), 23. / 102. * 100., 1e-9);
    // The gap 0.08 mm is 0.00315 in: 0.0031 in is not enough, 0.0032 in is.
    let gap = "hole diameter = 50.00 mm +0.03 -0.00\nshaft diameter = 49.90 mm +0.00 -0.03\n";
    let (c, j) = run(&t, &file(gap, "extrusion gap max = 0.0031 in\n"));
    assert_eq!(c, 3, "{j}");
    let (c, j) = run(&t, &file(gap, "extrusion gap max = 0.0032 in\n"));
    assert_eq!(c, 0, "{j}");
    near(num(&check_of(&j, "extrusion gap")["margin"]), 0.0032 * 25.4 - 0.08, 1e-6);
}

#[test]
fn bad_input_is_refused_with_the_line() {
    let t = TempDir::new("or-bad");
    let go = |text: &str, words: &[&str]| refused(&t, "oring", text, &[], words);
    go("", &["empty"]);
    go(&format!("Statics oring 1\n{SIZES}"), &["cut"]);
    go("Statics oring 3\nend of the oring\n", &["not a O-ring"]);
    go(&file("", ""), &["nothing can be worked out"]);
    go(&file("cord diameter = 3.53 mm\n", ""), &["+plus -minus"]);
    go(&file("cord diameter = 3.53 mm -0.08 +0.08\n", ""), &["+plus -minus"]);
    go(&file("cord diameter = 3.53 +0.08 -0.08\n", ""), &["+plus -minus"]);
    go(&file("cord diameter = 3.53 mm +0.08 -0.08x\n", ""), &["not a number"]);
    go(&file("cord diameter = 3.53 kg +0.08 -0.08\n", ""), &["cord diameter"]);
    go(&file("cord diameter = 3,53 mm +0.08 -0.08\n", ""), &["comma"]);
    go(&file("cord diameter = 0 mm +0.08 -0.08\n", ""), &["more than 0"]);
    go(&file("cord diameter = -3 mm +0.08 -0.08\n", ""), &["more than 0"]);
    go(&file("cord diameter = NaN mm +0.08 -0.08\n", ""), &["cord diameter"]);
    go(&file("cord diameter = 3.53 mm +0.08 -3.6\n", ""), &["as large as the size"]);
    go(&file("cord diameter = 3.53 mm +-0.08 -0.08\n", ""), &["plus"]);
    go(&file("cord diameter = 3.53 mm +0.08 -0.08\ncord diameter = 3.6 mm +0.08 -0.08\n", ""), &["twice"]);
    go(&file("cord diameter = 3.53 mm +0.08 -0.08\ncolour = red\n", ""), &["colour", "not known"]);
    go(&file(SIZES, "swell = -5 percent\n"), &["swell", "from 0"]);
    go(&file(SIZES, "swell = 120 percent\n"), &["swell", "from 0"]);
    go(&file(SIZES, "swell = 8\n"), &["swell", "percent"]);
    go(&file(SIZES, "squeeze min = 15\n"), &["squeeze min", "percent"]);
    go(&file(SIZES, "squeeze min = abc percent\n"), &["squeeze min", "not a number"]);
    go(&file(SIZES, "squeeze min = 30 percent\nsqueeze max = 15 percent\n"), &["above"]);
    go(&file(SIZES, "extrusion gap max = 0 mm\n"), &["more than 0"]);
    go(&file(SIZES, "extrusion gap max = 0.1\n"), &["no unit"]);
    // A limit without the sizes that it works from.
    go(&file("cord diameter = 3.53 mm +0.08 -0.08\n", "squeeze min = 15 percent\n"), &["limit for the squeeze", "gland depth"]);
    go(&file("cord diameter = 3.53 mm +0.08 -0.08\ngland depth = 2.80 mm +0.05 -0.05\n", "fill max = 85 percent\n"), &["limit for the fill", "groove width"]);
    go(&file("inside diameter = 40 mm +0.3 -0.3\n", "stretch max = 5 percent\n"), &["limit for the stretch", "diameter under the ring"]);
    go(&file("hole diameter = 50 mm +0.03 -0\n", "extrusion gap max = 0.1 mm\n"), &["limit for the extrusion gap", "shaft diameter"]);
    go(&file("hole diameter = 50 mm +0.03 -0\nshaft diameter = 51 mm +0 -0.03\n", "extrusion gap max = 0.1 mm\n"), &["larger than the hole"]);
}

/// 17.0 percent is held by the ring as it lies there, and not by the ring that is stretched over its groove.
#[test]
fn a_stretched_ring_is_thinner_and_squeezed_less() {
    let t = TempDir::new("or-thin");
    let limit = LIMITS.replace("squeeze min = 15", "squeeze min = 17");
    let (c, j) = run(&t, &file(SIZES, &limit));
    assert_eq!(c, 3, "{j}");
    near(num(&check_of(&j, "squeeze minimum")["margin"]), 16.254_670_994_271_887 - 17., 1e-8);
    // Without the two diameters the stretch is not known, and it is said that the thinning is not counted.
    let two = "cord diameter = 3.53 mm +0.08 -0.08\ngland depth = 2.80 mm +0.05 -0.05\n";
    let (c, text, _) = cmd_run(&t, "oring", "o.oring", &file(two, "squeeze min = 17 percent\n"), &[]);
    assert_eq!(c, 0, "{text}");
    assert!(text.contains("[PASS] squeeze minimum") && text.contains("stretch is not known"), "{text}");
    let (_, text, _) = cmd_run(&t, "oring", "o.oring", &file(SIZES, LIMITS), &[]);
    assert!(text.contains("off its middle"), "{text}");
}

/// The largest ring is 40.00 + 0.30 = 40.30 mm on a diameter of 40.30 mm: the smallest stretch is 0 percent exactly, and
/// a smallest stretch of 0 percent holds it. The same sum in doubles is −1.7e-14 percent.
#[test]
fn a_stretch_of_exactly_nothing_passes_a_smallest_stretch_of_zero() {
    let t = TempDir::new("or-zero");
    let sizes = "inside diameter = 40.00 mm +0.30 -0.30\ndiameter under the ring = 40.30 mm +0.00 -0.00\n";
    let (c, j) = run(&t, &file(sizes, "stretch min = 0 percent\n"));
    assert_eq!(c, 0, "{j}");
    assert_eq!(check_of(&j, "stretch minimum")["result"], "PASS", "{j}");
    assert_eq!(num(&q(&j, "stretch")["smallest"]), 0., "{j}");
    let (_, text, _) = cmd_run(&t, "oring", "o.oring", &file(sizes, "stretch min = 0 percent\n"), &[]);
    assert!(text.contains("stretch: 0 to 1.511 percent"), "{text}");
    // No stretch is short of the least bit of it.
    let (c, j) = run(&t, &file(sizes, "stretch min = 0.000001 percent\n"));
    assert_eq!(c, 3, "{j}");
}
