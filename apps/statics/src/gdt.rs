//! Row 37: maximum and least material condition, regardless of feature size, the projected tolerance zone: bonus,
//! allowed position tolerance, virtual condition, and measured holes and pins held against them. Also the fixed and
//! floating fastener rules for the largest position tolerance that still lets the parts go together.
//!
//! The definitions are those of ASME Y14.5 as they are taught, written from memory: the standard is sold and was not
//! opened. Measured dx and dy are from the true position in the datum frame. Datum shift is not taken in.

use quarter_units::Kind;

use crate::field::{self, Book};
use crate::job::{self, segs, Job};
use crate::verdict::Check;

pub const HEADER: &str = "statics gdt 1";
pub const END: &str = "end of the features";

#[derive(Clone, Copy, PartialEq)]
enum Mod {
    Mmc,
    Lmc,
    Rfs,
}

struct Feature {
    name: String,
    hole: bool,
    lo: f64,
    hi: f64,
    tol: f64,
    m: Mod,
    projected: f64,
    measured: usize,
}

/// "0.08 0.05 mm" in mm.
fn pair(line: usize, s: &str) -> Result<[f64; 2], String> {
    let v: Vec<&str> = s.split_whitespace().collect();
    let [x, y, u] = v[..] else { return Err(format!("line {line}: \"{s}\" has to be dx dy and a unit, as in 0.08 0.05 mm.")) };
    let f = quarter_units::units(u).filter(|x| x.1 == Kind::LENGTH).ok_or_else(|| format!("line {line}: \"{u}\" is not a length unit."))?.0 * 1e3;
    Ok([field::bare("dx", line, x)? * f, field::bare("dy", line, y)? * f])
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "feature")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let mut features: Vec<Feature> = vec![];
    let mm = |name: &str, l: usize, s: &str| job::q(name, l, s, Kind::LENGTH).map(|v| v * 1e3);
    let mut fasteners = vec![];
    let mut fixed = false;
    for (l, v) in b.many("feature") {
        let s = segs(&v);
        if s.len() < 4 {
            return Err(format!("line {l}: a feature is name; hole or pin; size +plus -minus; position T MMC, LMC or RFS; and projected P, or fastener D floating or fixed."));
        }
        let hole = match s[1] {
            "hole" => true,
            "pin" => false,
            x => return Err(format!("line {l}: \"{x}\" has to be hole or pin.")),
        };
        let size = crate::oring::tolerance("size", &(l, s[2].to_string()))?;
        let pos = s[3].strip_prefix("position ").ok_or_else(|| format!("line {l}: \"{}\" has to begin with position.", s[3]))?;
        let (t, m) = pos.rsplit_once(' ').ok_or_else(|| format!("line {l}: write MMC, LMC or RFS after the tolerance."))?;
        let m = match m {
            "MMC" => Mod::Mmc,
            "LMC" => Mod::Lmc,
            "RFS" => Mod::Rfs,
            x => return Err(format!("line {l}: \"{x}\" has to be MMC, LMC or RFS.")),
        };
        let tol = mm("position tolerance", l, t)?;
        if tol < 0. {
            return Err(format!("line {l}: a position tolerance is 0 or more."));
        }
        let mut f = Feature { name: s[0].to_string(), hole, lo: size.lo * 1e3, hi: size.hi * 1e3, tol, m, projected: 0., measured: 0 };
        for x in &s[4..] {
            if let Some(p) = x.strip_prefix("projected ") {
                f.projected = mm("projected height", l, p)?;
                // A height of 0 or less was passed over, and the position was judged at the face alone.
                if f.projected <= 0. {
                    return Err(format!("line {l}: the projected height is more than 0. Leave it out when there is no projected zone."));
                }
            } else if let Some(p) = x.strip_prefix("fastener ") {
                let (d, how) = p.rsplit_once(' ').ok_or_else(|| format!("line {l}: a fastener is its diameter, then floating or fixed."))?;
                let share = match how {
                    "floating" => 1.,
                    "fixed" => 0.5,
                    x => return Err(format!("line {l}: \"{x}\" has to be floating or fixed.")),
                };
                if !hole {
                    return Err(format!("line {l}: the fastener rule is for a hole."));
                }
                let d = mm("fastener diameter", l, d)?;
                if d <= 0. {
                    return Err(format!("line {l}: the fastener diameter is more than 0."));
                }
                if how == "fixed" {
                    fixed = true;
                }
                fasteners.push((features.len(), d, share, how.to_string()));
            } else {
                return Err(format!("line {l}: \"{x}\" is not known: projected or fastener."));
            }
        }
        if features.iter().any(|x| x.name == f.name) {
            return Err(format!("line {l}: the feature \"{}\" is there twice.", f.name));
        }
        features.push(f);
    }
    if features.is_empty() {
        return Err("there is no feature.".into());
    }
    let mut j = Job::new(format!("Position and material condition {title}"));
    for f in &features {
        let (mmc, lmc) = if f.hole { (f.lo, f.hi) } else { (f.hi, f.lo) };
        // Toward more material: a hole grows the virtual size downward, a pin upward.
        let s = if f.hole { -1. } else { 1. };
        let range = f.hi - f.lo;
        j.value(format!("{} MMC size", f.name), mmc, "mm");
        j.value(format!("{} LMC size", f.name), lmc, "mm");
        match f.m {
            Mod::Mmc => {
                j.value(format!("{} virtual condition", f.name), mmc + s * f.tol, "mm");
                j.value(format!("{} resultant condition", f.name), lmc - s * (f.tol + range), "mm");
                j.value(format!("{} largest bonus", f.name), range, "mm");
            }
            Mod::Lmc => {
                j.value(format!("{} virtual condition", f.name), lmc - s * f.tol, "mm");
                j.value(format!("{} resultant condition", f.name), mmc + s * (f.tol + range), "mm");
                j.value(format!("{} largest bonus", f.name), range, "mm");
            }
            Mod::Rfs => j.lines.push(format!("{}: regardless of feature size there is no bonus and no fixed virtual condition.", f.name)),
        }
    }
    for (i, d, share, how) in fasteners {
        let f = &features[i];
        // The largest tolerance at MMC with which the fastener still passes: H - F, halved between two parts when fixed.
        let max = (f.lo - d) * share;
        let name = format!("{} {how} fastener", f.name);
        j.value(format!("{} largest position tolerance for the fastener", f.name), max, "mm");
        if f.m == Mod::Rfs {
            j.checks.push(Check::not_checked(name, "the rule is for a tolerance at MMC, or with a bonus; this one is RFS or LMC."));
        } else if f.m == Mod::Lmc {
            j.checks.push(Check::not_checked(name, "the rule is for MMC; this tolerance is at LMC."));
        } else {
            j.at_most(&name, f.tol, Some(max), "mm");
        }
    }
    for (l, v) in b.many("measured") {
        let s = segs(&v);
        if s.len() < 3 {
            return Err(format!("line {l}: a measured feature is name; size; dx dy unit; and, for a projected zone, second dx dy unit at -DEPTH."));
        }
        let f = features.iter_mut().find(|f| f.name == s[0]).ok_or_else(|| format!("line {l}: no feature is named \"{}\".", s[0]))?;
        f.measured += 1;
        let size = mm("measured size", l, s[1])?;
        let p0 = pair(l, s[2])?;
        let name = if f.measured == 1 { f.name.clone() } else { format!("{} no. {}", f.name, f.measured) };
        j.checks.push(Check::with_margin(format!("{name} size"), (size - f.lo).min(f.hi - size), f.hi, "mm", format!("{} mm in {} to {} mm", quarter_units::number(size), quarter_units::number(f.lo), quarter_units::number(f.hi))));
        let bonus = match f.m {
            Mod::Mmc => (size - if f.hole { f.lo } else { f.hi }).abs(),
            Mod::Lmc => (size - if f.hole { f.hi } else { f.lo }).abs(),
            Mod::Rfs => 0.,
        };
        // A feature outside its size limits earns no bonus.
        let bonus = if size >= f.lo - 1e-9 && size <= f.hi + 1e-9 { bonus } else { 0. };
        let dev = |p: [f64; 2]| 2. * p[0].hypot(p[1]);
        let second = s.get(3).and_then(|x| x.strip_prefix("second ")).and_then(|x| x.rsplit_once(" at "));
        if s.len() > 4 || (s.len() == 4 && second.is_none()) {
            return Err(format!("line {l}: after dx dy unit only \"second dx dy mm at -10 mm\" can follow. Nothing is left out unread."));
        }
        let found = if f.projected > 0. {
            let Some((p, z)) = second else {
                j.checks.push(Check::not_checked(format!("{name} position"), "a projected zone needs the axis at a second height: second dx dy mm at -10 mm."));
                continue;
            };
            let (p1, z) = (pair(l, p)?, mm("second height", l, z)?);
            if z == 0. {
                return Err(format!("line {l}: the second point is at a height other than the face."));
            }
            // The axis carried to the top of the projected zone. Heights are from the face, up (above it) is +.
            let t = f.projected / z;
            let top = [0, 1].map(|k| p0[k] + (p1[k] - p0[k]) * t);
            dev(top).max(dev(p0))
        } else if let Some((p, z)) = second {
            // The zone goes through the whole depth of the feature: the worse end counts.
            mm("second height", l, z)?;
            dev(pair(l, p)?).max(dev(p0))
        } else {
            dev(p0)
        };
        j.value(format!("{name} bonus"), bonus, "mm");
        j.value(format!("{name} position found (diameter)"), found, "mm");
        j.at_most(&format!("{name} position"), found, Some(f.tol + bonus), "mm");
    }
    b.finish("title, feature, measured")?;
    for f in features.iter().filter(|f| f.measured == 0) {
        j.checks.push(Check::not_checked(format!("{} position", f.name), "nothing was measured."));
    }
    if fixed {
        j.notes.push("The rule for a fixed fastener takes a projected tolerance zone on the threaded or press fit hole of the other part. Without one the fastener can lean, and the parts may not go together inside this tolerance.".into());
    }
    j.notes.push("Rules of ASME Y14.5 from memory. Position is twice the distance from the true position. Datum shift and form of the hole are not taken in.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("gdt", argv, run)
}
