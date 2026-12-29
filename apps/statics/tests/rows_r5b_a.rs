//! Rows 162, 183, 200, 215 and 227 of the job list, each through the command itself. The inputs are made up.
//! Every expected number was worked out apart from the program with python3, by another way where there is one, as said at each test.

mod r5b;
use r5b::*;

/// The expected numbers come from a damped fixed point for the angle; the program halves an interval.
/// NASA contractor report SID 66-135, page 225, works an upright of 0.5 in² at k 0.44, 3850 psi and 45 degrees and prints 2430 psi.
#[test]
fn row_162_diagonal_tension_in_a_buckled_shear_web() {
    let report = statics::diagonal::Web { tau: 3850., k: 0.44, nu: 0.33, up: 0.5 / (24. * 0.05), fl: 1. };
    assert!((report.stresses(std::f64::consts::FRAC_PI_4).0 - 2430.).abs() < 5.);
    // Wagner, k = 1 and uprights and flanges alike: 45 degrees.
    let pure = statics::diagonal::Web { tau: 100., k: 1., nu: 0.33, up: 0.5, fl: 0.5 };
    close(pure.angle().to_degrees(), 45., 1e-9);

    let f = "spar.diagonal";
    let (code, v, _) = with("diagonal", f, &[]);
    assert_eq!(code, 0, "{v}");
    values(&v, &[
        ("web shear stress", 100.),
        ("diagonal tension factor k", 0.46211716),
        ("angle of the folds", 41.3892276),
        ("web stress factor C1", 1.12280332),
        ("largest web tension", 210.619611),
        ("upright stress, mean", 71.5814795),
        ("flange stress from the folds", 18.9374803),
        ("forced crippling stress", 135.001023),
        ("flange stress from bending between uprights, upper figure", 88.1284498),
    ]);
    close(margin(&v, "web tension"), 1.0415953, 1e-5);
    // 250 / (100 / 0.75) - 1. A web of 120 MPa breaks in shear while its tension still holds.
    close(margin(&v, "web in shear"), 0.875, 1e-9);
    let (code, weak, _) = with("diagonal", f, &[("shear strength = 250", "shear strength = 120")]);
    assert_eq!((result(&weak, "web in shear"), result(&weak, "web tension"), code), ("FAIL", "PASS", 3));
    assert_eq!(with("diagonal", f, &[("web shear strength = 250 MPa\n", "")]).0, 5);
    close(margin(&v, "upright as a column"), 6.0959883, 1e-5);
    close(margin(&v, "upright, forced crippling"), 0.5716473, 1e-5);
    close(margin(&v, "compression flange"), 0.4488140, 1e-5);
    // Two equal sides: the whole area works, and the folds shorten the column.
    let (code, v, _) = with("diagonal", f, &[("one side", "two sides"), ("eccentricity = 8 mm", "eccentricity = 0 mm")]);
    assert_eq!(code, 0);
    values(&v, &[("angle of the folds", 42.7441534), ("upright stress, mean", 49.1505243), ("column strength of the upright", 225.071748)]);
    // Each way to fail.
    assert_eq!(with("diagonal", f, &[("strength = 430", "strength = 210")]).0, 3);
    assert_eq!(with("diagonal", f, &[("constant = 26", "constant = 16")]).0, 3);
    assert_eq!(with("diagonal", f, &[("allowable stress = 300", "allowable stress = 207")]).0, 3);
    // Past the proportional limit the crippling stress is not known here.
    let (code, v, _) = with("diagonal", f, &[("limit = 200", "limit = 80")]);
    assert_eq!((result(&v, "upright, forced crippling"), code), ("Not checked", 5));
    // A web that does not buckle has no folds.
    let (code, v, _) = with("diagonal", f, &[("shear stress = 10 MPa", "shear stress = 120 MPa")]);
    assert_eq!((result(&v, "uprights"), code), ("Not checked", 5));
    values(&v, &[("diagonal tension factor k", 0.), ("largest web tension", 133.333333), ("flange stress from the folds", 0.)]);
    refuses("diagonal", f, &[("critical shear source = made up for this sample\n", "")], "Name where");
    refuses("diagonal", f, &[("eccentricity = 8 mm", "eccentricity = 0 mm")], "more than 0 for one side");
    refuses("diagonal", f, &[("end of the web\n", "")], "may be cut");
}

