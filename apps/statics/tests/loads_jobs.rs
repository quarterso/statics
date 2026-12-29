//! Rows 199, 213, 214, 216, 220, 221 and 223 through `statics wing`, `blade`, `lcf`, `thermstress` and `joint`. All inputs are made up;
//! every number was worked apart from the app with python3 (midpoint sums, bisection and a Gauss solve of its own).

mod common;
use common::{close, js, st, TempDir};

#[test]
fn an_elliptic_wing_with_no_weight_has_the_closed_form_root_loads() {
    // L = 1200 x 9.80665 x 3.8 / 2 = 22359.162 N, M = L 4 s / (3 pi) = 47447.615 N·m at s = 5 m.
    let t = TempDir::new("wing-ell");
    let f = t.write("e.wing", "Statics wing 1\naircraft mass = 1200 kg\nload factor = 3.8\nlift = elliptic\nstation = 0 m: chord 1 m, mass 0 kg/m\nstation = 5 m: chord 1 m, mass 0 kg/m\nend of the wing\n");
    let (code, j) = js(&t, &["wing", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{j}");
    close(j["stations"][0]["shear_n"].as_f64().unwrap(), 22359.161999999997);
    close(j["stations"][0]["bending_nm"].as_f64().unwrap(), 47447.61540923291);
}

#[test]
fn a_tapered_wing_with_fuel_has_shear_bending_and_torque_and_holds_them() {
    let t = TempDir::new("wing-taper");
    let st_ = |y: &str, c: &str, m: &str| format!("station = {y} m: chord {c} m, mass {m} kg/m, ac 0.4 m, axis 0.6 m, cg 0.7 m, cm0 -0.05\n");
    let text = format!("Statics wing 1\naircraft mass = 1200 kg\nload factor = 3.8\nlift = schrenk\ndynamic pressure = 3000 Pa\n{}{}{}point mass = tank: mass 40 kg, at 2 m, x 0.9 m\nsafety factor = 1.5\nallowable bending = at 0 m: 60 kN·m\nend of the wing\n", st_("0", "1.6", "14"), st_("2.5", "1.2", "10.5"), st_("5", "0.8", "7"));
    let f = t.write("t.wing", &text);
    let (code, j) = js(&t, &["wing", f.to_str().unwrap()]);
    // 41238 x 1.5 = 61858 N·m, over 60000.
    assert_eq!(code, 3, "{j}");
    let near = |a: &serde_json::Value, b: f64| assert!((a.as_f64().unwrap() - b).abs() < 1e-4 * b.abs(), "{a} {b}");
    near(&j["stations"][0]["shear_n"], 18912.1245);
    near(&j["stations"][0]["bending_nm"], 41238.485);
    near(&j["stations"][0]["torque_nm"], 3994.658);
    near(&j["stations"][1]["shear_n"], 8214.222);
    near(&j["stations"][1]["bending_nm"], 8964.440);
    near(&j["stations"][1]["torque_nm"], 1507.398);
}

#[test]
fn a_tapered_blade_with_a_tip_mass_pulls_hardest_at_the_root() {
    let t = TempDir::new("blade");
    let text = "Statics blade 1\ndensity = 4430 kg/m3\nspeed = 12000 rpm\nstation = 100 mm: 200 mm2\nstation = 300 mm: 80 mm2\ntip mass = 20 g at 300 mm\nallowable stress = 300 MPa\nsafety factor = 1.5\nend of the blade\n";
    let f = t.write("b.blade", text);
    let (code, j) = js(&t, &["blade", f.to_str().unwrap()]);
    // 229.259 MPa x 1.5 = 343.9 MPa, over 300.
    assert_eq!(code, 3, "{j}");
    close(j["root_load_n"].as_f64().unwrap(), 45851.81334240491);
    close(j["max_stress_mpa"].as_f64().unwrap(), 229.25906671202455);
    close(j["stations"][1]["stress_mpa"].as_f64().unwrap(), 118.43525281307221);
    let f = t.write("n.blade", &text.replace("allowable stress = 300 MPa\n", ""));
    assert_eq!(js(&t, &["blade", f.to_str().unwrap()]).0, 5);
}

#[test]
fn a_start_and_stop_cycle_has_its_low_cycle_life_by_morrow_and_by_swt() {
    let t = TempDir::new("lcf");
    let text = "Statics lcf 1\nmodulus = 200 GPa\ncyclic strength coefficient = 1200 MPa\ncyclic hardening exponent = 0.12\nfatigue strength coefficient = 1400 MPa\nfatigue strength exponent = -0.09\nfatigue ductility coefficient = 0.5\nfatigue ductility exponent = -0.6\nmean stress = morrow\ncycle = start: 0 MPa to 900 MPa, 1\nstarts = 5000\nscatter factor = 3\nend of the lcf\n";
    let f = t.write("m.lcf", text);
    let (code, j) = js(&t, &["lcf", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{j}");
    close(j["cycles"][0]["max_mpa"].as_f64().unwrap(), 610.4809117091986);
    close(j["cycles"][0]["min_mpa"].as_f64().unwrap(), -251.1456617943869);
    close(j["life_starts"].as_f64().unwrap(), 103683.06781335152);
    let f = t.write("s.lcf", &text.replace("morrow", "swt"));
    close(js(&t, &["lcf", f.to_str().unwrap()]).1["life_starts"].as_f64().unwrap(), 56564.743940401495);
    let f = t.write("x.lcf", &text.replace("starts = 5000", "starts = 50000"));
    assert_eq!(js(&t, &["lcf", f.to_str().unwrap()]).0, 3);
    let f = t.write("n.lcf", &text.replace("mean stress = morrow\n", ""));
    assert_eq!(st(&t, &["lcf", f.to_str().unwrap()]).0, 2);
}

#[test]
fn a_hot_skin_on_a_cooler_frame_and_the_margin_with_the_load() {
    // strain (E A a dT)/(E A): skin -66.977 thermal, 31.395 mechanical; frame 133.953 and 87.209 MPa.
    let t = TempDir::new("thermstress");
    let text = "Statics thermstress 1\nload = 30 kN\nsafety factor = 1.5\nmember = skin: e 72 GPa, area 400 mm2, expansion 23e-6 1/K, temperature change 80 K, tension 300 MPa, compression 250 MPa\nmember = frame: e 200 GPa, area 200 mm2, expansion 12e-6 1/K, temperature change 20 K, tension 500 MPa, compression 500 MPa\nend of the thermstress\n";
    let f = t.write("a.thermstress", text);
    let (code, j) = js(&t, &["thermstress", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{j}");
    close(j["places"][0]["thermal_mpa"].as_f64().unwrap(), -66.97674418604652);
    close(j["places"][0]["mechanical_mpa"].as_f64().unwrap(), 31.3953488372093);
    close(j["checks"][0]["margin"].as_f64().unwrap(), 1.4884259259259256);
    close(j["checks"][1]["margin"].as_f64().unwrap(), 0.5071854188573428);
    // A point whose load is relieved by the temperature is still held against the load alone; a sign with no allowable is not checked.
    let f = t.write("p.thermstress", "Statics thermstress 1\nsafety factor = 1.5\npoint = root: mechanical 300 MPa, thermal -100 MPa, tension 400 MPa, compression 350 MPa\nend of the thermstress\n");
    let (code, j) = js(&t, &["thermstress", f.to_str().unwrap()]);
    assert_eq!(code, 3, "{j}");
    close(j["checks"][0]["margin"].as_f64().unwrap(), 400. / 450. - 1.);
    let f = t.write("q.thermstress", "Statics thermstress 1\nsafety factor = 1.5\npoint = root: mechanical 100 MPa, thermal -100 MPa, tension 400 MPa\nend of the thermstress\n");
    assert_eq!(js(&t, &["thermstress", f.to_str().unwrap()]).0, 5);
}

#[test]
fn three_fasteners_share_by_stiffness_and_each_hole_is_held() {
    let t = TempDir::new("joint");
    let text = "Statics joint 1\nload = 30 kN\nfasteners = 3\npitch = 25 mm\ndiameter = 5 mm\nflexibility = 0.02 mm/kN\nplate 1 = alu: e 72 GPa, width 40 mm, thickness 3 mm, bearing 1200 MPa, tension 500 MPa\nplate 2 = steel: e 200 GPa, width 40 mm, thickness 2 mm, bearing 1800 MPa, tension 700 MPa\nfastener shear = 20 kN\nbypass point 1 = 0 MPa, 500 MPa\nbypass point 1 = 1200 MPa, 0 MPa\nsafety factor = 1.0\nend of the joint\n";
    let f = t.write("j.joint", text);
    let (code, j) = js(&t, &["joint", f.to_str().unwrap()]);
    // Plate 2 has no bypass line: not checked, never passed.
    assert_eq!(code, 5, "{j}");
    // Worked apart from the app by python3: the loads that make the strain energy of plates and fasteners least, with sum F = 30 kN.
    for (k, v) in [11162.038316870898, 9308.673011312627, 9529.288671816475].into_iter().enumerate() {
        close(j["fastener_loads_n"][k].as_f64().unwrap(), v);
    }
    close(j["holes"][0]["net_mpa"].as_f64().unwrap(), 285.7142857142857);
    close(j["holes"][0]["bearing_mpa"].as_f64().unwrap(), 744.1358877913932);
    close(j["holes"][0]["bypass_mpa"].as_f64().unwrap(), 156.98301402607586);
    let check = |n: &str| j["checks"].as_array().unwrap().iter().find(|c| c["check"] == n).unwrap().clone();
    close(check("plate 1 bearing-bypass")["margin"].as_f64().unwrap(), 0.07057295284095222);
    close(check("plate 2 net section")["margin"].as_f64().unwrap(), 700. / 428.57142857142856 - 1.);
    assert_eq!(check("plate 2 bearing-bypass")["result"], "Not checked");
    // The most loaded fastener takes 11 162 N, over 11 kN.
    let f = t.write("s.joint", &text.replace("fastener shear = 20 kN", "fastener shear = 11 kN"));
    let (code, j) = js(&t, &["joint", f.to_str().unwrap()]);
    assert_eq!(code, 3, "{j}");
    // Equal plates: the ends carry most, the same at both ends, and none is below 0.
    for (n, want) in [(5, vec![7444.621311266914, 5258.4584962399895, 4593.8403849861925, 5258.458496239982, 7444.62131126692]), (8, vec![6426.388736773111, 3945.5984407004994, 2606.4743601083896, 2021.5384624179974, 2021.538462417998, 2606.4743601083874, 3945.5984407005094, 6426.388736773107])] {
        let eq = text.replace("fasteners = 3", &format!("fasteners = {n}")).replace("steel: e 200 GPa, width 40 mm, thickness 2 mm", "alu: e 72 GPa, width 40 mm, thickness 3 mm");
        let f = t.write("e.joint", &eq);
        let (_, j) = js(&t, &["joint", f.to_str().unwrap()]);
        for (k, v) in want.iter().enumerate() {
            close(j["fastener_loads_n"][k].as_f64().unwrap(), *v);
        }
    }
    let f = t.write("o.joint", &text.replace("flexibility = 0.02 mm/kN\n", ""));
    assert_eq!(st(&t, &["joint", f.to_str().unwrap()]).0, 2);
}

#[test]
fn a_case_with_no_allowable_does_not_hide_a_case_that_fails() {
    // 300 MPa x 1.5 against 200 MPa: MS -0.5556. Thermal alone is compression with no allowable.
    let t = TempDir::new("thermstress-missing");
    let f = t.write("p.thermstress", "Statics thermstress 1\nsafety factor = 1.5\npoint = root: mechanical 300 MPa, thermal -100 MPa, tension 200 MPa\nend of the thermstress\n");
    let (code, j) = js(&t, &["thermstress", f.to_str().unwrap()]);
    assert_eq!(code, 3, "{j}");
    close(j["checks"][0]["margin"].as_f64().unwrap(), 200. / 450. - 1.);
}

fn swept(extra: &str, tip_mass: &str, cm0: &str) -> String {
    let s = |y: &str, m: &str, x: &str| format!("station = {y} m: chord 1 m, mass {m} kg/m, ac {x} m, axis {x} m, cg {x} m{cm0}\n");
    format!("Statics wing 1\naircraft mass = 1200 kg\nload factor = 3.8\nlift = chord\n{}{}{}{extra}end of the wing\n", s("0", "0", "0.6"), s("4.9", "0", "1.58"), s("5", tip_mass, "1.6"))
}

#[test]
fn a_mass_spread_at_the_tip_twists_the_root_as_a_point_mass_there_does() {
    // Lift alone, spread evenly, acts 0.5 m aft of the root axis: -22359.162 x 0.5 = -11179.581 N·m. 200 kg at x 1.6 m adds
    // 200 x 3.8 x 9.80665 x 1.0 = 7453.054 N·m. Spread from 0 to 4000 kg/m over the last 0.1 m it is 200 kg at y 4.96667 m,
    // x 1.59333 m, and adds 7403.367 N·m.
    let t = TempDir::new("wing-swept");
    let torque = |name: &str, text: &str| {
        let f = t.write(name, text);
        js(&t, &["wing", f.to_str().unwrap()]).1["stations"][0]["torque_nm"].as_f64().unwrap()
    };
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-3, "{a} {b}");
    near(torque("a.wing", &swept("", "0", "")), -11179.581);
    near(torque("p.wing", &swept("point mass = m: mass 200 kg, at 5 m, x 1.6 m\n", "0", "")), -11179.581 + 7453.054);
    near(torque("s.wing", &swept("", "4000", "")), -11179.581 + 7403.367);
}

#[test]
fn a_torque_allowable_needs_cm0_at_every_station_and_an_unswept_axis() {
    let t = TempDir::new("wing-cm0");
    let limit = "safety factor = 1.5\nallowable torque = at 0 m: 100 kN·m\n";
    let straight = |cm0: &str| swept(limit, "0", cm0).replace("1.58 m", "0.6 m").replace("1.6 m", "0.6 m");
    let code = |name: &str, text: &str| {
        let f = t.write(name, text);
        st(&t, &["wing", f.to_str().unwrap()]).0
    };
    assert_eq!(code("a.wing", &straight(", cm0 0")), 0);
    assert_eq!(code("b.wing", &straight("")), 5);
    assert_eq!(code("c.wing", &swept(limit, "0", ", cm0 0")), 5);
    assert_eq!(code("d.wing", &straight(", cm0 0").replacen(", cm0 0", "", 1)), 2);
}

/// QA 23 December: a cycle that SWT says nothing about hid a FAIL of the others. The start and stop alone leaves 56 565 starts,
/// and 50 000 x 3 = 150 000 are needed.
#[test]
fn a_cycle_that_is_not_checked_does_not_hide_a_life_that_is_too_short() {
    let t = TempDir::new("lcf-hidden");
    let text = "Statics lcf 1\nmodulus = 200 GPa\ncyclic strength coefficient = 1200 MPa\ncyclic hardening exponent = 0.12\nfatigue strength coefficient = 1400 MPa\nfatigue strength exponent = -0.09\nfatigue ductility coefficient = 0.5\nfatigue ductility exponent = -0.6\nmean stress = swt\ncycle = start: 0 MPa to 900 MPa, 1\ncycle = squeeze: -200 MPa to -100 MPa, 1\nstarts = 50000\nscatter factor = 3\nend of the lcf\n";
    let f = t.write("a.lcf", text);
    let (code, j) = js(&t, &["lcf", f.to_str().unwrap()]);
    assert_eq!(code, 3, "{j}");
    // With 5000 starts the checked cycle lives long enough, and the other one is still not checked.
    let f = t.write("b.lcf", &text.replace("starts = 50000", "starts = 5000"));
    assert_eq!(js(&t, &["lcf", f.to_str().unwrap()]).0, 5);
}
