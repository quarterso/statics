//! Known answers worked out a second time in a simpler way than the app does it, or from a formula or a table that is named at the test.
//! Then the same case in other clothes, which must not matter, and with something spoiled, which must never pass. All values are made up
//! here where no source is named.

mod on_paper;

use on_paper::*;
use quarter_report::limits::Answer;
use quarter_solid::step::boxes::{boxes, Group, Piece, Put};
use statics::margins::Say;
use statics::mass::roll;
use statics::sample::{GAP, PRESS, PULL, STRESS, TAP, WIND};
use statics::sheet::{Judged, Sheet};
use std::f64::consts::PI;

/// One pound-force in newtons, by its definition: 0.45359237 kg at 9.80665 m/s².
const LBF: f64 = 0.453_592_37 * 9.806_65;
/// One inch in metres.
const INCH: f64 = 0.0254;
/// Half a percent beside a limit is "too close to call", so a limit is put just outside of that.
const BESIDE: f64 = 0.006;

fn held(j: &Judged, what: &str) -> bool {
    of(j, what).answer == Answer::Held
}

#[track_caller]
fn is(j: &Judged, what: &str, answer: Answer) {
    assert_eq!(of(j, what).answer, answer, "{:?}", of(j, what));
}

#[track_caller]
fn open(j: &Judged, what: &str) {
    assert!(matches!(of(j, what).answer, Answer::NotChecked(_)), "{:?}", of(j, what));
}

/// A least value just under what the hand sum gives passes, and just over it fails.
#[track_caller]
fn least(text: &str, limit: &str, what: &str, worth: f64, unit: &str) {
    is(&judge(text, &[(limit, &format!("{}{unit}", worth * (1. - BESIDE)))]), what, Answer::Held);
    is(&judge(text, &[(limit, &format!("{}{unit}", worth * (1. + BESIDE)))]), what, Answer::Crossed);
}

/// A largest value just over what the hand sum gives passes, and just under it fails.
#[track_caller]
fn most(text: &str, limit: &str, what: &str, worth: f64, unit: &str) {
    is(&judge(text, &[(limit, &format!("{}{unit}", worth * (1. + BESIDE)))]), what, Answer::Held);
    is(&judge(text, &[(limit, &format!("{}{unit}", worth * (1. - BESIDE)))]), what, Answer::Crossed);
}

/// With one box spoiled at a time none of these limits is held.
#[track_caller]
fn never(text: &str, spoiled: &[(&str, &str)], whats: &[&str]) {
    for one in spoiled {
        let j = judge(text, &[*one]);
        for what in whats {
            assert!(!held(&j, what), "{one:?}: {:?}", of(&j, what));
        }
    }
}

/// A sheet with values that were worked out here.
fn changed(text: &str, changes: &[(&str, String)]) -> String {
    changes.iter().fold(text.to_string(), |t, (k, v)| with(&t, &[(*k, v.as_str())]))
}

/// The same sheet with the line ends of Windows.
fn windows(text: &str) -> Judged {
    Sheet::read(text.replace('\n', "\r\n").as_bytes()).unwrap().judge(0)
}

/// The place where `past` turns from false to true, by halving.
fn turning(mut low: f64, mut high: f64, past: impl Fn(f64) -> bool) -> f64 {
    for _ in 0..100 {
        let mid = (low + high) / 2.;
        if past(mid) { high = mid } else { low = mid }
    }
    (low + high) / 2.
}

/// A command by its own entry: its exit code.
fn code(cli: fn(&[String]) -> (String, String, i32), args: &[&str]) -> i32 {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    cli(&args).2
}

// ---------- a bolt group

const FIVE: &str = "Statics check sheet 1\n\ntitle = Bracket\ncompany =\nby =\n\n[Bolted joint]\nname = Bolts\nfrom =\nx [thread] = M12\nx [class] = 8.8\nx [torque] = 70 N·m\nx [k] = 0.2\nx [mu] = 0.15\nx [share] = 0.2\nx [scatter] = 0.25\nx [change] = Steady\nx [heat] = Not included\nx [layout] = By their places: 5 bolts\n";

/// The sheet of a bracket on five bolts. The places are in mm, the force in N and the moment in N·mm.
fn bracket(at: &[[f64; 2]; 5], load: [f64; 3], point: [f64; 3], turn: [f64; 3], inches: bool) -> String {
    let long = |v: f64| if inches { format!("{} in", v / 25.4) } else { format!("{v} mm") };
    let force = |v: f64| if inches { format!("{} lbf", v / LBF) } else { format!("{v} N") };
    let moment = |v: f64| if inches { format!("{} lbf*in", v / 1000. / (LBF * INCH)) } else { format!("{} N·m", v / 1000.) };
    let mut t = FIVE.to_string();
    for (n, [x, y]) in at.iter().enumerate() {
        t += &format!("x [x{}] = {}\nx [y{}] = {}\n", n + 1, long(*x), n + 1, long(*y));
    }
    for (n, axis) in ["x", "y", "z"].iter().enumerate() {
        t += &format!("x [f{axis}] = {}\nx [p{axis}] = {}\nx [m{axis}] = {}\n", force(load[n]), long(point[n]), moment(turn[n]));
    }
    t + "\nend of the sheet\n"
}

/// Three equations with three unknowns, by Cramer's rule.
fn three(a: [[f64; 3]; 3], b: [f64; 3]) -> [f64; 3] {
    let det = |m: [[f64; 3]; 3]| m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    [0, 1, 2].map(|k| {
        let mut m = a;
        m.iter_mut().zip(b).for_each(|(row, v)| row[k] = v);
        det(m) / det(a)
    })
}

/// The pull and the shear load of each bolt from the balance of forces and moments about the corner that is measured from, and not about
/// the middle of the bolts. A stiff bracket lifts evenly, so the pull is c + a·x + b·y. In its plane it slides by u and v and turns by w.
fn balance(at: &[[f64; 2]; 5], [fx, fy, fz]: [f64; 3], [px, py, pz]: [f64; 3], [mx, my, mz]: [f64; 3]) -> Vec<(f64, f64)> {
    let sum = |of: fn(&[f64; 2]) -> f64| at.iter().map(of).sum::<f64>();
    let (n, sx, sy) = (5., sum(|p| p[0]), sum(|p| p[1]));
    let (xx, yy, xy) = (sum(|p| p[0] * p[0]), sum(|p| p[1] * p[1]), sum(|p| p[0] * p[1]));
    let [c, a, b] = three([[n, sx, sy], [sy, xy, yy], [sx, xx, xy]], [fz, mx + py * fz - pz * fy, px * fz - pz * fx - my]);
    let [u, v, w] = three([[n, 0., -sy], [0., n, sx], [-sy, sx, xx + yy]], [fx, fy, mz + px * fy - py * fx]);
    at.iter().map(|[x, y]| (c + a * x + b * y, (u - w * y).hypot(v + w * x))).collect()
}

