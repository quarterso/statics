//! Row 87: a coating, a plating or another protection chosen for a part: `statics coating FILE.coating [--json]`.
//!
//! ```text
//! statics coating 1
//! base = steel
//! salt spray = 200 h
//! service temperature = 80 C
//! mate potential = -0.75 V                  what it touches, against the same electrode as the coatings
//! largest potential difference = 0.25 V
//! strength of the part = 900 MPa
//! hydrogen risk from = 1000 MPa             the strength from which your rule forbids a coating that brings hydrogen in
//! outside size = 19.960 mm to 19.970 mm     before coating (or: hole size)
//! limits = 19.970 mm to 20.000 mm           after coating
//! coating = zinc nickel: base steel, salt spray 720 h, temperature 200 C, thickness 8 um to 12 um, potential -0.80 V, hydrogen yes, source data sheet 7
//! end of the coating
//! ```
//! Every number of a coating is yours, from its data sheet. A coating grows on both sides: an outside size gets larger by twice its thickness, and a hole
//! smaller by as much. A coating that lacks a number that the part asks for is Not checked.

use std::collections::BTreeMap;

use quarter_units::{number, Kind};

use crate::field::{self, bare, Book, Got};
use crate::hold::yes;
use crate::job::{self, need_pos, opt_pos, q, Job};
use crate::roundout::named;
use crate::shop::{fail, pass, says_nothing};
use crate::verdict::Check;

pub const HEADER: &str = "statics coating 1";
pub const END: &str = "end of the coating";
const KNOWN: &str = "title, base, salt spray, service temperature, mate potential, largest potential difference, strength of the part, hydrogen risk from, outside size, hole size, limits, coating";

/// "80 C": degrees Celsius. Another unit is refused: a temperature in F is no multiple of one in C.
fn celsius(name: &str, g: &Got) -> Result<f64, String> {
    let s = g.1.trim();
    let n = s.strip_suffix("°C").or_else(|| s.strip_suffix('C')).ok_or_else(|| format!("line {}: the {name} is in degrees C, as in 80 C.", g.0))?;
    bare(name, g.0, n)
}

fn volts(name: &str, g: &Got) -> Result<f64, String> {
    let n = g.1.trim().strip_suffix('V').ok_or_else(|| format!("line {}: the {name} is in V, as in -0.75 V.", g.0))?;
    bare(name, g.0, n)
}

