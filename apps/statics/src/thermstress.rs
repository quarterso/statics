//! Rows 216 and 220: thermal stress of parts that are fastened along their length at different temperatures (a skin and a frame),
//! and the margin of thermal and mechanical stress together: `statics thermstress FILE.thermstress [--json]`.
//!
//! ```text
//! Statics thermstress 1
//! title = invented skin on a frame
//! load = 0 kN                        axial load that all members carry together (tension positive)
//! safety factor = 1.5
//! thermal factor = 1.0               optional, on the thermal stress; 1 when not given
//! mechanical factor = 1.0            optional, on the mechanical stress; 1 when not given
//! member = skin: e 72 GPa, area 400 mm2, expansion 23e-6 1/K, temperature change 80 K, tension 300 MPa, compression 250 MPa
//! member = frame: e 200 GPa, area 200 mm2, expansion 12e-6 1/K, temperature change 20 K, tension 500 MPa, compression 500 MPa
//! point = lug root: mechanical 120 MPa, thermal -60 MPa, tension 400 MPa, compression 350 MPa
//! end of the thermstress
//! ```
//! The members are joined so that they stretch by the same strain (ends free, no bending): strain = (load + sum E A a dT) / sum E A,
//! stress = E (strain - a dT). A `point` is a place whose two stresses you have from elsewhere. Each place is held against its allowables
//! three ways: mechanical alone, thermal alone and both together, and the lowest margin counts, because a temperature that relieves a load
//! may not be there when the load comes. MS = allowable / (factor of safety x stress) - 1. A stress of a sign with no allowable is
//! Not checked, unless another of the three already fails. Not in this: bending, the run-out of stress at the ends of a joint, fastener slip, and properties that change with temperature
//! (give E and the expansion at the temperature).

use quarter_units::{number, Kind};
use serde_json::json;

use crate::field::{items, qty, Book, Got};
use crate::roundout::{factor, get, get_pos, named, one_file, Out};
use crate::verdict::Check;

pub const HEADER: &str = "Statics thermstress 1";
pub const END: &str = "end of the thermstress";
const USAGE: &str = "usage: statics thermstress FILE.thermstress [--json]\n";
const KNOWN: &str = "title, load, safety factor, thermal factor, mechanical factor, member, point";

struct Place {
    name: String,
    mech: f64,
    therm: f64,
    tension: Option<f64>,
    compression: Option<f64>,
}

fn allow(m: &std::collections::BTreeMap<String, Got>, key: &str, g: &Got) -> Result<Option<f64>, String> {
    if m.contains_key(key) { get_pos(m, key, g, Kind::PRESSURE).map(Some) } else { Ok(None) }
}

fn judge(p: &Place, fs: f64, fm: f64, ft: f64) -> Check {
    let cases = [("mechanical alone", fm * p.mech), ("thermal alone", ft * p.therm), ("both together", fm * p.mech + ft * p.therm)];
    let mut worst: Option<(f64, &str, f64, f64)> = None;
    let mut missing = None;
    for (what, s) in cases {
        if s == 0. {
            continue;
        }
        let (a, side) = if s > 0. { (p.tension, "tension") } else { (p.compression, "compression") };
        let Some(a) = a else {
            missing = Some(format!("{what} gives {side} and there is no {side} allowable."));
            continue;
        };
        let ms = a / (fs * s.abs()) - 1.;
        if worst.is_none_or(|w| ms < w.0) {
            worst = Some((ms, what, s, a));
        }
    }
    // A case that cannot be judged does not hide one that fails.
    if let Some(why) = missing {
        if worst.is_none_or(|w| w.0 >= -1e-12) {
            return Check::not_checked(&p.name, why);
        }
    }
    match worst {
        None => Check::not_checked(&p.name, "there is no stress: no load and no temperature change."),
        Some((ms, what, s, a)) => Check::with_margin(&p.name, ms, 1., "MS", format!("{what}: {} MPa against {} MPa with the factor {}", number(s * 1e-6), number(a * 1e-6), number(fs))),
    }
}

