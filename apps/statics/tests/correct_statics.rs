//! The correctness check of 24 December 2026: cases where Statics said PASS and the right answer is FAIL, and limits that were not said.
//! Every expected number was worked apart from the app with python3, from the balance of forces that is written at each test.

mod common;
use statics::sums::{full, start, Grade, Notes, Out, SUMS};
use common::{check, cmd_json, near, num, refused, TempDir};

fn margin(j: &serde_json::Value, name: &str) -> f64 {
    num(&check(j, name)["margin"])
}

const TANK: &str = "Statics cylinder 1\nradius = 500 mm\nlength = 1000 mm\ncolumn length = 1000 mm\nthickness = 1 mm\nE = 70 GPa\nnu = 0.33\naxial load = 160 kN\npressure = 180 kPa\nend pressure = yes\nelastic limit = 250 MPa\nsafety factor = 1.5\nend of the cylinder\n";

/// 160 kN over 2 pi R t is 50.92958 MPa, the end pull p pi R² over the same area 45 MPa. The load takes the factor and the help does not:
/// 1.5 x 50.92958 - 45 = 31.39437 MPa against 27.54841 MPa. The factor on the difference gave 8.9 MPa and a PASS.
#[test]
fn the_factor_is_not_taken_on_the_pressure_that_relieves_a_cylinder() {
    let t = TempDir::new("cs-relief");
    let (c, j) = cmd_json(&t, "cylinder", "a.cylinder", TANK, &[]);
    assert_eq!(c, 3, "{j}");
    near(num(&j["axial_design_pa"]), 31_394_372.684, 1e-8);
    near(margin(&j, "shell buckling, Ra + Rp"), 1. - 1.139_607_538_9, 1e-8);
    assert_eq!(check(&j, "shell buckling with the pressure lost")["result"], "Not checked");
    near(num(&j["axial_ratio_without_pressure"]), 2.773_095_800_1, 1e-8);
    // 50 kN holds without the pressure too: 1.5 x 15.91549 = 23.87324 MPa.
    let (c, j) = cmd_json(&t, "cylinder", "b.cylinder", &TANK.replace("160 kN", "50 kN").replace("180 kPa", "20 kPa"), &[]);
    assert_eq!(check(&j, "shell buckling with the pressure lost")["result"], "PASS", "{c} {j}");
    near(num(&j["axial_ratio_without_pressure"]), 0.866_592_437_5, 1e-8);
}

/// The Euler stress of the tube is pi² E (R² / 2) / L² = 86 359.0 MPa. The wall buckles at 27.54841 MPa, and the end pull of 2.5 MPa comes on top:
/// Johnson from 30.04841 gives 30.04579 MPa against 1.5 x 15.91549. Without the ends it is 27.54841 + 1.5 x 2.5 = 31.29841, 31.29557, against 27.62324. The fluid inside pushes a bent tube further out with p pi R² times the
/// curvature, so the end pull gives the column nothing, and without an end pull the pressure adds p pi R² to the load.
#[test]
fn inside_pressure_does_not_help_the_column() {
    let t = TempDir::new("cs-column-p");
    let text = TANK.replace("160 kN", "50 kN").replace("180 kPa", "10 kPa");
    let (_, j) = cmd_json(&t, "cylinder", "a.cylinder", &text, &[]);
    near(margin(&j, "column buckling, pinned ends"), 6.172_552_056, 1e-8);
    let (_, j) = cmd_json(&t, "cylinder", "b.cylinder", &text.replace("end pressure = yes", "end pressure = no"), &[]);
    near(margin(&j, "column buckling, pinned ends"), 3.672_330_065, 1e-8);
}

/// A tube of 20 m with a ring every metre, R 200, t 1 mm, 40 kN: the Euler stress of the whole tube is pi² E (R² / 2) / L² = 34.54362 MPa, and
/// 1.5 x 40 kN / (2 pi R t) = 47.74648 MPa. The ring spacing in the place of the tube gave 13 817 MPa and a PASS.
#[test]
fn a_column_is_as_long_as_the_tube_and_not_as_the_ring_spacing() {
    let t = TempDir::new("cs-column");
    let text = TANK.replace("500 mm", "200 mm").replace("160 kN", "40 kN").replace("180 kPa", "0 kPa").replace("column length = 1000 mm", "column length = 20 m");
    let (c, j) = cmd_json(&t, "cylinder", "a.cylinder", &text, &[]);
    assert_eq!(c, 3, "{j}");
    assert_eq!(check(&j, "shell buckling, Ra + Rp")["result"], "PASS");
    near(num(&j["column_critical_pa"]), 34543615.403813, 1e-9);
    near(margin(&j, "column buckling, pinned ends"), -13.202867524, 1e-8);
    // Nobody said how long the tube is: never a pass.
    let (c, j) = cmd_json(&t, "cylinder", "b.cylinder", &text.replace("column length = 20 m\n", ""), &[]);
    assert_eq!((c, check(&j, "column buckling, pinned ends")["result"].as_str()), (5, Some("Not checked")), "{j}");
    refused(&t, "cylinder", &text.replace("column length = 20 m", "column length = 0.5 m"), &[], &["whole tube"]);
}

