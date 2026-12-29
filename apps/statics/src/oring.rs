//! Row 80: an O-ring in its groove: squeeze, stretch and fill at the worst tolerances, the swell of the ring, and the gap that it has to hold,
//! each against a limit that you type: `statics oring FILE.oring [--json]`.
//!
//! ```text
//! Statics oring 1
//! title = invented piston seal, made-up sizes
//! cord diameter = 3.53 mm +0.08 -0.08           the section of the ring, with its tolerance as +plus -minus (a space between each part)
//! gland depth = 2.80 mm +0.05 -0.05             the compressed height: the gap that the ring is squeezed into
//! groove width = 4.80 mm +0.10 -0.00
//! inside diameter = 40.00 mm +0.30 -0.30        the ring's own inside diameter
//! diameter under the ring = 40.80 mm +0.00 -0.05   the diameter that the inside of the ring sits on (the groove floor of a piston seal)
//! hole diameter = 50.00 mm +0.03 -0.00          the bore and the piston or rod that leave the gap that the ring has to hold
//! shaft diameter = 49.90 mm +0.00 -0.03
//! swell = 8 percent                             optional: the swell in volume in the fluid, at the temperature that you mean
//! squeeze min = 15 percent                      limits, each optional, each needs the sizes it works from
//! squeeze max = 30 percent
//! stretch min = 0 percent
//! stretch max = 5 percent
//! fill max = 85 percent
//! extrusion gap max = 0.10 mm                   the radial gap, (hole - shaft) / 2, that the ring may be asked to hold
//! end of the oring
//! ```
//! Every size carries its unit and its tolerance; a limit without the sizes it needs is refused, and sizes without a limit give a result
//! that is Not checked (no limit typed). The limits are yours: Statics has no table of them.
//! Squeeze = (d2 - h) / d2 in percent, d2 the cord diameter and h the gland depth. Stretch = (Du - d1) / d1 in percent, d1 the inside diameter of the ring
//! and Du the diameter under it (a ring that is not stretched has a stretch of 0 or less). Fill = (pi d2^2 / 4) / (w h) in percent, w the groove width: the
//! groove is taken as a rectangle with square corners, which is a statement of this sum, so a groove with rounded corners holds more than it says.
//! Swell: a volume swell s grows every length of the ring by (1 + s)^(1/3), the cord and the inside diameter. Each result is worked out for the ring
//! as it is and as it swells, and the worst of the two counts for each limit. The gap = (hole - shaft) / 2.
//! A stretched ring gets thinner: with the same volume the cord shrinks by 1 / sqrt(1 + stretch). The smallest squeeze and fill use the cord at its
//! largest stretch; the largest ones use the cord as it is, on the safe side.
//! Worst tolerances: the smallest squeeze has the smallest cord and the largest gland depth; the largest has the largest cord and the smallest gland depth; the
//! fill, the stretch and the gap likewise. Not in this sum: thermal expansion of the parts and of the ring, compression set, friction, dynamic seals, and the
//! pressure that the gap can hold: the limit of the gap is the one from your own table.

use quarter_units::{number, units, Kind};
use serde_json::json;

use crate::field::{bare, items, pos, Book, Got};
use crate::verdict::{self, bad, percent, pretty, read_file, Check};

pub const HEADER: &str = "Statics oring 1";
pub const END: &str = "end of the oring";
/// The unit of a margin in percent: a difference of two percents.
const POINTS: &str = "percentage points";

