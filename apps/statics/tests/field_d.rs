//! Rows 127, 130, 163, 177, 184, 186, 193, 208, 209, 212, 224, 232 and 236. Every expected number was worked apart from the app, by hand
//! or with a python3 script:
//! Cylinder R 500, L 1000, t 1 mm, E 70 GPa, nu 0.33: gamma = 0.321731, classical 85.62571 MPa, allowable 27.54841 MPa; 50 kN is
//! 15.91549 MPa, x 1.5 = Ra 0.866592. External: the Donnell smallest is 5924.47 Pa with 9 waves (Windenburg and Trilling's own formula
//! gives 5925.06 Pa); 5 kPa x 1.5 / (0.75 x 5924.47) = 1.687914.
//! Creep: C 20, 600 C, 150 MPa x 1.25: LMP 21711.263, 73357.51 h to rupture, 1000 h is 0.0136319.
//! Sandwich 1/20/1 mm, 100 mm wide, 200 N·m, 2 kN: d 21 mm, face 95.2381 MPa, core shear 0.952381 MPa, wrinkling 640.29 MPa.
//! Divergence: s 5 m, c 1.2 m, GJ 40 kN·m2, e 0.18 m, a 5.5: Vd 73.6578 m/s; a finite difference solve in python gives Vr 64.196 m/s.
//! Campbell 1F: order 2 crosses at 8734.2 rpm, order 4 at 3926.73 rpm; 4E in 8000 to 9500 rpm is 46.375 percent away, 1E 87.263.
//! Safe life: sqrt(180000 x 240000) = 207846.1, / 5 = 41569.2. MAC of (1, .98, .35) and (.9, .93, .30): 0.999042.

mod common;
use common::{check, check_of, cmd_json, cmd_run, js, near, num, st, TempDir};

fn margin(j: &serde_json::Value, name: &str) -> f64 {
    num(&check(j, name)["margin"])
}

#[test]
fn a_test_report_holds_every_sample_to_its_limits_and_leaves_nothing_out() {
    let t = TempDir::new("d-report");
    t.write("l.csv", "test,unit,min,max,samples\nleak,-,,0.5,2\nproof load,kN,12,,1\nend of the limits\n");
    t.write("r.csv", "test,sample,value,unit\nleak,P1,0.2,-\nleak,P2,0.6,-\nproof load,P1,12500,N\nend of the results\n");
    let who = ["--prototype", "pump A2", "--date", "2026-12-23", "--by", "A. Tester"];
    let mut a = vec!["testreport", "r.csv", "--limits", "l.csv"];
    a.extend(who);
    let (c, j) = js(&t, &a);
    assert_eq!(c, 3, "{j}");
    assert_eq!(check(&j, "leak, sample P1, maximum")["result"], "PASS");
    assert_eq!(check(&j, "leak, sample P2, maximum")["result"], "FAIL");
    near(margin(&j, "proof load, sample P1, minimum"), 500., 1e-9);
    // No identification, a missing sample, a result with no limit: none passes.
    t.write("r2.csv", "test,sample,value,unit\nleak,P1,0.2,-\nproof load,P1,13,kN\nnoise,P1,40,-\nend of the results\n");
    let (c, j) = js(&t, &["testreport", "r2.csv", "--limits", "l.csv"]);
    assert_eq!(c, 5, "{j}");
    for n in ["Prototype", "leak: samples", "noise, sample P1"] {
        assert_eq!(check(&j, n)["result"], "Not checked", "{n}");
    }
    // Celsius against kelvin is not converted by a factor.
    t.write("lt.csv", "test,unit,min,max,samples\nskin,K,,350,1\nend of the limits\n");
    t.write("rt.csv", "test,sample,value,unit\nskin,P1,100,C\nend of the results\n");
    let (c, j) = js(&t, &["testreport", "rt.csv", "--limits", "lt.csv"]);
    assert_eq!(c, 5, "{j}");
}