/// 70 N·m at K = 0.2 are 29 167 N in an M12 bolt, 21 875 N with 25 % scatter, and 18 958 N when the metal has settled by a tenth of the
/// nominal preload. The upper bolts have the pull, and another bolt than the one with the largest shear load slips first.
#[test]
fn a_bolt_group_by_the_balance_of_forces() {
    let at = [[0., 0.], [70., 10.], [95., 60.], [40., 90.], [-10., 55.]];
    let (load, point, turn) = ([3e3, -4e3, 6e3], [60., 30., 120.], [50e3, -80e3, 150e3]);
    let text = bracket(&at, load, point, turn, false);
    let bolts = balance(&at, load, point, turn);
    let pull = bolts.iter().map(|b| b.0).fold(0., f64::max);
    let push = bolts.iter().map(|b| b.1).fold(0., f64::max);
    let j = judge(&text, &[]);
    near(value(&j, "pull"), pull, 1e-9);
    near(value(&j, "push"), push, 1e-9);

    let preload = 70. / (0.2 * 0.012);
    let left = |gone: f64| preload * (0.75 - gone);
    let opens = |gone: f64| left(gone) / (0.8 * pull);
    let slips = |gone: f64| bolts.iter().map(|b| 0.15 * (left(gone) - 0.8 * b.0.max(0.)) / b.1).fold(f64::INFINITY, f64::min);
    let (separation, slip) = ("Safety factor, joint separation", "Safety factor, joint slip");
    near(value(&j, "open"), opens(0.), 1e-9);
    near(value(&j, "slip"), slips(0.), 1e-9);
    // Under the settled value it passes, over the value of the day it was tightened it fails, and between the two nobody can say.
    for (limit, what, sure, over) in [("limit open", separation, opens(0.1), opens(0.)), ("limit slip", slip, slips(0.1), slips(0.))] {
        let at = |v: f64| judge(&text, &[(limit, &v.to_string())]);
        is(&at(sure * (1. - BESIDE)), what, Answer::Held);
        open(&at((sure + over) / 2.), what);
        is(&at(over * (1. + BESIDE)), what, Answer::Crossed);
    }

    let limits = [("limit open", (opens(0.1) * (1. - BESIDE)).to_string()), ("limit slip", (slips(0.1) * (1. - BESIDE)).to_string())];
    let turned = [2, 4, 0, 3, 1].map(|n| at[n]);
    let moved = at.map(|[x, y]| [x + 200., y - 35.]);
    for same in [bracket(&turned, load, point, turn, false), bracket(&moved, load, [260., -5., 120.], turn, false), bracket(&at, load, point, turn, true)] {
        let j = windows(&changed(&same, &limits));
        near(value(&j, "open"), opens(0.), 1e-9);
        near(value(&j, "slip"), slips(0.), 1e-9);
        is(&j, separation, Answer::Held);
        is(&j, slip, Answer::Held);
    }
    // No place, a place on top of another bolt, a value of another kind, and one bad reading: ten times the pull.
    let good = changed(&text, &limits);
    never(&good, &[("y3", ""), ("x5", "n/a"), ("x2", "10 N"), ("x2", "0.5 mm"), ("px", ""), ("fz", ""), ("mz", ""), ("torque", ""), ("fz", "60 kN")], &[separation, slip]);
}

// ---------- a bolt under a load that changes

const TIRED_BOLT: &str = "statics bolt fatigue 1\ntitle = cover\nstress area = 84.3 mm2\npreload = 34 kN\njoint factor = 0.25\nload max = 36 kN\nload min = 2 kN\nultimate strength = 830 MPa\nendurance strength = 129 MPa\nproof strength = 600 MPa\nrequired factor = 1\nend of the bolt\n";

/// The code of the whole file, and what is said of the fatigue.
fn tired(text: &str) -> (i32, Say) {
    let j = statics::boltfatigue::run(text).unwrap();
    (j.code(), j.check("fatigue factor").unwrap().say)
}

/// Both loads are made larger, step by step, until the two stresses reach the Goodman line: σa/Se + σm/Sut = 1. That many times the load
/// is the safety factor. The endurance strength of 129 MPa is that of class 8.8 in Shigley, table 8-17.
#[test]
fn a_bolt_is_tired_when_the_grown_load_reaches_the_goodman_line() {
    let times = turning(1., 10., |by| {
        let stress = |load: f64| (34e3 + 0.25 * load * by) / 84.3;
        let (top, bottom) = (stress(36e3), stress(2e3));
        (top - bottom) / 2. / 129. + (top + bottom) / 2. / 830. > 1.
    });
    assert!((1.05..1.17).contains(&times), "the fatigue has to be the first of the three: {times}");
    let wants = |text: &str, factor: f64| with(text, &[("required factor", &factor.to_string())]);
    let ksi = 1000. * LBF / INCH / INCH;
    let pounds = changed(TIRED_BOLT, &[
        ("stress area", format!("{} in2", 84.3 / 645.16)), ("preload", format!("{} lbf", 34e3 / LBF)), ("load max", format!("{} lbf", 36e3 / LBF)), ("load min", format!("{} lbf", 2e3 / LBF)),
        ("ultimate strength", format!("{} ksi", 830e6 / ksi)), ("endurance strength", format!("{} ksi", 129e6 / ksi)), ("proof strength", format!("{} ksi", 600e6 / ksi)),
    ]).replace('\n', "\r\n");
    for text in [TIRED_BOLT, pounds.as_str()] {
        assert_eq!(tired(&wants(text, times * (1. - 1e-6))), (0, Say::Pass));
        assert_eq!(tired(&wants(text, times * (1. + 1e-6))), (3, Say::Fail));
    }
    // The file itself with its line ends, which `with` would take away.
    assert_eq!(tired(&pounds), (0, Say::Pass));

    // 45 kN is one bad reading. At 50 kN the parts have to give 37.5 kN of their 34 kN: the joint opens, and nothing is said of fatigue.
    let good = wants(TIRED_BOLT, 1.1);
    assert_eq!(tired(&good), (0, Say::Pass));
    assert_eq!(tired(&with(&good, &[("load max", "45 kN")])), (3, Say::Fail));
    assert_eq!(tired(&with(&good, &[("load max", "50 kN")])), (3, Say::NotChecked));
    // Without a required factor nothing passes.
    assert_eq!(tired(&TIRED_BOLT.replace("required factor = 1\n", "")), (5, Say::NotChecked));
    for (key, text) in [("stress area", ""), ("preload", "34"), ("preload", "34,000 N"), ("joint factor", ""), ("load min", ""), ("load max", "36 kg"), ("endurance strength", ""), ("endurance strength", "830 MPa")] {
        assert!(statics::boltfatigue::run(&with(&good, &[(key, text)])).is_err(), "{key} = \"{text}\"");
    }
    assert!(statics::boltfatigue::run(&good.replace("end of the bolt\n", "")).is_err());
}