/// W 22 mm on a 20 mm hole leaves 1 mm beside it. 0.4 x 450 MPa x 20 x 6 mm = 21.6 kN came out for this lug and for one 200 mm wide, over the
/// 10 x 1.5 x 1.15 = 17.25 kN of the load, and gave a PASS. The built-in number does not know the width, so it proves nothing sideways.
#[test]
fn the_built_in_lug_set_gives_no_pass_to_a_transverse_load() {
    let t = TempDir::new("cs-lug");
    let text = "Statics lug 1\nwidth = 22 mm\nhole diameter = 20 mm\nedge distance = 20 mm\nthickness = 6 mm\ntensile strength = 450 MPa\nbearing strength = 700 MPa\nshear strength = 270 MPa\nefficiency = simple conservative set\naxial load = 0 kN\ntransverse load = 10 kN\nfactor of safety = 1.5\nfitting factor = 1.15\nend of the lug\n";
    let (c, j) = cmd_json(&t, "lug", "a.lug", text, &[]);
    assert_eq!((c, j["transverse_not_checked"].as_bool()), (5, Some(true)), "{j}");
    // 13 kN x 1.725 = 22.4 kN is over even the 21.6 kN, and 0.4 is far over what the area ratio of 0.14164 gives.
    assert_eq!(cmd_json(&t, "lug", "b.lug", &text.replace("= 10 kN", "= 13 kN"), &[]).0, 3);
    // Along its axis the set still answers: 0.6 x 450 x 2 x 6 = 3.24 kN against 1 x 1.725 kN.
    let (c, j) = cmd_json(&t, "lug", "c.lug", &text.replace("axial load = 0 kN", "axial load = 1 kN").replace("transverse load = 10 kN", "transverse load = 0 kN"), &[]);
    assert_eq!(c, 0, "{j}");
    near(num(&j["margin"]), 3.24 / 1.725 - 1., 1e-9);
    // A typed efficiency is the person's own: 0.16 x 450 x 20 x 6 = 8.64 kN, under 17.25 kN.
    let typed = text.replace("efficiency = simple conservative set", "efficiency net tension = 0.6\nefficiency shear-out = 0.6\nefficiency transverse = 0.16");
    let (c, j) = cmd_json(&t, "lug", "d.lug", &typed, &[]);
    assert_eq!(c, 3, "{j}");
    near(num(&j["transverse_capacity_n"]), 8640., 1e-9);
    // 0.4 typed for this lug gave 21.6 kN and a PASS. The metal at 45 degrees is 11 - 7.07107 = 3.92893 mm, beside the hole 1 mm, at the end 10 mm:
    // 6 / (4 / 3.92893 + 1 / 1 + 1 / 10) / 20 = 0.14164.
    let (c, j) = cmd_json(&t, "lug", "e.lug", &typed.replace("transverse = 0.16", "transverse = 0.4"), &[]);
    assert_eq!((c, j["transverse_not_checked"].as_bool()), (5, Some(true)), "{j}");
    near(num(&j["area_ratio"]), 0.141_637_152_8, 1e-9);
}

/// W 200 mm on a hole of 20 mm: an area ratio of 4.6. 13 kN x 1.725 = 22.4 kN is over the 21.6 kN of the built-in 0.4, which is a low value and proves
/// no failure of a wide lug. Over 450 x 20 x 6 = 54 kN, an efficiency of 1, nothing typed could hold.
#[test]
fn a_wide_lug_does_not_fail_by_the_low_built_in_number() {
    let t = TempDir::new("cs-lug-wide");
    let text = |kn: &str| format!("Statics lug 1\nwidth = 200 mm\nhole diameter = 20 mm\nedge distance = 100 mm\nthickness = 6 mm\ntensile strength = 450 MPa\nbearing strength = 700 MPa\nshear strength = 270 MPa\nefficiency = simple conservative set\naxial load = 0 kN\ntransverse load = {kn} kN\nfactor of safety = 1.5\nfitting factor = 1.15\nend of the lug\n");
    let (c, j) = cmd_json(&t, "lug", "a.lug", &text("13"), &[]);
    assert_eq!(c, 5, "{j}");
    near(num(&j["area_ratio"]), 4.596_583_346_7, 1e-9);
    assert_eq!(cmd_json(&t, "lug", "b.lug", &text("32"), &[]).0, 3);
}

