//! Sums done a second time in another way, and the same sheet in other clothes: in inches and pounds, with decimal commas, Windows line
//! ends and its lines in another order. All values are made up here.

mod on_paper;

use on_paper::*;
use quarter_report::limits::Answer;
use quarter_solid::step::boxes::{boxes, Group, Piece, Put};
use statics::mass::roll;
use statics::sample::*;
use statics::sheet::{Judged, Sheet};

/// One pound-force in newtons, by its definition: 0.45359237 kg at 9.80665 m/s².
const LBF: f64 = 0.453_592_37 * 9.806_65;

/// Half a percent beside a limit is "too close to call", so a limit is put just outside of that.
const BESIDE: f64 = 0.006;

fn held(j: &Judged, what: &str) -> bool {
    of(j, what).answer == Answer::Held
}

#[track_caller]
fn is(j: &Judged, what: &str, answer: Answer) {
    assert_eq!(of(j, what).answer, answer, "{:?}", of(j, what));
}

/// A least value just under what the hand sum gives passes, and just over it fails.
#[track_caller]
fn least(text: &str, limit: &str, what: &str, worth: f64) {
    is(&judge(text, &[(limit, &(worth * (1. - BESIDE)).to_string())]), what, Answer::Held);
    is(&judge(text, &[(limit, &(worth * (1. + BESIDE)).to_string())]), what, Answer::Crossed);
}

/// P = 0.5·8 + 2·3 = 10 kN, and C is four times that.
fn bearing() -> String {
    with(BEARING, &[("c", "40 kN"), ("c0", "30 kN"), ("fr", "8 kN"), ("fa", "3 kN"), ("x", "0.5"), ("y", "2"), ("turns", "1000 rpm"), ("limit life", "1000 h"), ("limit static", "2")])
}

const LIFE: &str = "Basic rating life";

/// ISO 281: a ball bearing under its rating C does a million turns, and each halving of the load gives 2³ = 8 times as many. A quarter of C
/// is 64 million turns, 60 000 of them in an hour. The roller bearing has 2^(10/3), and 8 = 2³ of them are 2^10 = 1024 million turns.
#[test]
fn a_bearing_lasts_as_many_hours_as_its_turns_take() {
    let hours = 8. * 8. * 1e6 / (1000. * 60.);
    near(value(&judge(&bearing(), &[]), "life"), hours * 3600., 1e-9);
    near(value(&judge(&bearing(), &[("type", "Roller"), ("c", "80 kN")]), "life"), 1024e6 / 1000. * 60., 1e-9);
    // By the command. The lubrication is a person's statement in this sheet, so without a fail it ends with 5 and not with 0.
    for (part, word, ends) in [(1. - BESIDE, "[pass]", 5), (1. + BESIDE, "[fail]", 3)] {
        let (code, said) = check(&format!("hand-bearing-{ends}"), &with(&bearing(), &[("limit life", &format!("{} h", hours * part))]));
        assert_eq!(code, ends, "{said}");
        assert!(said.lines().any(|l| l.starts_with(word) && l.contains("basic rating life")), "{said}");
    }
}

/// Everything passes, then one box is spoiled at a time.
#[test]
fn a_bearing_with_a_spoiled_box_never_passes_as_a_whole() {
    let whole = |j: &Judged| !j.verdicts.is_empty() && j.verdicts.iter().all(|v| v.answer == Answer::Held);
    let good = judge(&bearing(), &[]);
    assert!(whole(&good), "{:?}", good.verdicts);
    let spoiled = [
        ("c", ""), ("c", "40 kg"), ("c", "40,000 N"), ("c0", ""), ("fr", ""), ("fr", "n/a"), ("fr", "8 mm"), ("fa", ""), ("x", ""), ("y", ""), ("x0", ""), ("y0", ""),
        ("turns", ""), ("turns", "1000 h"), ("turns", "0 rpm"), ("limit life", "1000 mm"), ("limit static", ""),
    ];
    for (key, text) in spoiled {
        let j = judge(&bearing(), &[(key, text)]);
        assert!(!whole(&j), "[{key}] = \"{text}\": {:?}", j.verdicts);
    }
    // One wrong load: 12 kN is 0.5·12 + 6 = 12 kN, and (40/12)³ = 37 million turns are 617 h.
    is(&judge(&bearing(), &[("fr", "12 kN")]), LIFE, Answer::Crossed);
}

