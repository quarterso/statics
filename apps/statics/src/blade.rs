//! Row 213: the centrifugal load along a blade and its stress: `statics blade FILE.blade [--json]`.
//!
//! ```text
//! Statics blade 1
//! title = invented blade
//! density = 4430 kg/m3
//! speed = 12000 rpm
//! overspeed factor = 1.0        optional: the stress is worked out at this many times the speed
//! station = 100 mm: 200 mm2     radius from the axis: cross section area, from the root out; the area goes straight between stations
//! station = 300 mm: 80 mm2
//! tip mass = 20 g at 300 mm     optional, any number: a shroud or a tip cap
//! allowable stress = 800 MPa
//! safety factor = 1.5
//! end of the blade
//! ```
//! Load at radius r: speed² times (density times the integral of A(r) r from r to the tip, plus each mass outside r times its radius).
//! Stress = load / A(r). The integral is exact for an area that goes straight between stations; the stress is also looked at between them.
//! Only the pull from rotation: no bending from gas or lean, no untwist, no stress concentration at the root and no heat.

use quarter_units::{number, Kind};
use serde_json::json;

use crate::field::{bare, items, pos, Book};
use crate::roundout::{factor, one_file, Out};
use crate::verdict::Check;

pub const HEADER: &str = "Statics blade 1";
pub const END: &str = "end of the blade";
const USAGE: &str = "usage: statics blade FILE.blade [--json]\n";
const KNOWN: &str = "title, density, speed, overspeed factor, station, tip mass, allowable stress, safety factor";

pub fn run(text: &str) -> Result<Out, String> {
    let mut b = Book::new(items(text, HEADER, END, "blade")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_else(|| "blade".into());
    let g = b.need("density", "Type it, for example 4430 kg/m3.")?;
    let rho = pos("density", &g, Kind::DENSITY)?;
    if !(100. ..=25000.).contains(&rho) {
        return Err(format!("line {}: a density of {} kg/m3 is no solid: check the unit.", g.0, number(rho)));
    }
    let g = b.need("speed", "Type it in rpm, for example 12000 rpm.")?;
    let rpm = g.1.strip_suffix("rpm").ok_or_else(|| format!("line {}: the speed is a number then rpm.", g.0))?;
    let rpm = bare("speed", g.0, rpm)?;
    if rpm <= 0. {
        return Err(format!("line {}: the speed has to be more than 0.", g.0));
    }
    let over = match b.once("overspeed factor")? { Some(g) => factor("overspeed factor", &g)?, None => 1. };
    let mut st: Vec<(f64, f64)> = vec![];
    for g in b.many("station") {
        let Some((r, a)) = g.1.split_once(':') else { return Err(format!("line {}: a station is radius, a colon, then the area.", g.0)) };
        let r = pos("radius", &(g.0, r.trim().to_string()), Kind::LENGTH)?;
        let a = pos("area", &(g.0, a.trim().to_string()), Kind::AREA)?;
        if st.last().is_some_and(|l| r <= l.0) {
            return Err(format!("line {}: the stations go from the root out, each radius larger than the one before.", g.0));
        }
        st.push((r, a));
    }
    if st.len() < 2 {
        return Err("give at least two stations: the root and the tip.".into());
    }
    let (root, tip) = (st[0].0, st[st.len() - 1].0);
    let mut masses = vec![];
    for g in b.many("tip mass") {
        let Some((m, r)) = g.1.split_once(" at ") else { return Err(format!("line {}: a tip mass is mass at radius.", g.0)) };
        let m = pos("mass", &(g.0, m.trim().to_string()), Kind::MASS)?;
        let r = pos("radius", &(g.0, r.trim().to_string()), Kind::LENGTH)?;
        if r < root || r > tip * (1. + 1e-9) {
            return Err(format!("line {}: the mass is outside the blade.", g.0));
        }
        masses.push((m, r));
    }
    let allow = match b.once("allowable stress")? { Some(g) => Some(pos("allowable stress", &g, Kind::PRESSURE)?), None => None };
    let fs = match b.once("safety factor")? { Some(g) => Some(factor("safety factor", &g)?), None => None };
    b.finish(KNOWN)?;
    let w = rpm * over * std::f64::consts::PI / 30.;
    let area = |r: f64| -> f64 {
        let k = st.windows(2).position(|s| r <= s[1].0).unwrap_or(st.len() - 2);
        let ((r0, a0), (r1, a1)) = (st[k], st[k + 1]);
        a0 + (a1 - a0) * (r - r0) / (r1 - r0)
    };
    // The integral of A(r) r from r to the tip.
    let moment = |r: f64| -> f64 {
        st.windows(2).map(|s| {
            let ((r0, a0), (r1, a1)) = (s[0], s[1]);
            let lo = r.max(r0);
            if lo >= r1 { return 0. }
            let k = (a1 - a0) / (r1 - r0);
            (a0 - k * r0) * (r1 * r1 - lo * lo) / 2. + k * (r1.powi(3) - lo.powi(3)) / 3.
        }).sum()
    };
    let load = |r: f64| w * w * (rho * moment(r) + masses.iter().filter(|m| m.1 >= r).map(|m| m.0 * m.1).sum::<f64>());
    let mut o = Out { title, ..Out::default() };
    o.lines.push(format!("Speed worked: {} rpm.", number(rpm * over)));
    let mut list = vec![];
    for &(r, a) in &st {
        o.lines.push(format!("Radius {} mm: area {} mm2, centrifugal load {} N, stress {} MPa.", number(r * 1e3), number(a * 1e6), number(load(r)), number(load(r) / a * 1e-6)));
        list.push(json!({"radius_mm": r * 1e3, "load_n": load(r), "stress_mpa": load(r) / a * 1e-6}));
    }
    let mut top = (0., root);
    let mut look: Vec<f64> = masses.iter().map(|m| m.1).collect();
    for s in st.windows(2) {
        look.extend((0..=400).map(|i| s[0].0 + (s[1].0 - s[0].0) * i as f64 / 400.));
    }
    for r in look {
        let s = load(r) / area(r);
        if s > top.0 {
            top = (s, r);
        }
    }
    o.lines.push(format!("Largest stress: {} MPa at radius {} mm. Load at the root: {} N.", number(top.0 * 1e-6), number(top.1 * 1e3), number(load(root))));
    o.put("stations", json!(list));
    o.put("root_load_n", json!(load(root)));
    o.put("max_stress_mpa", json!(top.0 * 1e-6));
    o.put("max_stress_radius_mm", json!(top.1 * 1e3));
    match (allow, fs) {
        (Some(a), Some(fs)) => o.checks.push(Check::with_margin("centrifugal stress", a / (fs * top.0) - 1., 1., "MS", format!("{} MPa at {} mm against {} MPa with the factor {}", number(top.0 * 1e-6), number(top.1 * 1e3), number(a * 1e-6), number(fs)))),
        _ => o.checks.push(Check::not_checked("centrifugal stress", "give both allowable stress and safety factor.")),
    }
    o.notes.push("Only the pull from rotation: no gas bending, lean, untwist, root concentration or heat.".into());
    Ok(o)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    one_file(args, USAGE, run)
}
