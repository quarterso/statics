//! Rows 157, 158 and 159 through `statics shear`. Every number was worked apart from the app, by hand and with a python3 script.
//! Channel (row 157): web 200 mm, flanges 100 mm, all 2 mm, Sy 10 kN. e = 3 b² / (h + 6 b) = 37.5 mm behind the web, Ixx = 5 333 333 mm4,
//! flow at the corner 37.5 N/mm, at mid web 56.25 N/mm (28.125 MPa). Through the web: T = 375 N·m, J = 1066.7 mm4, 703.125 MPa more.
//! Two cells (row 158): 200 x 100 and 300 x 100 mm, 1 mm, the web between them 2 mm, T = 1 kN·m: q1 = 9.6491, q2 = 10.2339 N/mm,
//! the web carries 0.5848 N/mm; twist 0.2544 deg/m at G = 27 GPa.
//! Idealised box (row 159): 400 x 200 x 2 mm under Mx: each corner boom t h/6 + t w/2 = 466.667 mm2, Ixx = 18 666 667 mm4,
//! corner stress at 10 kN·m 53.571 MPa, web flow at Sy 20 kN = Sy / (2 h) = 50 N/mm, none in the flanges.

mod common;
use common::{close, js, st, TempDir};

const CHANNEL: &str = "Statics shear 1\ndirect stress = walls and booms\nnode = A: 100 mm, 200 mm\nnode = B: 0 mm, 200 mm\nnode = C: 0 mm, 0 mm\nnode = D: 100 mm, 0 mm\nwall = A B: 2 mm\nwall = B C: 2 mm\nwall = C D: 2 mm\nshear x = 0 N\nshear y = 10 kN\ntorque = 0 N·m\nat = AT\nallowable shear stress = 150 MPa\nsafety factor = 1.5\nend of the shear\n";

