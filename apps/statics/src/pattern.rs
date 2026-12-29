//! Row 34: a position tolerance on a pattern of holes or pins: `statics pattern FILE.pattern [--json]`.
//!
//! ```text
//! statics pattern 1
//! feature = hole                         or pin
//! size = 10 mm +0.1 -0
//! position = 0.2 mm MMC                  to the datum frame: MMC, LMC or RFS
//! within pattern = 0.05 mm MMC           optional, the smaller tolerance of the features to each other
//! fastener = 9.7 mm floating             optional: floating or fixed
//! at = A: x 10 mm, y 10 mm               the basic position of each feature in the datum frame
//! measured = A: x 10.02 mm, y 9.99 mm, size 10.05 mm
//! end of the pattern
//! ```
//! A position tolerance is the diameter of the zone, so the deviation is twice the distance from the basic position. The tolerance
//! within the pattern lets the basic pattern move and turn as one body: the best place is searched, with the bonus of each feature
//! in it. A PASS there is a place that was found, worked out again without any approximation.
//! The rules are those of ASME Y14.5 as they are taught; the standard is sold and was not opened.

use quarter_units::{number, Kind};

use crate::field::{self, Book, Got};
use crate::job::{self, Job};
use crate::roundout::{get, get_pos, named};
use crate::verdict::Check;

pub const HEADER: &str = "statics pattern 1";
pub const END: &str = "end of the pattern";
const KNOWN: &str = "title, feature, size, position, within pattern, fastener, at, measured";
const MOST: usize = 60;

#[derive(Clone, Copy, PartialEq)]
enum Mod {
    Mmc,
    Lmc,
    Rfs,
}

type P = [f64; 2];

struct Measured {
    name: String,
    basic: P,
    found: P,
    size: f64,
}

/// "0.2 mm MMC" in mm.
fn tolerance(name: &str, g: &Got) -> Result<(f64, Mod), String> {
    let (t, m) = g.1.trim().rsplit_once(' ').ok_or_else(|| format!("line {}: {name} is a tolerance and MMC, LMC or RFS.", g.0))?;
    let m = match m {
        "MMC" => Mod::Mmc,
        "LMC" => Mod::Lmc,
        "RFS" => Mod::Rfs,
        o => return Err(format!("line {}: \"{o}\" has to be MMC, LMC or RFS.", g.0)),
    };
    let t = job::q(name, g.0, t, Kind::LENGTH)? * 1e3;
    if t < 0. {
        return Err(format!("line {}: a position tolerance is 0 or more.", g.0));
    }
    Ok((t, m))
}

/// The least of a function with one valley between two ends.
fn valley(mut lo: f64, mut hi: f64, steps: usize, f: impl Fn(f64) -> f64) -> (f64, f64) {
    for _ in 0..steps {
        let (a, b) = (lo + (hi - lo) / 3., hi - (hi - lo) / 3.);
        if f(a) < f(b) { hi = b } else { lo = a }
    }
    let x = (lo + hi) / 2.;
    (x, f(x))
}