/// A load on a coil spring twists its wire. The polar moment of the wire is added up here from thin rings, and the way is the twist of the
/// whole wire times the radius of the coil. The factor for the inside of the coil is Wahl's, as in Shigley, ch. 10.
#[test]
fn the_heaviest_case_of_a_spring_decides() {
    let (r, coil, turns): (f64, f64, f64) = (0.6e-3, 4.8e-3, 8.);
    let rings = 2000;
    let dr = r / rings as f64;
    let polar: f64 = (0..rings).map(|n| (n as f64 + 0.5) * dr).map(|at| 2. * std::f64::consts::PI * at.powi(3) * dr).sum();
    let c = coil / r;
    let wahl = (4. * c - 1.) / (4. * c - 4.) + 0.615 / c;
    let safety = |load: f64| 0.45 * 2000e6 / (load * coil * r / polar * wahl);
    let way = |load: f64| load * coil * (2. * std::f64::consts::PI * coil * turns) / (80e9 * polar) * coil;

    let text = |loads: [&str; 3]| with(SPRING, &[("by", "Load"), ("cases", "3"), ("f", loads[0]), ("f2", loads[1]), ("f3", loads[2]), ("limit strength", "1.5")]);
    let good = text(["20 N", "30 N", "25 N"]);
    let j = judge(&good, &[]);
    // The rings are 1/2000 of the radius thick, which costs a part of about 1e-7.
    near(value(&j, "strength"), safety(30.), 1e-6);
    near(value(&j, "move"), way(30.), 1e-6);
    let strength = "Safety factor, shear in the wire";
    is(&j, strength, Answer::Held);
    least(&good, "limit strength", strength, safety(30.));
    // 40 N is one bad reading, in whichever case it stands.
    assert!(safety(40.) < 1.4);
    for loads in [["40 N", "30 N", "25 N"], ["20 N", "40 N", "25 N"], ["20 N", "30 N", "40 N"]] {
        is(&judge(&text(loads), &[]), strength, Answer::Crossed);
    }
    for loads in [["", "30 N", "25 N"], ["20 N", "", "25 N"], ["20 N", "30 N", ""], ["20 N", "30 N", "25 mm"]] {
        assert!(!held(&judge(&text(loads), &[]), strength), "{loads:?}");
    }
}

/// 60 mm and 80 mm make a 3-4-5 triangle, so the corner of the welds is 50 mm from their middle. The shear by the torque has 3/5 of it
/// along the load and 4/5 across. The leg goes by AWS D1.1 as Shigley prints it in table 9-6: 3/16 in to a plate of 1/2 in, then 1/4 in.
#[test]
fn a_weld_by_its_triangle_and_its_least_leg_by_the_plate() {
    let throat = 0.707 * 5.;
    let along = 10e3 / (2. * throat * 80.);
    // Two lines of 80 mm, each 30 mm from the middle: their own 80³/12, and 80·30² for the distance.
    let turn = 10e3 * 100. * 50. / (throat * 2. * (80f64.powi(3) / 12. + 80. * 30. * 30.));
    let shear = (along + turn * 3. / 5.).hypot(turn * 4. / 5.);
    let text = with(WELD, &[("f", "10 kN"), ("limit strength", "1.5"), ("limit size", "1")]);
    let (strength, size) = ("Safety factor, weld throat shear", "Weld leg against the least size");
    near(value(&judge(&text, &[]), "strength"), 0.30 * 482. / shear, 1e-9);
    least(&text, "limit strength", strength, 0.30 * 482. / shear);
    for (plate, answer) in [("12.6 mm", Answer::Held), ("0.5 in", Answer::Held), ("0,51 in", Answer::Crossed), ("12.8 mm", Answer::Crossed)] {
        is(&judge(&text, &[("plate", plate)]), size, answer);
    }
    assert!(!held(&judge(&text, &[("plate", "")]), size));
    assert!(!held(&judge(&text, &[("su", "")]), strength));
}

/// In a closed tube the stress along it is the mean of the hoop stress and of the pressure on the wall, so the von Mises stress is √3 times
/// the largest shear stress, which is p·b² / (b² − a²) at the bore. 25 mm and 20 mm outside and inside: √3·p·625 / 225.
#[test]
fn a_closed_tube_by_its_shear_alone() {
    let head = STRESS.split("[Stress at a point]").next().unwrap();
    let tube = format!("{head}[Tube under pressure]\nx [d] = 50 mm\nx [t] = 5 mm\nx [p] = 20 MPa\nx [ends] = Closed\nx [change] = Steady\nx [limit yield] = 2\n\nend of the sheet\n");
    let safety = |p: f64| 235. / (3f64.sqrt() * p * 625. / 225.);
    let what = "Safety factor, yield";
    least(&tube, "limit yield", what, safety(20.));
    let psi = format!("{} psi", 20e6 / (LBF / 0.0254 / 0.0254));
    for p in ["20 MPa", "200 bar", "20000 kPa", "0,02 GPa", psi.as_str()] {
        let j = judge(&tube, &[("p", p)]);
        near(value(&j, "yield"), safety(20.), 1e-9);
        is(&j, what, Answer::Held);
    }
    assert!(safety(30.) < 1.7);
    is(&judge(&tube, &[("p", "300 bar")]), what, Answer::Crossed);
    for p in ["", "200 N", "200 mm", "20,000 kPa"] {
        assert!(!held(&judge(&tube, &[("p", p)]), what), "{p}");
    }
}

