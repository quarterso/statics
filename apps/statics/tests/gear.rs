//! Row 73: `statics gear FILE.gear`, a pair of spur or helical gears. Worked a second way by a small Python script of plain `math`:
//!   the contact ratio by eps = (z1 (tan a_a1 - tan a_t) + z2 (tan a_a2 - tan a_t)) / (2 pi) with the tip pressure angles a_a = acos(db / da) (the program uses the
//!   lengths of the path of contact), and the Hertz stress by the line contact formula p = sqrt(w E* / (pi R*)) with the radii of curvature at the pitch point in the
//!   normal plane, rho = d sin(a_t) / (2 cos(beta_b)) (the program uses Z_E Z_H sqrt(...); the two are the same by algebra, Z_H of a spur gear at 20 degrees is the known 2.495).
//!   Spur pair, module 3 mm, 20 degrees, 20 and 60 teeth, face width 30 mm, torque 150 N m on the pinion, ha = 1:
//!     d1 60 mm, d2 180 mm, centre distance 120 mm, db1 56.38155725 mm, da1 66 mm; contact ratio 1.670776433; least teeth without undercut 17.0972643;
//!     Wt = 2 · 150 / 0.06 = 5000 N; Z_H 2.494573171; Z_E sqrt(1 / (pi (2 · 0.91 / 206e9))) = 189 811.7 sqrt(Pa) = 189.8117 sqrt(MPa).
//!     With Ka 1.25, Kv 1.15, Km 1.3, Ks 1, Kb 1, J 0.34 and 0.41: bending 305.3513072 MPa (pinion), 253.2181572 MPa (gear); contact 1245.698518 MPa.
//!   Helical, 15 degrees: d1 62.11657082 mm, d2 186.3497125 mm, alpha_t 20.64689649 degrees, eps_alpha 1.592387565, eps_beta 0.8238466079, Wt 4829.629131 N, Z_H 2.424734599,
//!     bending 284.8966481 and 236.2557570 MPa, contact 1169.565875 MPa.
//!   12 and 30 teeth: undercut (least 17.0973), interference (the gear's tip reaches 22.71 mm, the pinion's base circle is at 21.55 mm); 17 and 17 teeth: 17 < 17.0973 fails by
//!     0.0973 teeth, 18 passes by 0.9027; 20 and 60 teeth with a tip height of 0.55 modules: contact ratio 0.977992 (under 1: fails).

mod common;
use common::{check_of, cmd_json, cmd_run, near, num, refused, TempDir};

const FACTORS: &str = "application factor = 1.25\ndynamic factor = 1.15\nload distribution factor = 1.3\nsize factor = 1.0\nrim thickness factor = 1.0\npinion geometry factor = 0.34\ngear geometry factor = 0.41\n";
const MATERIAL: &str = "pinion modulus = 206 GPa\npinion poisson ratio = 0.30\ngear modulus = 206 GPa\ngear poisson ratio = 0.30\n";
const ALLOW: &str = "pinion allowable bending stress = 320 MPa\ngear allowable bending stress = 280 MPa\npinion allowable contact stress = 1300 MPa\ngear allowable contact stress = 1250 MPa\n";

fn gear(z1: u32, z2: u32, helix: &str, ha: &str, rest: &str) -> String {
    format!("Statics gear 1\ntitle = invented pair, made-up numbers\nmodule = 3 mm\npressure angle = 20 deg\nhelix angle = {helix}\naddendum coefficient = {ha}\npinion teeth = {z1}\ngear teeth = {z2}\nface width = 30 mm\n{rest}end of the gear\n")
}

fn spur(rest: &str) -> String {
    gear(20, 60, "0 deg", "1.0", rest)
}

fn full() -> String {
    spur(&format!("torque = 150 N*m\n{FACTORS}{MATERIAL}{ALLOW}"))
}

fn run(t: &TempDir, text: &str) -> (i32, serde_json::Value) {
    cmd_json(t, "gear", "g.gear", text, &[])
}