#[test]
fn a_channel_has_its_shear_centre_and_flows_and_twists_when_loaded_off_it() {
    let t = TempDir::new("shear-channel");
    let f = t.write("c.shear", &CHANNEL.replace("AT", "-37.5 mm, 100 mm"));
    let (code, j) = js(&t, &["shear", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{j}");
    close(j["shear_centre_mm"][0].as_f64().unwrap(), -37.5);
    close(j["shear_centre_mm"][1].as_f64().unwrap(), 100.);
    close(j["walls"][0]["flow_end_n_per_mm"].as_f64().unwrap().abs(), 37.5);
    close(j["walls"][1]["max_shear_stress_mpa"].as_f64().unwrap(), 28.125);
    let f = t.write("w.shear", &CHANNEL.replace("AT", "0 mm, 100 mm"));
    let (code, j) = js(&t, &["shear", f.to_str().unwrap()]);
    assert_eq!(code, 3, "{j}");
    close(j["torque_about_shear_centre_nm"].as_f64().unwrap(), 375.);
    close(j["walls"][1]["max_shear_stress_mpa"].as_f64().unwrap(), 28.125 + 703.125);
}

#[test]
fn a_two_cell_box_shares_a_torque_as_worked_by_hand() {
    let t = TempDir::new("shear-cells");
    let text = "Statics shear 1\ndirect stress = walls and booms\nnode = A: 0 mm, 0 mm\nnode = B: 200 mm, 0 mm\nnode = C: 500 mm, 0 mm\nnode = D: 500 mm, 100 mm\nnode = E: 200 mm, 100 mm\nnode = F: 0 mm, 100 mm\nwall = A B: 1 mm\nwall = B C: 1 mm\nwall = C D: 1 mm\nwall = D E: 1 mm\nwall = E F: 1 mm\nwall = F A: 1 mm\nwall = B E: 2 mm\ncell = A B E F\ncell = B C D E\nshear x = 0 N\nshear y = 0 N\ntorque = 1 kN·m\nshear modulus = 27 GPa\nend of the shear\n";
    let f = t.write("t.shear", text);
    let (code, j) = js(&t, &["shear", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{j}");
    let flow = |k: usize| j["walls"][k]["flow_start_n_per_mm"].as_f64().unwrap();
    close(flow(0), 9.649122807017543);
    close(flow(1), 10.233918128654972);
    close(flow(6).abs(), 0.5847953216374293);
    close(j["twist_deg_per_m"].as_f64().unwrap(), 0.2543997141040042);
    // A cell left out is refused, not worked as open.
    let f = t.write("o.shear", &text.replace("cell = B C D E\n", ""));
    let (code, _, err) = st(&t, &["shear", f.to_str().unwrap()]);
    assert_eq!(code, 2);
    assert!(err.contains("2 cell(s)"), "{err}");
}

#[test]
fn an_idealised_box_lumps_its_skin_into_booms() {
    let t = TempDir::new("shear-ideal");
    let text = "Statics shear 1\ndirect stress = idealised\nnode = A: 0 mm, 0 mm\nnode = B: 400 mm, 0 mm\nnode = C: 400 mm, 200 mm\nnode = D: 0 mm, 200 mm\nwall = A B: 2 mm\nwall = B C: 2 mm\nwall = C D: 2 mm\nwall = D A: 2 mm\ncell = A B C D\nshear x = 0 N\nshear y = 20 kN\ntorque = 0 N·m\nat = 200 mm, 100 mm\nmoment mx = 10 kN·m\nmoment my = 0 N·m\nallowable direct stress = 50 MPa\nsafety factor = 1.0\nend of the shear\n";
    let f = t.write("b.shear", text);
    let (code, j) = js(&t, &["shear", f.to_str().unwrap()]);
    assert_eq!(code, 3, "53.6 MPa is over 50: {j}");
    close(j["nodes"][0]["boom_area_mm2"].as_f64().unwrap(), 466.6666666666667);
    close(j["inertia_mm4"]["ixx"].as_f64().unwrap(), 18666666.666666668);
    close(j["nodes"][2]["direct_stress_mpa"].as_f64().unwrap(), 53.57142857142857);
    close(j["walls"][1]["flow_start_n_per_mm"].as_f64().unwrap().abs(), 50.);
    assert!(j["walls"][0]["flow_start_n_per_mm"].as_f64().unwrap().abs() < 1e-6);
    // Without a moment there is nothing to idealise by.
    let f = t.write("n.shear", &text.replace("moment mx = 10 kN·m\n", ""));
    assert_eq!(st(&t, &["shear", f.to_str().unwrap()]).0, 2);
}

#[test]
fn a_load_that_is_not_typed_is_never_taken_as_none() {
    let t = TempDir::new("shear-missing");
    let text = CHANNEL.replace("AT", "-37.5 mm, 100 mm");
    for gone in [vec!["shear y = 10 kN\n", "at = -37.5 mm, 100 mm\n"], vec!["shear x = 0 N\n"], vec!["torque = 0 N·m\n"]] {
        let f = t.write("m.shear", &gone.iter().fold(text.clone(), |s, g| s.replace(g, "")));
        let (code, out, err) = st(&t, &["shear", f.to_str().unwrap()]);
        assert_eq!(code, 2, "{out}{err}");
        assert!(err.contains("is missing"), "{err}");
    }
    let f = t.write("z.shear", &text.replace("shear y = 10 kN", "shear y = 0 N"));
    assert_eq!(js(&t, &["shear", f.to_str().unwrap()]).0, 5);
}

#[test]
fn booms_lumped_for_one_bending_do_not_judge_the_shear_of_another() {
    // Box 400 x 200 x 2 with Mx only: booms for Mx give Iyy = 4 x 466.667 x 200² = 74 666 667 mm4, but booms for My would be
    // t w/6 + t h/2 = 333.333 mm2 and Iyy = 53 333 333 mm4. So nothing in x is given, and a shear in x is Not checked.
    let t = TempDir::new("shear-other-way");
    let text = include_str!("../samples/box.shear").replace("allowable direct stress = 50 MPa", "allowable shear stress = 100 MPa");
    let f = t.write("y.shear", &text);
    let (code, j) = js(&t, &["shear", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{j}");
    assert!(j["inertia_mm4"]["iyy"].is_null() && j["shear_centre_mm"][1].is_null(), "{j}");
    let f = t.write("x.shear", &text.replace("shear x = 0 N", "shear x = 10 kN"));
    let (code, j) = js(&t, &["shear", f.to_str().unwrap()]);
    assert_eq!(code, 5, "{j}");
    assert_eq!(j["checks"][0]["result"], "Not checked");
}