#[test]
fn a_test_plan_is_held_against_the_analysis_afterwards() {
    let t = TempDir::new("d-plan");
    t.write("p.csv", "id,quantity,analysis,method,predicted,unit,band,samples\nT1,tip deflection,CALC-12,dead weight,2.4,mm,10,2\nend of the plan\n");
    let (c, j) = js(&t, &["testplan", "p.csv"]);
    assert_eq!(c, 5, "{j}");
    t.write("r.csv", "test,sample,value,unit\nT1,a,2.5,mm\nT1,b,0.0027,m\nend of the results\n");
    let (c, j) = js(&t, &["testplan", "p.csv", "--results", "r.csv"]);
    // 2.5 is 4.17 percent above, 2.7 is 12.5 percent above.
    assert_eq!(c, 3, "{j}");
    near(margin(&j, "T1, sample a"), 10. - 100. / 24., 1e-9);
    near(margin(&j, "T1, sample b"), -2.5, 1e-9);
}

#[test]
fn a_design_fmea_asks_for_actions_and_for_what_they_changed() {
    let t = TempDir::new("d-fmea");
    let head = "item,function,mode,effect,cause,control,severity,occurrence,detection,action,owner,due,severity after,occurrence after,detection after\n";
    let rows = "seal,hold oil,leaks,loss,groove,test,7,5,4,,,,,,\npin,carry load,shears,drop,undersize,check,9,2,2,bigger pin,Ann,2027-01-05,9,1,2\ncap,close,loose,rattle,thread,look,3,3,3,,,,,,\n";
    t.write("f.csv", &format!("{head}{rows}end of the fmea\n"));
    let (c, j) = js(&t, &["fmea", "f.csv", "--rpn", "100", "--severity", "9"]);
    assert_eq!(c, 3, "{j}");
    assert_eq!(check_of(&j, "seal")["result"], "FAIL");
    assert_eq!(check_of(&j, "pin")["result"], "PASS");
    assert_eq!(j["rows"][0]["rpn"], 36);
    assert_eq!(j["rows"][1]["rpn"], 140);
    t.write("g.csv", &format!("{head}pin,carry load,shears,drop,undersize,check,9,2,2,bigger pin,Ann,2027-01-05,,,\nend of the fmea\n"));
    assert_eq!(js(&t, &["fmea", "g.csv", "--rpn", "100", "--severity", "9"]).0, 5);
    // An action that nobody has named is no action.
    t.write("i.csv", &format!("{head}pin,carry load,shears,drop,undersize,check,9,2,2,TBD,Ann,2027-01-05,9,1,2\nend of the fmea\n"));
    assert_eq!(js(&t, &["fmea", "i.csv", "--rpn", "100", "--severity", "9"]).0, 3);
    t.write("h.csv", &format!("{head}pin,carry load,shears,drop,undersize,check,9,,2,,,,,,\nend of the fmea\n"));
    assert_eq!(js(&t, &["fmea", "h.csv", "--rpn", "100", "--severity", "9"]).0, 5);
}

const CYL: &str = "Statics cylinder 1\nradius = 500 mm\nlength = 1000 mm\ncolumn length = 1000 mm\nthickness = 1 mm\nE = 70 GPa\nnu = 0.33\naxial load = 50 kN\npressure = 0 kPa\nend pressure = yes\npressure knockdown = 0.75\nelastic limit = 250 MPa\nsafety factor = 1.5\nend of the cylinder\n";

#[test]
fn a_thin_cylinder_buckles_at_the_knocked_down_stress_and_under_outside_pressure() {
    let t = TempDir::new("d-cyl");
    let (c, j) = cmd_json(&t, "cylinder", "a.cylinder", CYL, &[]);
    assert_eq!(c, 0, "{j}");
    near(num(&j["axial_allowable_pa"]), 27_548_407.336, 1e-8);
    near(margin(&j, "shell buckling, Ra + Rp"), 1. - 0.866_592_437_5, 1e-8);
    let (c, j) = cmd_json(&t, "cylinder", "b.cylinder", &CYL.replace("50 kN", "0 kN").replace("pressure = 0 kPa", "pressure = -5 kPa").replace("end pressure = yes", "end pressure = no"), &[]);
    assert_eq!(c, 3, "{j}");
    assert_eq!(j["waves"], 9);
    // Without the ends the pressure is a little higher than the 5924.47 Pa with them.
    assert!(num(&j["external_critical_pa"]) > 5924.4);
    let (_, j) = cmd_json(&t, "cylinder", "c.cylinder", &CYL.replace("50 kN", "0 kN").replace("pressure = 0 kPa", "pressure = -5 kPa"), &[]);
    near(num(&j["external_critical_pa"]), 5924.472_468, 1e-8);
    // No knockdown for the pressure: never a pass.
    let (c, _) = cmd_json(&t, "cylinder", "d.cylinder", &CYL.replace("pressure = 0 kPa", "pressure = -1 kPa").replace("pressure knockdown = 0.75\n", ""), &[]);
    assert_eq!(c, 5);
}