// ---------- a press fit

/// A thick ring that is pressed on one side and free on the other, by its own equations and not by Lamé's formula. It starts at the free
/// side and goes on in small steps: dσr/dr = (σt − σr)/r and du/dr = (σr − ν·σt)/E, with σt = E·u/r + ν·σr. For a contact pressure of 1 it
/// gives how far the pressed side moves, the hoop stress there, and the hoop stress on the free side.
fn ring(free: f64, pressed: f64, e: f64, nu: f64) -> [f64; 3] {
    let hoop = |r: f64, [s, u]: [f64; 2]| e * u / r + nu * s;
    let slope = |r: f64, at: [f64; 2]| [(hoop(r, at) - at[0]) / r, (at[0] - nu * hoop(r, at)) / e];
    let add = |at: [f64; 2], by: [f64; 2], step: f64| [at[0] + by[0] * step, at[1] + by[1] * step];
    let steps = 400;
    let h = (pressed - free) / f64::from(steps);
    let mut at = [0., free];
    for n in 0..steps {
        let r = free + f64::from(n) * h;
        let a = slope(r, at);
        let b = slope(r + h / 2., add(at, a, h / 2.));
        let c = slope(r + h / 2., add(at, b, h / 2.));
        let d = slope(r + h, add(at, c, h));
        at = [0, 1].map(|k| at[k] + h / 6. * (a[k] + 2. * b[k] + 2. * c[k] + d[k]));
    }
    let pressure = -at[0];
    [at[1] / pressure, hoop(pressed, at) / pressure, e / pressure]
}

/// A hub of 80 mm on a hollow shaft of 40 and 20 mm. The hub gets wider and the shaft narrower, together by half of the interference.
/// The smallest interference holds the fit and the largest one stresses it.
#[test]
fn a_press_fit_by_the_equations_of_its_two_rings() {
    let (e, nu) = (206e9, 0.3);
    let (hub, shaft) = (ring(0.040, 0.020, e, nu), ring(0.010, 0.020, e, nu));
    let pressure = |interference: f64| interference / 2. / (hub[0] - shaft[0]);
    let mises = |radial: f64, hoop: f64| (radial * radial - radial * hoop + hoop * hoop).sqrt();
    let worst = mises(-1., hub[1]).max(mises(-1., shaft[1])).max(shaft[2].abs());
    let yields = 355e6 / (worst * pressure(0.05e-3));
    // The friction all round the shaft against 300 N·m.
    let slips = 0.12 * pressure(0.03e-3) * PI * 0.040 * 0.050 * 0.020 / 300.;

    let turned = with(PRESS, &[
        ("material", "Steel of the test"), ("source", "Certificate 1"), ("E", "206 GPa"), ("yield", "355 MPa"), ("d", "40 mm"), ("l", "50 mm"), ("od", "80 mm"), ("di", "20 mm"), ("dd", "0.03 mm"), ("dx", "0.05 mm"),
        ("tq", "300 N·m"), ("limit slip", "1.5"), ("limit yield", "1.2"), ("limit push", ""),
    ]);
    // The torque stresses the shaft too, which the sheet counts apart, so the stress by the fit alone is without it.
    let still = with(&turned, &[("tq", ""), ("limit slip", "")]);
    let (yielding, slipping) = ("Safety factor, yield", "Safety factor, slip of the fit");
    let j = judge(&still, &[]);
    near(value(&j, "pressure"), pressure(0.05e-3), 1e-8);
    near(value(&j, "held"), pressure(0.03e-3), 1e-8);
    near(value(&j, "yield"), yields, 1e-8);
    near(value(&judge(&turned, &[]), "slip"), slips, 1e-8);
    least(&still, "limit yield", yielding, yields, "");
    least(&turned, "limit slip", slipping, slips, "");

    let ksi = 1000. * LBF / INCH / INCH;
    let inch = |mm: f64| format!("{} in", mm / 25.4);
    let inches = changed(&turned, &[("E", format!("{} ksi", 206e9 / ksi)), ("yield", format!("{} ksi", 355e6 / ksi)), ("d", inch(40.)), ("l", inch(50.)), ("od", inch(80.)), ("di", inch(20.)), ("dd", inch(0.03)), ("dx", inch(0.05)), ("tq", format!("{} lbf*in", 300. / (LBF * INCH)))]);
    let commas = with(&turned, &[("dd", "0,03 mm"), ("dx", "0,05 mm"), ("l", "5,0 cm"), ("tq", "0,3 kN·m")]);
    for same in [inches, commas] {
        near(value(&windows(&same), "slip"), slips, 1e-8);
        is(&windows(&same), slipping, Answer::Held);
        let still = with(&same, &[("tq", ""), ("limit slip", "")]);
        near(value(&windows(&still), "yield"), yields, 1e-8);
        is(&windows(&still), yielding, Answer::Held);
    }
    // One bad reading at each end of the range, and what is not there.
    is(&judge(&still, &[("dx", "0.1 mm")]), yielding, Answer::Crossed);
    is(&judge(&turned, &[("dd", "0.005 mm")]), slipping, Answer::Crossed);
    let spoiled = [("d", ""), ("od", ""), ("l", ""), ("dd", ""), ("dd", "0.03 kg"), ("dx", "0.02 mm"), ("E", ""), ("yield", ""), ("od", "40 mm")];
    never(&still, &spoiled, &[yielding]);
    never(&turned, &spoiled, &[slipping]);
    never(&turned, &[("mu", ""), ("mu", "12")], &[slipping]);
}

// ---------- springs

/// The stress at the inside of a round wire that is bent round a radius, by the theory of curved beams (Winkler, as in Shigley, table 3-4):
/// the neutral line of a round section is at (R + √(R² − c²)) / 2. The app has a short formula for the same factor.
fn curved(moment: f64, radius: f64, wire: f64) -> f64 {
    let c = wire / 2.;
    let neutral = (radius + (radius * radius - c * c).sqrt()) / 2.;
    let inside = radius - c;
    moment * (neutral - inside) / (PI * c * c * (radius - neutral) * inside)
}