#[test]
fn the_size_and_the_contact_ratio_of_a_spur_pair() {
    let t = TempDir::new("gear-size");
    let (c, j) = run(&t, &spur(""));
    // Only the geometry is typed: it holds, and the stresses are Not checked.
    assert_eq!(c, 5, "{j}");
    let g = &j["geometry"];
    near(num(&g["pitch_diameter_pinion_mm"]), 60., 1e-12);
    near(num(&g["pitch_diameter_gear_mm"]), 180., 1e-12);
    near(num(&g["centre_distance_mm"]), 120., 1e-12);
    near(num(&g["base_diameter_pinion_mm"]), 56.381_557_247_154_5, 1e-12);
    near(num(&g["tip_diameter_pinion_mm"]), 66., 1e-12);
    near(num(&g["transverse_contact_ratio"]), 1.670_776_432_527_399, 1e-12);
    assert_eq!(g["overlap_ratio"], 0.0);
    near(num(&g["total_contact_ratio"]), 1.670_776_432_527_399, 1e-12);
    near(num(&g["least_teeth_without_undercut"]), 17.097_264_340_826_06, 1e-12);
    near(num(&g["transverse_pressure_angle_deg"]), 20., 1e-12);
    near(num(&g["ratio"]), 3., 1e-12);
    for name in ["contact ratio", "undercut of the pinion", "undercut of the gear", "interference of the pinion", "interference of the gear"] {
        assert_eq!(check_of(&j, name)["result"], "PASS", "{name}: {j}");
    }
    for name in ["bending stress of the pinion", "bending stress of the gear", "contact stress of the pinion", "contact stress of the gear"] {
        assert_eq!(check_of(&j, name)["result"], "Not checked", "{name}");
        assert!(check_of(&j, name)["detail"].as_str().unwrap().contains("torque"), "{j}");
    }
    near(num(&check_of(&j, "contact ratio")["margin"]), 0.670_776_432_527_399, 1e-9);
    near(num(&check_of(&j, "undercut of the pinion")["margin"]), 20. - 17.097_264_340_826_06, 1e-9);
    // Interference margins in mm: line of action 41.0424 mm, the gear's tip at 38.6849 mm, the pinion's at 17.1546 mm.
    near(num(&check_of(&j, "interference of the pinion")["margin"]), 41.042_417_199_080_58 - 38.684_880_836_938_66, 1e-9);
    near(num(&check_of(&j, "interference of the gear")["margin"]), 41.042_417_199_080_58 - 17.154_591_239_562_4, 1e-9);
}

