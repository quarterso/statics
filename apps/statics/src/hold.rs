//! What the rows 62, 63, 74, 161, 165, 176, 189, 225, 226 and 230 share: a margin of safety that needs both of its numbers,
//! and the reading of a ratio, an angle, a yes or no, and a whole number.

use quarter_units::number;

use crate::field::{bare, Book, Got};
use crate::job::Job;
use crate::margins::Say;
use crate::verdict::Check;

/// MS = allowable / (factor x applied) - 1. `scale` is one `unit` in SI. With no allowable or no load it is Not checked.
pub fn margin(j: &mut Job, name: &str, applied: f64, allow: Option<f64>, factor: f64, scale: f64, unit: &str, missing: &str) {
    j.checks.push(match allow {
        None => Check::not_checked(name, format!("{} {unit} is applied. Enter {missing}.", number(applied / scale))),
        Some(_) if applied.abs() == 0. => Check::not_checked(name, "the applied value is 0, so there is no margin."),
        Some(a) => Check::with_margin(name, a / (factor * applied.abs()) - 1., 1., "MS", format!("{} {unit} x factor {}, allowable {} {unit}", number(applied / scale), number(factor), number(a / scale))),
    });
}

/// The stress at which a part buckles whose elastic critical stress is `f`: Johnson's parabola over half of the yield stress.
pub fn knee(f: f64, yields: f64) -> f64 {
    if f > yields / 2. { yields * (1. - yields / (4. * f)) } else { f }
}

/// What the line `elastic limit` is: true for the yield strength, which is also what it is taken for when nobody says, because a metal
/// leaves its elastic line below the yield strength.
pub fn limit_is_yield(b: &mut Book) -> Result<bool, String> {
    let Some(g) = b.once("elastic limit kind")? else { return Ok(true) };
    match g.1.to_lowercase().as_str() {
        "yield" => Ok(true),
        "proportional" => Ok(false),
        o => Err(format!("line {}: the elastic limit kind \"{o}\" is not known. Say yield or proportional.", g.0)),
    }
}

/// Takes back a PASS that rests on something that is not known: a FAIL stays, and the reason is given.
pub fn no_pass(j: &mut Job, name: &str, why: &str) {
    for c in j.checks.iter_mut().filter(|c| c.name == name && c.say == Say::Pass) {
        let detail = format!("{}. {why}", c.detail);
        *c = Check::not_checked(name, detail);
    }
}

/// A plain number, or a number with %. A unit word is refused.
pub fn ratio(name: &str, g: &Got) -> Result<f64, String> {
    let t = g.1.trim();
    match t.strip_suffix('%') {
        Some(p) => bare(name, g.0, p).map(|v| v / 100.),
        None => bare(name, g.0, t),
    }
}

/// A ratio from `lo` to `hi`, both included.
pub fn ratio_in(name: &str, g: &Got, lo: f64, hi: f64) -> Result<f64, String> {
    let v = ratio(name, g)?;
    if !(lo..=hi).contains(&v) {
        return Err(format!("line {}: the {name} is {}. It is from {} to {}.", g.0, number(v), number(lo), number(hi)));
    }
    Ok(v)
}

/// A ratio of more than 0.
pub fn ratio_pos(name: &str, g: &Got) -> Result<f64, String> {
    let v = ratio(name, g)?;
    if v <= 0. {
        return Err(format!("line {}: the {name} has to be more than 0.", g.0));
    }
    Ok(v)
}

pub fn yes(name: &str, g: &Got) -> Result<bool, String> {
    match g.1.trim().to_lowercase().as_str() {
        "yes" => Ok(true),
        "no" => Ok(false),
        o => Err(format!("line {}: {name} is yes or no, not \"{o}\".", g.0)),
    }
}