/// 1200 kg at 3.8 on a constant chord: 22 359.162 N on one wing of 5 m, 3/5 of it outboard of 2 m = 13 415.497 N. The engine of 300 kg at 2 m takes
/// off 300 x 3.8 x 9.80665 = 11 179.581 N, but only inboard of itself. 1.5 x 13 415.497 is over 10 kN; the 2235.916 N inboard passed.
#[test]
fn the_shear_beside_a_point_mass_is_judged_on_its_larger_side() {
    let t = TempDir::new("cs-wing");
    let text = "Statics wing 1\naircraft mass = 1200 kg\nload factor = 3.8\nlift = chord\nstation = 0 m: chord 1 m, mass 0 kg/m\nstation = 5 m: chord 1 m, mass 0 kg/m\npoint mass = engine: mass 300 kg, at 2 m\nsafety factor = 1.5\nallowable shear = at 2 m: 10 kN\nend of the wing\n";
    let (c, j) = cmd_json(&t, "wing", "a.wing", text, &[]);
    assert_eq!(c, 3, "{j}");
    near(margin(&j, "shear at 2 m"), -10_123.245_8, 1e-9);
    near(num(&j["point_masses"][0]["shear_inboard_n"]), 2235.916_2, 1e-9);
    near(num(&j["point_masses"][0]["shear_outboard_n"]), 13_415.497_2, 1e-9);
    // The same with a station at the engine: both sides stand at the station.
    let (c, j) = cmd_json(&t, "wing", "b.wing", &text.replace("station = 5 m", "station = 2 m: chord 1 m, mass 0 kg/m\nstation = 5 m"), &[]);
    assert_eq!(c, 3, "{j}");
    near(num(&j["stations"][1]["shear_n"]), 2235.916_2, 1e-9);
    near(num(&j["stations"][1]["shear_outboard_n"]), 13_415.497_2, 1e-9);
    assert!(j["point_masses"].is_null(), "{j}");
}

/// 300 x 100 x 3 mm: the elastic critical stress is 4 pi² E / (12 (1 - nu²)) (t / b)² = 232.59083 MPa. With 250 MPa as the yield strength
/// Johnson's parabola makes it 250 (1 - 250 / (4 x 232.59083)) = 182.82194 MPa, under the 220 MPa applied. The elastic figure alone passed.
#[test]
fn a_plate_is_not_elastic_up_to_its_yield_strength() {
    let t = TempDir::new("cs-plate");
    let text = |mpa: &str, kind: &str| format!("Statics plate 1\nlength = 300 mm\nwidth = 100 mm\nthickness = 3 mm\nE = 70 GPa\nnu = 0.33\nedges = simply supported\ncompression = {mpa} MPa\nelastic limit = 250 MPa\n{kind}end of the plate\n");
    let (c, j) = cmd_json(&t, "plate", "a.plate", &text("220", ""), &[]);
    assert_eq!(c, 3, "{j}");
    near(num(&j["sigma_cr_pa"]), 232_590_834.275, 1e-9);
    near(num(&j["margin"]), -0.168_991_161_9, 1e-8);
    // 150 MPa holds by the parabola, which is a fit: no proof over half of the yield strength. 90 MPa is under that half.
    let (c, j) = cmd_json(&t, "plate", "b.plate", &text("150", "elastic limit kind = yield\n"), &[]);
    assert_eq!(c, 5, "{j}");
    near(num(&j["margin"]), 0.218_812_962_6, 1e-8);
    let (c, j) = cmd_json(&t, "plate", "c.plate", &text("90", ""), &[]);
    assert_eq!(c, 0, "{j}");
    near(num(&j["margin"]), 1.031_354_937_6, 1e-8);
    // A real proportional limit keeps the elastic answer.
    assert_eq!(cmd_json(&t, "plate", "d.plate", &text("220", "elastic limit kind = proportional\n"), &[]).0, 0);
    refused(&t, "plate", &text("90", "elastic limit kind = soft\n"), &[], &["yield or proportional"]);
}

/// R 100, t 1, L 300 mm: the knocked down elastic stress is 248.85852 MPa, by the parabola 187.21332 MPa. 1.5 x 100.5 kN / (2 pi R t) is
/// 239.92608 MPa: 0.964 and a PASS before, 1.28157 now.
#[test]
fn a_cylinder_is_not_elastic_up_to_its_yield_strength() {
    let t = TempDir::new("cs-cyl-yield");
    let text = TANK.replace("radius = 500 mm", "radius = 100 mm").replace("1000 mm", "300 mm").replace("180 kPa", "0 kPa");
    let at = |name: &str, load: &str, kind: &str| cmd_json(&t, "cylinder", name, &text.replace("160 kN", load).replace("safety factor", &format!("{kind}safety factor")), &[]);
    let (c, j) = at("a.cylinder", "100.5 kN", "");
    assert_eq!(c, 3, "{j}");
    near(margin(&j, "shell buckling, Ra + Rp"), 1. - 1.281_565_202_5, 1e-8);
    // 60 kN x 1.5 is 143.2 MPa, over half of 250: it holds by the parabola and that is no proof. 40 kN x 1.5 is 95.5 MPa.
    let (c, j) = at("b.cylinder", "60 kN", "");
    assert_eq!((c, check(&j, "plastic buckling")["result"].as_str()), (5, Some("Not checked")), "{j}");
    near(margin(&j, "shell buckling, Ra + Rp"), 1. - 0.765_113_553_7, 1e-8);
    assert_eq!(at("c.cylinder", "40 kN", "").0, 0);
    assert_eq!(at("d.cylinder", "100.5 kN", "elastic limit kind = proportional\n").0, 0);
}