/// The expected chances were counted: 1.44 million directions, each a piece on its tangent, held against each bar.
#[test]
fn row_215_rotor_burst_zones_and_containment() {
    let f = "fan.burst";
    let near = |v: &serde_json::Value, name: &str, want: f64| assert!((value(v, name) - want).abs() < 3e-6, "{name}: {} is not {want}", value(v, name));
    let (code, v, _) = with("burst", f, &[]);
    assert_eq!(code, 0, "{v}");
    // 0.5 x 40 kg x (523.6 / s x 0.3 m)² and 0.5 x 4 kg x (523.6 / s x 0.3 m)².
    values(&v, &[("fan, third of the disc, energy", 493.480220), ("fan, intermediate piece, energy", 49.3480220), ("containment, fan, energy of the blade", 197.392088)]);
    near(&v, "fan, third of the disc, hits line A + line C", 0.02022707);
    near(&v, "fan, third of the disc, hits line B", 0.01163655);
    near(&v, "turbine, third of the disc, chance of a catastrophe", 0.01812186);
    near(&v, "third of the disc, mean of all stages", 0.02208360);
    near(&v, "fan, intermediate piece, hits line A + line C", 0.);
    near(&v, "intermediate piece, mean of all stages", 0.00392557);
    // Turning the other way.
    let (_, v, _) = with("burst", f, &[("turns +", "turns -")]);
    near(&v, "fan, third of the disc, hits line A + line C", 0.01995485);
    // With line A alone a catastrophe, the mean is over 1 in 20.
    let (code, v, _) = with("burst", f, &[("catastrophe = line B: risk 0.5", "catastrophe = line B: risk 1\ncatastrophe = line A: risk 1")]);
    assert_eq!((result(&v, "third of the disc, mean of all stages"), code), ("FAIL", 3));
    // A shield that carries more than the piece has saves the item; one that carries less does nothing.
    let shield = |kj: &str| with("burst", f, &[("y 0 m, z 4 m, radius 0.05 m", &format!("y 0 m, z 4 m, radius 0.05 m, shield {kj}"))]).1;
    near(&shield("50 kJ"), "fan, intermediate piece, hits line B", 0.);
    near(&shield("49 kJ"), "fan, intermediate piece, hits line B", 0.00572522);
    let (code, v, _) = with("burst", f, &[("y 0 m, z 4 m, radius", "y 0 m, z 0.7 m, radius")]);
    assert_eq!((result(&v, "third of the disc, mean of all stages"), code), ("Not checked", 5));
    assert_eq!(with("burst", f, &[("stops 250 kJ", "stops 190 kJ")]).0, 3);
    assert_eq!(with("burst", f, &[("stops 250 kJ, ", "")]).0, 5);
    let (code, v, _) = with("burst", f, &[("three thirds shown in = invented report 9\n", "")]);
    assert_eq!((result(&v, "three thirds at once"), code), ("Not checked", 5));
    assert_eq!(with("burst", f, &[("complete = yes", "complete = no")]).0, 5);
    assert_eq!(with("burst", f, &[("catastrophe = line A + line C: risk 1\ncatastrophe = line B: risk 0.5\n", "")]).0, 3);
    refuses("burst", f, &[("line A + line C", "line A + line D")], "is not an item");
    refuses("burst", f, &[("third sweep 0.5 m", "third sweep 0.2 m")], "corner of its rim");
}