/// The wire of the sample is a straight bar of π·D·N that the moment bends, and each leg turns like a third of its length. Shigley takes
/// 10.8 in place of 32/π for the rubbing of the coils. The wire keeps its length, so with more turns the coils get narrower.
/// Music wire yields in bending at 0.78 of its tensile strength (Shigley, ch. 10).
#[test]
fn a_torsion_spring_by_its_curved_wire() {
    let (wire, coil, turns, moment) = (1.5f64, 12., 5.25, 300.);
    let body = PI * coil * turns;
    let twisted = |length: f64| moment * length / (200e3 * PI * wire.powi(4) / 64.) / (2. * PI) * 10.8 / (32. / PI);
    let strength = 0.78 * 1800. / curved(moment, coil / 2., wire);
    let degrees = 360. * twisted(body + (25. + 25.) / 3.);
    let clear = body / (PI * (turns + twisted(body))) - wire - 9.;
    let (bends, angle, room) = ("Safety factor, bending in the wire", "Angle of twist under load, degrees", "Clearance between coils and pin under load");

    let j = judge(WIND, &[]);
    near(value(&j, "strength"), strength, 1e-3);
    near(value(&j, "turn"), degrees, 1e-9);
    near(value(&j, "clear"), clear * 1e-3, 1e-9);
    least(WIND, "limit strength", bends, strength, "");
    most(WIND, "limit turn", angle, degrees, "");
    least(WIND, "limit clear", room, clear, " mm");

    let inch = |mm: f64| format!("{} in", mm / 25.4);
    let inches = changed(WIND, &[("d", inch(1.5)), ("dm", inch(12.)), ("l1", inch(25.)), ("l2", inch(25.)), ("pin", inch(9.)), ("m", format!("{} lbf*in", 0.3 / (LBF * INCH))), ("e", format!("{} psi", 200e9 / (LBF / INCH / INCH))), ("su", format!("{} psi", 1800e6 / (LBF / INCH / INCH)))]);
    let commas = with(WIND, &[("d", "1,5 mm"), ("dm", "1,2 cm"), ("n", "5,25"), ("m", "0,3 N·m"), ("su", "1,8 GPa")]);
    for same in [inches, commas] {
        let j = windows(&same);
        near(value(&j, "turn"), degrees, 1e-9);
        for what in [bends, angle, room] {
            is(&j, what, Answer::Held);
        }
    }
    // Twice the moment is one bad reading. A pin of 10.4 mm fits before the load and not under it.
    is(&judge(WIND, &[("m", "600 N·mm")]), bends, Answer::Crossed);
    is(&judge(WIND, &[("m", "600 N·mm")]), angle, Answer::Crossed);
    let tight = judge(WIND, &[("pin", "10.4 mm")]);
    is(&tight, room, Answer::Crossed);
    assert!(!held(&tight, bends) && !held(&tight, angle), "{:?}", tight.verdicts);
    never(WIND, &[("d", ""), ("dm", ""), ("n", ""), ("l1", ""), ("m", ""), ("m", "300 N"), ("e", ""), ("su", ""), ("wire", "Not stated"), ("way", "Not stated"), ("way", "Opens them")], &[bends]);
    never(WIND, &[("pin", ""), ("pin", "9 N"), ("dm", ""), ("m", "")], &[room]);
}

/// The hook of an extension spring is a wire that is bent round r1 by the load at half the coil, and pulled by it. It may have 0.75 of
/// the tensile strength (Shigley, ch. 10). With a wide side bend the hook is the weakest place.
#[test]
fn the_hook_of_an_extension_spring_by_its_curved_wire() {
    let hook = |load: f64, radius: f64| 0.75 * 1900. / (curved(load * 4.8, radius, 1.2) + load / (PI * 0.36));
    let weakest = "Safety factor, weakest place";
    let text = with(PULL, &[("r2", "4.8 mm"), ("limit weak", "1.4"), ("limit strength", ""), ("limit move", "")]);
    for (radius, typed) in [(4.8, "4.8 mm"), (2.4, "2.4 mm")] {
        let one = with(&text, &[("r1", typed)]);
        let j = judge(&one, &[]);
        near(value(&j, "hook"), hook(30., radius), 1e-3);
        near(value(&j, "weak"), hook(30., radius), 1e-3);
        least(&one, "limit weak", weakest, hook(30., radius), "");
    }
    let inch = |mm: f64| format!("{} in", mm / 25.4);
    let inches = changed(&text, &[("d", inch(1.2)), ("dm", inch(9.6)), ("r1", inch(4.8)), ("r2", inch(4.8)), ("fi", format!("{} lbf", 8. / LBF)), ("f", format!("{} lbf", 30. / LBF)), ("su", format!("{} psi", 1900e6 / (LBF / INCH / INCH)))]);
    for same in [inches, with(&text, &[("d", "1,2 mm"), ("dm", "9,6 mm"), ("f", "0,03 kN"), ("su", "1,9 GPa")])] {
        near(value(&windows(&same), "weak"), hook(30., 4.8), 1e-3);
        is(&windows(&same), weakest, Answer::Held);
    }
    // A sharper hook, a load that was read too low, and a side bend as narrow as the wire: each is weaker than 1.4.
    for bad in [("r1", "2.4 mm"), ("f", "36 N"), ("r2", "1.2 mm")] {
        is(&judge(&text, &[bad]), weakest, Answer::Crossed);
    }
    never(&text, &[("d", ""), ("dm", ""), ("f", ""), ("f", "30 mm"), ("fi", ""), ("r1", "0.5 mm"), ("r2", ""), ("su", ""), ("wire", "Not stated")], &[weakest]);
}

// ---------- a gap with heat

/// A length that grows degree by degree, in mm.
fn grown(length: f64, per_degree: f64, from: i32, to: i32) -> f64 {
    let step = if to > from { 1. } else { -1. };
    (0..(to - from).abs()).map(|_| length * per_degree * step).sum()
}

#[test]
fn a_gap_that_is_warmed_degree_by_degree() {
    let change = |outer: i32, inner: i32| grown(200., 23.6e-6, 20, outer) - grown(200., 12e-6, 20, inner);
    let (warm, cold) = (change(60, 70), change(-40, -40));
    let (small, large) = (0.2 + warm.min(cold).min(0.), 0.3 + warm.max(cold).max(0.));
    let (smallest, largest) = ("Smallest gap, hot or cold", "Largest gap, hot or cold");
    let text = with(GAP, &[("gs", "0.2 mm"), ("gl", "0.3 mm"), ("limit least", &format!("{} mm", small - 0.005)), ("limit most", &format!("{} mm", large + 0.005))]);
    let j = judge(&text, &[]);
    near(value(&j, "least"), small * 1e-3, 1e-9);
    near(value(&j, "most"), large * 1e-3, 1e-9);
    is(&judge(&text, &[("limit least", &format!("{} mm", small + 0.005))]), smallest, Answer::Crossed);
    is(&judge(&text, &[("limit most", &format!("{} mm", large - 0.005))]), largest, Answer::Crossed);
    // One micrometre on the wrong side is too close to call, and never a pass.
    open(&judge(&text, &[("limit least", &format!("{} mm", small + 0.001))]), smallest);
    open(&judge(&text, &[("limit most", &format!("{} mm", large - 0.001))]), largest);

    let swapped = with(&text, &[("to1", "-40 °C"), ("ti1", "-40 °C"), ("to2", "60 °C"), ("ti2", "70 °C")]);
    let inch = |mm: f64| format!("{} in", mm / 25.4);
    let inches = changed(&text, &[("gs", inch(0.2)), ("gl", inch(0.3)), ("lo", inch(200.)), ("li", inch(200.)), ("ao", format!("{} 1/°F", 23.6e-6 * 5. / 9.)), ("ai", format!("{} 1/°F", 12e-6 * 5. / 9.)), ("limit least", inch(small - 0.005)), ("limit most", inch(large + 0.005))]);
    let commas = with(&text, &[("gs", "0,2 mm"), ("gl", "0,3 mm"), ("lo", "0,2 m"), ("ao", "23,6 µm/m/K"), ("ai", "1,2e-5 1/K")]);
    for same in [text.clone(), swapped, inches, commas] {
        let j = windows(&same);
        near(value(&j, "least"), small * 1e-3, 1e-9);
        near(value(&j, "most"), large * 1e-3, 1e-9);
        is(&j, smallest, Answer::Held);
        is(&j, largest, Answer::Held);
    }
    // One temperature that was read 20 degrees off.
    is(&judge(&text, &[("to2", "-60 °C")]), smallest, Answer::Crossed);
    is(&judge(&text, &[("to1", "80 °C")]), largest, Answer::Crossed);
    never(&text, &[("gs", ""), ("gl", ""), ("lo", ""), ("li", "200 N"), ("ao", ""), ("ao", "23.6 mm"), ("ai", ""), ("t0", ""), ("to1", ""), ("ti1", "158 °F"), ("to2", ""), ("ti2", "n/a")], &[smallest, largest]);
}