#[test]
fn creep_damage_is_summed_from_your_larson_miller_curve() {
    let t = TempDir::new("d-creep");
    let text = "Statics creep 1\nparameter temperature = K\nC = 20\nrupture point = 300 MPa | 20000\nrupture point = 100 MPa | 24000\nstep = hold: stress 150 MPa, temperature 600 C, hours 1000\nstress factor = 1.25\nallowed damage = 0.5\nend of the creep\n";
    let (c, j) = cmd_json(&t, "creep", "a.creep", text, &[]);
    assert_eq!(c, 0, "{j}");
    near(num(&j["rupture_damage"]), 0.013_631_868_6, 1e-8);
    assert_eq!(cmd_json(&t, "creep", "b.creep", &text.replace("hours 1000", "hours 50000"), &[]).0, 3);
    // C typed as 0 gave 10^21 hours.
    common::refused(&t, "creep", &text.replace("C = 20", "C = 0"), &[], &["C is 0"]);
    // 250 MPa x 1.25 is above the curve: not extrapolated.
    assert_eq!(cmd_json(&t, "creep", "c.creep", &text.replace("stress 150", "stress 250"), &[]).0, 5);
}

/// The first step is counted, 1000 h of 0.0136, and the second, 250 MPa x 1.25, is above the curve. The sum of the first alone is a floor.
#[test]
fn a_creep_damage_of_some_of_the_steps_is_called_a_floor() {
    let t = TempDir::new("d-creep-part");
    let text = "Statics creep 1\nparameter temperature = K\nC = 20\nrupture point = 300 MPa | 20000\nrupture point = 100 MPa | 24000\nstep = hold: stress 150 MPa, temperature 600 C, hours 1000\nstep = peak: stress 250 MPa, temperature 600 C, hours 1000\nstress factor = 1.25\nallowed damage = 0.5\nend of the creep\n";
    let (c, j) = cmd_json(&t, "creep", "a.creep", text, &[]);
    assert!(c == 5 && j["rupture_damage_is_a_floor"] == true, "{j}");
    let (c, j) = cmd_json(&t, "creep", "b.creep", &text.replace("stress 250", "stress 150"), &[]);
    assert!(c == 0 && j["rupture_damage_is_a_floor"] == false, "{j}");
}

#[test]
fn a_sandwich_strip_is_checked_for_faces_core_wrinkling_and_dimpling() {
    let t = TempDir::new("d-sw");
    let text = "Statics sandwich 1\ntop face thickness = 1 mm\nbottom face thickness = 1 mm\ncore thickness = 20 mm\nwidth = 100 mm\nface E = 70 GPa\nface nu = 0.33\ncore E = 300 MPa\ncore G = 100 MPa\ncore = honeycomb\ncell size = 6 mm\nmoment = 200 N·m\nshear force = 2 kN\nedge compression = 0 N\nface allowable = 250 MPa\ncore shear allowable = 1.5 MPa\nsafety factor = 1.5\nend of the sandwich\n";
    let (c, j) = cmd_json(&t, "sandwich", "a.sandwich", text, &[]);
    assert_eq!(c, 0, "{j}");
    near(num(&j["top_face_stress_pa"]), 95_238_095.238, 1e-8);
    near(num(&j["core_shear_pa"]), 952_380.952_38, 1e-8);
    near(num(&j["wrinkling_stress_pa"]), 640_289_582.49, 1e-8);
    near(num(&j["top_dimpling_stress_pa"]), 4_364_144_191.3, 1e-8);
    assert_eq!(cmd_json(&t, "sandwich", "b.sandwich", &text.replace("2 kN", "3 kN"), &[]).0, 3);
    assert_eq!(cmd_json(&t, "sandwich", "c.sandwich", &text.replace("cell size = 6 mm\n", ""), &[]).0, 5);
}