/// Braking was worked apart as two equations for the two wheels, the rest by hand from the numbers of the rule.
#[test]
fn row_200_landing_and_ground_handling_loads() {
    let f = "jet.ground";
    let (code, v, _) = with("ground-loads", f, &[]);
    assert_eq!(code, 0, "{v}");
    values(&v, &[
        // 3.048² / (2 x 9.80665 x (0.8 x 0.4 + 0.45 x 0.12)) and 1.8288² over the same.
        ("landing reaction factor at landing weight", 1.26650717),
        ("landing reaction factor at takeoff weight", 0.45594258),
        ("main gear, level landing, 25.479, and one gear, 25.483, vertical", 372.605775),
        ("main gear, level landing, 25.479, and one gear, 25.483, drag", 93.1514439),
        ("main gear, drift landing, 25.479(d)(2), drag", 111.781733),
        ("main gear, drift landing, 25.479(d)(2), side", 69.8635829),
        ("main gear, side load inward, 25.485, side", 149.042310),
        ("main gear, side load outward, 25.485, side", 111.781733),
        ("main gear, taxi, 25.491, vertical", 564.045819),
        ("main gear, braked roll, main wheels only, 25.493(b), drag", 284.392850),
        ("nose gear, braked roll, all wheels, 25.493(b), vertical", 179.788583),
        ("nose gear, sudden braking, 25.493(e), vertical", 262.953484),
        ("main gear, turning, outer gear, 25.495, side", 242.072485),
        ("nose gear, yaw, 25.499(a), side", 75.8380933),
        ("main gear, pivoting, 25.503, torque", 159.259996),
        ("main gear, reversed braking, 25.507, drag", 182.485412),
        ("towing load of 25.509", 106.647319),
        ("nose gear, jacking, 25.519(b)(1), vertical", 126.080830),
        ("main gear, rebound, 25.487, vertical", 176.5197),
    ]);
    // The three ways of the towing rule meet at 30 000 lb and at 100 000 lb.
    const LBF: f64 = 4.4482216152605;
    for (lb, want) in [(20e3, 6000.), (30e3, 9000.), (65e3, 12000.), (100e3, 15000.), (200e3, 30000.)] {
        close(statics::groundloads::tow(lb * LBF) / LBF, want, 1e-9);
    }
    assert_eq!(with("ground-loads", f, &[("nose gear vertical limit = 270", "nose gear vertical limit = 260")]).0, 3);
    assert_eq!(with("ground-loads", f, &[("main gear side limit = 260", "main gear side limit = 240")]).0, 3);
    assert_eq!(with("ground-loads", f, &[("torque limit = 200", "torque limit = 150")]).0, 3);
    for (old, name) in [("main gear torque limit = 200 kNm\n", "main gear, torque"), ("pivot arm = 0.6 m\n", "pivoting, 25.503"), ("unsprung mass of a main gear = 900 kg\n", "rebound, 25.487"), ("other cases shown in = invented report 7\n", "cases not worked here"), ("main gear drag limit = 320 kN\n", "main gear, drag")] {
        let (code, v, _) = with("ground-loads", f, &[(old, "")]);
        assert_eq!((result(&v, name), code), ("Not checked", 5), "{name}");
    }
    // A narrow track: at 0.5 g the inner gear lifts, and the shares do not hold.
    let (_, v, _) = with("ground-loads", f, &[("track = 7 m", "track = 3 m")]);
    assert_eq!(result(&v, "turning, the inner gear stays down"), "Not checked");
    refuses("ground-loads", f, &[("taxi load factor = 1.7\n", "")], "gives no number");
    refuses("ground-loads", f, &[("takeoff weight = 72000 kg", "takeoff weight = 73000 kg")], "at most the ramp weight");
    refuses("ground-loads", f, &[("cg ahead of main aft = 1 m", "cg ahead of main aft = 3 m")], "between the wheels");
}

/// The expected loads come from the force method (least energy with the 16 loads of the shear planes as unknowns); the program solves
/// for the movements.
#[test]
fn row_227_load_share_in_a_large_splice() {
    let f = "wing.splice";
    let (code, v, _) = with("splice", f, &[]);
    assert_eq!(code, 0, "{v}");
    for (r, up, down) in [(1, 2.8687530, -3.2570736), (2, 1.7386603, -2.5364287), (3, 1.6852912, -2.2760933), (4, 2.6502508, -2.9874490)] {
        close(value(&v, &format!("row {r}, upper strap to skin A, each fastener")), up, 1e-6);
        close(value(&v, &format!("row {r}, skin A to lower strap, each fastener")), down, 1e-6);
    }
    for (r, up, down) in [(5, -2.8443953, 2.9934281), (6, -1.5195419, 1.9697478), (7, -1.5547663, 2.2201550), (8, -3.0242518, 3.8737139)] {
        close(value(&v, &format!("row {r}, upper strap to skin B, each fastener")), up, 1e-6);
        close(value(&v, &format!("row {r}, skin B to lower strap, each fastener")), down, 1e-6);
    }
    values(&v, &[("lower strap, bearing", 434.276485), ("upper strap, net tension", 235.340929), ("skin A, net tension", 250.), ("skin B, net tension", 263.157895), ("lower strap, net tension", 193.983240)]);
    // 9 / (1.15 x 3.2570736) - 1 and 350 / (1.15 x 263.157895) - 1.
    close(margin(&v, "row 1, skin A to lower strap, each fastener, shear"), 1.4027991, 1e-5);
    close(margin(&v, "skin B, net tension"), 0.1565217, 1e-5);
    assert_eq!(with("splice", f, &[("diameter 6 mm, shear 12 kN", "diameter 6 mm, shear 4 kN")]).0, 3);
    assert_eq!(with("splice", f, &[("diameter 6 mm, shear 12 kN", "diameter 6 mm")]).0, 5);
    refuses("splice", f, &[("load last 100 kN", "load last 90 kN")], "do not balance");
    refuses("splice", f, &[("fastener = 5 to 8", "fastener = 5 to 7")], "has no fastener line");
    refuses("splice", f, &[("fastener = 5 to 8", "fastener = 4 to 8")], "its fastener already");
}