/// Faces of 1 mm on 20 mm of foam with G 10 MPa, 26 kN on 100 mm: 1.5 x 130 = 195 MPa in the faces, under the 206 MPa of wrinkling. The core
/// shears through at G d² / (c (t1 + t2)) = 10 x 21² / (20 x 2) = 110.25 MPa.
#[test]
fn a_sandwich_under_edge_compression_is_held_against_crimping() {
    let t = TempDir::new("cs-crimp");
    let text = "Statics sandwich 1\ntop face thickness = 1 mm\nbottom face thickness = 1 mm\ncore thickness = 20 mm\nwidth = 100 mm\nface E = 70 GPa\nface nu = 0.33\ncore E = 100 MPa\ncore G = 10 MPa\ncore = foam\nmoment = 0 N·m\nshear force = 0 N\nedge compression = 26 kN\nface allowable = 250 MPa\ncore shear allowable = 1.5 MPa\nsafety factor = 1.5\nend of the sandwich\n";
    let (c, j) = cmd_json(&t, "sandwich", "a.sandwich", text, &[]);
    assert_eq!(c, 3, "{j}");
    assert_eq!(check(&j, "top face wrinkling")["result"], "PASS");
    near(margin(&j, "shear crimping"), 110.25 - 195., 1e-9);
    // 10 kN crimps nothing, and overall buckling is still open.
    let (c, j) = cmd_json(&t, "sandwich", "b.sandwich", &text.replace("26 kN", "10 kN"), &[]);
    assert_eq!((c, check(&j, "overall buckling")["result"].as_str()), (5, Some("Not checked")), "{j}");
    near(margin(&j, "shear crimping"), 110.25 - 75., 1e-9);
    // A typed load closes it: 1.5 x 10 kN against 18 kN, and against 14 kN.
    let whole = |kn: &str| text.replace("26 kN", "10 kN").replace("safety factor", &format!("overall buckling load = {kn} kN\nsafety factor"));
    let (c, j) = cmd_json(&t, "sandwich", "c.sandwich", &whole("18"), &[]);
    assert_eq!(c, 0, "{j}");
    near(margin(&j, "overall buckling"), 3., 1e-9);
    assert_eq!(cmd_json(&t, "sandwich", "d.sandwich", &whole("14"), &[]).0, 3);
}

/// A calculation of the quick page, with the boxes that are not given as they start.
fn quick(id: &str, given: &[(&str, &str)]) -> (Vec<Out>, Notes) {
    let s = SUMS.iter().find(|s| s.id == id).unwrap();
    full(s, &|f| given.iter().find(|g| g.0 == f).map(|g| g.1.to_string()).unwrap_or_else(|| s.fields.iter().find(|x| x.id == f).map(start).unwrap_or_default()), None).unwrap()
}

fn result<'a>(v: &'a [Out], id: &str) -> &'a Out {
    v.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("no {id}"))
}

/// S235 of 100 x 100 mm, 2 m, 36 kN at midspan: F L / 4 x 50 mm / (100^4 / 12) = 108 MPa. EN 10025-2 gives 215 MPa over 40 to 100 mm, so the
/// factor is 1.99 and not the 2.18 of 235 MPa.
#[test]
fn s235_of_the_quick_page_goes_by_its_thickness() {
    let bar = |side: &str| quick("beam", &[("how", "2"), ("l", "2 m"), ("f", "36 kN"), ("section", "0"), ("b", side), ("h", side), ("material", "3"), ("weight", "1"), ("want", "2")]);
    let (v, _) = bar("100");
    near(result(&v, "stress").value, 108e6, 1e-9);
    near(result(&v, "yield").value, 215. / 108., 1e-9);
    assert_eq!(result(&v, "yield").grade, Grade::Near);
    // 16 mm is the last of 235 MPa, 16.1 mm has 225.
    let round = |d: &str| { let (v, _) = quick("shaft", &[("d", d), ("material", "3")]); result(&v, "yield").value * result(&v, "all").value };
    near(round("16"), 235e6, 1e-9);
    near(round("16.1"), 225e6, 1e-9);
    // Over 100 mm the source has nothing.
    assert!(bar("120").1.stop("yield").is_some_and(|w| w.contains("certificate")));
    // A profile typed by its area does not say how thick it is.
    let (_, n) = quick("beam", &[("section", "5"), ("sa", "1000"), ("si", "1000000"), ("sw", "1000000"), ("sc", "50"), ("material", "3")]);
    assert!(n.open("yield").is_some_and(|w| w.contains("thickness")));
}

/// 6061-T6 warmed by 130 K: 68.9 GPa x 23.6e-6 x 130 = 211.3852 MPa in a bar held along its length. A sheet held along both sides has
/// 1 / (1 - 0.33) times that, 315.5003 MPa, over the 276 MPa of yield.
#[test]
fn a_sheet_held_in_both_directions_has_more_thermal_stress_than_a_bar() {
    let (v, _) = quick("heat", &[("dt", "130 K"), ("a", "0")]);
    let (one, two) = (result(&v, "held"), result(&v, "held_both"));
    near(one.value, 211385200.000, 1e-9);
    near(two.value, 315500298.507, 1e-9);
    assert_eq!((one.grade, two.grade), (Grade::Plain, Grade::Over));
    assert!(one.name.contains("one direction"));
}

