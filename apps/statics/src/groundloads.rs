//! Row 200: landing and ground handling loads on the gear of a large aeroplane with a nose wheel and two main gears:
//! `statics ground-loads FILE.ground [--json]`. The conditions and factors are those of 14 CFR 25.473 to 25.519, as published by eCFR
//! on 1 January 2026, and each case names its paragraph.
//!
//! Landing: the gear takes the energy of the descent, with lift equal to the weight. 10 ft/s at the landing weight and 6 ft/s at the
//! takeoff weight: reaction = W v² / (2 g (strut efficiency x stroke + tyre efficiency x deflection)).
//! Three points at once (25.479(c)(2)): the moments about the cg of the reactions, each with a drag of a quarter of itself, balance.
//! Spin-up: the method of Appendix D of the former part 23, F = sqrt(2 I (speed) 0.8 V / t) / r and at most 0.8 V, taken together with the largest vertical load V; spring-back is the same force forward,
//! as that appendix asks. Tail down (25.481): the same reaction with and without them, turned into the axes of the gear.
//! Handling: at the ramp weight, no lift, the wheels in their static places. The loads are limit loads.

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::hold::{need_ratio_in, need_ratio_pos};
use crate::job::{self, need_pos, opt_pos, Job};
use crate::shop::pass;
use crate::verdict::Check;

pub const HEADER: &str = "statics ground loads 1";
pub const END: &str = "end of the ground loads";
const KNOWN: &str = "title, landing weight, takeoff weight, ramp weight, wheel base, track, cg height, cg ahead of main forward, cg ahead of main aft, strut stroke, strut efficiency, tyre deflection, tyre efficiency, unsprung mass of a main gear, dynamic response factor, taxi load factor, taxi load factor source, pivot arm, main gear vertical limit, main gear drag limit, main gear side limit, main gear torque limit, nose gear vertical limit, nose gear drag limit, nose gear side limit, rolling mass of a main gear, radius of gyration, rolling radius, touchdown speed, time to the largest load, tail down angle, steering torque, nose gear torque limit, other cases shown in";
const G: f64 = 9.806_65;
const FT: f64 = 0.3048;
const LBF: f64 = 4.448_221_615_260_5;

/// Loads on one gear: vertical, drag (fore or aft) and side.
pub struct Case {
    pub nose: bool,
    pub name: &'static str,
    pub load: [f64; 3],
}

