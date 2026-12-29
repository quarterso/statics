//! Rows 221 and 223: the load of each fastener in a row that joins two plates in single shear, by the stiffness of plates and fasteners,
//! and at each hole the bearing, net section and bearing-bypass margins: `statics joint FILE.joint [--json]`.
//!
//! ```text
//! Statics joint 1
//! title = invented splice
//! load = 30 kN                  plate 1 is loaded before fastener 1, plate 2 carries the load on after the last one
//! fasteners = 3
//! pitch = 25 mm
//! diameter = 5 mm
//! flexibility = 0.02 mm/kN      slip of one fastener for each load (your test or your handbook value)
//! plate 1 = aluminium: e 72 GPa, width 40 mm, thickness 3 mm, bearing 700 MPa, tension 420 MPa
//! plate 2 = aluminium: e 72 GPa, width 40 mm, thickness 3 mm, bearing 700 MPa, tension 420 MPa
//! fastener shear = 9 kN         optional allowable shear load of one fastener
//! bypass point 1 = 0 MPa, 420 MPa    optional, two or more for a plate: bearing stress, gross bypass stress on the allowable line
//! bypass point 1 = 700 MPa, 0 MPa    from a bearing of 0 to a bypass of 0 (from your tests)
//! safety factor = 1.5
//! end of the joint
//! ```
//! `width` is the strip of plate that goes with the row (the pitch across the load). Method: the slip of each fastener is its flexibility
//! times its load, and from one fastener to the next it changes by the difference of the stretches of the two plates (gross section).
//! Bearing stress = F / (d t). Net section stress = load in the plate at the hole (bearing load plus bypass) / ((w - d) t). Gross bypass
//! stress = bypass / (w t). The bearing-bypass margin is how far the point (bearing, bypass) times the factor of safety can grow along
//! its own line before it meets your allowable line. MS = allowable / (factor x applied) - 1.
//! Not in this: clearance, friction from preload, fastener bending beyond the flexibility you type, yield and load redistribution,
//! stress concentration factors (your allowables have to hold them), and more than one row across the load.

use quarter_units::{number, Kind};
use serde_json::json;

use crate::field::{bare, items, pos, qty, Book, Got};
use crate::roundout::{factor, get_pos, named, one_file, solve, Out};
use crate::verdict::Check;

pub const HEADER: &str = "Statics joint 1";
pub const END: &str = "end of the joint";
const USAGE: &str = "usage: statics joint FILE.joint [--json]\n";
const KNOWN: &str = "title, load, fasteners, pitch, diameter, flexibility, plate 1, plate 2, fastener shear, bypass point 1, bypass point 2, safety factor";

struct Plate {
    name: String,
    e: f64,
    w: f64,
    t: f64,
    bearing: Option<f64>,
    tension: Option<f64>,
    curve: Vec<(f64, f64)>,
}

/// How far the ray to (x, y) can grow before it meets the line through the points: the factor.
fn reach(curve: &[(f64, f64)], x: f64, y: f64) -> Option<f64> {
    curve.windows(2).find_map(|s| {
        let ((x0, y0), (x1, y1)) = (s[0], s[1]);
        let (dx, dy) = (x1 - x0, y1 - y0);
        let det = x * -dy + y * dx;
        if det.abs() < 1e-300 {
            return None;
        }
        let k = (x0 * -dy + y0 * dx) / det;
        let u = (x * y0 - y * x0) / det;
        (k > 0. && (-1e-9..=1. + 1e-9).contains(&u)).then_some(k)
    })
}