/// A cut through the point is turned in steps of a twentieth of a degree, and the largest and the smallest stress on it are kept. The
/// third one is the free surface, 0. Between two steps a part of less than 1e-6 is missed.
#[test]
fn the_stress_at_a_point_by_turning_a_cut() {
    let worst = |sx: f64, sy: f64, t: f64| {
        let on = (0..3600).map(|n| (n as f64 / 20.).to_radians()).map(|a| sx * a.cos().powi(2) + sy * a.sin().powi(2) + 2. * t * a.sin() * a.cos());
        let (high, low) = on.fold((f64::MIN, f64::MAX), |(h, l), s| (h.max(s), l.min(s)));
        let mises = (((high - low).powi(2) + high * high + low * low) / 2.).sqrt();
        (235. / mises, 235. / (high.max(0.) - low.min(0.)))
    };
    let text = with(STRESS, &[("sx", "120 MPa"), ("sy", "40 MPa"), ("txy", "50 MPa"), ("limit yield", "1.5"), ("limit tresca", "1.5")]);
    let (mises, tresca) = ("Safety factor, yield (von Mises)", "Safety factor, yield (maximum shear");
    let good = judge(&text, &[]);
    let (m, t) = worst(120., 40., 50.);
    near(value(&good, "yield"), m, 1e-5);
    near(value(&good, "tresca"), t, 1e-5);
    least(&text, "limit yield", mises, m);
    least(&text, "limit tresca", tresca, t);
    // The same numbers with one sign lost.
    let bad = judge(&text, &[("sy", "-40 MPa")]);
    let (m, t) = worst(120., -40., 50.);
    near(value(&bad, "yield"), m, 1e-5);
    near(value(&bad, "tresca"), t, 1e-5);
    is(&bad, mises, Answer::Crossed);
    is(&bad, tresca, Answer::Crossed);
    for key in ["sx", "sy", "txy"] {
        let j = judge(&text, &[(key, "")]);
        assert!(!held(&j, mises) && !held(&j, tresca), "{key}");
    }
}

/// The arm of the sample, 30 x 50 mm with a wall of 3 mm, cut into flat strips for its stiffness and into 2000 short pieces along it. Each
/// piece bends by its own moment, and the slope and the way add up from the wall to the free end.
#[test]
fn an_arm_bends_by_the_sum_of_its_short_pieces() {
    let strips = 5000;
    let dy = 50. / strips as f64;
    let i: f64 = (0..strips).map(|n| -25. + (n as f64 + 0.5) * dy).map(|y| if y.abs() > 22. { 30. * y * y * dy } else { 6. * y * y * dy }).sum();
    let pieces = 2000;
    let dx = 600. / pieces as f64;
    let (mut slope, mut way) = (0., 0.);
    for n in 0..pieces {
        let bends = 590. * (600. - (n as f64 + 0.5) * dx) / (210e3 * i) * dx;
        way += (slope + bends / 2.) * dx;
        slope += bends;
    }
    let text = with(SHEET, &[("weight", "Do not allow for it: already in the load, or the beam is vertical")]);
    let j = judge(&text, &[]);
    near(value(&j, "bend"), way / 1e3, 1e-5);
    near(value(&j, "stress"), 590. * 600. * 25. / i * 1e6, 1e-5);
    // The sheet leaves room for the shear that both sums neglect, 1 % here by F·L / (G·A) with the two upright walls. So 2 % passes.
    is(&judge(&text, &[("limit bend", &format!("{} mm", way * 1.02))]), "Deflection", Answer::Held);
    is(&judge(&text, &[("limit bend", &format!("{} mm", way * 0.99))]), "Deflection", Answer::Crossed);
    assert!(!held(&judge(&text, &[("limit bend", &format!("{} N", way * 1.02))]), "Deflection"));
}