#[test]
fn the_wing_diverges_and_the_aileron_reverses_where_worked_apart() {
    let t = TempDir::new("d-div");
    let text = "Statics divergence 1\nsemispan = 5 m\nchord = 1.2 m\nGJ = 40 kN·m2\nelastic axis = 40 percent\naerodynamic centre = 25 percent\nlift curve slope = 5.5\naileron lift = 3.0\naileron moment = -0.6\naileron from = 3 m\naileron to = 5 m\ndensity = 1.225 kg/m3\ndive speed = 50 m/s\nspeed factor = 1.15\nend of the divergence\n";
    let (c, j) = cmd_json(&t, "divergence", "a.divergence", text, &[]);
    assert_eq!(c, 0, "{j}");
    near(num(&j["divergence_speed_m_per_s"]), 73.657_775_958, 1e-8);
    near(num(&j["reversal_speed_m_per_s"]), 64.196, 2e-4);
    assert_eq!(cmd_json(&t, "divergence", "b.divergence", &text.replace("50 m/s", "60 m/s"), &[]).0, 3);
}

#[test]
fn a_campbell_diagram_finds_the_crossings_inside_the_running_range() {
    let t = TempDir::new("d-camp");
    let text = "Statics campbell 1\nmode = 1F: 0 rpm at 250 Hz; 5000 rpm at 265 Hz; 10000 rpm at 300 Hz\norders = 1 2 4\nrunning = cruise: 8000 rpm to 9500 rpm\nseparation = 10 percent\nend of the campbell\n";
    let (c, j) = cmd_json(&t, "campbell", "a.campbell", text, &["--svg", t.0.join("c.svg").to_str().unwrap()]);
    assert_eq!(c, 3, "{j}");
    near(margin(&j, "1F against order 1 in cruise"), 87.263_157_9 - 10., 1e-8);
    near(margin(&j, "1F against order 2 in cruise"), -10., 1e-9);
    near(margin(&j, "1F against order 4 in cruise"), 46.375 - 10., 1e-9);
    let x = j["crossings"].as_array().unwrap();
    assert_eq!(x.len(), 2, "{j}");
    near(num(&x[0]["rpm"]), 8734.2, 1e-4);
    near(num(&x[1]["rpm"]), 3926.73, 1e-4);
    assert!(std::fs::read_to_string(t.0.join("c.svg")).unwrap().contains("<polyline"));
    // The drawing is not written over; a range past the data is not a pass.
    assert_eq!(cmd_run(&t, "campbell", "a.campbell", text, &["--svg", t.0.join("c.svg").to_str().unwrap()]).0, 2);
    let far = text.replace("8000 rpm to 9500", "9800 rpm to 12000").replace("orders = 1 2 4", "orders = 1");
    assert_eq!(cmd_json(&t, "campbell", "b.campbell", &far, &[]).0, 5);
}

#[test]
fn holes_keep_their_edge_distance_and_pitch() {
    let t = TempDir::new("d-edge");
    let text = "Statics edges 1\noutline = 0 mm, 0 mm; 200 mm, 0 mm; 200 mm, 100 mm; 0 mm, 100 mm\ncutout = 90 mm, 40 mm; 110 mm, 40 mm; 110 mm, 60 mm; 90 mm, 60 mm\nhole = H1: 15 mm, 15 mm, 6 mm\nhole = H2: 45 mm, 15 mm, 6 mm\nedge distance min = 2\npitch min = 4\nend of the edges\n";
    let (c, j) = cmd_json(&t, "edge-rules", "a.edges", text, &[]);
    assert_eq!(c, 0, "{j}");
    near(margin(&j, "H1 edge distance"), 2.5 - 2., 1e-9);
    // H3 is 8 mm from the cut-out corner side (1.33 D) and 20 mm from H2 (3.33 D).
    let (c, j) = cmd_json(&t, "edge-rules", "b.edges", &text.replace("edge distance min", "hole = H3: 45 mm, 35 mm, 6 mm\nhole = H4: 82 mm, 50 mm, 6 mm\nedge distance min"), &[]);
    assert_eq!(c, 3, "{j}");
    near(margin(&j, "H4 edge distance"), 8. / 6. - 2., 1e-9);
    near(margin(&j, "H2 to H3 pitch"), 20. / 6. - 4., 1e-9);
    let (c, j) = cmd_json(&t, "edge-rules", "c.edges", &text.replace("15 mm, 15 mm, 6", "100 mm, 50 mm, 6"), &[]);
    assert_eq!(c, 3, "{j}");
}