/// Two welds with a leg of 5 mm under 100 kN along them: n = 144.6 x 1.414 x 5 x d / 100 000. At 1000 mm, 200 legs, 1.2 - 0.002 x 200 = 0.8 of it
/// counts. At 500 mm, 100 legs, all of it. At 2000 mm, 400 legs, 180 of the 400.
#[test]
fn a_long_fillet_weld_does_not_count_over_its_whole_length() {
    let n = |d: &str| { let (v, _) = quick("weld", &[("h", "5"), ("d", d), ("f", "100 kN"), ("a", "0"), ("su", "482")]); result(&v, "strength").value };
    let full = |d: f64| 144.6 * 1.414 * 5. * d / 100_000.;
    near(n("1000"), 0.8 * full(1000.), 1e-9);
    near(n("500"), full(500.), 1e-9);
    near(n("2000"), 0.45 * full(2000.), 1e-9);
}

/// A box of 400 x 200 x 2 mm: Iyy = 2 x 2 x 400^3 / 12 + 2 x 400 x 200^2 = 53 333 333 mm4, so 10 kN·m gives 10e6 x 200 / Iyy = 37.5 MPa at the
/// sides. By the right-hand rule a positive My pulls where x is negative, in `statics bending` and now in `statics shear` too.
#[test]
fn my_has_one_sign_in_bending_and_in_shear() {
    let t = TempDir::new("cs-my");
    let text = "Statics shear 1\ndirect stress = walls and booms\nnode = A: 0 mm, 0 mm\nnode = B: 400 mm, 0 mm\nnode = C: 400 mm, 200 mm\nnode = D: 0 mm, 200 mm\nwall = A B: 2 mm\nwall = B C: 2 mm\nwall = C D: 2 mm\nwall = D A: 2 mm\ncell = A B C D\nshear x = 0 N\nshear y = 0 N\ntorque = 0 N·m\nmoment mx = 0 N·m\nmoment my = 10 kN·m\nend of the shear\n";
    let (_, j) = cmd_json(&t, "shear", "a.shear", text, &[]);
    near(num(&j["nodes"][0]["direct_stress_mpa"]), 37.5, 1e-9);
    near(num(&j["nodes"][1]["direct_stress_mpa"]), -37.5, 1e-9);
}

const CABIN: &str = include_str!("../samples/rows/fuselage.cabin");

/// 200 N/mm of pull on the sample cabin. From the balance of skin, stringers and frames (numpy): the frame has 27.53592 MPa with both, 49.27201 with
/// the pressure alone and -21.73609 with the load alone, each with 20 MPa of bending. 1.5 x 69.27201 = 103.9 MPa is over 90; 1.5 x 47.5 passed.
#[test]
fn a_pull_along_the_cabin_does_not_hide_the_frame_stress_of_the_pressure() {
    let t = TempDir::new("cs-cabin");
    let text = CABIN.replace("axial line load = 50 N/mm", "axial line load = 200 N/mm").replace("frame allowable = 300 MPa", "frame allowable = 90 MPa");
    let (c, j) = cmd_json(&t, "cabin", "a.cabin", &text, &[]);
    assert_eq!(c, 3, "{j}");
    near(margin(&j, "frame stress"), 90. / (1.5 * 47.535_918_06) - 1., 1e-7);
    near(margin(&j, "frame stress, pressure alone"), 90. / (1.5 * 69.272_005_73) - 1., 1e-7);
    near(margin(&j, "frame in compression, load alone"), 100. / (1.5 * 41.736_087_67) - 1., 1e-7);
    // The compression is asked for, and not left out.
    let (c, j) = cmd_json(&t, "cabin", "b.cabin", &CABIN.replace("frame compression allowable = 100 MPa\n", ""), &[]);
    assert_eq!((c, check(&j, "frame in compression, load alone")["result"].as_str()), (5, Some("Not checked")), "{j}");
    // Pressure alone is as it was: one case, and a pass.
    let (c, j) = cmd_json(&t, "cabin", "c.cabin", &CABIN.replace("axial line load = 50 N/mm", "axial line load = 0 N/mm").replace("frame compression allowable = 100 MPa\n", ""), &[]);
    assert_eq!(c, 0, "{j}");
}

/// A load that squeezes can be closed with the panel allowable: 1.5 x 30 N/mm against 60 leaves 1/3, and against 40 it fails.
#[test]
fn a_squeezed_cabin_is_held_against_a_typed_panel_allowable() {
    let t = TempDir::new("cs-cabin-panel");
    let text = |n: &str, panel: &str| CABIN.replace("axial line load = 50 N/mm", &format!("axial line load = {n} N/mm")).replace("end of the cabin", &format!("{panel}end of the cabin"));
    let (c, j) = cmd_json(&t, "cabin", "a.cabin", &text("-30", "panel compression allowable = 60 N/mm\n"), &[]);
    assert_eq!(c, 0, "{j}");
    near(margin(&j, "the load with the pressure lost"), 60. / 45. - 1., 1e-9);
    assert_eq!(cmd_json(&t, "cabin", "b.cabin", &text("-30", "panel compression allowable = 40 N/mm\n"), &[]).0, 3);
    assert_eq!(cmd_json(&t, "cabin", "c.cabin", &text("-30", ""), &[]).0, 5);
}

