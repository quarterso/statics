//! Row 155: section properties of a thin-walled open or closed section, from a file of walls: `statics section FILE.section`.
//! Every number is worked by hand below (parallel axis; the books were not opened: any strength of materials text has them).
//! A wall of length L and thickness t at angle θ is a rectangle: about its own centre
//!   Ixx = L³t/12·sin²θ + L·t³/12·cos²θ, Iyy = L³t/12·cos²θ + L·t³/12·sin²θ, Ixy = (L³t/12 − L·t³/12)·sinθ·cosθ,
//! and each adds A·d² (A·dx·dy for the product) about the centroid. Open: J = (1/3)·Σ L·t³. One closed cell: J = 4·Am² / Σ(L/t).

use std::process::Command;

mod common;
use common::TempDir;

fn file(walls: &[&str]) -> String {
    format!("Statics section 1\ntitle = Test\nunit = mm\n{}\nend of the section\n", walls.iter().map(|w| format!("wall: {w}")).collect::<Vec<_>>().join("\n"))
}

fn run(t: &TempDir, text: &str, more: &[&str]) -> (Option<i32>, String, String) {
    let f = t.write("s.section", text);
    let o = Command::new(env!("CARGO_BIN_EXE_statics")).arg("section").arg(&f).args(more).output().unwrap();
    (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn json(t: &TempDir, text: &str) -> serde_json::Value {
    let (_, out, err) = run(t, text, &["--json"]);
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}"))
}

#[track_caller]
fn near(v: &serde_json::Value, key: &str, want: f64) {
    let got = v[key].as_f64().unwrap_or_else(|| panic!("{key} in {v}"));
    assert!((got - want).abs() <= 1e-9 * want.abs().max(1.), "{key}: Statics has {got}, by hand {want}");
}

const TUBE: [&str; 4] = ["0 | 0 | 100 | 0 | 4", "100 | 0 | 100 | 60 | 4", "100 | 60 | 0 | 60 | 4", "0 | 60 | 0 | 0 | 4"];

#[test]
fn a_closed_rectangular_tube() {
    // Walls 100 and 60 long, 4 thick. A = 4·320 = 1280. Centre (50, 30).
    // Ixx = 2·(100·4³/12 + 400·30²) + 2·(4·60³/12) = 2·360 533.33 + 144 000 = 865 066.67
    // Iyy = 2·(4·100³/12) + 2·(60·4³/12 + 240·50²) = 666 666.67 + 1 200 640 = 1 867 306.67. Ixy = 0.
    // J = 4·Am² / Σ(L/t) = 4·6000² / 80 = 1 800 000.
    let t = TempDir::new("sec-tube");
    let (code, text, _) = run(&t, &file(&TUBE), &[]);
    assert_eq!(code, Some(0), "{text}");
    let j = json(&t, &file(&TUBE));
    for (k, w) in [("area", 1280.), ("cx", 50.), ("cy", 30.), ("ixx", 865_066.666_666_7), ("iyy", 1_867_306.666_666_7), ("ixy", 0.), ("j", 1_800_000.)] { near(&j, k, w) }
    assert!(j["j_how"].as_str().unwrap().contains("closed cell") && j["thin"] == true && j["unit"] == "mm");
}

#[test]
fn an_open_channel_and_an_angle() {
    // Channel: web (0,0)-(0,100), flanges (0,0)-(50,0) and (0,100)-(50,100), t = 4. A = 800, centre (12.5, 50).
    // Ixx = 4·100³/12 + 2·(50·4³/12 + 200·50²) = 333 333.33 + 1 000 533.33 = 1 333 866.67
    // Iyy = (100·4³/12 + 400·12.5²) + 2·(4·50³/12 + 200·12.5²) = 63 033.33 + 145 833.33 = 208 866.67. Ixy = 0. J = 200·64/3 = 4266.67.
    let t = TempDir::new("sec-open");
    let j = json(&t, &file(&["0 | 0 | 0 | 100 | 4", "0 | 0 | 50 | 0 | 4", "0 | 100 | 50 | 100 | 4"]));
    for (k, w) in [("area", 800.), ("cx", 12.5), ("cy", 50.), ("ixx", 1_333_866.666_666_7), ("iyy", 208_866.666_666_7), ("ixy", 0.), ("j", 4266.666_666_7)] { near(&j, k, w) }
    assert!(j["j_how"].as_str().unwrap().contains("open"));
    // Angle, legs 60 and 40, t = 3: A = 300, centre (18, 8). Ixx = (60·27/12 + 180·64) + (3·40³/12 + 120·144) = 11 655 + 33 280 = 44 935.
    // Iyy = (3·60³/12 + 180·144) + (40·27/12 + 120·324) = 79 920 + 38 970 = 118 890. Ixy = 180·12·(−8) + 120·(−18)·12 = −43 200. J = 100·27/3 = 900.
    let j = json(&t, &file(&["0 | 0 | 60 | 0 | 3", "0 | 0 | 0 | 40 | 3"]));
    for (k, w) in [("area", 300.), ("cx", 18.), ("cy", 8.), ("ixx", 44_935.), ("iyy", 118_890.), ("ixy", -43_200.), ("j", 900.)] { near(&j, k, w) }
}

#[test]
fn a_wall_at_an_angle_and_a_triangle_in_any_order() {
    // One wall (0,0)-(30,40), t = 1: L = 50, sinθ = 0.8, cosθ = 0.6. A = 50, centre (15, 20). L³t/12 = 10 416.67, L·t³/12 = 4.1667.
    // Ixx = 10 416.67·0.64 + 4.1667·0.36 = 6668.167. Iyy = 10 416.67·0.36 + 4.1667·0.64 = 3752.667. Ixy = (10 416.67 − 4.1667)·0.48 = 4998. J = 50/3.
    let t = TempDir::new("sec-slant");
    let j = json(&t, &file(&["0 | 0 | 30 | 40 | 1"]));
    for (k, w) in [("area", 50.), ("cx", 15.), ("cy", 20.), ("ixx", 6668.166_666_7), ("iyy", 3752.666_666_7), ("ixy", 4998.), ("j", 50. / 3.)] { near(&j, k, w) }
    // Triangle 60, 80, 100 (a 3-4-5), t = 2, walls given out of order and turned about: A = 2·240 = 480, Am = 2400, Σ L/t = 120,
    // J = 4·2400² / 120 = 192 000.
    let j = json(&t, &file(&["60 | 0 | 0 | 80 | 2", "0 | 0 | 60 | 0 | 2", "0 | 80 | 0 | 0 | 2"]));
    near(&j, "area", 480.);
    near(&j, "j", 192_000.);
}

#[test]
fn a_wall_that_is_not_thin_is_said_and_at_a_tenth_it_is_still_thin() {
    let t = TempDir::new("sec-thick");
    // A wall 20 long: 2 thick is exactly a tenth and thin, 2.5 is not.
    let (code, text, _) = run(&t, &file(&["0 | 0 | 20 | 0 | 2"]), &[]);
    assert!(code == Some(0) && text.contains("All walls are thin"), "{text}");
    let (code, text, _) = run(&t, &file(&["0 | 0 | 20 | 0 | 2.5"]), &[]);
    assert!(code == Some(5) && text.contains("not thin") && text.contains("line 4"), "{text}");
    let j = json(&t, &file(&["0 | 0 | 20 | 0 | 2.5"]));
    assert!(j["thin"] == false && j["exit"] == 5);
    // A box of which one wall is thick: the thick one is named, the others are not.
    let (_, text, _) = run(&t, &file(&["0 | 0 | 100 | 0 | 4", "100 | 0 | 100 | 60 | 7", "100 | 60 | 0 | 60 | 4", "0 | 60 | 0 | 0 | 4"]), &[]);
    assert!(text.contains("line 5") && !text.contains("line 4:") && text.matches("is not thin").count() == 1, "{text}");
}

#[test]
fn branches_inside_a_cell_leave_the_torsion_constant_not_checked() {
    // Two cells sharing a wall: 20 x 10 with a wall at x = 10. The area and the second moments are still given.
    let t = TempDir::new("sec-two-cells");
    let w = ["0 | 0 | 10 | 0 | 1", "10 | 0 | 20 | 0 | 1", "20 | 0 | 20 | 10 | 1", "20 | 10 | 10 | 10 | 1", "10 | 10 | 0 | 10 | 1", "0 | 10 | 0 | 0 | 1", "10 | 0 | 10 | 10 | 1"];
    let (code, text, _) = run(&t, &file(&w), &[]);
    assert!(code == Some(5) && text.contains("Torsion constant J: not checked") && text.contains("Area A = 70"), "{text}");
    let j = json(&t, &file(&w));
    assert!(j["j"].is_null());
}

#[test]
fn files_that_are_wrong_cut_or_odd_are_refused_with_a_reason() {
    let t = TempDir::new("sec-bad");
    for (what, text, says) in [
        ("empty", String::new(), "empty"),
        ("not a section", "hello\nend of the section\n".to_string(), "not a section file"),
        ("blank thickness", file(&["0 | 0 | 10 | 0 |"]), "thickness is blank"),
        ("zero thickness", file(&["0 | 0 | 10 | 0 | 0"]), "more than 0"),
        ("negative", file(&["0 | 0 | 10 | 0 | -1"]), "more than 0"),
        ("nan", file(&["0 | 0 | 10 | 0 | nan"]), "not a number"),
        ("inf", file(&["0 | 0 | inf | 0 | 1"]), "not a number"),
        ("four fields", file(&["0 | 0 | 10 | 0"]), "five fields"),
        ("no length", file(&["5 | 5 | 5 | 5 | 1"]), "no length"),
        ("repeated", file(&["0 | 0 | 10 | 0 | 1", "10 | 0 | 0 | 0 | 1"]), "repeats"),
        ("crossing", file(&["0 | 0 | 10 | 10 | 1", "0 | 10 | 10 | 0 | 1"]), "cross"),
        ("t joint", file(&["0 | 0 | 20 | 0 | 1", "10 | 0 | 10 | 10 | 1"]), "middle of the wall"),
        ("no unit", "Statics section 1\nwall: 0 | 0 | 10 | 0 | 1\nend of the section\n".to_string(), "unit"),
        ("bad unit", "Statics section 1\nunit = furlong\nwall: 0 | 0 | 10 | 0 | 1\nend of the section\n".to_string(), "not known"),
        ("unknown line", "Statics section 1\nunit = mm\nflange: 1\nend of the section\n".to_string(), "not understood"),
        ("no wall", "Statics section 1\nunit = mm\nend of the section\n".to_string(), "no wall"),
        ("huge", file(&["0 | 0 | 1e200 | 0 | 1e199"]), "not a number"),
    ] {
        let (code, out, err) = run(&t, &text, &[]);
        assert!(code == Some(2) && out.is_empty() && err.starts_with("refused: ") && err.contains(says), "{what}: {code:?} {out}{err}");
    }
}

#[test]
fn a_cut_file_is_never_read_as_a_smaller_section() {
    let whole = file(&TUBE);
    for cut in 0..whole.len() {
        let r = statics::section::parse(&whole[..cut]);
        // Only the last line end may be missing.
        assert_eq!(r.is_ok(), cut >= whole.len() - 1, "cut at {cut} of {}: {:?}", whole.len(), r.err());
    }
    assert!(statics::section::parse(&whole).is_ok());
    let t = TempDir::new("sec-cut");
    let (code, out, err) = run(&t, &whole[..whole.len() - 30], &[]);
    assert!(code == Some(2) && out.is_empty() && err.contains("may be cut"), "{err}");
}

#[test]
fn a_corner_that_misses_and_parts_that_do_not_touch_are_said() {
    let t = TempDir::new("sec-near");
    // The tube with one corner at 0.1 instead of 0: open, its J would be 320 * 64 / 3 = 6827 and not 1 800 000.
    let (code, text, _) = run(&t, &file(&[TUBE[0], TUBE[1], TUBE[2], "0 | 60 | 0 | 0.1 | 4"]), &[]);
    assert!(code == Some(5) && text.contains("Torsion constant J: not checked") && text.contains("does not touch it"), "{text}");
    // A web that stops 0.5 short of the middle of a flange.
    let (code, text, _) = run(&t, &file(&["-50 | 0 | 50 | 0 | 4", "0 | 0.5 | 0 | 80 | 4"]), &[]);
    assert!(code == Some(5) && text.contains("0.5 mm from another wall"), "{text}");
    // A real slit, wider than the wall: open, J = (100 + 60 + 100 + 50) * 64 / 3 = 6613.33.
    let slit = file(&[TUBE[0], TUBE[1], TUBE[2], "0 | 60 | 0 | 10 | 4"]);
    assert_eq!(run(&t, &slit, &[]).0, Some(0));
    near(&json(&t, &slit), "j", 6613.333_333_333_3);
    // Two flats 40 apart: nothing holds them together in the file.
    let (code, text, _) = run(&t, &file(&["0 | 0 | 50 | 0 | 2", "0 | 40 | 50 | 40 | 2"]), &[]);
    assert!(code == Some(5) && text.contains("2 parts that do not touch"), "{text}");
}