// ---------- a tolerance chain

/// Name, nominal size, plus and minus in mm, and whether it adds to the gap.
const CHAIN: [(&str, f64, f64, f64, bool); 4] = [("Housing", 30., 0.2, 0., true), ("Bearing A", 10., 0., 0.12, false), ("Spacer", 9.5, 0.05, 0.05, false), ("Bearing B", 10., 0., 0.12, false)];

/// Each of the 16 ways to have every size at one of its two ends is built. The smallest gap is 0.45 mm and the largest 0.99 mm, and the same
/// chain is held to them as a sheet and as a table.
#[test]
fn a_tolerance_chain_by_every_corner_of_it() {
    let gaps: Vec<f64> = (0..16u32).map(|way| CHAIN.iter().enumerate().map(|(n, s)| (if s.4 { 1f64 } else { -1. }) * (s.1 + if way >> n & 1 == 1 { s.2 } else { -s.3 })).sum()).collect();
    let (small, large) = (gaps.iter().copied().fold(f64::INFINITY, f64::min), gaps.iter().copied().fold(f64::NEG_INFINITY, f64::max));
    near(small, 0.45, 1e-9);
    near(large, 0.99, 1e-9);

    let sheet = |order: [usize; 4], long: &dyn Fn(f64) -> String| {
        let rows: String = order.iter().enumerate().map(|(n, k)| (n, CHAIN[*k])).map(|(n, s)| format!("x [size {}] = {} | {} | {} | {} | {}\n", n + 1, s.0, long(s.1), long(s.2), long(s.3), if s.4 { "+1" } else { "-1" })).collect();
        format!("Statics check sheet 1\n\n[Tolerance stack]\nname = Play\nx [gap] = End play\nx [limit least] = {}\nx [limit most] = {}\n{rows}\nend of the sheet\n", long(0.45), long(0.99))
    };
    let (smallest, largest) = ("End play, smallest gap", "End play, largest gap");
    let mm = |v: f64| format!("{v} mm");
    let text = sheet([0, 1, 2, 3], &mm);
    for same in [text.clone(), sheet([2, 0, 3, 1], &mm), sheet([0, 1, 2, 3], &|v| format!("{} in", v / 25.4)), sheet([3, 2, 1, 0], &|v| format!("{} µm", v * 1000.)), sheet([0, 1, 2, 3], &|v| format!("{v} mm").replace('.', ","))] {
        let j = windows(&same);
        near(value(&j, "worst_least"), small * 1e-3, 1e-9);
        near(value(&j, "worst_most"), large * 1e-3, 1e-9);
        is(&j, smallest, Answer::Held);
        is(&j, largest, Answer::Held);
    }
    // A micrometre inside of what the chain can come to.
    is(&judge(&text, &[("limit least", "0.451 mm")]), smallest, Answer::Crossed);
    is(&judge(&text, &[("limit most", "0.989 mm")]), largest, Answer::Crossed);
    let spoiled = ["Spacer | 9.5 mm |  | 0.05 mm | -1", "Spacer |  | 0.05 mm | 0.05 mm | -1", "Spacer | 9.5 mm | 0.05 mm | n/a | -1", "Spacer | 9.5 kg | 0.05 mm | 0.05 mm | -1", "Spacer | 9.5 mm | 0.05 mm | 0.05 mm | "];
    for row in spoiled {
        let j = judge(&text, &[("size 3", row)]);
        assert!(j.refused.is_some() && j.verdicts.iter().all(|v| matches!(v.answer, Answer::NotChecked(_))), "{row}: {:?}", j.verdicts);
    }
    assert!(Sheet::read(text.replace("end of the sheet\n", "").as_bytes()).is_err());

    let room = Room::new("big6-chain");
    let run = |table: &str, least: &str, most: &str| code(statics::tolerance::cli, &[&room.write("sizes.csv", table), "--min", least, "--max", most]);
    let word = |adds: bool| if adds { "adds" } else { "subtracts" };
    let rows: String = CHAIN.iter().map(|s| format!("{},{},{},{},{}\n", s.0, s.1, s.2, s.3, word(s.4))).collect();
    let table = format!("name,nominal (mm),plus (mm),minus (mm),direction\n{rows}end of the sizes\n");
    let other: String = CHAIN.iter().rev().map(|s| format!("{};{};{};{};{}\r\n", word(s.4), s.3 / 25.4, s.0, s.2 / 25.4, s.1 / 25.4)).collect();
    let other = format!("direction;minus (in);name;plus (in);nominal (in)\r\n{other}end of the sizes\r\n");
    for same in [&table, &other] {
        assert_eq!(run(same, "0.45 mm", "0.99 mm"), 0, "{same}");
        assert_eq!(run(same, "0.451 mm", "0.99 mm"), 3, "{same}");
        assert_eq!(run(same, "0.45 mm", "0.989 mm"), 3, "{same}");
    }
    for bad in [table.replace("9.5,0.05,0.05", "9.5,,0.05"), table.replace("9.5,0.05,0.05", "9.5,0.05,n/a"), table.replace("9.5,", "9,5,"), table.replace("nominal (mm)", "nominal"), table.replace("end of the sizes\n", "")] {
        assert_eq!(run(&bad, "0.45 mm", "0.99 mm"), 2, "{bad}");
    }
}

// ---------- a STEP file in inches

/// Boxes in an assembly, each use at its place. The sizes and the places are in inches, and are written `by` times as large.
fn assembled(pieces: &[(&str, [f64; 3])], uses: &[(usize, [f64; 3])], by: f64) -> String {
    let pieces: Vec<Piece> = pieces.iter().map(|p| Piece { name: p.0, size: p.1.map(|v| v * by), density: None }).collect();
    let puts = uses.iter().map(|u| Put { piece: u.0, at: u.1.map(|v| v * by), z: [0., 0., 1.], x: [1., 0., 0.] }).collect();
    boxes(&pieces, &[Group { name: "all", puts }])
}