#[test]
fn bending_and_contact_stress_by_the_typed_factors() {
    let t = TempDir::new("gear-stress");
    let (c, j) = run(&t, &full());
    assert_eq!(c, 0, "{j}");
    near(num(&j["load"]["tangential_force_n"]), 5000., 1e-12);
    near(num(&j["load"]["z_h"]), 2.494_573_171_394_594_5, 1e-12);
    near(num(&j["load"]["z_e_sqrt_mpa"]), 189.811_700_437_566_51, 1e-12);
    near(num(&j["stress_mpa"]["bending_pinion"]), 305.351_307_189_547_5, 1e-12);
    near(num(&j["stress_mpa"]["bending_gear"]), 253.218_157_181_571_85, 1e-12);
    near(num(&j["stress_mpa"]["contact"]), 1245.698_518_333_478, 1e-9);
    // Allowables 320, 280, 1300 and 1250 MPa: the margins are the allowable less the stress.
    near(num(&check_of(&j, "bending stress of the pinion")["margin"]), 320. - 305.351_307_189_547_5, 1e-9);
    near(num(&check_of(&j, "bending stress of the gear")["margin"]), 280. - 253.218_157_181_571_85, 1e-9);
    near(num(&check_of(&j, "contact stress of the pinion")["margin"]), 1300. - 1245.698_518_333_478, 1e-9);
    near(num(&check_of(&j, "contact stress of the gear")["margin"]), 1250. - 1245.698_518_333_478, 1e-8);
    let (_, text, _) = cmd_run(&t, "gear", "g.gear", &full(), &[]);
    assert!(text.contains("20 and 60 teeth, module 3 mm, ratio 3") && text.contains("[PASS] contact ratio") && text.contains("Tangential force 5000 N; Z_H 2.495"), "{text}");
    // Lower allowables: the pinion in bending and the gear in contact fail.
    let low = full().replace("pinion allowable bending stress = 320 MPa", "pinion allowable bending stress = 300 MPa").replace("gear allowable contact stress = 1250 MPa", "gear allowable contact stress = 1200 MPa");
    let (c, j) = run(&t, &low);
    assert_eq!(c, 3, "{j}");
    assert_eq!(check_of(&j, "bending stress of the pinion")["result"], "FAIL");
    near(num(&check_of(&j, "bending stress of the pinion")["margin"]), 300. - 305.351_307_189_547_5, 1e-9);
    assert_eq!(check_of(&j, "bending stress of the gear")["result"], "PASS");
    assert_eq!(check_of(&j, "contact stress of the gear")["result"], "FAIL");
    assert_eq!(check_of(&j, "contact stress of the pinion")["result"], "PASS");
    // Exactly the stress as the allowable passes; a hair under it fails.
    let own = num(&j["stress_mpa"]["bending_pinion"]);
    let (c, j) = run(&t, &full().replace("pinion allowable bending stress = 320 MPa", &format!("pinion allowable bending stress = {own:?} MPa")));
    assert_eq!(c, 0, "{j}");
    let (c, j) = run(&t, &full().replace("pinion allowable bending stress = 320 MPa", &format!("pinion allowable bending stress = {:?} MPa", own * 0.999_999)));
    assert_eq!(c, 3, "{j}");
    // Another load unit, and a power with a speed: 5 kW at 1450 rpm is 32.93 N m.
    let (_, a) = run(&t, &full().replace("torque = 150 N*m", "torque = 150000 N*mm"));
    near(num(&a["stress_mpa"]["contact"]), 1245.698_518_333_478, 1e-9);
    let (c, j) = run(&t, &full().replace("torque = 150 N*m", "power = 5 kW\nspeed = 1450 rpm"));
    assert_eq!(c, 0, "{j}");
    let torque = 5000. / (2. * std::f64::consts::PI * 1450. / 60.);
    near(num(&j["load"]["tangential_force_n"]), 2. * torque / 0.06, 1e-12);
    near(num(&j["stress_mpa"]["bending_pinion"]), 305.351_307_189_547_5 * (2. * torque / 0.06) / 5000., 1e-12);
}

#[test]
fn a_factor_or_an_allowable_that_is_not_typed_makes_its_check_not_checked_and_is_named() {
    let t = TempDir::new("gear-missing");
    let without = |line: &str| full().replace(line, "");
    // No size factor: bending and contact both need it.
    let (c, j) = run(&t, &without("size factor = 1.0\n"));
    assert_eq!(c, 5, "{j}");
    for name in ["bending stress of the pinion", "bending stress of the gear", "contact stress of the pinion", "contact stress of the gear"] {
        assert_eq!(check_of(&j, name)["result"], "Not checked", "{name}");
        assert!(check_of(&j, name)["detail"].as_str().unwrap().contains("size factor"), "{j}");
    }
    // No rim thickness factor: only bending.
    let (c, j) = run(&t, &without("rim thickness factor = 1.0\n"));
    assert_eq!(c, 5, "{j}");
    assert_eq!(check_of(&j, "bending stress of the pinion")["result"], "Not checked");
    assert!(check_of(&j, "bending stress of the gear")["detail"].as_str().unwrap().contains("rim thickness factor"));
    assert_eq!(check_of(&j, "contact stress of the pinion")["result"], "PASS");
    // J of 34 for 0.34 made the stress a hundred times too low.
    refused(&t, "gear", &without("pinion geometry factor = 0.34\n").replace("end of the gear", "pinion geometry factor = 34\nend of the gear"), &[], &["geometry factor"]);
    // No geometry factor of the gear: only the gear's bending.
    let (_, j) = run(&t, &without("gear geometry factor = 0.41\n"));
    assert_eq!(check_of(&j, "bending stress of the pinion")["result"], "PASS");
    assert_eq!(check_of(&j, "bending stress of the gear")["result"], "Not checked");
    assert!(check_of(&j, "bending stress of the gear")["detail"].as_str().unwrap().contains("gear geometry factor"));
    // No Poisson ratio: contact only. No allowable: that check only. A stress that fails is a FAIL whatever else is missing.
    let (_, j) = run(&t, &without("gear poisson ratio = 0.30\n"));
    assert!(check_of(&j, "contact stress of the pinion")["detail"].as_str().unwrap().contains("gear poisson ratio"));
    assert_eq!(check_of(&j, "bending stress of the pinion")["result"], "PASS");
    let (_, j) = run(&t, &without("gear allowable contact stress = 1250 MPa\n"));
    assert_eq!(check_of(&j, "contact stress of the gear")["result"], "Not checked");
    assert_eq!(check_of(&j, "contact stress of the pinion")["result"], "PASS");
    let (c, j) = run(&t, &without("gear allowable contact stress = 1250 MPa\n").replace("pinion allowable bending stress = 320 MPa", "pinion allowable bending stress = 200 MPa"));
    assert_eq!(c, 3, "{j}");
    // No load: every stress is Not checked, the geometry is judged.
    let (c, j) = run(&t, &without("torque = 150 N*m\n"));
    assert_eq!(c, 5, "{j}");
    assert!(check_of(&j, "contact stress of the pinion")["detail"].as_str().unwrap().contains("torque"));
    assert_eq!(check_of(&j, "contact ratio")["result"], "PASS");
}

