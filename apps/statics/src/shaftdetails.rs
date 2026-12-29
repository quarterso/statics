//! Row 62: the details of a shaft: keys, splines, retaining rings, and a section with a notch (shoulder, keyway, groove).
//! Textbook formulas (Shigley ch. 3 and 7), from memory. Every size, allowable and concentration factor is typed.
//!
//! Key: shear 2 T / (d w L), side pressure 4 T / (d h L), with half of the height in the shaft and half in the hub.
//! Spline: side pressure T / (k N h L r), tooth shear T / (k N s L r), h = (D - d) / 2, r = (D + d) / 4.
//! Ring: wall pressure F / (pi (d^2 - g^2) / 4), shear of the shaft end F / (pi g z).
//! Each key, spline and ring cuts a notch into the shaft: it needs a section of its own, `at` its name.
//! Section: s = kt 32 M / (pi c), t = kts 16 T / (pi c), c = d^3 (1 - (bore/d)^4), von Mises sqrt(s^2 + 3 t^2).

use std::collections::BTreeMap;
use std::f64::consts::PI;

use quarter_units::Kind;

use crate::field::{self, Book, Got};
use crate::hold::{margin, need_factor, ratio_in, whole};
use crate::job::{self, need_pos, Job};
use crate::roundout::{get_pos, named, need};
use crate::verdict::Check;

pub const HEADER: &str = "statics shaft details 1";
pub const END: &str = "end of the shaft";
const KNOWN: &str = "title, torque, safety factor, key, spline, ring, section";

fn stress(m: &BTreeMap<String, Got>, key: &str, g: &Got) -> Result<Option<f64>, String> {
    if m.contains_key(key) { get_pos(m, key, g, Kind::PRESSURE).map(Some) } else { Ok(None) }
}