const MM: &str = "(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))";

/// The same numbers, and the file says that they are inches.
fn as_inches(step: &str) -> String {
    let unit = format!("#99998=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),#99997);\n#99997={MM};\nENDSEC;\nEND-ISO");
    step.replacen(MM, "(CONVERSION_BASED_UNIT('INCH',#99998)LENGTH_UNIT()NAMED_UNIT(*))", 1).replace("ENDSEC;\nEND-ISO", &unit)
}

/// The same numbers, and the file does not say what they are.
fn without_unit(step: &str) -> String {
    step.replacen(MM, "(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())", 1)
}

/// All in pounds and inches: a plate of 4 · 3 · 0.5 = 6 in³ of aluminum at 0.1 lb/in³ is 0.6 lb, and each of two pins of 2 in³ of steel at
/// 0.284 lb/in³ is 0.568 lb.
#[test]
fn an_assembly_in_inches_weighs_its_pounds() {
    let (parts, uses) = ([("Plate", [4., 3., 0.5]), ("Pin", [1., 1., 2.])], [(0, [0., 0., 0.]), (1, [0., 0., 0.5]), (1, [1., 2., 0.5])]);
    let weighed = [(0.6, [2., 1.5, 0.25]), (0.568, [0.5, 0.5, 1.5]), (0.568, [1.5, 2.5, 1.5])];
    let pounds: f64 = weighed.iter().map(|w| w.0).sum();
    let middle = [0, 1, 2].map(|k| weighed.iter().map(|w| w.0 * w.1[k]).sum::<f64>() / pounds);

    let bare = assembled(&parts, &uses, 1.);
    let (inches, metric) = (as_inches(&bare), assembled(&parts, &uses, 25.4));
    // One pound in a cubic inch is 453.59237 g in 16.387064 cm³.
    let grams = |v: f64| v * 453.592_37 / 16.387_064;
    let lists = [
        "part,density (lb/in3)\nPlate,0.1\nPin,0.284\nend of the densities\n".to_string(),
        format!("part,density (g/cm3)\nPin,{}\nPlate,{}\nend of the densities\n", grams(0.284), grams(0.1)),
        format!("density [kg/m3];part\r\n{};Plate\r\n{};Pin\r\nend of the densities\r\n", grams(0.1) * 1000., grams(0.284) * 1000.).replace('.', ","),
        // A cell with a unit of its own does not take the one of the heading.
        format!("part,density (lb/in3)\nplate,0.1\npin,{} g/cm3\nend of the densities\n", grams(0.284)),
    ];
    for step in [&inches, &metric] {
        for list in &lists {
            let r = roll("all.step", step, Some(("list.csv", list.as_str()))).unwrap();
            assert_eq!((r.whole(), r.exit_code()), (true, 0), "{list}{}", r.text());
            near(r.mass, pounds * 0.453_592_37, 1e-9);
            r.centre.unwrap().iter().zip(middle).for_each(|(is, inch)| near(*is, inch * 25.4, 1e-9));
        }
    }
    // Without a unit of length, without a unit of density, with a hole in the list or with a unit that no solid fits, there is no total.
    let good = lists[0].as_str();
    let open = |step: &str, list: &str| {
        let r = roll("all.step", step, Some(("list.csv", list))).unwrap();
        assert_eq!((r.whole(), r.exit_code()), (false, 5), "{list}{}", r.text());
    };
    open(&without_unit(&bare), good);
    for (from, to) in [("density (lb/in3)", "density"), ("Pin,0.284", "Pin,"), ("Pin,0.284\n", ""), ("Pin,0.284", "Pin,n/a"), ("(lb/in3)", "(lb/ft3)")] {
        open(&inches, &good.replace(from, to));
    }
    for (from, to) in [("(lb/in3)", "(lb)"), ("end of the densities\n", ""), ("Pin,0.284\n", "Pin,0.284\nPin,0.1\n")] {
        assert!(roll("all.step", &inches, Some(("list.csv", good.replace(from, to).as_str()))).is_err(), "{to}");
    }
    let room = Room::new("big6-pounds");
    let list = room.write("list.csv", good);
    assert_eq!(code(statics::mass::cli, &[&room.write("all.step", &inches), "--densities", &list]), 0);
    assert_eq!(code(statics::mass::cli, &[&room.write("bare.step", without_unit(&bare)), "--densities", &list]), 5);
}

/// A post of 1 · 1 · 2 in on a plate of 4 · 3 · 0.5 in: 4 · 3 · 2.5 in in all, which is 101.6 · 76.2 · 63.5 mm.
#[test]
fn an_assembly_in_inches_fits_its_envelope_and_its_post_does_not_clash() {
    let room = Room::new("big6-inches");
    let parts = [("Plate", [4., 3., 0.5]), ("Post", [1., 1., 2.])];
    let at = |height: f64, by: f64| assembled(&parts, &[(0, [0., 0., 0.]), (1, [1., 1., height])], by);
    let bare = room.write("bare.step", without_unit(&at(0.5, 1.)));
    let whole = as_inches(&at(0.5, 1.));
    let cut = room.write("cut.step", &whole[..whole.len() / 2]);
    for (name, step, sunk) in [("inches", whole.clone(), as_inches(&at(0.49, 1.))), ("mm", at(0.5, 25.4), at(0.49, 25.4))] {
        let file = room.write(&format!("{name}.step"), &step);
        let within = |more: &[&str]| code(statics::within::cli, &[&[file.as_str(), "--envelope"][..], more].concat());
        for (envelope, want) in [("4.01 in; 3.01 in; 2.51 in", 0), ("101.8 mm; 76.4 mm; 63.7 mm", 0), ("3.99 in; 3.01 in; 2.51 in", 3), ("4.01 in; 2.99 in; 2.51 in", 3), ("4.01 in; 3.01 in; 2.49 in", 3), ("101.8 mm; 76.4 mm; 63.3 mm", 3), ("4.01; 3.01; 2.51", 2), ("4.01 in; 3.01 in", 2), ("4.01 in; 3.01 in; 2.51 lb", 2)] {
            assert_eq!(within(&[envelope]), want, "{name}: {envelope}");
        }
        // The room is 0.01 in, so a wall at 0.02 in stands in the plate.
        assert_eq!(within(&["4.01 in; 3.01 in; 2.51 in", "--corner", "-0.005 in; -0.005 in; -0.005 in"]), 0, "{name}");
        assert_eq!(within(&["4.01 in; 3.01 in; 2.51 in", "--corner", "0.02 in; -0.005 in; -0.005 in"]), 3, "{name}");
        // On the plate it touches, and a hundredth of an inch lower it stands in it.
        assert_eq!(code(statics::clash::cli, &[file.as_str()]), 0, "{name}");
        assert_eq!(code(statics::clash::cli, &[&room.write(&format!("{name}-sunk.step"), &sunk)]), 3, "{name}");
    }
    for step in [&bare, &cut] {
        assert_ne!(code(statics::within::cli, &[step, "--envelope", "4.01 in; 3.01 in; 2.51 in"]), 0, "{step}");
        assert_ne!(code(statics::clash::cli, &[step]), 0, "{step}");
    }
}

