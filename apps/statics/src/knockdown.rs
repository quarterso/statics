//! Row 176: an allowable knocked down for temperature, moisture and other effects, by curves and factors that you type with
//! their source. The curve of each condition (dry, wet, ...) gives the share of the base allowable that is left at a
//! temperature, straight between its points and never extrapolated.

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::hold::{margin, need_factor, ratio_in};
use crate::job::{self, need_pos, opt_pos, Job};
use crate::verdict::Check;

pub const HEADER: &str = "statics knockdown 1";
pub const END: &str = "end of the knockdown";
const KNOWN: &str = "title, property, base allowable, base condition, source, temperature, condition, curve, factor, applied stress, safety factor";

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "knockdown")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let mut words = vec![];
    for (k, hint) in [("property", "As in open hole compression, B-basis."), ("base condition", "Where the base allowable was measured, as in 23 C, dry."), ("source", "Name the source of the curves.")] {
        let g = b.need(k, hint)?;
        if g.1.is_empty() {
            return Err(format!("line {}: the {k} is empty. {hint}", g.0));
        }
        words.push(g.1);
    }
    let base = need_pos(&mut b, "base allowable", Kind::PRESSURE)?;
    let at = |g: &field::Got, s: &str| crate::heat::temperature(s, None).map_err(|e| format!("line {}: {e}", g.0));
    let mut temps = vec![];
    for g in b.many("temperature") {
        temps.push(at(&g, &g.1)?);
    }
    if temps.is_empty() {
        return Err("the line \"temperature\" is missing. Enter each temperature of service on a line of its own, the coldest and the hottest.".into());
    }
    let condition = b.need("condition", "The name of the curve that belongs to the service, as in wet.")?;
    let mut curves: Vec<(String, Vec<(f64, f64)>)> = vec![];
    for g in b.many("curve") {
        let Some((name, pts)) = g.1.split_once(':') else { return Err(format!("line {}: a curve is its condition, a colon, and its points, as in wet: 23 C 0.95, 80 C 0.7.", g.0)) };
        let name = name.trim().to_string();
        if name.is_empty() || curves.iter().any(|c| c.0.eq_ignore_ascii_case(&name)) {
            return Err(format!("line {}: the condition of the curve is blank or there twice.", g.0));
        }
        let mut c: Vec<(f64, f64)> = vec![];
        for p in pts.split(',') {
            let Some((temp, share)) = p.trim().rsplit_once(char::is_whitespace) else { return Err(format!("line {}: \"{}\" has to be a temperature with its unit, a space, and a share.", g.0, p.trim())) };
            let k = at(&g, temp)?;
            // A cold metal can be stronger than at room temperature.
            let s = ratio_in("share left", &(g.0, share.to_string()), 0.001, 2.)?;
            if c.last().is_some_and(|l| k <= l.0) {
                return Err(format!("line {}: the temperatures of the points have to go up.", g.0));
            }
            c.push((k, s));
        }
        if c.len() < 2 {
            return Err(format!("line {}: a curve needs two points or more.", g.0));
        }
        curves.push((name, c));
    }
    let Some(curve) = curves.iter().find(|c| c.0.eq_ignore_ascii_case(&condition.1)) else {
        return Err(format!("line {}: there is no curve for the condition \"{}\".", condition.0, condition.1));
    };
    let mut j = Job::new(format!("Allowable after knockdown {title}"));
    let mut rest = 1.;
    let mut seen: Vec<String> = vec![];
    for g in b.many("factor") {
        let Some((name, v)) = g.1.split_once(':') else { return Err(format!("line {}: a factor is its name, a colon, and the share left, as in impact damage: 0.7.", g.0)) };
        let name = name.trim().to_lowercase();
        if name.is_empty() || seen.contains(&name) {
            return Err(format!("line {}: the name of the factor is blank or there twice.", g.0));
        }
        let v = ratio_in(&name, &(g.0, v.trim().to_string()), 0.001, 1.)?;
        j.value(format!("share left, {name}"), v, "");
        rest *= v;
        seen.push(name);
    }
    let applied = opt_pos(&mut b, "applied stress", Kind::PRESSURE)?;
    let fs = need_factor(&mut b, "safety factor")?;
    b.finish(KNOWN)?;
    let mut least = f64::INFINITY;
    let mut open = false;
    for k in &temps {
        let label = format!("{} °C, {}", number(k - 273.15), curve.0);
        // A temperature typed in F or C can miss the end point by the last digit.
        let c = &curve.1;
        let x = if (k - c[0].0).abs() < 1e-9 { c[0].0 } else if (k - c[c.len() - 1].0).abs() < 1e-9 { c[c.len() - 1].0 } else { *k };
        match c.windows(2).find(|w| w[0].0 <= x && x <= w[1].0) {
            Some(w) => {
                let share = w[0].1 + (w[1].1 - w[0].1) * (x - w[0].0) / (w[1].0 - w[0].0);
                let a = base * share * rest;
                j.value(format!("share left at {label}"), share, "");
                j.value(format!("allowable at {label}"), a / 1e6, "MPa");
                least = least.min(a);
            }
            None => {
                open = true;
                j.checks.push(Check::not_checked(format!("allowable at {label}"), format!("the curve runs from {} to {} °C. Nothing is extrapolated.", number(c[0].0 - 273.15), number(c[c.len() - 1].0 - 273.15))));
            }
        }
    }
    if least.is_finite() {
        j.value(if open { "lowest of the allowables that were worked out" } else { "lowest allowable" }, least / 1e6, "MPa");
        match applied {
            Some(s) => margin(&mut j, "applied stress", s, Some(least), fs, 1e6, "MPa", ""),
            None => j.checks.push(Check::not_checked("applied stress", "no applied stress was entered.")),
        }
    } else {
        j.checks.push(Check::not_checked("applied stress", "there is no allowable at any of the temperatures."));
    }
    j.notes.push(format!("Property: {}. Base condition: {}. Curves and factors typed from: {}. They are not compared with that source here.", words[0], words[1], words[2]));
    j.notes.push("The factors are multiplied. Two effects that were tested together belong in one factor, and effects that make each other worse need a test of both.".into());
    if curve.1.windows(2).any(|w| w[1].1 < 0.5 * w[0].1) {
        j.notes.push("Warning: the curve drops by more than half between two of its points, as near a glass transition. A straight line there can be too high: add points.".into());
    }
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("knockdown", argv, run)
}
