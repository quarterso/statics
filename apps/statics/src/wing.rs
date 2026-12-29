//! Row 199: shear, bending moment and torque along a wing from the lift and the relief of the weight in the wing:
//! `statics wing FILE.wing [--json]`.
//!
//! ```text
//! Statics wing 1
//! title = invented wing
//! aircraft mass = 1200 kg        the two wings carry this times the load factor
//! load factor = 3.8
//! lift = schrenk                 or elliptic, or chord (lift in proportion to the chord)
//! station = 0 m: chord 1.6 m, mass 14 kg/m
//! station = 5 m: chord 0.8 m, mass 7 kg/m          the last station is the tip
//! point mass = fuel tank: mass 40 kg, at 2 m       optional, any number
//! safety factor = 1.5            needed with an allowable
//! allowable shear = at 0 m: 30 kN                  optional, any number
//! allowable bending = at 0 m: 60 kN·m
//! allowable torque = at 0 m: 8 kN·m
//! end of the wing
//! ```
//! Torque is worked out when every station also has `ac`, `axis` and `cg` (distances aft of one reference line: of the aerodynamic centre,
//! of the elastic axis and of the mass), each point mass has `x`, and, if the section has a pitching moment, `cm0` and the line
//! `dynamic pressure = 3 kPa` are given. Nose up is positive. The torque at a section is that of all loads outboard about a line square to the flight direction through the elastic axis there; give cm0 at every station or at none; a torque allowable is Not checked without cm0 or with a swept axis. Shear up and bending tip-up are positive.
//! Lift on one wing = mass x 9.80665 x load factor / 2, spread by chord, ellipse or Schrenk (the mean of the two, from memory).
//! Chord and mass per length go straight between stations. Weight acts down, times the load factor.
//! The shear and the torque jump at a point mass. Both sides are given there, and an allowable is held against the larger one.
//! Not in this: the lift of the tail and the fuselage, the twist and bend of the wing changing the lift, sweep, gusts, roll and landing.

use quarter_units::{number, Kind};
use serde_json::json;

use crate::field::{items, plain, pos, qty, Book, Got};
use crate::roundout::{factor, get, get_pos, named, one_file, Out};
use crate::verdict::Check;

pub const HEADER: &str = "Statics wing 1";
pub const END: &str = "end of the wing";
const USAGE: &str = "usage: statics wing FILE.wing [--json]\n";
const KNOWN: &str = "title, aircraft mass, load factor, lift, station, point mass, dynamic pressure, safety factor, allowable shear, allowable bending, allowable torque";
const G: f64 = 9.80665;
/// Gauss-Legendre points and weights on -1 to 1.
const GAUSS: [(f64, f64); 5] = [(-0.906_179_845_938_664, 0.236_926_885_056_189_1), (-0.538_469_310_105_683, 0.478_628_670_499_366_5), (0., 0.568_888_888_888_888_9), (0.538_469_310_105_683, 0.478_628_670_499_366_5), (0.906_179_845_938_664, 0.236_926_885_056_189_1)];

struct Station {
    y: f64,
    chord: f64,
    mass: f64,
    /// aerodynamic centre, elastic axis, mass centre, cm0
    twist: Option<(f64, f64, f64, f64)>,
}

/// The integral of f from a to b, in the angle y = s sin p, which takes away the root of the ellipse at the tip.
fn integral(a: f64, b: f64, s: f64, f: &dyn Fn(f64) -> f64) -> f64 {
    let (p0, p1) = ((a / s).clamp(-1., 1.).asin(), (b / s).clamp(-1., 1.).asin());
    let parts = 8;
    let h = (p1 - p0) / parts as f64;
    (0..parts).map(|i| {
        let mid = p0 + (i as f64 + 0.5) * h;
        GAUSS.iter().map(|(x, w)| { let p = mid + x * h / 2.; w * f(s * p.sin()) * s * p.cos() }).sum::<f64>() * h / 2.
    }).sum()
}

