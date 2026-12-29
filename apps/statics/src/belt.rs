//! Row 76: a flat or V belt, a roller chain and a wire rope over a drum (Shigley ch. 17, formulas from memory).
//! Strengths, friction and ratings are the values you type from the maker.

use std::f64::consts::PI;

use quarter_units::Kind;

use crate::field::{self, Book};
use crate::job::{self, need_pos, opt_pos, Job};
use crate::verdict::Check;

pub const HEADER: &str = "statics belt 1";
pub const END: &str = "end of the belt";

fn whole(b: &mut Book, key: &str) -> Result<f64, String> {
    let v = need_pos(b, key, Kind::NUMBER)?;
    if v.fract() != 0. {
        return Err(format!("the line \"{key}\" is a whole number."));
    }
    Ok(v)
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "belt")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let kind = b.need("kind", "belt, chain or rope.")?;
    let mut j = Job::new(format!("{} {title}", kind.1));
    let per_length = Kind::MASS.times(Kind::LENGTH, -1);
    match kind.1.as_str() {
        "belt" => {
            let d = need_pos(&mut b, "small pulley", Kind::LENGTH)?;
            let big = need_pos(&mut b, "large pulley", Kind::LENGTH)?;
            let c = need_pos(&mut b, "centre distance", Kind::LENGTH)?;
            if big < d || c <= (big + d) / 2. {
                return Err("the large pulley is at least the small one, and the pulleys do not overlap.".into());
            }
            let speed = need_pos(&mut b, "small pulley speed", Kind::RATE)?;
            let power = need_pos(&mut b, "power", Kind::POWER)?;
            let f = crate::drive::friction(&mut b)?;
            let groove = need_pos(&mut b, "groove angle", Kind::NUMBER)?;
            if groove > 180. {
                return Err("the groove angle is in degrees: 180 for a flat belt, near 38 for a V belt.".into());
            }
            let mass = need_pos(&mut b, "mass per length", per_length)?;
            let n = whole(&mut b, "belts")?;
            let allow = opt_pos(&mut b, "allowable tension", Kind::FORCE)?;
            b.finish("title, kind, small pulley, large pulley, centre distance, small pulley speed, power, friction, groove angle, mass per length, belts, allowable tension")?;
            let half = ((big - d) / (2. * c)).asin();
            let wrap = PI - 2. * half;
            let v = PI * d * speed;
            let fc = mass * v * v;
            let pull = power / (v * n);
            let e = (f * wrap / (groove.to_radians() / 2.).sin()).exp();
            let f1 = fc + pull * e / (e - 1.);
            j.value("belt speed", v, "m/s");
            j.value("wrap angle on the small pulley", wrap.to_degrees(), "deg");
            j.value("belt length", (4. * c * c - (big - d).powi(2)).sqrt() + (big * (PI + 2. * half) + d * wrap) / 2., "m");
            j.value("speed ratio", big / d, "");
            j.value("tight side tension per belt", f1, "N");
            j.value("slack side tension per belt", f1 - pull, "N");
            j.value("standing tension needed per belt", f1 - pull / 2. - fc, "N");
            j.at_most("belt tension", f1, allow, "N");
            j.notes.push("Capstan law at the edge of slip on the small pulley; a V groove raises the friction by 1 / sin(half its angle). Pulley slip and belt stretch leave the ratio a little under the one told.".into());
        }
        "chain" => {
            let p = need_pos(&mut b, "pitch", Kind::LENGTH)?;
            let n1 = whole(&mut b, "small sprocket teeth")?;
            let n2 = whole(&mut b, "large sprocket teeth")?;
            if n1 < 7. || n2 < n1 {
                return Err("the small sprocket has at least 7 teeth, and the large one at least as many.".into());
            }
            let c = need_pos(&mut b, "centre distance", Kind::LENGTH)?;
            let speed = need_pos(&mut b, "small sprocket speed", Kind::RATE)?;
            let power = need_pos(&mut b, "power", Kind::POWER)?;
            let breaking = need_pos(&mut b, "breaking load", Kind::FORCE)?;
            let mass = opt_pos(&mut b, "mass per length", per_length)?;
            let need = b.once("required factor")?.map(|g| crate::roundout::factor("required factor", &g)).transpose()?;
            let ripple = match b.once("speed ripple limit")? {
                Some((l, v)) if !v.ends_with('%') => return Err(format!("line {l}: the speed ripple limit is a percent, as in 2 %.")),
                Some(g) => Some(field::pos("speed ripple limit", &g, Kind::NUMBER)?),
                None => None,
            };
            let rating = opt_pos(&mut b, "power rating", Kind::POWER)?;
            b.finish("title, kind, pitch, small sprocket teeth, large sprocket teeth, centre distance, small sprocket speed, power, breaking load, mass per length, required factor, speed ripple limit, power rating")?;
            let v = n1 * p * speed;
            let tension = power / v + mass.unwrap_or(0.) * v * v;
            let pitches = 2. * c / p + (n1 + n2) / 2. + (n2 - n1).powi(2) / (4. * PI * PI * c / p);
            j.value("chain speed", v, "m/s");
            j.value("speed ratio", n2 / n1, "");
            j.value("chain length", pitches, "pitches");
            j.value("chain length to fit (next even number)", (pitches / 2. - 1e-9).ceil() * 2., "pitches");
            j.value("chain tension", tension, "N");
            j.value("factor against breaking", breaking / tension, "");
            j.at_least("strength factor", breaking / tension, need, "");
            // Fastest less slowest chain speed, over the mean speed N p n.
            let half = PI / n1;
            let r = half * (1. / half.sin() - 1. / half.tan()) * 100.;
            j.value("speed ripple from the small sprocket", r, "percent");
            if let Some(l) = ripple {
                j.at_most("speed ripple", r, Some(l * 100.), "percent");
            }
            // The pull of its own speed grows with the square of it. A roller chain weighs about 4.5e-5 kg/m for each N of its breaking load:
            // where twice that would still do, the mass is not asked for.
            if let (None, Some(need)) = (mass, need) {
                let most = (breaking / need - tension) / (v * v);
                if most < breaking * 1e-4 {
                    crate::hold::no_pass(&mut j, "strength factor", &format!("That is without the pull of the chain's own speed: it holds only for a chain under {} kg/m. Type its mass per length.", quarter_units::number(most)));
                }
            }
            if mass.is_none() {
                j.notes.push("No mass per length was typed: the centrifugal pull is left out.".into());
            }
            match rating {
                Some(x) => j.at_most("wear rating", power / 1000., Some(x / 1000.), "kW"),
                None => j.checks.push(Check::not_checked("wear rating", "type the line \"power rating\" from the maker's table for this chain and speed.")),
            }
            j.notes.push("The power rating is the one you typed: take it from the maker's table with its factors for service and strands applied.".into());
        }
        "rope" => {
            let load = need_pos(&mut b, "load", Kind::FORCE)?;
            let acc = b.need("acceleration", "Upward; 0 m/s^2 for none.")?;
            let acc = field::qty("acceleration", &acc, Kind::ACCELERATION)?;
            let parts = whole(&mut b, "rope parts")?;
            let d = need_pos(&mut b, "rope diameter", Kind::LENGTH)?;
            let wire = need_pos(&mut b, "wire diameter", Kind::LENGTH)?;
            let area = need_pos(&mut b, "metal area", Kind::AREA)?;
            let e = need_pos(&mut b, "rope modulus", Kind::PRESSURE)?;
            let drum = need_pos(&mut b, "drum diameter", Kind::LENGTH)?;
            let fu = need_pos(&mut b, "breaking load", Kind::FORCE)?;
            let need = b.once("required factor")?.map(|g| crate::roundout::factor("required factor", &g)).transpose()?;
            let pmax = opt_pos(&mut b, "allowable bearing pressure", Kind::PRESSURE)?;
            b.finish("title, kind, load, acceleration, rope parts, rope diameter, wire diameter, metal area, rope modulus, drum diameter, breaking load, required factor, allowable bearing pressure")?;
            let t = load * (1. + acc / 9.806_65) / parts;
            if t <= 0. {
                return Err("the acceleration downward takes all the load off the rope.".into());
            }
            let fb = e * wire * area / drum;
            j.value("rope tension", t, "N");
            j.value("force that bending adds", fb, "N");
            let n = (fu - fb) / t;
            j.value("factor of safety with bending", n, "");
            j.at_least("strength factor", n, need, "");
            let p = 2. * t / (d * drum) / 1e6;
            j.value("bearing pressure on the drum", p, "MPa");
            j.at_most("bearing pressure", p, pmax.map(|x| x / 1e6), "MPa");
            j.notes.push("Friction of sheaves and the rope's own weight are not in this sum; type them into the load.".into());
        }
        other => return Err(format!("line {}: the kind \"{other}\" is not known: belt, chain or rope.", kind.0)),
    }
    j.notes.push("Formulas of Shigley ch. 17 from memory.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("belt", argv, run)
}