const TUBE: &str = "Statics cylinder 1\nradius = 100 mm\nlength = 300 mm\nCOLUMNthickness = 3 mm\nE = 70 GPa\nnu = 0.33\naxial load = 0 kN\npressure = -1 MPa\nend pressure = yes\npressure knockdown = 0.75\nelastic limit = 250 MPa\nsafety factor = 1.5\nend of the cylinder\n";

/// Outside pressure p on closed ends pushes p pi R² through the wall, and its push on the sides of the bent tube takes p pi R² off again: the column
/// has no load. The wall is judged as before: Ra + Rp = 0.65602 here and 0.44598 for the tank of 20 kPa (python, the Donnell equation over n).
#[test]
fn outside_pressure_on_closed_ends_is_no_column_load() {
    let t = TempDir::new("cs-outside");
    let none = |j: &serde_json::Value| !j["checks"].as_array().unwrap().iter().any(|c| c["check"].as_str().unwrap().starts_with("column"));
    let (c, j) = cmd_json(&t, "cylinder", "a.cylinder", &TUBE.replace("COLUMN", "column length = 15 m\n"), &[]);
    assert_eq!((c, none(&j)), (0, true), "{j}");
    near(margin(&j, "shell buckling, Ra + Rp"), 1. - 0.656_016_919_7, 1e-8);
    let tank = TUBE.replace("COLUMN", "").replace("radius = 100 mm", "radius = 500 mm").replace("length = 300 mm", "length = 1000 mm").replace("-1 MPa", "-20 kPa");
    let (c, j) = cmd_json(&t, "cylinder", "b.cylinder", &tank, &[]);
    assert_eq!((c, none(&j)), (0, true), "{j}");
    near(margin(&j, "shell buckling, Ra + Rp"), 1. - 0.445_980_331_6, 1e-8);
}

/// R 200, t 1 mm, 10 m between its ends, 75 kN: 89.52466 MPa with the factor. The wall buckles at 100.88226 and Euler gives 138.17446 MPa; Johnson
/// from the first gives 82.46853. Each of the two alone passed.
#[test]
fn a_column_whose_wall_buckles_first_is_judged_for_both() {
    let t = TempDir::new("cs-both");
    let text = TANK.replace("500 mm", "200 mm").replace("160 kN", "75 kN").replace("180 kPa", "0 kPa").replace("column length = 1000 mm", "column length = 10 m");
    let (c, j) = cmd_json(&t, "cylinder", "a.cylinder", &text, &[]);
    assert_eq!(c, 3, "{j}");
    assert_eq!(check(&j, "shell buckling, Ra + Rp")["result"], "PASS");
    near(num(&j["column_critical_pa"]), 82_468_528.000, 1e-9);
    assert_eq!(cmd_json(&t, "cylinder", "b.cylinder", &text.replace("75 kN", "60 kN"), &[]).0, 0);
}

/// The same tube under 59 kN and 3 kPa from outside. Ra 0.69810 + Rp 0.24498 (5 waves) is under 1. The pressure leaves 1 - Rp of the wall, so the
/// column curve starts at 100.88226 x 0.75502 = 76.16786 MPa and gives 65.67110; from the whole wall it gave 82.46853, and 70.42606 passed.
#[test]
fn outside_pressure_takes_its_part_of_the_wall_from_the_column_too() {
    let t = TempDir::new("cs-outside-column");
    let text = TANK.replace("500 mm", "200 mm").replace("160 kN", "59 kN").replace("180 kPa", "-3 kPa").replace("end pressure = yes", "end pressure = no\npressure knockdown = 0.75").replace("column length = 1000 mm", "column length = 10 m");
    let name = "column buckling, pinned ends";
    let (c, j) = cmd_json(&t, "cylinder", "a.cylinder", &text, &[]);
    assert_eq!((c, check(&j, name)["result"].as_str()), (3, Some("FAIL")), "{j}");
    assert_eq!(check(&j, "shell buckling, Ra + Rp")["result"], "PASS");
    near(num(&j["column_critical_pa"]), 65_671_103.127, 1e-9);
    // 45 kN is 53.71479 MPa, and holds.
    assert_eq!(cmd_json(&t, "cylinder", "b.cylinder", &text.replace("59 kN", "45 kN"), &[]).0, 0);
    // On closed ends: 55 kN is 65.65141 MPa against 65.20303, and Ra + Rp is 0.90215.
    let ends = text.replace("59 kN", "55 kN").replace("end pressure = no", "end pressure = yes");
    let (c, j) = cmd_json(&t, "cylinder", "c.cylinder", &ends, &[]);
    assert_eq!((c, check(&j, name)["result"].as_str()), (3, Some("FAIL")), "{j}");
    near(num(&j["column_critical_pa"]), 65_203_027.176, 1e-9);
    // Without the knockdown Rp is not known, and neither is the column. One that is over the whole wall still fails.
    let open = text.replace("pressure knockdown = 0.75\n", "");
    let (c, j) = cmd_json(&t, "cylinder", "d.cylinder", &open, &[]);
    assert_eq!((c, check(&j, name)["result"].as_str()), (5, Some("Not checked")), "{j}");
    let (_, j) = cmd_json(&t, "cylinder", "e.cylinder", &open.replace("59 kN", "75 kN"), &[]);
    assert_eq!(check(&j, name)["result"], "FAIL", "{j}");
}