#[test]
fn weighed_masses_take_the_place_of_estimates_with_the_gap() {
    let t = TempDir::new("d-weigh");
    t.write("p.csv", "part,qty,mass (kg),x (mm),y (mm),z (mm)\narm,2,1.5,100,0,0\nbase,1,4,0,0,0\nend of the parts\n");
    t.write("w.csv", "part,mass,date\narm,1650 g,2026-12-20\nend of the weighed\n");
    let (c, j) = js(&t, &["weighed", "p.csv", "--weighed", "w.csv", "--to", "n.csv"]);
    assert_eq!(c, 0, "{j}");
    near(num(&j["total_kg"]), 7.3, 1e-12);
    near(num(&j["total_before_kg"]), 7., 1e-12);
    near(num(&j["parts"][0]["gap_percent"]), 10., 1e-9);
    // The new list goes into balance as it is: x = 2 x 1.65 x 0.1 / 7.3.
    let (c, b) = js(&t, &["balance", "n.csv"]);
    assert_eq!(c, 0, "{b}");
    near(num(&b["centre_m"]["x"]), 0.33 / 7.3, 1e-9);
    assert_eq!(st(&t, &["weighed", "p.csv", "--weighed", "w.csv", "--to", "n.csv"]).0, 2);
    assert_eq!(js(&t, &["weighed", "p.csv", "--weighed", "w.csv", "--tolerance", "5 percent"]).0, 3);
    t.write("w2.csv", "part,mass,date\nlid,1 kg,2026-12-20\nend of the weighed\n");
    assert_eq!(js(&t, &["weighed", "p.csv", "--weighed", "w2.csv"]).0, 5);
}

#[test]
fn the_flight_profile_gives_its_blocks_and_the_ground_air_ground_cycle() {
    let t = TempDir::new("d-spec");
    let text = "Statics spectrum 1\nflights = 1000\nsegment = taxi: mean -20 MPa\ncycle = taxi: amplitude 10 MPa, per flight 15\nsegment = cruise: mean 60 MPa\ncycle = cruise: amplitude 50 MPa, per flight 0.4\ncycle = cruise: amplitude 30 MPa, per flight 0.7\ncycle = cruise: amplitude 5 MPa, per flight 20\nend of the spectrum\n";
    let (c, j) = cmd_json(&t, "spectrum", "a.spectrum", text, &[]);
    assert_eq!(c, 0, "{j}");
    // From the top: 110 MPa 0.4 a flight, then 90 MPa brings it to 1.1: once a flight is 90. From the bottom: -30 MPa, 15 a flight.
    near(num(&j["gag_max_pa"]), 90e6, 1e-12);
    near(num(&j["gag_min_pa"]), -30e6, 1e-12);
    near(num(&j["cycles_per_flight"]), 37.1, 1e-12);
    assert_eq!(cmd_run(&t, "spectrum", "b.spectrum", &text.replace("cycle = taxi: amplitude 10 MPa, per flight 15\n", ""), &[]).0, 2);
}

#[test]
fn a_safe_life_is_the_mean_over_the_scatter_factor() {
    let t = TempDir::new("d-safe");
    let text = "Statics safelife 1\nunit = landings\ntest = 180000 failed\ntest = 240000 runout\nscatter factor = 5\nrequired life = 40000\nused = 8000\nend of the safelife\n";
    let (c, j) = cmd_json(&t, "safelife", "a.safelife", text, &[]);
    assert_eq!(c, 0, "{j}");
    near(num(&j["safe_life"]), 41_569.219_381_653, 1e-9);
    assert_eq!(cmd_json(&t, "safelife", "b.safelife", &text.replace("40000", "45000"), &[]).0, 3);
}