/// 25.509: the towing load of an aeroplane of this ramp weight, both in newtons.
pub fn tow(w: f64) -> f64 {
    let lb = w / LBF;
    LBF * if lb < 30e3 { 0.3 * lb } else if lb <= 100e3 { (6. * lb + 450e3) / 70. } else { 0.15 * lb }
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "ground loads")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let (wl, wt, wr) = (need_pos(&mut b, "landing weight", Kind::MASS)? * G, need_pos(&mut b, "takeoff weight", Kind::MASS)? * G, need_pos(&mut b, "ramp weight", Kind::MASS)? * G);
    if wl > wt || wt > wr {
        return Err("the landing weight is at most the takeoff weight, and that at most the ramp weight.".into());
    }
    let base = need_pos(&mut b, "wheel base", Kind::LENGTH)?;
    let track = need_pos(&mut b, "track", Kind::LENGTH)?;
    let high = need_pos(&mut b, "cg height", Kind::LENGTH)?;
    let ahead = need_pos(&mut b, "cg ahead of main forward", Kind::LENGTH)?;
    let behind = need_pos(&mut b, "cg ahead of main aft", Kind::LENGTH)?;
    if !(behind <= ahead && ahead < base) {
        return Err("the cg stands between the wheels, and its forward limit is farther ahead of the main wheels than its aft limit.".into());
    }
    let stroke = need_pos(&mut b, "strut stroke", Kind::LENGTH)?;
    let es = need_ratio_in(&mut b, "strut efficiency", 0.01, 1., "The energy it takes over the greatest force times the stroke, from the drop test or its design.")?;
    let tyre = need_pos(&mut b, "tyre deflection", Kind::LENGTH)?;
    let et = need_ratio_in(&mut b, "tyre efficiency", 0.01, 1., "The same ratio for the tyre.")?;
    let unsprung = opt_pos(&mut b, "unsprung mass of a main gear", Kind::MASS)?;
    let f = need_ratio_in(&mut b, "dynamic response factor", 1., 2., "2 unless a lower one is substantiated (25.493(e)).")?;
    let taxi = need_ratio_pos(&mut b, "taxi load factor", "25.491 gives no number: type the one that your runway roughness study gives.")?;
    let from = b.need("taxi load factor source", "Name the study that the taxi load factor is from.")?;
    if from.1.is_empty() || taxi < 1. {
        return Err(format!("line {}: the taxi load factor is 1 or more, and its source is named.", from.0));
    }
    let arm = opt_pos(&mut b, "pivot arm", Kind::LENGTH)?;
    let mut limits = [[None; 3]; 2];
    for (g, gear) in ["main", "nose"].iter().enumerate() {
        for (k, way) in ["vertical", "drag", "side"].iter().enumerate() {
            limits[g][k] = opt_pos(&mut b, &format!("{gear} gear {way} limit"), Kind::FORCE)?;
        }
    }
    let torque = opt_pos(&mut b, "main gear torque limit", Kind::MOMENT)?;
    let nose_torque = opt_pos(&mut b, "nose gear torque limit", Kind::MOMENT)?;
    let steer = opt_pos(&mut b, "steering torque", Kind::MOMENT)?;
    let down = b.once("tail down angle")?.map(|g| crate::hold::angle("tail down angle", &g, 45.)).transpose()?;
    let spin: [Option<f64>; 5] = [opt_pos(&mut b, "rolling mass of a main gear", Kind::MASS)?, opt_pos(&mut b, "radius of gyration", Kind::LENGTH)?, opt_pos(&mut b, "rolling radius", Kind::LENGTH)?, opt_pos(&mut b, "touchdown speed", Kind::SPEED)?, opt_pos(&mut b, "time to the largest load", Kind::TIME)?];
    if spin.iter().any(Option::is_some) && spin.iter().any(Option::is_none) {
        return Err("spin-up needs all of: rolling mass of a main gear, radius of gyration, rolling radius, touchdown speed, time to the largest load.".into());
    }
    let other = b.once("other cases shown in")?;
    b.finish(KNOWN)?;

    let mut j = Job::new(format!("Landing and ground handling loads {title}"));
    let factor = |v: f64| v * v / (2. * G * (es * stroke + et * tyre));
    let (nl, nt) = (factor(10. * FT), factor(6. * FT));
    j.value("landing reaction factor at landing weight", nl, "");
    j.value("landing reaction factor at takeoff weight", nt, "");
    j.value("load factor of the aeroplane at landing weight, lift included", nl + 1., "");
    let landing = (nl * wl).max(nt * wt) / 2.;
    // Static shares: the most on the nose with the cg forward, the most on a main gear with it aft.
    let nose = wr * ahead / base;
    let main = wr * (base - behind) / (2. * base);
    let mu = 0.8;
    // All wheels on the ground, the main wheels braked: moments about the main contact points with the drag of the main wheels alone.
    let steady = |w: f64| w * (ahead + mu * high) / (base + mu * high);
    let braked = (1.2 * steady(wl)).max(steady(wr));
    let sudden = {
        let (a, e) = (base - ahead, high);
        wt / base * (ahead + f * mu * a * e / (base + mu * e))
    };
    let two = (1.2 * wl).max(wr) / 2.;
    // The nose wheel stands in the middle, so the main gears alone hold the roll of the turn.
    let roll = 0.5 * wr * high / track;
    let least = wr * (base - ahead) / (2. * base);
    let t = tow(wr);
    j.value("towing load of 25.509", t / 1e3, "kN");
    let m = |name, load| Case { nose: false, name, load };
    let n = |name, load| Case { nose: true, name, load };
    let mut cases = vec![
        m("level landing, 25.479, and one gear, 25.483", [landing, 0.25 * landing, 0.]),
        m("drift landing, 25.479(d)(2)", [0.75 * landing, 0.4 * 0.75 * landing, 0.25 * 0.75 * landing]),
        m("side load inward, 25.485", [0.5 * landing, 0., 0.8 * 0.5 * landing]),
        m("side load outward, 25.485", [0.5 * landing, 0., 0.6 * 0.5 * landing]),
        m("taxi, 25.491", [taxi * main, 0., 0.]),
        m("braked roll, main wheels only, 25.493(b)", [two, mu * two, 0.]),
        m("turning, outer gear, 25.495", [main + roll, 0., 0.5 * (main + roll)]),
        m("reversed braking, 25.507", [main, 0.55 * main, 0.]),
        m("towing, 25.509", [main, 0.75 * t, 0.75 * t * 0.5]),
        m("jacking, 25.519(b)(1)", [1.33 * main, 0.33 * main, 0.33 * main]),
        n("taxi, 25.491", [taxi * nose, 0., 0.]),
        n("braked roll, all wheels, 25.493(b)", [braked, 0., 0.]),
        n("sudden braking, 25.493(e)", [sudden, 0., 0.]),
        n("turning, 25.495", [nose, 0., 0.5 * nose]),
        n("yaw, 25.499(a)", [nose, 0., 0.8 * nose]),
        n("steering, 25.499(e)", [1.33 * nose, 0., 0.]),
        n("towing, 25.509", [nose, t, t * 0.5f64.sqrt() * 0.5]),
        n("jacking, 25.519(b)(1)", [1.33 * nose, 0.33 * nose, 0.33 * nose]),
    ];
    // Nose and main wheels at once, the cg forward: Vn (base - ahead) = Vm ahead + a quarter of both at the height of the cg.
    let three = 2. * landing * (ahead + 0.25 * high) / base;
    cases.push(n("three point landing, 25.479(c)(2)", [three, 0.25 * three, 0.]));
    // One main gear braked: a drag of 0.8 of its own load at the ground, the same forward at the cg. The mains carry alike, since nothing pushes the cg sideways. The nose holds the turn that the drag makes,
    // and the main wheels push back as much sideways: all of it is put on the braked gear.
    for (at, main_name, nose_name) in [(ahead, "one-sided braking, cg forward, 25.499(b)", "one-sided braking, cg forward, 25.499(b)"), (behind, "one-sided braking, cg aft, 25.499(b)", "one-sided braking, cg aft, 25.499(b)")] {
        let front = wr * (at + mu * high / 2.) / (base + mu * high / 2.);
        let one = (wr - front) / 2.;
        let side = (mu * one * track / 2. / base).min(mu * front);
        cases.push(m(main_name, [one, mu * one, side]));
        cases.push(n(nose_name, [front, 0., side]));
    }
    let mut missing: Vec<&str> = vec![];
    let turning = if let [Some(mass), Some(k), Some(radius), Some(speed), Some(time)] = spin {
        // The wheels of one gear together, under the reaction of that gear.
        let force = (2. * mass * k * k * speed * mu * landing / time).sqrt() / radius;
        let force = force.min(mu * landing);
        j.value("spin-up drag of a main gear", force / 1e3, "kN");
        cases.push(m("spin-up, level landing", [landing, force, 0.]));
        cases.push(m("spring-back, level landing, forward", [landing, force, 0.]));
        Some(force)
    } else {
        missing.push("spin-up and spring-back drag");
        None
    };
    match down {
        Some(a) => {
            // With the nose up the ground pushes along the strut and forward of it; a drag pushes aft.
            let (s, c) = a.sin_cos();
            cases.push(m("tail-down landing, no drag, 25.481", [landing * c, landing * s, 0.]));
            if let Some(f) = turning {
                cases.push(m("tail-down landing, spin-up, 25.481", [landing * c + f * s, (f * c - landing * s).abs(), 0.]));
                cases.push(m("tail-down landing, spring-back, 25.481", [landing * c - f * s, f * c + landing * s, 0.]));
            }
        }
        None => missing.push("tail-down landing (enter tail down angle)"),
    }
    if let Some(u) = unsprung {
        // It pulls on the extended gear: told with the vertical loads by its size.
        cases.push(m("rebound, 25.487", [20. * u * G, 0., 0.]));
    }
    for c in &cases {
        let gear = if c.nose { "nose gear" } else { "main gear" };
        for (k, way) in ["vertical", "drag", "side"].iter().enumerate() {
            if c.load[k] > 0. {
                j.value(format!("{gear}, {}, {way}", c.name), c.load[k] / 1e3, "kN");
            }
        }
    }
    for (g, gear) in ["main gear", "nose gear"].iter().enumerate() {
        for (k, way) in ["vertical", "drag", "side"].iter().enumerate() {
            let worst = cases.iter().filter(|c| c.nose == (g == 1)).max_by(|x, y| x.load[k].total_cmp(&y.load[k]));
            let Some(w) = worst else { continue };
            j.lines.push(format!("{gear}, largest {way} load: {} kN in {}", number(w.load[k] / 1e3), w.name));
            j.at_most(&format!("{gear}, {way}"), w.load[k] / 1e3, limits[g][k].map(|l: f64| l / 1e3), "kN");
        }
    }
    j.checks.push(if roll < least {
        pass("turning, the inner gear stays down", format!("{} kN of roll against {} kN on it", number(roll / 1e3), number(least / 1e3)))
    } else {
        Check::not_checked("turning, the inner gear stays down", "at 0.5 g the inner main gear lifts, so the shares above do not hold.")
    });
    match arm {
        Some(a) => {
            let t = mu * main * a / 1e3;
            j.value("main gear, pivoting, 25.503, torque", t, "kNm");
            j.at_most("main gear, torque", t, torque.map(|l| l / 1e3), "kNm");
        }
        None => j.checks.push(Check::not_checked("pivoting, 25.503", "enter pivot arm: the mean distance of the wheels of a main gear from its turning point, for the torque at a friction of 0.8.")),
    }
    if unsprung.is_none() {
        j.checks.push(Check::not_checked("rebound, 25.487", "enter unsprung mass of a main gear."));
    }
    match steer {
        Some(t) => {
            j.value("nose gear, steering, 25.499(e), torque", t / 1e3, "kNm");
            j.at_most("nose gear, torque", t / 1e3, nose_torque.map(|l| l / 1e3), "kNm");
        }
        None => missing.push("the steering torque of 25.499(e)"),
    }
    if !missing.is_empty() {
        let rest = missing.join(", ");
        j.checks.push(match other {
            Some(o) if !o.1.is_empty() => pass("cases not worked here", format!("{rest}: typed as shown in {}, which is not opened here", o.1)),
            _ => Check::not_checked("cases not worked here", format!("{rest}. Enter what they need, or name the report with other cases shown in.")),
        });
    } else if let Some(o) = other.filter(|o| !o.1.is_empty()) {
        j.notes.push(format!("Also shown in: {}, which is not opened here.", o.1));
    }
    j.notes.push("These are the loads on the gears at the ground, and in a tail-down landing along the strut and square to it. The balance of the whole aeroplane under them, and the springing of the gear beyond the reversed spin-up drag, are not worked.".into());
    j.notes.push(format!("Limit loads: the ultimate ones are 1.5 times as high (25.303). Taxi load factor {} from: {}. Each way of loading is held alone against its limit; a gear is checked for the loads of one case together.", number(taxi), from.1));
    j.notes.push("The rule asks for the worst weight and cg; the ones typed here are taken as those. The drag of 0.25 in the level landing is the least that the rule takes.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("ground-loads", argv, run)
}