/// 50 kW at 1500 rpm are 318 N·m, and this pair fails. 1500 rpm are ω = 157.08 1/s, and as turns that was 51 N·m and a pass.
#[test]
fn a_speed_in_one_over_seconds_is_refused() {
    let t = TempDir::new("gear-speed");
    let at = |speed: &str| full().replace("torque = 150 N*m", &format!("power = 50 kW\nspeed = {speed}"));
    assert_eq!(run(&t, &at("1500 rpm")).0, 3);
    for speed in ["157.08 1/s", "157.08 /s", "157.08 s^-1"] {
        refused(&t, "gear", &at(speed), &[], &["turns or radians"]);
    }
}

#[test]
fn a_helical_pair_has_an_overlap_ratio_and_a_base_helix_angle() {
    let t = TempDir::new("gear-helical");
    let text = gear(20, 60, "15 deg", "1.0", &format!("torque = 150 N*m\n{FACTORS}{MATERIAL}{ALLOW}"));
    let (c, j) = run(&t, &text);
    assert_eq!(c, 0, "{j}");
    let g = &j["geometry"];
    near(num(&g["pitch_diameter_pinion_mm"]), 62.116_570_824_604_985, 1e-12);
    near(num(&g["pitch_diameter_gear_mm"]), 186.349_712_473_814_95, 1e-12);
    near(num(&g["centre_distance_mm"]), 124.233_141_649_209_97, 1e-12);
    near(num(&g["transverse_pressure_angle_deg"]), 20.646_896_487_046_47, 1e-12);
    near(num(&g["transverse_contact_ratio"]), 1.592_387_565_060_022_3, 1e-12);
    near(num(&g["overlap_ratio"]), 0.823_846_607_887_807_6, 1e-12);
    near(num(&g["total_contact_ratio"]), 1.592_387_565_060_022_3 + 0.823_846_607_887_807_6, 1e-12);
    near(num(&g["least_teeth_without_undercut"]), 15.537_824_300_606_804, 1e-12);
    near(num(&j["load"]["tangential_force_n"]), 4829.629_131_445_341, 1e-12);
    near(num(&j["load"]["z_h"]), 2.424_734_598_969_828_3, 1e-12);
    near(num(&j["stress_mpa"]["bending_pinion"]), 284.896_648_147_235_96, 1e-9);
    near(num(&j["stress_mpa"]["bending_gear"]), 236.255_757_000_146_99, 1e-9);
    near(num(&j["stress_mpa"]["contact"]), 1169.565_875_160_889_4, 1e-9);
    assert!(g["base_helix_angle_deg"].as_f64().unwrap() > 14.0 && g["base_helix_angle_deg"].as_f64().unwrap() < 14.2);
    // 16 teeth do not undercut at 15 degrees (the least is 15.54) and do at 0.
    let (_, j) = run(&t, &gear(16, 60, "15 deg", "1.0", ""));
    assert_eq!(check_of(&j, "undercut of the pinion")["result"], "PASS");
    let (_, j) = run(&t, &gear(15, 60, "15 deg", "1.0", ""));
    assert_eq!(check_of(&j, "undercut of the pinion")["result"], "FAIL");
}