/// A line of a sheet with its value in inches, pounds, minutes or hertz, and a comma for the point.
fn other_unit(line: &str) -> String {
    let same = || line.to_string();
    let Some((key, (number, unit))) = line.split_once(" = ").and_then(|(k, v)| Some((k, v.split_once(' ')?))) else { return same() };
    let Ok(v) = number.parse::<f64>() else { return same() };
    let (to, by) = match unit {
        "mm" => ("in", 1. / 25.4),
        "N" => ("lbf", 1. / LBF),
        "kN" => ("lbf", 1e3 / LBF),
        "MPa" => ("ksi", 1e6 * 0.0254 * 0.0254 / LBF / 1e3),
        "GPa" => ("psi", 1e9 * 0.0254 * 0.0254 / LBF),
        "N·m" => ("lbf·in", 1. / LBF / 0.0254),
        "N·mm" => ("lbf·in", 1. / LBF / 25.4),
        "N/mm" => ("lbf/in", 25.4 / LBF),
        "h" => ("min", 60.),
        "rpm" => ("Hz", 1. / 60.),
        _ => return same(),
    };
    format!("{key} = {} {to}", (v * by).to_string().replace('.', ","))
}

/// Each calculation of the sheet in other units and with its lines from the last to the first, and Windows line ends for all.
fn dressed(text: &str) -> String {
    let (mut all, mut own, mut inside) = (Vec::<String>::new(), Vec::<String>::new(), false);
    for l in text.lines() {
        if l.starts_with('[') || l.starts_with("end of the sheet") {
            own.reverse();
            all.append(&mut own);
            inside = true;
            all.push(l.to_string());
        } else if inside {
            own.push(other_unit(l));
        } else {
            all.push(l.to_string());
        }
    }
    all.join("\r\n") + "\r\n"
}

#[test]
fn a_sheet_in_inches_and_in_another_order_says_the_same() {
    let (mut pass, mut fail) = (0, 0);
    for text in [SHEET, STRESS, WELD, PRESS, TAP, SPRING, BEARING, TIRED, CASES, PULL, WIND] {
        let other = dressed(text);
        // Only the boxes: a note may end with "120 mm".
        assert!(other.lines().filter(|l| l.contains("] = ")).all(|l| ![" mm", " N", " kN", " MPa"].iter().any(|u| l.ends_with(*u))), "{other}");
        let (a, b) = (Sheet::read(text.as_bytes()).unwrap(), Sheet::read(other.as_bytes()).unwrap());
        assert_eq!(a.checks.len(), b.checks.len());
        for n in 0..a.checks.len() {
            let (a, b) = (a.judge(n), b.judge(n));
            assert_eq!((&a.refused, &b.refused), (&None, &None));
            assert_eq!(a.outs.len(), b.outs.len());
            for (x, y) in a.outs.iter().zip(&b.outs) {
                assert_eq!(x.id, y.id);
                // Only the last digits of the unit factors differ.
                assert!((x.value - y.value).abs() <= 1e-9 * x.value.abs(), "{}: {} and {}", x.id, x.value, y.value);
            }
            assert_eq!(a.verdicts.len(), b.verdicts.len());
            for (x, y) in a.verdicts.iter().zip(&b.verdicts) {
                assert_eq!(x.what, y.what);
                assert_eq!(std::mem::discriminant(&x.answer), std::mem::discriminant(&y.answer), "{x:?} and {y:?}");
                pass += usize::from(x.answer == Answer::Held);
                fail += usize::from(x.answer == Answer::Crossed);
            }
        }
    }
    assert!(pass > 0 && fail > 0, "{pass} and {fail}");
}

/// A plate of 100 x 50 x 20 mm and a cube of 40 mm beside it.
fn two_boxes() -> String {
    let pieces = [Piece { name: "Plate", size: [100., 50., 20.], density: None }, Piece { name: "Cube", size: [40., 40., 40.], density: None }];
    let put = |piece, at| Put { piece, at, z: [0., 0., 1.], x: [1., 0., 0.] };
    boxes(&pieces, &[Group { name: "both", puts: vec![put(0, [0.; 3]), put(1, [200., 0., 0.])] }])
}