pub fn run(text: &str) -> Result<Out, String> {
    let mut b = Book::new(items(text, HEADER, END, "joint")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_else(|| "a row of fasteners".into());
    let g = b.need("load", "Type the load that the joint carries.")?;
    let load = pos("load", &g, Kind::FORCE)?;
    let g = b.need("fasteners", "Type how many there are in the row.")?;
    let n = bare("fasteners", g.0, &g.1)?;
    if n.fract() != 0. || !(1. ..=200.).contains(&n) {
        return Err(format!("line {}: fasteners is a whole number from 1 to 200.", g.0));
    }
    let n = n as usize;
    let g = b.need("pitch", "Type the distance between fasteners.")?;
    let pitch = pos("pitch", &g, Kind::LENGTH)?;
    let g = b.need("diameter", "Type the hole diameter.")?;
    let dia = pos("diameter", &g, Kind::LENGTH)?;
    let g = b.need("flexibility", "Type the slip for each load, for example 0.02 mm/kN.")?;
    let flex = pos("flexibility", &g, Kind::LENGTH.times(Kind::FORCE, -1))?;
    let mut plates = vec![];
    for k in ["1", "2"] {
        let g = b.need(&format!("plate {k}"), "Type name: e, width, thickness.")?;
        let (name, m) = named(&g, &["e", "width", "thickness", "bearing", "tension"])?;
        let opt = |key: &str| -> Result<Option<f64>, String> { if m.contains_key(key) { get_pos(&m, key, &g, Kind::PRESSURE).map(Some) } else { Ok(None) } };
        let w = get_pos(&m, "width", &g, Kind::LENGTH)?;
        if w <= dia {
            return Err(format!("line {}: the width has to be more than the hole diameter.", g.0));
        }
        let mut curve = vec![];
        for p in b.many(&format!("bypass point {k}")) {
            let parts: Vec<&str> = p.1.split(',').collect();
            let [x, y] = parts.as_slice() else { return Err(format!("line {}: a bypass point is bearing stress, bypass stress.", p.0)) };
            let read = |s: &str| -> Result<f64, String> {
                let v = qty("bypass point", &(p.0, s.trim().to_string()) as &Got, Kind::PRESSURE)?;
                if v < 0. { return Err(format!("line {}: a stress on the allowable line is 0 or more.", p.0)) }
                Ok(v)
            };
            curve.push((read(x)?, read(y)?));
        }
        if !curve.is_empty() {
            curve.sort_by(|a, b| a.0.total_cmp(&b.0));
            if curve.len() < 2 || curve[0].0 != 0. || curve[0].1 <= 0. || curve[curve.len() - 1].1 != 0. || curve.windows(2).any(|s| s[1].0 <= s[0].0 || s[1].1 > s[0].1) {
                return Err(format!("the bypass line of plate {k} has to begin at a bearing of 0, end at a bypass of 0, and fall as the bearing grows."));
            }
        }
        plates.push(Plate { name, e: get_pos(&m, "e", &g, Kind::PRESSURE)?, w, t: get_pos(&m, "thickness", &g, Kind::LENGTH)?, bearing: opt("bearing")?, tension: opt("tension")?, curve });
    }
    let shear = match b.once("fastener shear")? { Some(g) => Some(pos("fastener shear", &g, Kind::FORCE)?), None => None };
    let g = b.need("safety factor", "Type it.")?;
    let fs = factor("safety factor", &g)?;
    b.finish(KNOWN)?;
    let stretch = |p: &Plate| pitch / (p.e * p.w * p.t);
    let (s1, s2) = (stretch(&plates[0]), stretch(&plates[1]));
    let mut rows = vec![];
    let mut rhs = vec![];
    for i in 0..n - 1 {
        // Slip is plate 2 less plate 1: flex (F[i+1] - F[i]) = s2 sum F[..=i] - s1 (load - sum F[..=i])
        let mut r = vec![0.; n];
        r[i + 1] += flex;
        r[i] -= flex;
        r.iter_mut().take(i + 1).for_each(|v| *v -= s1 + s2);
        rows.push(r);
        rhs.push(-s1 * load);
    }
    rows.push(vec![1.; n]);
    rhs.push(load);
    let f = solve(rows, rhs).ok_or("the loads could not be worked out: check the stiffnesses.")?;
    let mut o = Out { title, ..Out::default() };
    let top = f.iter().cloned().fold(0., f64::max);
    for (i, v) in f.iter().enumerate() {
        o.lines.push(format!("Fastener {}: {} N, {} percent of the load.", i + 1, number(*v), number(v / load * 100.)));
    }
    o.put("fastener_loads_n", json!(f));
    match shear {
        Some(a) => o.checks.push(Check::with_margin("fastener shear", a / (fs * top) - 1., 1., "MS", format!("the most loaded takes {} N against {} N", number(top), number(a)))),
        None => o.checks.push(Check::not_checked("fastener shear", "no line fastener shear = ...")),
    }
    let mut holes = vec![];
    for (k, p) in plates.iter().enumerate() {
        let mut taken = 0.;
        // (margin, hole, stress)
        let mut worst_br: Option<(f64, usize, f64)> = None;
        let mut worst_net: Option<(f64, usize, f64)> = None;
        let mut worst_by: Option<(f64, usize, f64, f64)> = None;
        let lower = |w: &mut Option<(f64, usize, f64)>, m: f64, i: usize, s: f64| if w.is_none_or(|x| m < x.0) { *w = Some((m, i, s)) };
        let mut unmet = false;
        for (i, &v) in f.iter().enumerate() {
            // Plate 1 comes in full and gives its load away; plate 2 takes it up.
            let total = if k == 0 { load - taken } else { taken + v };
            let bypass = total - v;
            taken += v;
            let br = v.abs() / (dia * p.t);
            let net = total / ((p.w - dia) * p.t);
            let by = (bypass / (p.w * p.t)).max(0.);
            o.lines.push(format!("Plate {} ({}) hole {}: bearing {} MPa, net section {} MPa, gross bypass {} MPa.", k + 1, p.name, i + 1, number(br * 1e-6), number(net * 1e-6), number(by * 1e-6)));
            holes.push(json!({"plate": k + 1, "hole": i + 1, "bearing_mpa": br * 1e-6, "net_mpa": net * 1e-6, "bypass_mpa": by * 1e-6}));
            if let Some(a) = p.bearing {
                if br > 0. { lower(&mut worst_br, a / (fs * br) - 1., i + 1, br) }
            }
            if let Some(a) = p.tension {
                if net > 0. { lower(&mut worst_net, a / (fs * net) - 1., i + 1, net) }
            }
            if !p.curve.is_empty() && (br > 0. || by > 0.) {
                match reach(&p.curve, br, by) {
                    Some(r) => {
                        let m = r / fs - 1.;
                        if worst_by.is_none_or(|x| m < x.0) { worst_by = Some((m, i + 1, br, by)) }
                    }
                    None => unmet = true,
                }
            }
        }
        let name = |what: &str| format!("plate {} {what}", k + 1);
        for (what, w) in [("bearing", worst_br), ("net section", worst_net)] {
            match w {
                Some((m, i, s)) => o.checks.push(Check::with_margin(name(what), m, 1., "MS", format!("hole {i}: {} MPa with the factor {}", number(s * 1e-6), number(fs)))),
                None => o.checks.push(Check::not_checked(name(what), format!("plate {} has no {} allowable.", k + 1, if what == "bearing" { "bearing" } else { "tension" }))),
            }
        }
        match worst_by {
            Some((m, i, br, by)) if !unmet => o.checks.push(Check::with_margin(name("bearing-bypass"), m, 1., "MS", format!("hole {i}: bearing {} MPa with bypass {} MPa", number(br * 1e-6), number(by * 1e-6)))),
            _ => o.checks.push(Check::not_checked(name("bearing-bypass"), format!("no lines bypass point {} = ...", k + 1))),
        }
    }
    o.put("holes", json!(holes));
    o.notes.push("No clearance, friction or yield. Flexibility and allowables are yours.".into());
    Ok(o)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    one_file(args, USAGE, run)
}