/// "A to B", in m, A no more than B.
fn range(name: &str, g: &Got) -> Result<(f64, f64), String> {
    let (a, b) = g.1.split_once(" to ").ok_or_else(|| format!("line {}: the {name} is two lengths with \"to\" between them.", g.0))?;
    let (a, b) = (q(name, g.0, a, Kind::LENGTH)?, q(name, g.0, b, Kind::LENGTH)?);
    if a <= 0. || b < a {
        return Err(format!("line {}: the {name} goes from the smaller to the larger length, both over 0.", g.0));
    }
    Ok((a, b))
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "coating")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let base = b.need("base", "Name the metal of the part.")?.1;
    let hours = need_pos(&mut b, "salt spray", Kind::TIME)?;
    let g = b.need("service temperature", "Enter it in C.")?;
    let hot = celsius("service temperature", &g)?;
    let mate = b.once("mate potential")?.map(|g| volts("mate potential", &g)).transpose()?;
    let apart = b.once("largest potential difference")?.map(|g| volts("largest potential difference", &g)).transpose()?;
    if mate.is_some() != apart.is_some() || apart.is_some_and(|a| a <= 0.) {
        return Err("the mate potential and the largest potential difference, more than 0, go together.".into());
    }
    let strength = need_pos(&mut b, "strength of the part", Kind::PRESSURE)?;
    let risk = opt_pos(&mut b, "hydrogen risk from", Kind::PRESSURE)?;
    let (outside, hole, limits) = (b.once("outside size")?, b.once("hole size")?, b.once("limits")?);
    if outside.is_some() && hole.is_some() {
        return Err("enter the outside size or the hole size, not both.".into());
    }
    let grow = if hole.is_some() { -1. } else { 1. };
    let size = outside.as_ref().or(hole.as_ref()).map(|g| range("size before coating", g)).transpose()?;
    let limits = limits.map(|g| range("limits", &g)).transpose()?;
    if size.is_some() != limits.is_some() {
        return Err("a size before coating and the limits after it go together.".into());
    }
    let coatings = b.many("coating");
    b.finish(KNOWN)?;
    if coatings.is_empty() {
        return Err("there is no coating to choose from.".into());
    }
    let mut j = Job::new(format!("Coating {title}").trim_end().to_string());
    let (mut good, mut open, mut names) = (vec![], vec![], vec![]);
    for g in &coatings {
        let (name, m): (String, BTreeMap<String, Got>) = named(g, &["base", "salt spray", "temperature", "thickness", "potential", "hydrogen", "source"])?;
        if names.contains(&name.to_lowercase()) {
            return Err(format!("line {}: the coating \"{name}\" is there twice.", g.0));
        }
        names.push(name.to_lowercase());
        let (mut no, mut blank) = (vec![], vec![]);
        match m.get("base") {
            None => blank.push("base"),
            Some(v) if !crate::more_a::names_cell(&v.1).iter().any(|x| x.eq_ignore_ascii_case(&base)) => no.push(format!("it is for {}", v.1)),
            _ => {}
        }
        match m.get("salt spray").map(|v| field::pos("salt spray", v, Kind::TIME)).transpose()? {
            None => blank.push("salt spray"),
            Some(h) if h < hours * (1. - 1e-9) => no.push(format!("{} h of salt spray against {} h", number(h / 3600.), number(hours / 3600.))),
            _ => {}
        }
        match m.get("temperature").map(|v| celsius("temperature", v)).transpose()? {
            None => blank.push("temperature"),
            Some(t) if t < hot => no.push(format!("it holds to {} C and the part is at {} C", number(t), number(hot))),
            _ => {}
        }
        if let (Some(mate), Some(apart)) = (mate, apart) {
            match m.get("potential").map(|v| volts("potential", v)).transpose()? {
                None => blank.push("potential"),
                Some(v) if (v - mate).abs() > apart + 1e-9 => no.push(format!("{} V from what it touches, over {} V", number((v - mate).abs()), number(apart))),
                _ => {}
            }
        }
        match (m.get("hydrogen").map(|v| yes("hydrogen", v)).transpose()?, risk) {
            (None, _) => blank.push("hydrogen"),
            (Some(true), None) => blank.push("hydrogen risk from (of the part)"),
            (Some(true), Some(r)) if strength >= r => no.push(format!("it brings hydrogen into a part of {} MPa", number(strength / 1e6))),
            _ => {}
        }
        if let (Some((lo, hi)), Some((least, most))) = (size, limits) {
            match m.get("thickness").map(|v| range("thickness", v)).transpose()? {
                None => blank.push("thickness"),
                Some((thin, thick)) => {
                    let (a, z) = if grow > 0. { (lo + 2. * thin, hi + 2. * thick) } else { (lo - 2. * thick, hi - 2. * thin) };
                    j.lines.push(format!("{name}: {:.4} to {:.4} mm after coating", a * 1e3, z * 1e3));
                    if a < least - 1e-10 || z > most + 1e-10 {
                        no.push(format!("the coated size leaves {:.4} to {:.4} mm", least * 1e3, most * 1e3));
                    }
                }
            }
        }
        if m.get("source").is_none_or(|s| says_nothing(&s.1)) {
            blank.push("source");
        }
        if !no.is_empty() {
            j.lines.push(format!("[does not fit] {name}: {}", no.join("; ")));
        } else if !blank.is_empty() {
            j.lines.push(format!("[not known] {name}: missing: {}", blank.join(", ")));
            open.push(name);
        } else {
            j.lines.push(format!("[fits] {name}"));
            good.push(name);
        }
    }
    let name = "a coating that fits";
    j.checks.push(if !good.is_empty() { pass(name, good.join(", ")) } else if open.is_empty() { fail(name, "none of them meets the part.") } else { Check::not_checked(name, format!("a number is missing for {}.", open.join(", "))) });
    if size.is_none() {
        j.checks.push(Check::not_checked("size after coating", "no size before coating and no limits were entered. A thread grows by more than twice the thickness and needs its own rule."));
    }
    if mate.is_none() {
        j.checks.push(Check::not_checked("contact with another metal", "no mate potential was entered."));
    }
    j.notes.push("Salt spray hours compare coatings in one test: they are no years of service. Wear, friction, paint on top, bare spots and the rules on substances are not in this check.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("coating", argv, run)
}