/// A load that may be 0 but has to be typed.
fn load(m: &BTreeMap<String, Got>, key: &str, g: &Got, kind: Kind) -> Result<f64, String> {
    crate::roundout::get(m, key, g, kind).map(f64::abs)
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "shaft details")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let torque = need_pos(&mut b, "torque", Kind::MOMENT)?;
    let fs = need_factor(&mut b, "safety factor")?;
    let mut j = Job::new(format!("Shaft details {title}"));
    let mut names: Vec<String> = vec![];
    // The name of each detail, the largest section that is left beside it, and the torque that its section has to carry.
    let mut cuts: Vec<(String, f64, f64)> = vec![];
    let mut covered: Vec<String> = vec![];
    let mut new = |name: &str, line: usize| {
        if names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
            return Err(format!("line {line}: \"{name}\" is there twice."));
        }
        names.push(name.to_string());
        Ok(())
    };
    for g in b.many("key") {
        let (name, m) = named(&g, &["shaft", "width", "height", "length", "ends", "shear", "pressure"])?;
        new(&name, g.0)?;
        let len = |k: &str| get_pos(&m, k, &g, Kind::LENGTH);
        let (d, w, h, l) = (len("shaft")?, len("width")?, len("height")?, len("length")?);
        let ends = need(&m, "ends", &g)?;
        // The round ends of a key carry nothing along its sides.
        let l = match ends.1.as_str() {
            "square" => l,
            "one round" => l - w / 2.,
            "round" => l - w,
            o => return Err(format!("line {}: ends is square, one round or round, not \"{o}\".", g.0)),
        };
        if l <= 0. {
            return Err(format!("line {}: the key is no longer than its round ends.", g.0));
        }
        if w >= d / 2. || h >= d {
            return Err(format!("line {}: the key is too large for the shaft: check the sizes.", g.0));
        }
        j.value(format!("{name}, length that carries"), l * 1e3, "mm");
        margin(&mut j, &format!("{name}, key shear"), 2. * torque / (d * w * l), stress(&m, "shear", &g)?, fs, 1e6, "MPa", "the allowable shear stress of the key");
        margin(&mut j, &format!("{name}, side pressure"), 4. * torque / (d * h * l), stress(&m, "pressure", &g)?, fs, 1e6, "MPa", "the allowable pressure of the weakest of key, shaft and hub");
        cuts.push((name, d, torque));
    }
    for g in b.many("spline") {
        let (name, m) = named(&g, &["teeth", "outside", "inside", "tooth width", "length", "teeth in contact", "shear", "pressure"])?;
        new(&name, g.0)?;
        let len = |k: &str| get_pos(&m, k, &g, Kind::LENGTH);
        let n = whole("teeth", need(&m, "teeth", &g)?, 2, 500)? as f64;
        let (big, small, s, l) = (len("outside")?, len("inside")?, len("tooth width")?, len("length")?);
        let k = ratio_in("teeth in contact", need(&m, "teeth in contact", &g)?, 0.01, 1.)?;
        if small >= big {
            return Err(format!("line {}: the inside diameter has to be under the outside diameter.", g.0));
        }
        let (h, r) = ((big - small) / 2., (big + small) / 4.);
        if n * s >= 2. * PI * r {
            return Err(format!("line {}: the teeth fill the whole circle: check the tooth width.", g.0));
        }
        margin(&mut j, &format!("{name}, side pressure"), torque / (k * n * h * l * r), stress(&m, "pressure", &g)?, fs, 1e6, "MPa", "the allowable pressure on the teeth");
        margin(&mut j, &format!("{name}, tooth shear"), torque / (k * n * s * l * r), stress(&m, "shear", &g)?, fs, 1e6, "MPa", "the allowable shear stress of the teeth");
        cuts.push((name, small, torque));
    }
    for g in b.many("ring") {
        let (name, m) = named(&g, &["thrust", "shaft", "groove", "to end", "ring rating", "pressure", "shear"])?;
        new(&name, g.0)?;
        let f = get_pos(&m, "thrust", &g, Kind::FORCE)?;
        let len = |k: &str| get_pos(&m, k, &g, Kind::LENGTH);
        let (d, v, z) = (len("shaft")?, len("groove")?, len("to end")?);
        if v >= d {
            return Err(format!("line {}: the groove diameter of an outside ring is under the shaft diameter.", g.0));
        }
        let rating = if m.contains_key("ring rating") { Some(get_pos(&m, "ring rating", &g, Kind::FORCE)?) } else { None };
        margin(&mut j, &format!("{name}, ring"), f, rating, fs, 1e3, "kN", "the thrust rating of the ring from its maker");
        margin(&mut j, &format!("{name}, groove wall pressure"), f / (PI * (d * d - v * v) / 4.), stress(&m, "pressure", &g)?, fs, 1e6, "MPa", "the allowable pressure of the shaft");
        margin(&mut j, &format!("{name}, shear of the shaft end"), f / (PI * v * z), stress(&m, "shear", &g)?, fs, 1e6, "MPa", "the allowable shear stress of the shaft");
        cuts.push((name, v, 0.));
    }
    for g in b.many("section") {
        let (name, m) = named(&g, &["at", "diameter", "bore", "moment", "torque", "kt", "kts", "allowable"])?;
        new(&name, g.0)?;
        let d = get_pos(&m, "diameter", &g, Kind::LENGTH)?;
        let bore = if m.contains_key("bore") { load(&m, "bore", &g, Kind::LENGTH)? } else { 0. };
        if bore >= d {
            return Err(format!("line {}: the bore has to be under the diameter.", g.0));
        }
        let (mo, to) = (load(&m, "moment", &g, Kind::MOMENT)?, load(&m, "torque", &g, Kind::MOMENT)?);
        let c = PI * d.powi(3) * (1. - (bore / d).powi(4));
        let k = |key: &str| ratio_in(key, need(&m, key, &g)?, 1., 20.);
        let (kt, kts) = (k("kt")?, k("kts")?);
        let (s, t) = (kt * 32. * mo / c, kts * 16. * to / c);
        if let Some(at) = m.get("at") {
            let Some(cut) = cuts.iter().find(|x| x.0.eq_ignore_ascii_case(&at.1)) else { return Err(format!("line {}: there is no key, spline or ring named \"{}\".", g.0, at.1)) };
            if d > cut.1 * (1. + 1e-9) {
                return Err(format!("line {}: the section at {} has {} mm at most.", g.0, cut.0, quarter_units::number(cut.1 * 1e3)));
            }
            // A factor of 1 is no notch, and a section beside a key carries the torque of the key.
            if kt > 1. && kts > 1. && to >= cut.2 * (1. - 1e-9) {
                covered.push(cut.0.clone());
            }
        }
        j.value(format!("{name}, bending stress at the notch"), s / 1e6, "MPa");
        j.value(format!("{name}, torsion stress at the notch"), t / 1e6, "MPa");
        margin(&mut j, &format!("{name}, stress at the notch"), (s * s + 3. * t * t).sqrt(), stress(&m, "allowable", &g)?, fs, 1e6, "MPa", "the allowable stress of the shaft");
    }
    b.finish(KNOWN)?;
    if j.checks.is_empty() {
        return Err("there is no key, spline, ring or section to check.".into());
    }
    for (name, _, _) in cuts.iter().filter(|c| !covered.contains(&c.0)) {
        j.checks.push(Check::not_checked(format!("{name}, shaft at its notch"), format!("it raises the stress in the shaft. Enter section = NAME: at {name}, diameter, moment, torque, kt, kts, allowable, with kt and kts over 1 and the whole torque of a key or spline.")));
    }
    j.notes.push("A shoulder, a cross hole or a groove that is not entered as a section is not checked.".into());
    j.notes.push("Steady load: fatigue of the shaft at these notches is in the calculations shaft and tired of a sheet. The concentration factors are yours: `statics kt` reads one from the curves that you copy from your handbook.".into());
    j.notes.push("Not in this calculation: the wear and fretting of splines, shock, the turning speed that opens a ring, a ring against a rounded corner, and hub walls.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("shaft-details", argv, run)
}