#[test]
fn a_small_pinion_fails_by_undercut_and_by_interference() {
    let t = TempDir::new("gear-undercut");
    let (c, j) = run(&t, &gear(12, 30, "0 deg", "1.0", ""));
    assert_eq!(c, 3, "{j}");
    assert_eq!(check_of(&j, "undercut of the pinion")["result"], "FAIL");
    near(num(&check_of(&j, "undercut of the pinion")["margin"]), 12. - 17.097_264_340_826_06, 1e-9);
    assert_eq!(check_of(&j, "undercut of the gear")["result"], "PASS");
    assert_eq!(check_of(&j, "interference of the pinion")["result"], "FAIL");
    near(num(&check_of(&j, "interference of the pinion")["margin"]), 21.547_269_029_517_13 - 22.712_991_906_440_575, 1e-9);
    assert_eq!(check_of(&j, "contact ratio")["result"], "PASS");
    // 17 teeth against 17: the least is 17.0973, so 17 fails by 0.0973 teeth, and 18 passes by 0.9027.
    let (c, j) = run(&t, &gear(17, 17, "0 deg", "1.0", ""));
    assert_eq!(c, 3, "{j}");
    near(num(&check_of(&j, "undercut of the pinion")["margin"]), 17. - 17.097_264_340_826_06, 1e-9);
    assert_eq!(check_of(&j, "undercut of the gear")["result"], "FAIL");
    assert_eq!(check_of(&j, "interference of the pinion")["result"], "PASS");
    let (c, j) = run(&t, &gear(18, 18, "0 deg", "1.0", ""));
    assert_eq!(c, 5, "{j}");
    near(num(&check_of(&j, "undercut of the pinion")["margin"]), 18. - 17.097_264_340_826_06, 1e-9);
    assert_eq!(check_of(&j, "undercut of the pinion")["result"], "PASS");
}

#[test]
fn a_contact_ratio_below_one_always_fails() {
    let t = TempDir::new("gear-contact");
    // A tooth with a tip of 0.55 modules: the contact ratio is 0.977992.
    let (c, j) = run(&t, &gear(20, 60, "0 deg", "0.55", ""));
    assert_eq!(c, 3, "{j}");
    assert_eq!(check_of(&j, "contact ratio")["result"], "FAIL");
    near(num(&check_of(&j, "contact ratio")["margin"]), 0.977_992_244_075_948 - 1., 1e-9);
    assert!(check_of(&j, "contact ratio")["detail"].as_str().unwrap().contains("always fails"), "{j}");
    // The minimum that is typed: 1.8 fails the ratio 1.6708, 1.2 passes, and the program's own number passes and a hair above it fails.
    let (c, j) = run(&t, &spur("minimum contact ratio = 1.8\n"));
    assert_eq!(c, 3, "{j}");
    near(num(&check_of(&j, "contact ratio")["margin"]), 1.670_776_432_527_399 - 1.8, 1e-9);
    let (_, j) = run(&t, &spur("minimum contact ratio = 1.2\n"));
    assert_eq!(check_of(&j, "contact ratio")["result"], "PASS");
    let (_, j) = run(&t, &spur("minimum contact ratio = 1.670776432527399\n"));
    assert_eq!(check_of(&j, "contact ratio")["result"], "PASS");
    let (_, j) = run(&t, &spur("minimum contact ratio = 1.6707765\n"));
    assert_eq!(check_of(&j, "contact ratio")["result"], "FAIL");
    // A helical pair with a transverse ratio under 1 is judged on the total, and told.
    let (_, j) = run(&t, &gear(20, 60, "20 deg", "0.55", ""));
    assert!(j["geometry"]["transverse_contact_ratio"].as_f64().unwrap() < 1.0);
    assert_eq!(check_of(&j, "contact ratio")["result"], "PASS");
    assert!(j["notes"].as_array().unwrap().iter().any(|n| n.as_str().unwrap().contains("transverse contact ratio is under 1")), "{j}");
}