#[test]
fn a_ground_vibration_test_is_paired_to_the_predicted_modes_by_shape() {
    let t = TempDir::new("d-gvt");
    t.write("p.csv", "mode,frequency (Hz),a,b,c\nbend,8.2,1,0.98,0.35\ntwist,21,1,-1,0\nend of the modes\n");
    // The test points stand in another order, and the sign of a shape is free.
    t.write("t.csv", "mode,frequency (Hz),c,a,b\nm1,8.0,-0.30,-0.9,-0.93\nm2,24,0,1,-1\nend of the modes\n");
    let a = ["modes-compare", "p.csv", "--test", "t.csv", "--frequency", "5 percent", "--mac", "0.9"];
    let (c, j) = js(&t, &a);
    assert_eq!(c, 3, "{j}");
    near(num(&j["pairs"][0]["mac"]), 0.999_042_126_1, 1e-9);
    assert_eq!(check(&j, "bend frequency")["result"], "PASS");
    assert_eq!(check(&j, "twist frequency")["result"], "FAIL");
    t.write("t.csv", "mode,frequency (Hz),c,a,b\nm1,8.0,-0.30,-0.9,-0.93\nend of the modes\n");
    assert_eq!(js(&t, &a).0, 5);
}

#[test]
fn faults_found_by_a_second_reader_do_not_pass() {
    let t = TempDir::new("d-reader");
    // A list with loading cases is not added up.
    t.write("p.csv", "part,mass (kg),case\nfuel,100,full\nfuel,50,half\nend of the parts\n");
    t.write("w.csv", "part,mass,date\nfuel,100 kg,2026-12-20\nend of the weighed\n");
    assert_eq!(st(&t, &["weighed", "p.csv", "--weighed", "w.csv"]).0, 2);
    // No estimate: no gap to hold against the tolerance.
    t.write("q.csv", "part,mass (kg)\nlid,\nend of the parts\n");
    t.write("x.csv", "part,mass,date\nlid,1 kg,2026-12-20\nend of the weighed\n");
    assert_eq!(js(&t, &["weighed", "q.csv", "--weighed", "x.csv", "--tolerance", "5 percent"]).0, 5);
    // Two pairs far apart in one row: the gap between them counts.
    let edges = "Statics edges 1\noutline = -20 mm, -20 mm; 600 mm, -20 mm; 600 mm, 20 mm; -20 mm, 20 mm\nhole = A: 0 mm, 0 mm, 5 mm\nhole = B: 30 mm, 0 mm, 5 mm\nhole = C: 500 mm, 0 mm, 5 mm\nhole = D: 530 mm, 0 mm, 5 mm\nedge distance min = 2\npitch min = 4\npitch max = 120 mm\nrow = A B C D\nend of the edges\n";
    let (c, j) = cmd_json(&t, "edge-rules", "a.edges", edges, &[]);
    assert_eq!(c, 3, "{j}");
    near(margin(&j, "B to C largest pitch"), -350., 1e-9);
    assert_eq!(cmd_json(&t, "edge-rules", "b.edges", &edges.replace("row = A B C D\n", ""), &[]).0, 5);
    // A separation of 0 would pass a crossing; swapped units are not read.
    let camp = "Statics campbell 1\nmode = 1F: 0 rpm at 250 Hz; 10000 rpm at 300 Hz\norders = 2\nrunning = cruise: 8000 rpm to 9500 rpm\nseparation = 0 percent\nend of the campbell\n";
    assert_eq!(cmd_run(&t, "campbell", "a.campbell", camp, &[]).0, 2);
    let swapped = camp.replace("0 percent", "10 percent").replace("0 rpm at 250 Hz", "250 Hz at 0 rpm");
    assert_eq!(cmd_run(&t, "campbell", "b.campbell", &swapped, &[]).0, 2);
    // Ratings after that are worse than the limit fail, though none was asked for.
    t.write("f.csv", "item,function,mode,effect,cause,control,severity,occurrence,detection,severity after,occurrence after,detection after\ncap,close,loose,rattle,thread,look,5,3,3,5,10,10\nend of the fmea\n");
    assert_eq!(st(&t, &["fmea", "f.csv", "--rpn", "100", "--severity", "9"]).0, 3);
}