/// 100 cm³ of steel at 7.85 g and 64 cm³ of aluminum at 2.7 g: 785 g and 172.8 g.
#[test]
fn a_densities_list_in_other_clothes_weighs_the_same() {
    let step = two_boxes();
    // g/cm³ in pounds for a cubic inch.
    let lb = |d: f64| (d * 2.54f64.powi(3) / 453.592_37).to_string();
    let lists = [
        "part,density\nPlate,7.85 g/cm3\nCube,2.7 g/cm3\nend of the densities\n".to_string(),
        "density;part\r\n2,7 g/cm3;Cube\r\n7,85 g/cm3;Plate\r\nend of the densities\r\n".to_string(),
        "part\tdensity\nCube\t2700 kg/m3\nPlate\t7850 kg/m3\nend of the densities\n".to_string(),
        format!("part;density\r\nPlate;{} lb/in3\r\nCube;{} lb/in3\r\nend of the densities\r\n", lb(7.85).replace('.', ","), lb(2.7).replace('.', ",")),
    ];
    for list in &lists {
        let r = roll("both.step", &step, Some(("list.csv", list.as_str()))).unwrap();
        assert_eq!((r.whole(), r.exit_code()), (true, 0), "{list}{}", r.text());
        near(r.mass, 0.785 + 0.1728, 1e-9);
        // Along x the plate has its middle at 50 mm and the cube at 220 mm.
        near(r.centre.unwrap()[0], (0.785 * 50. + 0.1728 * 220.) / 0.9578, 1e-9);
    }
}

#[test]
fn a_densities_list_with_a_hole_in_it_is_no_whole_mass() {
    let step = two_boxes();
    let ends = "end of the densities\n";
    for rows in ["Plate,7.85 g/cm3\n", "Plate,7.85 g/cm3\nCube,\n", "Plate,7.85 g/cm3\nCube,2.7\n", "Plate,7.85 g/cm3\nCube,2.7 kg\n", "Plate,7.85 g/cm3\nCube,0 g/cm3\n"] {
        let list = format!("part,density\n{rows}{ends}");
        let r = roll("both.step", &step, Some(("list.csv", list.as_str()))).unwrap();
        assert_eq!((r.whole(), r.exit_code()), (false, 5), "{rows}{}", r.text());
    }
    // A decimal comma in a list with commas makes one cell more, and a cut list has lost its last line.
    for list in [format!("part,density\nPlate,7,85 g/cm3\nCube,2,7 g/cm3\n{ends}"), "part,density\nPlate,7.85 g/cm3\nCube,2.7 g/cm3\n".to_string()] {
        assert!(roll("both.step", &step, Some(("list.csv", list.as_str()))).is_err(), "{list}");
    }
}

/// "0 5 mm" and "0 500 mm" are a 0.5 that lost its point. Only groups of three digits stand between thousands, and none begins with "0 ".
#[test]
fn a_limit_that_lost_its_point_is_no_larger_limit() {
    near(value(&judge(TAP, &[("load", "8 000 N")]), "holds"), value(&judge(TAP, &[("load", "8 kN")]), "holds"), 1e-12);
    // 300 N in the middle of the shelf beam move it by more than 0.5 mm.
    let bends = "Largest deflection of all cases";
    is(&judge(CASES, &[("limit bend", "0.5 mm")]), bends, Answer::Crossed);
    for limit in ["0 5 mm", "1 5 mm", "0 500 mm"] {
        let j = judge(CASES, &[("limit bend", limit)]);
        assert!(!held(&j, bends), "\"{limit}\": {:?}", of(&j, bends));
    }
}

/// "1 1/mm" was read as 11 mm, and the arm that bends 1.4 mm passed.
#[test]
fn a_limit_in_one_over_a_length_is_no_length() {
    is(&judge(SHEET, &[("limit bend", "1 mm")]), "Deflection", Answer::Crossed);
    for limit in ["1 1/mm", "1 1/ in", "5 /mm"] {
        let j = judge(SHEET, &[("limit bend", limit)]);
        assert!(!held(&j, "Deflection"), "\"{limit}\": {:?}", of(&j, "Deflection"));
    }
}

/// Turns a minute as makers and drawings write them, all for 1000 rpm.
#[test]
fn a_speed_in_one_over_minutes_is_a_speed() {
    for speed in ["1000 rpm", "1000 min-1", "1000 min^-1", "1000 1/min"] {
        let j = judge(&bearing(), &[("turns", speed)]);
        assert_eq!(j.refused, None, "\"{speed}\"");
        near(value(&j, "life"), 64e6 / 1000. * 60., 1e-9);
        is(&j, LIFE, Answer::Held);
    }
}

/// A speed in 1/s can be in turns or in radians, so nothing is worked out from it.
#[test]
fn a_speed_in_one_over_seconds_is_not_checked() {
    for speed in ["16 1/s", "16 /s", "16 s^-1", "16 s-1"] {
        let j = judge(&bearing(), &[("turns", speed)]);
        assert!(j.refused.as_ref().is_some_and(|e| e.contains("turns or radians")), "\"{speed}\": {:?}", j.refused);
        assert!(!held(&j, LIFE), "\"{speed}\"");
    }
}