/// A stocky steel tube of R 100, t 5 mm under 10 kN has 4.77 MPa in it, 2 % of what it carries. Its elastic critical stress of 4959 MPa is over
/// the yield strength, and that made it Not checked.
#[test]
fn a_stocky_tube_with_a_small_load_passes() {
    let t = TempDir::new("cs-stocky");
    let text = "Statics cylinder 1\nradius = 100 mm\nlength = 500 mm\ncolumn length = 2 m\nthickness = 5 mm\nE = 210 GPa\nnu = 0.3\naxial load = 10 kN\npressure = 0 kPa\nend pressure = no\nelastic limit = 235 MPa\nsafety factor = 1.5\nend of the cylinder\n";
    let (c, j) = cmd_json(&t, "cylinder", "a.cylinder", text, &[]);
    assert_eq!(c, 0, "{j}");
    near(margin(&j, "shell buckling, Ra + Rp"), 1. - 0.020_561_259_6, 1e-8);
    near(num(&j["column_critical_pa"]), 227_012_263.923, 1e-9);
}

/// R 500, t 2 mm, 600 kPa inside, 1 kN on it: the wall is pulled along by 74.8 MPa and the column has 0.24 of 149 MPa. The hoop stress makes 195 MPa of
/// von Mises, over half of the yield strength, and none of it is compression. With 50 kN the compression is 16 % of what the wall carries, and is asked for.
#[test]
fn a_vessel_in_hoop_tension_is_not_asked_for_plastic_buckling() {
    let t = TempDir::new("cs-hoop");
    let text = TANK.replace("thickness = 1 mm", "thickness = 2 mm").replace("160 kN", "1 kN").replace("180 kPa", "600 kPa");
    let (c, j) = cmd_json(&t, "cylinder", "a.cylinder", &text, &[]);
    assert_eq!(c, 0, "{j}");
    near(margin(&j, "wall stress against the elastic limit"), 250. - 194.855_862_096, 1e-8);
    let (c, j) = cmd_json(&t, "cylinder", "b.cylinder", &text.replace("= 1 kN", "= 50 kN"), &[]);
    assert_eq!((c, check(&j, "plastic buckling")["result"].as_str()), (5, Some("Not checked")), "{j}");
}

/// Steel, 300 x 100 x 3 mm: the critical stress is 683.28 MPa, and 10 MPa on it was Not checked because that is over the 235 MPa. A stocky plate is
/// the safe one: Johnson gives 235 (1 - 235 / (4 x 683.28030)) = 214.79416 MPa.
#[test]
fn a_stocky_plate_with_a_small_stress_passes() {
    let t = TempDir::new("cs-stocky-plate");
    let text = "Statics plate 1\nlength = 300 mm\nwidth = 100 mm\nthickness = 3 mm\nE = 210 GPa\nnu = 0.3\nedges = simply supported\ncompression = 10 MPa\nelastic limit = 235 MPa\nend of the plate\n";
    let (c, j) = cmd_json(&t, "plate", "a.plate", text, &[]);
    assert_eq!(c, 0, "{j}");
    near(num(&j["margin"]), 20.479_416_367_6, 1e-9);
    // As a proportional limit the margin ends at the 235 MPa.
    let (c, j) = cmd_json(&t, "plate", "b.plate", &text.replace("235 MPa\n", "235 MPa\nelastic limit kind = proportional\n"), &[]);
    assert_eq!(c, 0, "{j}");
    near(num(&j["margin"]), 22.5, 1e-9);
}

/// The compression of 220 MPa is over the 182.82194 MPa of Johnson for k = 4, whatever the shear does, whose coefficient is not typed.
#[test]
fn a_known_load_that_fails_by_the_parabola_fails_without_the_other_coefficient() {
    let t = TempDir::new("cs-one-k");
    let text = |mpa: &str| format!("Statics plate 1\nlength = 300 mm\nwidth = 100 mm\nthickness = 3 mm\nE = 70 GPa\nnu = 0.33\nedges = other\nk compression = 4\ncompression = {mpa} MPa\nshear = 5 MPa\nelastic limit = 250 MPa\nend of the plate\n");
    let (c, j) = cmd_json(&t, "plate", "a.plate", &text("220"), &[]);
    assert_eq!(c, 3, "{j}");
    near(num(&j["margin"]), -0.168_991_161_9, 1e-8);
    assert_eq!(cmd_json(&t, "plate", "b.plate", &text("180"), &[]).0, 5);
}

/// S235 warmed by 90 K: 210 GPa x 12e-6 x 90 = 226.8 MPa in a bar. That is under the 235 MPa of a thin part and over the 215 MPa of one of 40 to 100 mm,
/// and nobody was told. In a sheet it is 324 MPa, over both.
#[test]
fn heat_in_s235_is_held_against_the_yield_of_a_thick_part_too() {
    let (v, n) = quick("heat", &[("dt", "90 K"), ("a", "3")]);
    near(result(&v, "held").value, 226.8e6, 1e-9);
    assert_eq!((result(&v, "held").grade, result(&v, "held_both").grade), (Grade::Near, Grade::Over));
    assert!(n.taken.len() == 1 && n.taken[0].contains("215 MPa") && n.taken[0].contains("100 mm"), "{:?}", n.taken);
    // 80 K give 201.6 MPa, under both. Aluminum has one value and no word.
    assert_eq!(result(&quick("heat", &[("dt", "80 K"), ("a", "3")]).0, "held").grade, Grade::Plain);
    assert!(quick("heat", &[("dt", "90 K"), ("a", "0")]).1.taken.is_empty());
}