#[derive(Debug, Clone, Copy)]
pub struct Tol {
    /// Metres.
    pub lo: f64,
    pub hi: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Ring {
    pub title: String,
    pub cord: Option<Tol>,
    pub depth: Option<Tol>,
    pub width: Option<Tol>,
    pub inside: Option<Tol>,
    pub under: Option<Tol>,
    pub hole: Option<Tol>,
    pub shaft: Option<Tol>,
    pub swell: Option<f64>,
    pub squeeze: (Option<f64>, Option<f64>),
    pub stretch: (Option<f64>, Option<f64>),
    pub fill: (Option<f64>, Option<f64>),
    pub gap_max: Option<f64>,
}

/// "3.53 mm +0.08 -0.08": the size and its limits, in metres.
pub(crate) fn tolerance(name: &str, g: &Got) -> Result<Tol, String> {
    let toks: Vec<&str> = g.1.split_whitespace().collect();
    if toks.len() < 4 || !toks[toks.len() - 2].starts_with('+') || !toks[toks.len() - 1].starts_with('-') {
        return Err(format!("line {}: {name} \"{}\" has to be a size with its unit and its tolerance as +plus -minus, as in 3.53 mm +0.08 -0.08.", g.0, g.1));
    }
    let base = toks[..toks.len() - 2].join(" ");
    let v = pos(name, &(g.0, base), Kind::LENGTH)?;
    let unit = toks[1..toks.len() - 2].join("");
    let f = units(&unit).filter(|u| u.1 == Kind::LENGTH).map(|u| u.0).ok_or_else(|| format!("line {}: the unit \"{unit}\" of {name} is not a length unit.", g.0))?;
    let plus = bare(name, g.0, &toks[toks.len() - 2][1..])? * f;
    let minus = -bare(name, g.0, toks[toks.len() - 1])? * f;
    if plus < 0. || minus < 0. {
        return Err(format!("line {}: the tolerance of {name} has a plus above 0 or equal, and a minus below 0 or equal (as +0.08 -0.08).", g.0));
    }
    if minus >= v {
        return Err(format!("line {}: the minus tolerance of {name} is as large as the size.", g.0));
    }
    Ok(Tol { lo: v - minus, hi: v + plus })
}

pub fn parse(text: &str) -> Result<Ring, String> {
    let mut b = Book::new(items(text, HEADER, END, "O-ring")?);
    let mut r = Ring { title: b.once("title")?.map(|g| g.1).unwrap_or_default(), ..Ring::default() };
    for (key, slot) in [("cord diameter", 0), ("gland depth", 1), ("groove width", 2), ("inside diameter", 3), ("diameter under the ring", 4), ("hole diameter", 5), ("shaft diameter", 6)] {
        if let Some(g) = b.once(key)? {
            let t = Some(tolerance(key, &g)?);
            match slot {
                0 => r.cord = t,
                1 => r.depth = t,
                2 => r.width = t,
                3 => r.inside = t,
                4 => r.under = t,
                5 => r.hole = t,
                _ => r.shaft = t,
            }
        }
    }
    if let Some(g) = b.once("swell")? {
        let s = percent("swell", g.0, &g.1)?;
        if s < 0. || s >= 100. {
            return Err(format!("line {}: the swell is a percent from 0 up to, not including, 100.", g.0));
        }
        r.swell = Some(s);
    }
    let mut side = |key: &str| -> Result<Option<f64>, String> {
        match b.once(key)? {
            Some(g) => Ok(Some(percent(key, g.0, &g.1)?)),
            None => Ok(None),
        }
    };
    r.squeeze = (side("squeeze min")?, side("squeeze max")?);
    r.stretch = (side("stretch min")?, side("stretch max")?);
    r.fill = (side("fill min")?, side("fill max")?);
    if let Some(g) = b.once("extrusion gap max")? {
        r.gap_max = Some(pos("extrusion gap max", &g, Kind::LENGTH)?);
    }
    b.finish("title, cord diameter, gland depth, groove width, inside diameter, diameter under the ring, hole diameter, shaft diameter, swell, squeeze min, squeeze max, stretch min, stretch max, fill min, fill max, extrusion gap max")?;
    for (name, (lo, hi)) in [("squeeze", r.squeeze), ("stretch", r.stretch), ("fill", r.fill)] {
        if let (Some(a), Some(z)) = (lo, hi) {
            if a > z {
                return Err(format!("the {name} min is above the {name} max."));
            }
        }
    }
    let missing = |what: &str, need: &[(&str, bool)]| -> Result<(), String> {
        let lacks: Vec<&str> = need.iter().filter(|n| !n.1).map(|n| n.0).collect();
        if lacks.is_empty() { Ok(()) } else { Err(format!("a limit for the {what} is typed, and the line {} is missing.", lacks.join(", "))) }
    };
    if r.squeeze.0.is_some() || r.squeeze.1.is_some() {
        missing("squeeze", &[("cord diameter", r.cord.is_some()), ("gland depth", r.depth.is_some())])?;
    }
    if r.fill.0.is_some() || r.fill.1.is_some() {
        missing("fill", &[("cord diameter", r.cord.is_some()), ("gland depth", r.depth.is_some()), ("groove width", r.width.is_some())])?;
    }
    if r.stretch.0.is_some() || r.stretch.1.is_some() {
        missing("stretch", &[("inside diameter", r.inside.is_some()), ("diameter under the ring", r.under.is_some())])?;
    }
    if r.gap_max.is_some() {
        missing("extrusion gap", &[("hole diameter", r.hole.is_some()), ("shaft diameter", r.shaft.is_some())])?;
    }
    if let (Some(h), Some(s)) = (r.hole, r.shaft) {
        if s.lo > h.hi {
            return Err("the shaft is larger than the hole at every tolerance.".into());
        }
    }
    Ok(r)
}

/// The smallest and the largest of a result over the scenarios (the ring as it is and, if it swells, as it swells).
fn spread(f: impl Fn(f64, bool) -> f64, k: Option<f64>) -> (f64, f64) {
    let mut v = vec![f(1., false), f(1., true)];
    if let Some(k) = k {
        v.push(f(k, false));
        v.push(f(k, true));
    }
    (v.iter().cloned().fold(f64::INFINITY, f64::min), v.iter().cloned().fold(f64::NEG_INFINITY, f64::max))
}

pub struct Quantity {
    pub name: &'static str,
    pub unit: &'static str,
    pub range: (f64, f64),
}

pub fn quantities(r: &Ring) -> Vec<Quantity> {
    let k = r.swell.filter(|s| *s > 0.).map(|s| (1. + s / 100.).powf(1. / 3.));
    let mut out = vec![];
    // `high` is true for the side that makes the result larger. A swell makes the cord and the inside diameter larger.
    // A stretched ring gets thinner: its volume stays, so the cord shrinks by the root of its length. The smallest cord is the one that is
    // stretched the most. The largest cord is kept as it is, which is on the safe side for the largest squeeze and fill.
    let thin = |kk: f64| match (r.inside, r.under) {
        (Some(i), Some(u)) => 1. / (u.hi / (i.lo * kk)).max(1.).sqrt(),
        _ => 1.,
    };
    if let (Some(c), Some(h)) = (r.cord, r.depth) {
        let sq = |kk: f64, high: bool| {
            let (d2, hh) = if high { (c.hi * kk, h.lo) } else { (c.lo * kk * thin(kk), h.hi) };
            (d2 - hh) / d2 * 100.
        };
        out.push(Quantity { name: "squeeze", unit: "percent", range: spread(sq, k) });
        if let Some(w) = r.width {
            let fi = |kk: f64, high: bool| {
                let (d2, area) = if high { (c.hi * kk, w.lo * h.lo) } else { (c.lo * kk * thin(kk), w.hi * h.hi) };
                std::f64::consts::PI / 4. * d2 * d2 / area * 100.
            };
            out.push(Quantity { name: "fill", unit: "percent", range: spread(fi, k) });
        }
    }
    if let (Some(i), Some(u)) = (r.inside, r.under) {
        let st = |kk: f64, high: bool| {
            let (d1, du) = if high { (i.lo * kk, u.hi) } else { (i.hi * kk, u.lo) };
            (du - d1) / d1 * 100.
        };
        out.push(Quantity { name: "stretch", unit: "percent", range: spread(st, k) });
    }
    if let (Some(h), Some(s)) = (r.hole, r.shaft) {
        out.push(Quantity { name: "extrusion gap", unit: "mm", range: ((h.lo - s.hi) / 2. * 1e3, (h.hi - s.lo) / 2. * 1e3) });
    }
    // Sums of sizes carry rounding: a stretch of exactly 0 came out as -1.7e-14 percent and failed a smallest stretch of 0.
    // Only what is that near to 0: rounding every value would move one past a limit that is typed to 12 digits.
    let snap = |v: f64| if v.abs() < 1e-9 { 0. } else { v };
    for q in &mut out {
        q.range = (snap(q.range.0), snap(q.range.1));
    }
    out
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let usage = "usage: statics oring FILE.oring [--json]\n";
    let js = argv.iter().any(|a| a == "--json");
    let files: Vec<&String> = argv.iter().filter(|a| *a != "--json").collect();
    let Some(file) = files.first().filter(|_| files.len() == 1).copied() else { return bad(format!("one file is needed.\n{usage}")) };
    if file.starts_with("--") {
        return bad(format!("{file} is not known.\n{usage}"));
    }
    let text = match read_file(file) {
        Ok(t) => t,
        Err(e) => return bad(e),
    };
    let r = match parse(&text) {
        Ok(r) => r,
        Err(e) => return bad(format!("{file}: {e}")),
    };
    let qs = quantities(&r);
    if qs.is_empty() {
        return bad(format!("{file}: nothing can be worked out. Give the cord diameter and the gland depth (squeeze), with the groove width (fill), the inside diameter and the diameter under the ring (stretch), or the hole and the shaft (extrusion gap)."));
    }
    let mut checks: Vec<Check> = vec![];
    for q in &qs {
        let (lo_lim, hi_lim) = match q.name {
            "squeeze" => r.squeeze,
            "stretch" => r.stretch,
            "fill" => r.fill,
            _ => (None, r.gap_max.map(|g| g * 1e3)),
        };
        let u = if q.unit == "percent" { POINTS } else { q.unit };
        let shown = format!("{} to {} {}", number(q.range.0), number(q.range.1), q.unit);
        if lo_lim.is_none() && hi_lim.is_none() {
            checks.push(Check::not_checked(q.name, format!("{shown}. No limit was typed for the {}.", q.name)));
        }
        if let Some(l) = lo_lim {
            checks.push(Check::at_least(format!("{} minimum", q.name), q.range.0, l, u, format!("smallest {} {} against at least {} {}", number(q.range.0), q.unit, number(l), q.unit)));
        }
        if let Some(l) = hi_lim {
            checks.push(Check::at_most(format!("{} maximum", q.name), q.range.1, l, u, format!("largest {} {} against at most {} {}", number(q.range.1), q.unit, number(l), q.unit)));
        }
    }
    let code = verdict::code(&checks);
    let mut notes = vec![
        "Method: the worst tolerances on each side of each result, as in the header of the file. The limits are the ones you typed.".to_string(),
        "The groove is a rectangle with square corners; thermal expansion, compression set and friction are not in this sum.".to_string(),
    ];
    if r.cord.is_some() {
        notes.push(if r.inside.is_some() && r.under.is_some() {
            "A stretched ring gets thinner: the smallest squeeze and fill are those of the cord at its largest stretch.".to_string()
        } else {
            "The stretch is not known (inside diameter and diameter under the ring are not both typed). A ring that is stretched gets thinner and is squeezed less than told here.".to_string()
        });
    }
    if r.hole.is_some() && r.shaft.is_some() {
        notes.push("The shaft is taken in the middle of the hole. A shaft that lies off its middle has up to twice this gap on one side, and more or less squeeze around the ring.".to_string());
    }
    match r.swell {
        Some(s) if s > 0. => notes.push(format!("Swell {} percent in volume: every length of the ring grows by {} percent; each result is worked out with and without it and the worst counts.", number(s), number(((1. + s / 100.).powf(1. / 3.) - 1.) * 100.))),
        _ => notes.push("No swell was typed: the ring is taken not to swell.".into()),
    }
    if js {
        let qj: Vec<_> = qs.iter().map(|q| json!({"quantity": q.name, "smallest": q.range.0, "largest": q.range.1, "unit": q.unit})).collect();
        let v = json!({"result": verdict::result_word(code), "exit": code, "title": r.title, "quantities": qj, "swell_percent": r.swell, "checks": verdict::checks_json(&checks), "notes": notes});
        return pretty(&v, code);
    }
    let mut t = format!("O-ring{}\n", if r.title.is_empty() { String::new() } else { format!(" {}", r.title) });
    for q in &qs {
        t += &format!("  {}: {} to {} {}\n", q.name, number(q.range.0), number(q.range.1), q.unit);
    }
    t += &verdict::checks_text(&checks);
    notes.iter().for_each(|x| t += &format!("{x}\n"));
    (t, String::new(), code)
}