pub fn whole(name: &str, g: &Got, lo: usize, hi: usize) -> Result<usize, String> {
    let v = bare(name, g.0, &g.1)?;
    if v.fract() != 0. || v < lo as f64 || v > hi as f64 {
        return Err(format!("line {}: {name} is a whole number from {lo} to {hi}.", g.0));
    }
    Ok(v as usize)
}

/// An angle with deg behind it, in radians, more than 0 and under `under` degrees.
pub fn angle(name: &str, g: &Got, under: f64) -> Result<f64, String> {
    let d = crate::shop::degrees(name, g.0, &g.1)?;
    if !(d > 0. && d < under) {
        return Err(format!("line {}: the {name} is more than 0 and under {} deg.", g.0, number(under)));
    }
    Ok(d.to_radians())
}

/// A line that has to be there, as a factor of 1 or more.
pub fn need_factor(b: &mut Book, key: &str) -> Result<f64, String> {
    let g = b.need(key, "Enter a factor of 1 or more.")?;
    let v = ratio(key, &g)?;
    if v < 1. {
        return Err(format!("line {}: the {key} is {}. A factor is 1 or more.", g.0, number(v)));
    }
    Ok(v)
}

pub fn need_ratio_in(b: &mut Book, key: &str, lo: f64, hi: f64, hint: &str) -> Result<f64, String> {
    let g = b.need(key, hint)?;
    ratio_in(key, &g, lo, hi)
}

pub fn need_ratio_pos(b: &mut Book, key: &str, hint: &str) -> Result<f64, String> {
    let g = b.need(key, hint)?;
    ratio_pos(key, &g)
}

pub fn need_yes(b: &mut Book, key: &str, hint: &str) -> Result<bool, String> {
    let g = b.need(key, hint)?;
    yes(key, &g)
}

/// A line that has to be there, as a quantity of 0 or more: a 0 is typed, never assumed.
pub fn need_zero_up(b: &mut Book, key: &str, kind: quarter_units::Kind) -> Result<f64, String> {
    let g = b.need(key, "Enter 0 with its unit if there is none.")?;
    let v = crate::field::qty(key, &g, kind)?;
    if v < 0. {
        return Err(format!("line {}: the {key} is 0 or more.", g.0));
    }
    Ok(v)
}

/// "x y, x y": the points of a curve that a person copies from a source, two or more, x rising, every number more than 0.
pub fn points(name: &str, line: usize, s: &str) -> Result<Vec<(f64, f64)>, String> {
    let mut out: Vec<(f64, f64)> = vec![];
    for p in s.split(',') {
        let w: Vec<&str> = p.split_whitespace().collect();
        let [x, y] = w[..] else { return Err(format!("line {line}: {name}: \"{}\" has to be two numbers with a space between them. Commas divide the points.", p.trim())) };
        let (x, y) = (bare(name, line, x)?, bare(name, line, y)?);
        if x <= 0. || y <= 0. {
            return Err(format!("line {line}: {name}: every number of a point is more than 0."));
        }
        if out.last().is_some_and(|l| x <= l.0) {
            return Err(format!("line {line}: {name}: the points have to go up in their first number."));
        }
        out.push((x, y));
    }
    if out.len() < 2 {
        return Err(format!("line {line}: {name} needs two points or more."));
    }
    Ok(out)
}

/// Between two points of a curve, straight in log-log. None outside the curve: nothing is extrapolated.
pub fn between_log(curve: &[(f64, f64)], x: f64) -> Option<f64> {
    // A ratio of two sizes misses the end of a curve by its last digit.
    let (first, last) = (curve.first()?.0, curve.last()?.0);
    let x = if (x - first).abs() <= 1e-9 * first { first } else if (x - last).abs() <= 1e-9 * last { last } else { x };
    curve.windows(2).find(|w| w[0].0 <= x && x <= w[1].0).map(|w| {
        let f = (x / w[0].0).ln() / (w[1].0 / w[0].0).ln();
        w[0].1 * (w[1].1 / w[0].1).powf(f)
    })
}