/// A sphere of 10 mm on a flat, both S235, 1 N: p0 = 295.34694 MPa, the largest shear 0.31002049 of it (Hertz, python). Half of 215 MPa over that is
/// 1.17405. No box asks for the thickness, so this could never pass.
#[test]
fn a_contact_and_a_tapped_hole_of_s235_take_the_least_yield_strength() {
    let (v, n) = quick("hertz", &[("shape", "0"), ("setting", "1"), ("r1", "10 mm"), ("f", "1 N"), ("material", "3"), ("want", "1.1")]);
    near(result(&v, "yield").value, 1.174_047_265_7, 1e-8);
    assert_eq!((result(&v, "yield").grade, n.open("yield"), n.stop("yield")), (Grade::Good, None, None));
    assert!(n.taken.len() == 1 && n.taken[0].contains("215 MPa"), "{:?}", n.taken);
    let (_, n) = quick("tap", &[("thread", "7"), ("class", "0"), ("le", "8"), ("material", "3"), ("su", "360"), ("ductile", "1"), ("load", "1 kN"), ("ls", "")]);
    assert_eq!((n.open("holds"), n.stop("holds")), (None, None));
    assert!(n.taken.len() == 1 && n.taken[0].contains("215 MPa"), "{:?}", n.taken);
}

/// The box of the test above as booms, under Mx 10 and My 2 kN·m (numpy: the lumping and the flows apart from the app). With 20 kN down y the shear that
/// goes with them is Sx = -Sy My / Mx = -4 kN: every boom then changes its load by the same part, 0.002 for each mm, and the flows are 50 and 5 N/mm.
/// With +4 kN the parts are 0.00244 and 0.00164, so the booms do not hold for it.
#[test]
fn idealised_booms_know_which_shear_goes_with_a_positive_my() {
    let t = TempDir::new("cs-my-booms");
    let text = |sx: &str| format!("Statics shear 1\ndirect stress = idealised\nnode = A: 0 mm, 0 mm\nnode = B: 400 mm, 0 mm\nnode = C: 400 mm, 200 mm\nnode = D: 0 mm, 200 mm\nwall = A B: 2 mm\nwall = B C: 2 mm\nwall = C D: 2 mm\nwall = D A: 2 mm\ncell = A B C D\nshear x = {sx} kN\nshear y = 20 kN\nat = 200 mm, 100 mm\ntorque = 0 N·m\nmoment mx = 10 kN·m\nmoment my = 2 kN·m\nallowable shear stress = 50 MPa\nsafety factor = 1.5\nend of the shear\n");
    let (c, j) = cmd_json(&t, "shear", "a.shear", &text("-4"), &[]);
    assert_eq!(c, 0, "{j}");
    near(num(&j["nodes"][0]["direct_stress_mpa"]), -46.071_428_57, 1e-8);
    near(num(&j["nodes"][1]["direct_stress_mpa"]), -61.071_428_57, 1e-8);
    near(margin(&j, "shear stress"), 50. - 1.5 * 25., 1e-8);
    let (c, j) = cmd_json(&t, "shear", "b.shear", &text("4"), &[]);
    assert_eq!((c, check(&j, "shear flows")["result"].as_str()), (5, Some("Not checked")), "{j}");
}

/// The wing of 1200 kg at 3.8 with its axis 0.15 m behind the lift: 13 415.497 N outboard of 2 m make 2012.325 N·m. The engine of 300 kg hangs 0.1 m ahead of
/// the axis and takes 1117.958 off, inboard only. 1.5 x 2012.325 is over the 2 kN·m, 1.5 x 894.366 is not.
#[test]
fn the_torque_beside_a_point_mass_is_judged_on_its_larger_side() {
    let t = TempDir::new("cs-wing-torque");
    let at = "chord 1 m, mass 0 kg/m, ac 0.25 m, axis 0.4 m, cg 0.4 m, cm0 0";
    let text = format!("Statics wing 1\naircraft mass = 1200 kg\nload factor = 3.8\nlift = chord\nstation = 0 m: {at}\nstation = 5 m: {at}\npoint mass = engine: mass 300 kg, at 2 m, x 0.3 m\nsafety factor = 1.5\nallowable torque = at 2 m: 2 kN·m\nend of the wing\n");
    let (c, j) = cmd_json(&t, "wing", "a.wing", &text, &[]);
    assert_eq!(c, 3, "{j}");
    near(num(&j["point_masses"][0]["torque_outboard_nm"]), 2012.324_58, 1e-9);
    near(num(&j["point_masses"][0]["torque_inboard_nm"]), 894.366_48, 1e-9);
    near(margin(&j, "torque at 2 m"), -1018.486_87, 1e-8);
}