/// The most that any feature is outside its zone (mm of radius, below 0 when all are inside), at the best place of the pattern.
fn best(m: &[(P, P, f64)]) -> f64 {
    let n = m.len() as f64;
    let mean = |f: &dyn Fn(&(P, P, f64)) -> f64| m.iter().map(f).sum::<f64>() / n;
    let (cb, cf) = ([mean(&|x| x.0[0]), mean(&|x| x.0[1])], [mean(&|x| x.1[0]), mean(&|x| x.1[1])]);
    // Both about their own middle.
    let v: Vec<(P, P, f64)> = m.iter().map(|x| ([x.0[0] - cb[0], x.0[1] - cb[1]], [x.1[0] - cf[0], x.1[1] - cf[1]], x.2)).collect();
    let far = v.iter().map(|x| x.0[0].hypot(x.0[1])).fold(0., f64::max);
    let off = v.iter().map(|x| (x.0[0] - x.1[0]).hypot(x.0[1] - x.1[1])).fold(0., f64::max);
    let zone = v.iter().map(|x| x.2).fold(0., f64::max);
    // Past these no place is better than the one with no move at all.
    let reach = 2. * (off + zone) + 1e-6;
    let turn = (4. * reach / far.max(1e-9)).min(0.5);
    let at = |t: f64, x: f64, y: f64| {
        let (s, c) = t.sin_cos();
        v.iter().map(|(b, f, r)| (c * b[0] - s * b[1] + x - f[0]).hypot(s * b[0] + c * b[1] + y - f[1]) - r).fold(f64::NEG_INFINITY, f64::max)
    };
    valley(-turn, turn, 50, |t| valley(-reach, reach, 45, |x| valley(-reach, reach, 45, |y| at(t, x, y)).1).1).1
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "pattern")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let g = b.need("feature", "Write hole or pin.")?;
    let hole = match g.1.as_str() {
        "hole" => true,
        "pin" => false,
        o => return Err(format!("line {}: \"{o}\" has to be hole or pin.", g.0)),
    };
    let size = crate::oring::tolerance("size", &b.need("size", "As in 10 mm +0.1 -0.")?)?;
    let (lo, hi) = (size.lo * 1e3, size.hi * 1e3);
    let (tol, m) = tolerance("position", &b.need("position", "As in 0.2 mm MMC.")?)?;
    let within = b.once("within pattern")?.map(|g| tolerance("within pattern", &g).map(|t| (g.0, t))).transpose()?;
    if let Some((l, (t, _))) = within {
        if t >= tol {
            return Err(format!("line {l}: the tolerance within the pattern has to be smaller than the one to the datum frame."));
        }
    }
    let fastener = b.once("fastener")?;
    let mut basic: Vec<(String, P)> = vec![];
    for g in b.many("at") {
        let (name, v) = named(&g, &["x", "y"])?;
        let p = [get(&v, "x", &g, Kind::LENGTH)? * 1e3, get(&v, "y", &g, Kind::LENGTH)? * 1e3];
        if basic.iter().any(|x| x.0 == name || x.1 == p) {
            return Err(format!("line {}: the feature \"{name}\" or its place is there twice.", g.0));
        }
        basic.push((name, p));
    }
    if basic.len() < 2 || basic.len() > MOST {
        return Err(format!("a pattern has from 2 to {MOST} features: at = NAME: x 10 mm, y 10 mm."));
    }
    let mut found: Vec<Measured> = vec![];
    for g in b.many("measured") {
        let (name, v) = named(&g, &["x", "y", "size"])?;
        let Some(at) = basic.iter().find(|x| x.0 == name) else { return Err(format!("line {}: no at line names \"{name}\".", g.0)) };
        if found.iter().any(|x| x.name == name) {
            return Err(format!("line {}: \"{name}\" is measured twice. One part goes in one file.", g.0));
        }
        found.push(Measured { basic: at.1, found: [get(&v, "x", &g, Kind::LENGTH)? * 1e3, get(&v, "y", &g, Kind::LENGTH)? * 1e3], size: get_pos(&v, "size", &g, Kind::LENGTH)? * 1e3, name });
    }
    let mut j = Job::new(format!("Position of a pattern {title}"));
    let (mmc, lmc) = if hole { (lo, hi) } else { (hi, lo) };
    match m {
        Mod::Mmc => j.value("virtual condition", if hole { mmc - tol } else { mmc + tol }, "mm"),
        Mod::Lmc => j.value("virtual condition", if hole { lmc + tol } else { lmc - tol }, "mm"),
        Mod::Rfs => {}
    }
    if let Some(g) = fastener {
        let (d, how) = g.1.trim().rsplit_once(' ').ok_or_else(|| format!("line {}: a fastener is its diameter, then floating or fixed.", g.0))?;
        let share = match how {
            "floating" => 1.,
            "fixed" => 0.5,
            o => return Err(format!("line {}: \"{o}\" has to be floating or fixed.", g.0)),
        };
        let d = field::pos("fastener", &(g.0, d.to_string()), Kind::LENGTH)? * 1e3;
        if !hole {
            return Err(format!("line {}: the fastener rule is for holes.", g.0));
        }
        // Both parts have holes of this size and tolerance; the smallest hole less the fastener is what may be shared out.
        let most = (lo - d) * share;
        j.value("largest position tolerance for the fastener", most, "mm");
        if how == "fixed" {
            j.notes.push("The fixed rule takes the same position tolerance in both parts and a projected tolerance zone over the height of the fastener. With no projected zone a tilted fastener can still touch.".into());
        }
        if m == Mod::Mmc {
            j.at_most("fastener goes through", tol, Some(most), "mm");
        } else {
            j.checks.push(Check::not_checked("fastener goes through", "the rule is for a tolerance at MMC."));
        }
    }
    b.finish(KNOWN)?;
    let bonus = |size: f64, m: Mod| match m {
        // A feature outside its size limits earns no bonus.
        _ if size < lo - 1e-9 || size > hi + 1e-9 => 0.,
        Mod::Mmc => (size - mmc).abs(),
        Mod::Lmc => (size - lmc).abs(),
        Mod::Rfs => 0.,
    };
    for x in &found {
        j.checks.push(Check::with_margin(format!("{} size", x.name), (x.size - lo).min(hi - x.size), hi, "mm", format!("{} mm in {} to {} mm", number(x.size), number(lo), number(hi))));
        let dev = 2. * (x.found[0] - x.basic[0]).hypot(x.found[1] - x.basic[1]);
        let free = tol + bonus(x.size, m);
        // The last digits of a difference of two coordinates are not a deviation.
        j.checks.push(Check::with_margin(format!("{} position", x.name), free - dev, x.basic[0].abs().max(x.basic[1].abs()).max(1.), "mm", format!("{} mm of diameter, {} mm allowed with the bonus", number(dev), number(free))));
    }
    let missing: Vec<&str> = basic.iter().filter(|x| !found.iter().any(|f| f.name == x.0)).map(|x| x.0.as_str()).collect();
    if !missing.is_empty() {
        j.checks.push(Check::not_checked("every feature measured", format!("not measured: {}", missing.join(", "))));
    }
    if let Some((_, (t, m))) = within {
        let name = "within the pattern";
        if missing.is_empty() {
            let v: Vec<(P, P, f64)> = found.iter().map(|x| (x.basic, x.found, (t + bonus(x.size, m)) / 2.)).collect();
            let spare = -2. * best(&v);
            j.checks.push(if spare.abs() < 1e-5 {
                Check::not_checked(name, "too close to call: the best place of the pattern is at the edge of a zone to 0.00001 mm.")
            } else {
                Check::with_margin(name, spare, 1., "mm", format!("{} mm with the bonus of each, at the best place of the pattern", number(t)))
            });
        } else {
            j.checks.push(Check::not_checked(name, "it needs every feature measured."));
        }
    }
    j.notes.push("Coordinates are in the datum frame. Datum shift, the tilt of an axis and the form of a feature are not taken in. Rules of ASME Y14.5 as taught; the standard was not opened.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("pattern", argv, run)
}