// ---------- a V-n diagram

const VN: &str = "Statics vn 1\nwing loading = 17 lbf/ft2\nsea level density = 1.225 kg/m3\nclmax up = 1.6\nclmax down = 1\nlimit load factor up = 3.8\nlimit load factor down = -1.52\nmanoeuvre speed = 115 kt\ncruise speed = 120 kt\ndive speed = 160 kt\ndensity = 0.0765 lb/ft3\nmean chord = 4.9 ft\nlift curve slope = 4.9\ngust speed at cruise = 50 ft/s\ngust speed at dive = 25 ft/s\npoint = 100 kt at 2\nend of the vn\n";

/// The stall speed in knots as pilots and the older FAR 23 work with it: V² = 295·(W/S)/CL, with W/S in lb/ft².
fn stall(cl: f64) -> f64 {
    (295. * 17. / cl).sqrt()
}

fn vn(text: &str, name: &str) -> (i32, Say) {
    let d = statics::vn::read("a.vn", text, None).unwrap();
    (d.code, d.checks.iter().find(|c| c.name.starts_with(name)).unwrap_or_else(|| panic!("no {name}")).say)
}

/// FAR 23.341(c) as it stood before 2017, in its own units: n = 1 ± Kg·Ude·V·a / (498·W/S), Kg = 0.88·µg / (5.3 + µg) and
/// µg = 2·(W/S) / (ρ·C·a·g), with V in knots, Ude in ft/s and W/S in lb/ft². Its 498 is rounded by about a thousandth.
#[test]
fn a_gust_in_the_units_of_the_far() {
    let mass = 2. * 17. / (0.0765 * 4.9 * 4.9);
    let gust = |speed: f64, knots: f64| 0.88 * mass / (5.3 + mass) * speed * knots * 4.9 / (498. * 17.);
    let metric = changed(VN, &[
        ("wing loading", format!("{} Pa", 17. * LBF / 0.3048 / 0.3048)), ("manoeuvre speed", format!("{} km/h", 115. * 1.852)), ("cruise speed", format!("{} km/h", 120. * 1.852)), ("dive speed", format!("{} m/s", 160. * 1.852 / 3.6)),
        ("density", format!("{} kg/m3", 0.0765 * 0.453_592_37 / 0.3048 / 0.3048 / 0.3048)), ("mean chord", format!("{} m", 4.9 * 0.3048)), ("gust speed at cruise", "15.24 m/s".into()), ("gust speed at dive", "7.62 m/s".into()),
    ]).replace('\n', "\r\n");
    for text in [VN, metric.as_str()] {
        let d = statics::vn::read("a.vn", text, None).unwrap();
        let g = d.gust.clone().unwrap();
        near(g.mass_ratio, mass, 1e-9);
        near(g.dn_cruise, gust(50., 120.), 2e-3);
        near(g.dn_dive, gust(25., 160.), 2e-3);
        near(d.vs_up * 3.6 / 1.852, stall(1.6), 1e-3);
        near(d.vs_dn * 3.6 / 1.852, stall(1.), 1e-3);
        assert_eq!(d.code, 0, "{:?}", d.checks);
    }
    let (up, down, corner) = ("gust at the cruise speed, up", "gust at the cruise speed, down", "manoeuvre speed");
    for (key, what, n) in [("limit load factor up", up, 1. + gust(50., 120.)), ("limit load factor down", down, 1. - gust(50., 120.))] {
        assert_eq!(vn(&with(VN, &[(key, &(n * 1.005).to_string())]), what), (0, Say::Pass), "{key}");
        assert_eq!(vn(&with(VN, &[(key, &(n * 0.995).to_string())]), what), (3, Say::Fail), "{key}");
    }
    // The stall line meets 3.8 g at √3.8 times the stall speed.
    let meets = stall(1.6) * 3.8f64.sqrt();
    assert_eq!(vn(&with(VN, &[("manoeuvre speed", &format!("{} kt", meets * 1.005))]), corner), (0, Say::Pass));
    assert_eq!(vn(&with(VN, &[("manoeuvre speed", &format!("{} kt", meets * 0.995))]), corner), (3, Say::Fail));
    // 50 m/s in place of 50 ft/s, and no gust at all.
    assert_eq!(vn(&with(VN, &[("gust speed at cruise", "50 m/s")]), up), (3, Say::Fail));
    let calm: String = VN.lines().filter(|l| !["density", "mean chord", "lift curve slope", "gust speed"].iter().any(|k| l.starts_with(k))).map(|l| format!("{l}\n")).collect();
    assert_eq!(vn(&calm, up), (5, Say::NotChecked));
    for (key, text) in [("mean chord", ""), ("gust speed at cruise", "50"), ("wing loading", "17"), ("wing loading", "17 lbf"), ("density", "0,0765 lb/ft3"), ("cruise speed", "n/a"), ("limit load factor up", "")] {
        assert!(statics::vn::read("a.vn", &with(VN, &[(key, text)]), None).is_err(), "{key} = \"{text}\"");
    }
    assert!(statics::vn::read("a.vn", &VN.replace("mean chord = 4.9 ft\n", ""), None).is_err());
    assert!(statics::vn::read("a.vn", &VN.replace("end of the vn\n", ""), None).is_err());
}