/// The double lap was worked apart by finite differences with Newton steps on the shear lag equation (two grids, extrapolated), and the
/// single lap by finite differences of its beam equations.
#[test]
fn row_183_shear_and_peel_along_a_bonded_joint() {
    let f = "strap.bond";
    let (code, v, _) = with("bond", f, &[]);
    assert_eq!(code, 0, "{v}");
    let near = |name: &str, want: f64, by: f64| close(value(&v, name), want, by);
    near("room, largest shear strain", 0.2118032, 1e-5);
    near("room, yielded at the end of part 1", 2.43625, 1e-4);
    near("room, yielded at the end of part 2", 6.93390, 1e-4);
    near("room, least shear", 0.0697928, 1e-4);
    near("hot wet, largest shear strain", 0.3043283, 1e-5);
    near("hot wet, least shear", 1.414853, 1e-5);
    // 36 MPa x 2.4 mm x (2200 / (4 x 0.15 x D))^(1/4), D = 60 GPa x 2.4³ / 12 / 0.91.
    near("room, largest peel", 40.4986938, 1e-6);
    // 0.4 / 0.2118032 - 1.
    close(margin(&v, "room, shear strain"), 0.8885454, 1e-4);
    // Without the heat both ends would stand almost alike.
    let (_, v, _) = with("bond", f, &[("temperature change -60 K", "temperature change 0 K")]);
    assert!(value(&v, "room, largest shear strain") < 0.16);
    // A tougher adhesive in which one end alone yields, and turned round.
    let (c1, c2) = (1. / 140e3, 1. / 144e3);
    let lam = (800.0f64 * (c1 + c2) / 0.15).sqrt();
    let (l, r) = ((c1 * 600. - 0.0012) / 0.15, (c2 * 600. + 0.0012) / 0.15);
    let one = statics::bond::Lap::solve(60., lam, 75. / 800., l, r).expect("it carries");
    close(one.at(60.), 0.1377404, 1e-5);
    close(one.at(0.), 0.0750501, 1e-5);
    let back = statics::bond::Lap::solve(60., lam, 75. / 800., r, l).expect("it carries");
    close(back.at(0.), one.at(60.), 1e-9);
    // 60 mm x 18 MPa = 1080 N/mm for each half: 2500 N/mm of load with 1.5 is over it.
    let (code, v, _) = with("bond", f, &[("load per width = 800 N/mm", "load per width = 2500 N/mm")]);
    assert_eq!((result(&v, "hot wet, shear strain"), code), ("FAIL", 3));
    assert_eq!(with("bond", f, &[("strain limit 0.4", "strain limit 0.2")]).0, 3);
    assert_eq!(with("bond", f, &[("peel limit 60 MPa", "peel limit 40 MPa")]).0, 3);
    assert_eq!(with("bond", f, &[("overlap = 60 mm", "overlap = 40 mm")]).0, 3, "no elastic trough is left");
    let (code, v, _) = with("bond", f, &[("trough share = 0.1\n", "")]);
    assert_eq!((result(&v, "elastic trough"), code), ("Not checked", 5));
    let (code, v, _) = with("bond", f, &[("expansion 1 = 23e-6 1/K\n", ""), ("expansion 2 = 3e-6 1/K\n", ""), (", temperature change -60 K", ""), (", temperature change -20 K", "")]);
    assert_eq!((result(&v, "stress from the cure"), code), ("Not checked", 5));

    let f = "tab.bond";
    let (code, v, _) = with("bond", f, &[]);
    assert_eq!(code, 0, "{v}");
    close(value(&v, "moment factor k"), 0.5201802, 1e-6);
    close(value(&v, "room, largest shear"), 19.442182, 1e-5);
    close(value(&v, "room, largest peel"), 18.528072, 1e-5);
    // 300 / (120 / 2 x (1 + 3 k)) - 1.
    close(margin(&v, "part 1"), 0.9527126, 1e-5);
    let (code, v, _) = with("bond", f, &[("yield shear 36 MPa", "yield shear 19 MPa")]);
    assert_eq!((result(&v, "room, shear"), code), ("Not checked", 5));
    let (code, v, _) = with("bond", f, &[("poisson ratio", "expansion 1 = 23e-6 1/K\nexpansion 2 = 12e-6 1/K\npoisson ratio"), ("peel limit 40 MPa", "peel limit 40 MPa, temperature change -60 K")]);
    assert_eq!((result(&v, "room, heat"), code), ("Not checked", 5));
    refuses("bond", f, &[("thickness 2 = 2 mm", "thickness 2 = 3 mm")], "two equal parts");
    refuses("bond", "strap.bond", &[("expansion 1 = 23e-6 1/K\n", "")], "of both parts");
}