pub fn run(text: &str) -> Result<Out, String> {
    let mut b = Book::new(items(text, HEADER, END, "thermal stress")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_else(|| "thermal and mechanical stress".into());
    let load = match b.once("load")? { Some(g) => Some(qty("load", &g, Kind::FORCE)?), None => None };
    let g = b.need("safety factor", "Type it.")?;
    let fs = factor("safety factor", &g)?;
    let ft = match b.once("thermal factor")? { Some(g) => factor("thermal factor", &g)?, None => 1. };
    let fm = match b.once("mechanical factor")? { Some(g) => factor("mechanical factor", &g)?, None => 1. };
    let mut members = vec![];
    for g in b.many("member") {
        let (name, m) = named(&g, &["e", "area", "expansion", "temperature change", "tension", "compression"])?;
        let e = get_pos(&m, "e", &g, Kind::PRESSURE)?;
        let area = get_pos(&m, "area", &g, Kind::AREA)?;
        let alpha = get(&m, "expansion", &g, Kind::EXPANSION)?;
        if alpha.abs() > 1e-3 {
            return Err(format!("line {}: an expansion of {} 1/K is over that of any structural material: check the number.", g.0, number(alpha)));
        }
        let dt = get(&m, "temperature change", &g, Kind::HEAT)?;
        members.push((name, e, area, alpha, dt, allow(&m, "tension", &g)?, allow(&m, "compression", &g)?));
    }
    let mut places = vec![];
    for g in b.many("point") {
        let (name, m) = named(&g, &["mechanical", "thermal", "tension", "compression"])?;
        places.push(Place { name, mech: get(&m, "mechanical", &g, Kind::PRESSURE)?, therm: get(&m, "thermal", &g, Kind::PRESSURE)?, tension: allow(&m, "tension", &g)?, compression: allow(&m, "compression", &g)? });
    }
    b.finish(KNOWN)?;
    if members.is_empty() && places.is_empty() {
        return Err("give at least one member or point.".into());
    }
    if members.len() == 1 {
        return Err("one member alone is free to grow and has no thermal stress: give the parts that hold each other, or a point with its stresses.".into());
    }
    let mut o = Out { title, ..Out::default() };
    let mut found = vec![];
    if !members.is_empty() {
        let Some(load) = load else { return Err("the line load = ... is missing (0 kN when the members carry no load).".into()) };
        let ea: f64 = members.iter().map(|m| m.1 * m.2).sum();
        let free: f64 = members.iter().map(|m| m.1 * m.2 * m.3 * m.4).sum::<f64>() / ea;
        let by_load = load / ea;
        o.lines.push(format!("Common strain: {} from the temperatures, {} from the load.", number(free * 1e6) + " microstrain", number(by_load * 1e6) + " microstrain"));
        o.put("strain_thermal", json!(free));
        o.put("strain_mechanical", json!(by_load));
        for (name, e, area, alpha, dt, tension, compression) in &members {
            let therm = e * (free - alpha * dt);
            let mech = e * by_load;
            o.lines.push(format!("{name}: thermal stress {} MPa, mechanical {} MPa, together {} MPa; force {} N.", number(therm * 1e-6), number(mech * 1e-6), number((therm + mech) * 1e-6), number((therm + mech) * area)));
            found.push(Place { name: name.clone(), mech, therm, tension: *tension, compression: *compression });
        }
    } else if load.is_some() {
        return Err("a load is given and no member carries it.".into());
    }
    found.extend(places);
    let mut list = vec![];
    for p in &found {
        list.push(json!({"name": p.name, "thermal_mpa": p.therm * 1e-6, "mechanical_mpa": p.mech * 1e-6}));
        o.checks.push(judge(p, fs, fm, ft));
    }
    o.put("places", json!(list));
    o.notes.push("Members stretch together with free ends and no bending. The lowest margin of mechanical alone, thermal alone and both together counts.".into());
    Ok(o)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    one_file(args, USAGE, run)
}