/// Points a hundredth inside and outside of the lines: the stall line up at 80 kt and down at 60 kt, the two limit load factors and the
/// dive speed.
#[test]
fn flight_points_on_both_sides_of_each_line() {
    let line = |knots: f64, cl: f64| (knots / stall(cl)).powi(2);
    let inside = [("A", 80., 0.99 * line(80., 1.6)), ("B", 140., 3.79), ("C", 60., -0.99 * line(60., 1.)), ("D", 159., -1.51)];
    let comma = |points: &[(&str, f64, f64)]| format!("name,speed (kt),load factor\n{}end of the points\n", points.iter().map(|p| format!("{},{},{}\n", p.0, p.1, p.2)).collect::<String>());
    let read = |points: &str| statics::vn::read("a.vn", VN, Some(("p.csv", points)));
    let good = comma(&inside);
    let semicolon = format!("load factor;speed [km/h];point\r\n{}end of the points\r\n", inside.iter().rev().map(|p| format!("{};{};{}\r\n", p.2, p.1 * 1.852, p.0)).collect::<String>());
    let cells = format!("speed\tname\tn\n{}end of the points\n", inside.iter().map(|p| format!("{} m/s\t{}\t{}\n", p.1 * 1.852 / 3.6, p.0, p.2)).collect::<String>());
    for same in [&good, &semicolon, &cells] {
        let d = read(same).unwrap();
        assert_eq!((d.code, d.points.len()), (0, 5), "{same}: {:?}", d.checks);
    }
    for outside in [("A", 80., 1.01 * line(80., 1.6)), ("B", 140., 3.81), ("C", 60., -1.01 * line(60., 1.)), ("D", 159., -1.53), ("D", 161., -1.)] {
        // One bad point among the good ones, wherever it stands.
        let points: Vec<(&str, f64, f64)> = inside.iter().map(|p| if p.0 == outside.0 { outside } else { *p }).collect();
        let d = read(&comma(&points)).unwrap();
        assert_eq!(d.code, 3, "{outside:?}");
        assert_eq!(d.points.iter().filter(|p| p.check.say == Say::Fail).map(|p| p.name.as_str()).collect::<Vec<_>>(), [outside.0]);
    }
    for bad in [good.replace(" (kt)", ""), good.replace("B,140,3.79", "B,140,"), good.replace("B,140,3.79", "B,,3.79"), good.replace("B,140,3.79", "B,140,n/a"), good.replace("B,140,3.79", "B,140,3,79"), good.replace("B,140", "A,140"), good.replace("(kt)", "(kg)"), good.replace("end of the points\n", "")] {
        assert_ne!(bad, good);
        assert!(read(&bad).is_err(), "{bad}");
    }
}

// ---------- a column

/// A flat bar of 40 · 15 mm and 600 mm long bends over its thin side, so I = 40·15³/12. No bar is straight: EN 1993-1-1 takes a bow e for
/// its lowest curve, d, with e·A/W = 0.76·(λ − 0.2). The load grows here until the edge of that bent bar yields. Under that load a limit
/// passes, over the load of Euler for the straight bar it fails, and between the two nothing is said.
#[test]
fn a_column_by_the_load_at_which_a_crooked_bar_yields() {
    let area = 40. * 15.;
    let euler = PI * PI * 210e3 * (40. * 15f64.powi(3) / 12.) / (600. * 600.);
    let slender = (area * 235. / euler).sqrt();
    let crooked = turning(0., euler.min(area * 235.), |load| load / area * (1. + 0.76 * (slender - 0.2) / (1. - load / euler)) > 235.);
    let head = STRESS.split("[Stress at a point]").next().unwrap();
    let text = format!("{head}[Column]\nname = Strut\nx [ends] = Pinned-pinned\nx [l] = 600 mm\nx [f] = 20 kN\nx [section] = Rectangular bar\nx [b] = 40 mm\nx [h] = 15 mm\nx [limit buckle] = 1.9\n\nend of the sheet\n");
    let what = "Safety factor, buckling";
    near(value(&judge(&text, &[]), "load"), euler, 1e-9);
    let at = |factor: f64| judge(&text, &[("limit buckle", &factor.to_string())]);
    is(&at(crooked / 20e3 * (1. - BESIDE)), what, Answer::Held);
    open(&at(crooked / 20e3 * (1. + BESIDE)), what);
    open(&at(euler / 20e3 * (1. - BESIDE)), what);
    is(&at(euler / 20e3 * (1. + BESIDE)), what, Answer::Crossed);

    let inch = |mm: f64| format!("{} in", mm / 25.4);
    let inches = changed(&text, &[("l", inch(600.)), ("b", inch(40.)), ("h", inch(15.)), ("f", format!("{} lbf", 20e3 / LBF))]);
    for same in [inches, with(&text, &[("b", "15 mm"), ("h", "40 mm")]), with(&text, &[("l", "0,6 m"), ("h", "1,5 cm"), ("f", "2e4 N")])] {
        near(value(&windows(&same), "load"), euler, 1e-9);
        is(&windows(&same), what, Answer::Held);
    }
    // Half as long again is one bad reading. The listed steel holds its 235 MPa only up to 16 mm.
    is(&judge(&text, &[("l", "900 mm")]), what, Answer::Crossed);
    never(&text, &[("l", ""), ("f", ""), ("f", "20 kg"), ("b", ""), ("ends", ""), ("section", ""), ("E", ""), ("yield", ""), ("the same every way", ""), ("h", "17 mm")], &[what]);
}

// ---------- a screw in a tapped hole

/// ISO 898-1, the table of the least breaking loads of screws with a coarse thread, in N, for class 8.8, 10.9 and 12.9.
const BREAKS: [(&str, f64, [f64; 3]); 4] = [("M6", 6., [16_100., 20_900., 24_500.]), ("M8", 8., [29_200., 38_100., 44_600.]), ("M10", 10., [46_400., 60_300., 70_800.]), ("M12", 12., [67_400., 87_700., 103_000.])];

/// One and a half diameters deep in strong steel the screw breaks before a thread strips, so the breaking load is that of the table. The
/// table is rounded, so the limits stand 1.5 % beside it.
#[test]
fn a_screw_deep_in_steel_holds_what_the_standard_says() {
    let what = "Safety factor, load against the first thing that breaks";
    let steel = with(TAP, &[("material", "Steel of the test"), ("source", "Certificate 1"), ("E", "210 GPa"), ("yield", "355 MPa"), ("su", "470 MPa"), ("ls", ""), ("limit first", "")]);
    let screw = |thread: &str, class: &str, deep: f64, load: f64, limit: f64| changed(&steel, &[("thread", thread.into()), ("class", class.into()), ("le", format!("{deep} mm")), ("load", format!("{load} N")), ("limit holds", limit.to_string())]);
    for (thread, d, loads) in BREAKS {
        for (class, breaks) in ["8.8", "10.9", "12.9"].into_iter().zip(loads) {
            let at = |limit: f64| judge(&screw(thread, class, 1.5 * d, breaks / 2., limit), &[]);
            near(value(&at(1.97), "least"), breaks, 5e-3);
            is(&at(1.97), what, Answer::Held);
            is(&at(2.03), what, Answer::Crossed);
        }
    }
    let good = screw("M8", "12.9", 12., 22_300., 1.97);
    let same = with(&good, &[("le", "1,2 cm"), ("load", "22,3 kN"), ("su", "0,47 GPa")]);
    near(value(&windows(&same), "holds"), 2., 5e-3);
    is(&windows(&same), what, Answer::Held);
    // A softer screw than was ordered, and a hole that is tapped only 4 mm deep.
    is(&judge(&good, &[("class", "8.8")]), what, Answer::Crossed);
    is(&judge(&good, &[("le", "4 mm")]), what, Answer::Crossed);
    never(&good, &[("thread", ""), ("class", ""), ("le", ""), ("le", "1 mm"), ("load", ""), ("load", "22300 kg"), ("su", ""), ("E", ""), ("yield", ""), ("ductile", "Not stated"), ("ductile", "No: brittle, such as gray cast iron")], &[what]);
}