pub fn run(text: &str) -> Result<Out, String> {
    let mut b = Book::new(items(text, HEADER, END, "wing")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_else(|| "wing".into());
    let g = b.need("aircraft mass", "Type it.")?;
    let mass = pos("aircraft mass", &g, Kind::MASS)?;
    let g = b.need("load factor", "Type it.")?;
    let nz = plain("load factor", &g)?;
    if nz == 0. || nz.abs() > 20. {
        return Err(format!("line {}: a load factor is not 0 and not over 20 either way.", g.0));
    }
    let g = b.need("lift", "Say schrenk, elliptic or chord.")?;
    let shape = g.1.to_lowercase();
    if !["schrenk", "elliptic", "chord"].contains(&shape.as_str()) {
        return Err(format!("line {}: lift \"{shape}\" is not known: schrenk, elliptic or chord.", g.0));
    }
    let q = match b.once("dynamic pressure")? { Some(g) => Some(pos("dynamic pressure", &g, Kind::PRESSURE)?), None => None };
    let mut st: Vec<Station> = vec![];
    let mut twisting = vec![];
    let mut cm0_at = vec![];
    for g in b.many("station") {
        let (at, m) = named(&g, &["chord", "mass", "ac", "axis", "cg", "cm0"])?;
        let y = qty("station", &(g.0, at), Kind::LENGTH)?;
        let has = ["ac", "axis", "cg"].iter().filter(|k| m.contains_key(**k)).count();
        if has != 0 && has != 3 {
            return Err(format!("line {}: torque needs ac, axis and cg together.", g.0));
        }
        let cm0 = match m.get("cm0") { Some(v) => plain("cm0", v)?, None => 0. };
        if cm0 != 0. && (q.is_none() || has == 0) {
            return Err(format!("line {}: cm0 needs the line dynamic pressure = ... and ac, axis and cg.", g.0));
        }
        let twist = if has == 3 { Some((get(&m, "ac", &g, Kind::LENGTH)?, get(&m, "axis", &g, Kind::LENGTH)?, get(&m, "cg", &g, Kind::LENGTH)?, cm0)) } else { None };
        let per = get(&m, "mass", &g, Kind::MASS.times(Kind::LENGTH, -1))?;
        if per < 0. {
            return Err(format!("line {}: the mass per length is 0 or more.", g.0));
        }
        if st.last().map_or(y != 0., |l| y <= l.y) {
            return Err(format!("line {}: the stations begin at 0 m and go out, each further than the one before.", g.0));
        }
        twisting.push(twist.is_some());
        cm0_at.push(m.contains_key("cm0"));
        st.push(Station { y, chord: get_pos(&m, "chord", &g, Kind::LENGTH)?, mass: per, twist });
    }
    if st.len() < 2 {
        return Err("give at least two stations: at 0 m and at the tip.".into());
    }
    if cm0_at.iter().any(|t| *t) && cm0_at.iter().any(|t| !*t) {
        return Err("give cm0 at every station, or at none: a missing one is not 0.".into());
    }
    if twisting.iter().any(|t| *t) && twisting.iter().any(|t| !*t) {
        return Err("give ac, axis and cg at every station, or at none.".into());
    }
    let torsion = twisting[0];
    let span = st[st.len() - 1].y;
    let mut points = vec![];
    for g in b.many("point mass") {
        let (name, m) = named(&g, &["mass", "at", "x"])?;
        let kg = get_pos(&m, "mass", &g, Kind::MASS)?;
        let y = get(&m, "at", &g, Kind::LENGTH)?;
        if y < 0. || y > span {
            return Err(format!("line {}: {name} is outside the wing.", g.0));
        }
        let x = if torsion { get(&m, "x", &g, Kind::LENGTH)? } else { 0. };
        points.push((kg, y, x));
    }
    let fs = match b.once("safety factor")? { Some(g) => Some(factor("safety factor", &g)?), None => None };
    let mut limits = vec![];
    for (key, kind) in [("allowable shear", Kind::FORCE), ("allowable bending", Kind::MOMENT), ("allowable torque", Kind::MOMENT)] {
        for g in b.many(key) {
            let (at, v) = g.1.split_once(':').ok_or_else(|| format!("line {}: {key} is at Y: value.", g.0))?;
            let at = at.trim().strip_prefix("at ").ok_or_else(|| format!("line {}: {key} is at Y: value.", g.0))?;
            let y = qty("at", &(g.0, at.trim().to_string()) as &Got, Kind::LENGTH)?;
            if y < 0. || y >= span {
                return Err(format!("line {}: the place is not on the wing inboard of the tip.", g.0));
            }
            limits.push((key, y, pos(key, &(g.0, v.trim().to_string()), kind)?));
        }
    }
    b.finish(KNOWN)?;
    if !limits.is_empty() && fs.is_none() {
        return Err("an allowable needs the line safety factor = ...".into());
    }
    let interval = |y: f64| st.windows(2).position(|s| y <= s[1].y).unwrap_or(st.len() - 2);
    let along = |y: f64, f: &dyn Fn(&Station) -> f64| { let k = interval(y); let t = (y - st[k].y) / (st[k + 1].y - st[k].y); f(&st[k]) + t * (f(&st[k + 1]) - f(&st[k])) };
    let chord_at = |y: f64| along(y, &|s| s.chord);
    let breaks = |from: f64| { let mut v = vec![from]; v.extend(st.iter().map(|s| s.y).filter(|y| *y > from)); v };
    let over = |from: f64, f: &dyn Fn(f64) -> f64| -> f64 { breaks(from).windows(2).map(|w| integral(w[0], w[1], span, f)).sum() };
    let area = over(0., &chord_at);
    let ellipse = |y: f64| (1. - (y / span).powi(2)).max(0.).sqrt();
    let ellipse_area = std::f64::consts::PI * span / 4.;
    let half = mass * G * nz / 2.;
    let lift = |y: f64| half * match shape.as_str() {
        "chord" => chord_at(y) / area,
        "elliptic" => ellipse(y) / ellipse_area,
        _ => (chord_at(y) / area + ellipse(y) / ellipse_area) / 2.,
    };
    let net = |y: f64| lift(y) - nz * G * along(y, &|s| s.mass);
    // What hangs outboard of a section, with a mass that is right at it (`at`: the inboard side) or without (the outboard side).
    // The same place in two units can differ in the last digit.
    let reach = 1e-9 * span;
    let same = |a: f64, b: f64| (a - b).abs() <= reach;
    let hung = |y: f64, at: bool| points.iter().filter(move |p| if at { p.1 >= y - reach } else { p.1 > y + reach });
    let shear = |y: f64, at: bool| over(y, &net) - nz * G * hung(y, at).map(|p| p.0).sum::<f64>();
    let bending = |y: f64| over(y, &|e| net(e) * (e - y)) - nz * G * points.iter().filter(|p| p.1 >= y).map(|p| p.0 * (p.1 - y)).sum::<f64>();
    // Moments of everything outboard about one line square to the flight direction, through the axis at the section `y`.
    let twist_at = |e: f64, axis: f64| {
        let t = |s: &Station| s.twist.unwrap_or_default();
        let (ac, cg, cm0) = (along(e, &|s| t(s).0), along(e, &|s| t(s).2), along(e, &|s| t(s).3));
        lift(e) * (axis - ac) + nz * G * along(e, &|s| s.mass) * (cg - axis) + q.unwrap_or(0.) * chord_at(e).powi(2) * cm0
    };
    let torque = |y: f64, at: bool| {
        let axis = along(y, &|s| s.twist.unwrap_or_default().1);
        over(y, &|e| twist_at(e, axis)) + nz * G * hung(y, at).map(|p| p.0 * (p.2 - axis)).sum::<f64>()
    };
    let swept = torsion && st.windows(2).any(|s| (s[0].twist.unwrap_or_default().1 - s[1].twist.unwrap_or_default().1).abs() > 1e-9);
    let has_cm0 = cm0_at[0];
    let mut o = Out { title, ..Out::default() };
    o.lines.push(format!("Lift on one wing: {} N ({shape}).", number(half)));
    o.put("half_lift_n", json!(half));
    let mut list = vec![];
    let jumps = |y: f64| points.iter().any(|p| same(p.1, y));
    let beyond = |y: f64| {
        let t = if torsion { format!(", torque {} N·m", number(torque(y, false))) } else { String::new() };
        format!("y {} m, just outboard of the point mass: shear {} N{t}.", number(y), number(shear(y, false)))
    };
    for s in &st {
        let (v, m) = (shear(s.y, true), bending(s.y));
        let t = torsion.then(|| torque(s.y, true));
        o.lines.push(format!("y {} m: shear {} N, bending {} N·m{}.", number(s.y), number(v), number(m), t.map_or(String::new(), |t| format!(", torque {} N·m", number(t)))));
        let mut row = json!({"y_m": s.y, "shear_n": v, "bending_nm": m, "torque_nm": t});
        if jumps(s.y) {
            o.lines.push(beyond(s.y));
            row["shear_outboard_n"] = json!(shear(s.y, false));
            row["torque_outboard_nm"] = json!(torsion.then(|| torque(s.y, false)));
        }
        list.push(row);
    }
    o.put("stations", json!(list));
    // Point masses between the stations, each place once.
    let mut places: Vec<f64> = points.iter().map(|p| p.1).filter(|y| !st.iter().any(|s| same(s.y, *y))).collect();
    places.sort_by(f64::total_cmp);
    places.dedup_by(|a, b| same(*a, *b));
    let mut at_masses = vec![];
    for y in places {
        o.lines.push(format!("y {} m, just inboard of the point mass: shear {} N, bending {} N·m{}.", number(y), number(shear(y, true)), number(bending(y)), if torsion { format!(", torque {} N·m", number(torque(y, true))) } else { String::new() }));
        o.lines.push(beyond(y));
        at_masses.push(json!({"y_m": y, "shear_inboard_n": shear(y, true), "shear_outboard_n": shear(y, false), "bending_nm": bending(y), "torque_inboard_nm": torsion.then(|| torque(y, true)), "torque_outboard_nm": torsion.then(|| torque(y, false))}));
    }
    if !at_masses.is_empty() {
        o.put("point_masses", json!(at_masses));
    }
    // The larger of the two sides of a section.
    let worse = |f: &dyn Fn(f64, bool) -> f64, y: f64| { let (a, b) = (f(y, true), f(y, false)); if b.abs() > a.abs() { b } else { a } };
    for (key, y, allow) in limits {
        let what = format!("{} at {} m", key.trim_start_matches("allowable "), number(y));
        let v = match key {
            "allowable shear" => worse(&shear, y),
            "allowable bending" => bending(y),
            _ if torsion && !has_cm0 => {
                o.checks.push(Check::not_checked(what, "no cm0 at the stations: type cm0 0 if the section has no pitching moment."));
                continue;
            }
            _ if swept => {
                o.checks.push(Check::not_checked(what, "the elastic axis is swept: the torque about the axis itself also takes part of the bending, which is not worked out."));
                continue;
            }
            _ if torsion => worse(&torque, y),
            _ => {
                o.checks.push(Check::not_checked(what, "the stations have no ac, axis and cg, so there is no torque."));
                continue;
            }
        };
        let used = v.abs() * fs.unwrap_or(1.);
        let unit = if key == "allowable shear" { "N" } else { "N·m" };
        o.checks.push(Check::at_most(what, used, allow, unit, format!("{} {unit} times the factor against {} {unit}", number(v), number(allow))));
    }
    if torsion {
        o.notes.push("Torque is about a line square to the flight direction through the elastic axis at that section.".into());
    }
    if torsion && !has_cm0 {
        o.notes.push("No cm0 is given, so no pitching moment of the wing section is in the torque.".into());
    }
    if !torsion {
        o.notes.push("No torque: the stations have no ac, axis and cg.".into());
    }
    if !points.is_empty() {
        o.notes.push("A point mass relieves the wing. If it can be gone (fuel, a store), work the wing without it too.".into());
    }
    o.notes.push("Lift of the tail and fuselage, and the change of lift as the wing bends and twists, are not in this.".into());
    Ok(o)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    one_file(args, USAGE, run)
}