#[test]
fn bad_input_is_refused_with_the_line() {
    let t = TempDir::new("gear-bad");
    let go = |text: &str, words: &[&str]| refused(&t, "gear", text, &[], words);
    go("", &["empty"]);
    go("Statics gear 1\nmodule = 3 mm\n", &["cut"]);
    go("Statics gear 2\nend of the gear\n", &["not a gear"]);
    let base = spur("");
    go(&base.replace("module = 3 mm\n", ""), &["module", "missing"]);
    go(&base.replace("module = 3 mm", "module = 3"), &["line 3", "no unit"]);
    go(&base.replace("module = 3 mm", "module = 0 mm"), &["line 3", "more than 0"]);
    go(&base.replace("module = 3 mm", "module = -3 mm"), &["line 3", "more than 0"]);
    go(&base.replace("module = 3 mm", "module = 3 kg"), &["line 3", "module"]);
    go(&base.replace("module = 3 mm", "module = 3,5 mm"), &["line 3", "comma"]);
    go(&base.replace("pressure angle = 20 deg", "pressure angle = 20"), &["line 4", "deg"]);
    go(&base.replace("pressure angle = 20 deg", "pressure angle = 0 deg"), &["line 4", "above 0"]);
    go(&base.replace("pressure angle = 20 deg", "pressure angle = 60 deg"), &["line 4", "below 45"]);
    go(&base.replace("pressure angle = 20 deg", "pressure angle = abc deg"), &["line 4", "not a number"]);
    go(&base.replace("pressure angle = 20 deg", "pressure angle = NaN deg"), &["line 4", "not a number"]);
    go(&base.replace("helix angle = 0 deg", "helix angle = 45 deg"), &["line 5", "45 deg"]);
    go(&base.replace("helix angle = 0 deg", "helix angle = -5 deg"), &["line 5", "45 deg"]);
    go(&base.replace("helix angle = 0 deg\n", ""), &["helix angle", "missing"]);
    go(&base.replace("addendum coefficient = 1.0", "addendum coefficient = 0"), &["line 6", "above 0"]);
    go(&base.replace("addendum coefficient = 1.0", "addendum coefficient = 3"), &["line 6", "at most 2"]);
    go(&base.replace("addendum coefficient = 1.0\n", ""), &["addendum coefficient", "missing"]);
    go(&base.replace("pinion teeth = 20", "pinion teeth = 20.5"), &["line 7", "whole number"]);
    go(&base.replace("pinion teeth = 20", "pinion teeth = 2"), &["line 7", "whole number"]);
    go(&base.replace("pinion teeth = 20", "pinion teeth = many"), &["line 7", "pinion teeth"]);
    go(&base.replace("gear teeth = 60", "gear teeth = 5000"), &["line 8", "whole number"]);
    go(&base.replace("face width = 30 mm", "face width = 30"), &["line 9", "no unit"]);
    go(&base.replace("face width = 30 mm", "face width = 0 mm"), &["line 9", "more than 0"]);
    go(&spur("torque = 150 N*m\npower = 5 kW\n"), &["Use one way"]);
    go(&spur("power = 5 kW\n"), &["no speed"]);
    go(&spur("speed = 1450 rpm\n"), &["no power or torque"]);
    go(&spur("torque = -150 N*m\n"), &["more than 0"]);
    go(&spur("torque = 150 N\n"), &["torque"]);
    go(&spur("torque = 150 N*m\ntorque = 160 N*m\n"), &["twice"]);
    go(&spur("application factor = 0\n"), &["more than 0"]);
    go(&spur("application factor = abc\n"), &["application factor"]);
    go(&spur("application factor = 1,25\n"), &["comma"]);
    go(&spur("dynamic factor = NaN\n"), &["dynamic factor"]);
    go(&spur("pinion poisson ratio = 0.6\n"), &["Poisson"]);
    go(&spur("pinion poisson ratio = 0\n"), &["Poisson"]);
    go(&spur("pinion modulus = 206 kg\n"), &["pinion modulus"]);
    go(&spur("pinion allowable bending stress = 300\n"), &["no unit"]);
    go(&spur("minimum contact ratio = 0.9\n"), &["1 or more"]);
    go(&spur("colour = red\n"), &["colour", "not known"]);
}
