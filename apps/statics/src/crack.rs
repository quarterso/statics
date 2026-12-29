//! Rows 190 to 192: growth of a crack by the Paris law, the residual strength with a crack, and the inspection interval:
//! `statics crack FILE.crack [--json]`.
//!
//! ```text
//! Statics crack 1
//! title = invented test plate
//! case = centre crack            wide plate | centre crack | edge crack
//! width = 100 mm                 centre crack and edge crack only; a wide plate has none
//! initial size = 1 mm            a0: the half length of a centre crack, the depth of an edge crack
//! stress range = 100 MPa         constant amplitude, on the gross section
//! R = 0.1                        smallest over largest stress, below 1
//! C = 1e-11                      the Paris constant; it means nothing without the next line
//! C units = m/cycle, MPa*sqrt(m) da/dN in m, mm or in per cycle; dK in MPa*sqrt(m), MPa*sqrt(mm) or ksi*sqrt(in)
//! paris exponent = 3             between 1 and 10, or the C and the exponent may have been swapped
//! threshold = 3 MPa*sqrt(m)      optional: no growth at or below it (a space between the number and its unit)
//! toughness = 60 MPa*sqrt(m)     the fracture toughness that goes with this thickness: yours
//! limit stress = 200 MPa         the gross stress at limit load
//! yield strength = 400 MPa       the centre crack needs it (net section yield); a wide plate gives no PASS without it
//! residual size = 10 mm          optional: the crack size where the residual strength is judged (row 191)
//! detectable size = 2 mm         optional: the smallest crack an inspection finds (row 192)
//! scatter factor = 2             needed with a detectable size: the life is divided by it
//! required life = 50000 cycles   optional
//! planned interval = 10000 cycles optional, needs the detectable size
//! end of the crack
//! ```
//! Stress intensity, K = S · beta(a) · sqrt(pi · a): a wide plate (beta 1, the crack is small against the width); a centre crack of the
//! half length a in a plate of the width W, beta = sqrt(sec(pi a / W)) (Feddersen), used up to 2a/W = 0.6, a choice of Statics; an edge crack
//! of the depth a, beta = 1.12 - 0.231 x + 10.55 x² - 21.72 x³ + 30.39 x⁴ with x = a / W, the polynomial of Tada, Paris and Irwin (from memory,
//! not opened), within 0.5 percent up to x = 0.6, which is as far as it is used. Past the range a result is Not checked.
//! Growth: da/dN = C · dK^m, dK = S_range · beta · sqrt(pi a), integrated from the initial size to the critical size
//! N = integral of da / (C dK^m), worked in ln(a) by Simpson's rule with the steps doubled until two results agree to 1e-12 (relative).
//! For a wide plate the closed form (a0^(1-m/2) - ac^(1-m/2)) / (C (1-m/2) (S sqrt(pi))^m) is worked too, and the two are compared.
//! With R below 0 only the tension part of the cycle is counted (dK from the largest stress). The critical size is where K reaches the
//! toughness at the limit stress, or, for the centre crack, where the net section reaches yield, whichever is smaller. The residual strength
//! margin is the allowable stress over the limit stress, less one. The inspection interval is the life from the detectable size (not under the
//! initial size) to the critical size, divided by the scatter factor. Not in this sum: retardation and acceleration, region III growth,
//! plasticity at the tip, thickness effects, and for an edge crack net section collapse (the ligament bends), which is Not checked.

use quarter_units::Kind;
use serde_json::json;

use crate::field::{bare, items, n, plain, pos, Book, Got};
use crate::margins::Say;

pub const HEADER: &str = "Statics crack 1";
pub const END: &str = "end of the crack";
const TOL: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Case {
    Wide,
    Centre,
    Edge,
}

#[derive(Debug, Clone)]
pub struct Crack {
    pub title: String,
    pub case: Case,
    /// m
    pub width: Option<f64>,
    /// m
    pub a0: f64,
    /// MPa
    pub range: f64,
    pub r: f64,
    /// Paris constant in m per cycle with dK in MPa·sqrt(m).
    pub c_si: f64,
    pub c_typed: f64,
    pub c_units: String,
    pub m: f64,
    /// MPa·sqrt(m)
    pub threshold: Option<f64>,
    pub kc: f64,
    /// MPa
    pub limit: f64,
    pub yield_: Option<f64>,
    pub residual: Option<f64>,
    pub detectable: Option<f64>,
    pub scatter: Option<f64>,
    pub required: Option<f64>,
    pub planned: Option<f64>,
    pub yield_unused: bool,
}

/// How many MPa·sqrt(m) one of this unit is.
fn k_factor(u: &str) -> Option<f64> {
    let s: String = u.chars().filter(|c| !c.is_whitespace()).collect::<String>().replace('·', "*").replace('⋅', "*").replace('√', "sqrt");
    let s = s.replace(['*', '(', ')'], "");
    match s.as_str() {
        "MPasqrtm" | "MPam^0.5" => Some(1.),
        "MPasqrtmm" => Some(1. / 1000f64.sqrt()),
        "ksisqrtin" => Some(6.894_757_293_168_361 * 0.0254f64.sqrt()),
        _ => None,
    }
}

pub(crate) fn kval(name: &str, g: &Got) -> Result<f64, String> {
    let t = g.1.trim();
    let Some((num, unit)) = t.split_once(char::is_whitespace) else {
        return Err(format!("line {}: {name} \"{t}\" needs a number, a space and its unit (MPa*sqrt(m), MPa*sqrt(mm) or ksi*sqrt(in)). Nothing is taken for a missing unit.", g.0));
    };
    let v = bare(name, g.0, num)?;
    let f = k_factor(unit).ok_or_else(|| format!("line {}: {name}: the unit \"{}\" is not known. Use MPa*sqrt(m), MPa*sqrt(mm) or ksi*sqrt(in).", g.0, unit.trim()))?;
    if v <= 0. {
        return Err(format!("line {}: the {name} has to be more than 0.", g.0));
    }
    Ok(v * f)
}

fn cycles(name: &str, g: &Got) -> Result<f64, String> {
    let parts: Vec<&str> = g.1.split_whitespace().collect();
    if parts.len() != 2 || !["cycles", "cycle"].contains(&parts[1]) {
        return Err(format!("line {}: {name} \"{}\" has to be a number and the word cycles, as in 50000 cycles.", g.0, g.1));
    }
    let v = bare(name, g.0, parts[0])?;
    if v <= 0. {
        return Err(format!("line {}: the {name} has to be more than 0.", g.0));
    }
    Ok(v)
}

pub fn parse(text: &str) -> Result<Crack, String> {
    let mut b = Book::new(items(text, HEADER, END, "crack")?);
    let known = "title, case, width, initial size, stress range, R, C, C units, paris exponent, threshold, toughness, limit stress, yield strength, residual size, detectable size, scatter factor, required life, planned interval";
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let g = b.need("case", "Say wide plate, centre crack or edge crack.")?;
    let case = match g.1.to_lowercase().as_str() {
        "wide plate" => Case::Wide,
        "centre crack" | "center crack" => Case::Centre,
        "edge crack" => Case::Edge,
        o => return Err(format!("line {}: the case \"{o}\" is not known. Known: wide plate, centre crack, edge crack.", g.0)),
    };
    let width = match (b.once("width")?, case) {
        (Some(g), Case::Wide) => return Err(format!("line {}: a wide plate has no width here. For a plate of a width, say centre crack.", g.0)),
        (Some(g), _) => Some(pos("width", &g, Kind::LENGTH)?),
        (None, Case::Wide) => None,
        (None, _) => return Err("the line \"width\" is missing. A centre crack and an edge crack need the width of the plate.".into()),
    };
    let g = b.need("initial size", "Nothing is taken for the initial crack size.")?;
    let a0 = pos("initial size", &g, Kind::LENGTH)?;
    let g = b.need("stress range", "Constant amplitude: give the range of the stress.")?;
    let range = pos("stress range", &g, Kind::PRESSURE)? / 1e6;
    let g = b.need("r", "Nothing is taken for the stress ratio R.")?;
    let r = plain("R", &g)?;
    if r >= 1. {
        return Err(format!("line {}: R is {}: it has to be below 1.", g.0, n(r)));
    }
    if r < -5. {
        return Err(format!("line {}: R is {}: below -5 it is more likely a slip than a stress ratio.", g.0, n(r)));
    }
    let gc = b.need("c", "Nothing is taken for the Paris constant.")?;
    let c_typed = plain("C", &gc)?;
    if c_typed <= 0. {
        return Err(format!("line {}: C has to be more than 0.", gc.0));
    }
    let gu = b.need("c units", "C means nothing without its units: write them in full, as in m/cycle, MPa*sqrt(m).")?;
    let (da, dk) = gu.1.split_once(',').ok_or_else(|| format!("line {}: C units \"{}\" has two parts with a comma: da/dN, then dK, as in m/cycle, MPa*sqrt(m).", gu.0, gu.1))?;
    let da = da.trim();
    let da_unit = da.strip_suffix("/cycles").or_else(|| da.strip_suffix("/cycle")).ok_or_else(|| format!("line {}: the unit of da/dN \"{da}\" has to be m/cycle, mm/cycle or in/cycle.", gu.0))?;
    let fa = match da_unit.trim() {
        "m" => 1.,
        "mm" => 1e-3,
        "in" => 0.0254,
        o => return Err(format!("line {}: the length \"{o}\" in the unit of da/dN is not known. Use m, mm or in.", gu.0)),
    };
    let fk = k_factor(dk).ok_or_else(|| format!("line {}: the unit of dK \"{}\" is not known. Use MPa*sqrt(m), MPa*sqrt(mm) or ksi*sqrt(in).", gu.0, dk.trim()))?;
    let g = b.need("paris exponent", "Nothing is taken for the exponent.")?;
    let m = plain("paris exponent", &g)?;
    if !(1. ..=10.).contains(&m) {
        return Err(format!("line {}: the Paris exponent {} is not between 1 and 10. C and the exponent may have been typed the wrong way round.", g.0, n(m)));
    }
    // da[unit] = C dK[unit]^m, with dK[unit] = dK[MPa·sqrt(m)] / fk, and da[m] = fa · da[unit].
    let c_si = c_typed * fa * fk.powf(-m);
    let threshold = match b.once("threshold")? {
        Some(g) => Some(kval("threshold", &g)?),
        None => None,
    };
    let g = b.need("toughness", "Nothing is taken for the fracture toughness.")?;
    let kc = kval("toughness", &g)?;
    let g = b.need("limit stress", "The critical size is found at the limit load: give its gross stress.")?;
    let limit = pos("limit stress", &g, Kind::PRESSURE)? / 1e6;
    let yield_ = match b.once("yield strength")? {
        Some(g) => Some(pos("yield strength", &g, Kind::PRESSURE)? / 1e6),
        None => None,
    };
    if case == Case::Centre && yield_.is_none() {
        return Err("the line \"yield strength\" is missing. The net section of a centre crack can yield before the toughness is reached, and that is checked.".into());
    }
    let mut size = |key: &str| -> Result<Option<f64>, String> {
        match b.once(key)? {
            Some(g) => Ok(Some(pos(key, &g, Kind::LENGTH)?)),
            None => Ok(None),
        }
    };
    let residual = size("residual size")?;
    let detectable = size("detectable size")?;
    let scatter = match b.once("scatter factor")? {
        Some(g) => {
            let v = pos("scatter factor", &g, Kind::NUMBER)?;
            // Under 1 it would make the inspection interval longer than the life.
            if v < 1. {
                return Err(format!("line {}: the scatter factor is {}. A factor is 1 or more.", g.0, n(v)));
            }
            Some(v)
        }
        None => None,
    };
    if detectable.is_some() && scatter.is_none() {
        return Err("the line \"scatter factor\" is missing. The life from the detectable size is divided by a factor that you give: nothing is taken.".into());
    }
    if detectable.is_none() && scatter.is_some() {
        return Err("a scatter factor was given and no detectable size.".into());
    }
    let required = match b.once("required life")? {
        Some(g) => Some(cycles("required life", &g)?),
        None => None,
    };
    let planned = match b.once("planned interval")? {
        Some(g) => Some(cycles("planned interval", &g)?),
        None => None,
    };
    if planned.is_some() && detectable.is_none() {
        return Err("a planned interval was given, and the interval needs a detectable size and a scatter factor.".into());
    }
    b.finish(known)?;
    let smax = range / (1. - r);
    if smax > limit * (1. + TOL) {
        return Err(format!("the largest stress of the cycle, {} MPa, is above the limit stress {} MPa.", n(smax), n(limit)));
    }
    let yield_unused = case == Case::Edge && yield_.is_some();
    Ok(Crack { title, case, width, a0, range, r, c_si, c_typed, c_units: gu.1.clone(), m, threshold, kc, limit, yield_, residual, detectable, scatter, required, planned, yield_unused })
}

pub(crate) fn beta(case: Case, w: f64, a: f64) -> f64 {
    match case {
        Case::Wide => 1.,
        Case::Centre => (1. / (std::f64::consts::PI * a / w).cos()).sqrt(),
        Case::Edge => {
            let x = a / w;
            1.12 - 0.231 * x + 10.55 * x * x - 21.72 * x * x * x + 30.39 * x * x * x * x
        }
    }
}

pub(crate) fn a_max(case: Case, w: f64) -> f64 {
    match case {
        Case::Wide => f64::INFINITY,
        Case::Centre => 0.3 * w,
        Case::Edge => 0.6 * w,
    }
}

fn simpson(g: &dyn Fn(f64) -> f64, u1: f64, u2: f64, n: usize) -> f64 {
    let h = (u2 - u1) / n as f64;
    let mut s = g(u1) + g(u2);
    for i in 1..n {
        s += g(u1 + i as f64 * h) * if i % 2 == 1 { 4. } else { 2. };
    }
    s * h / 3.
}

/// The cycles from size a1 to size a2 (a1 below a2).
fn life(k: &Crack, dk_range: f64, a1: f64, a2: f64) -> f64 {
    let w = k.width.unwrap_or(1.);
    let g = |u: f64| {
        let a = u.exp();
        a / (k.c_si * (dk_range * beta(k.case, w, a) * (std::f64::consts::PI * a).sqrt()).powf(k.m))
    };
    let (u1, u2) = (a1.ln(), a2.ln());
    let mut nn = 256;
    let mut prev = simpson(&g, u1, u2, nn);
    loop {
        nn *= 2;
        let cur = simpson(&g, u1, u2, nn);
        if (cur - prev).abs() <= 1e-12 * cur.abs() || nn >= 1 << 22 {
            return cur;
        }
        prev = cur;
    }
}

fn closed_form(k: &Crack, dk_range: f64, a1: f64, a2: f64) -> f64 {
    let p = 1. - k.m / 2.;
    let base = k.c_si * (dk_range * std::f64::consts::PI.sqrt()).powf(k.m);
    if p.abs() < 1e-12 {
        (a2 / a1).ln() / base
    } else {
        (a2.powf(p) - a1.powf(p)) / (base * p)
    }
}

#[derive(Debug, Clone)]
pub struct Check {
    pub name: String,
    pub say: Say,
    pub margin: Option<f64>,
    pub detail: String,
}

pub struct Answer {
    pub smax: f64,
    pub dk_range_stress: f64,
    pub a_max: f64,
    /// Critical size in m and what decides it.
    pub a_crit: Option<(f64, &'static str)>,
    pub why_no_crit: String,
    pub life: Option<f64>,
    pub why_no_life: String,
    pub closed: Option<(f64, f64)>,
    pub det_life: Option<f64>,
    pub interval: Option<f64>,
    pub residual: Option<(f64, f64, Option<f64>)>,
    pub rate10: f64,
    pub checks: Vec<Check>,
    pub dk0: f64,
}

pub fn work(k: &Crack) -> Result<Answer, String> {
    let w = k.width.unwrap_or(1.);
    let pi = std::f64::consts::PI;
    let smax = k.range / (1. - k.r);
    let dk_stress = if k.r < 0. { smax } else { k.range };
    let amax = a_max(k.case, w);
    let kk = |s: f64, a: f64| s * beta(k.case, w, a) * (pi * a).sqrt();
    let mut checks: Vec<Check> = vec![];
    let nc = |name: &str, why: String| Check { name: name.into(), say: Say::NotChecked, margin: None, detail: why };
    // The critical size.
    let a_k: Option<f64> = match k.case {
        Case::Wide => Some((k.kc / k.limit).powi(2) / pi),
        _ if kk(k.limit, amax) < k.kc => None,
        _ => {
            let (mut lo, mut hi) = (1e-12 * w, amax);
            for _ in 0..200 {
                let mid = (lo + hi) / 2.;
                if kk(k.limit, mid) < k.kc { lo = mid } else { hi = mid }
            }
            Some((lo + hi) / 2.)
        }
    };
    let a_net = match (k.case, k.yield_) {
        (Case::Centre, Some(y)) => Some((w * (1. - k.limit / y) / 2.).max(0.)),
        _ => None,
    };
    let (a_crit, why_no_crit) = match (a_k, a_net) {
        (Some(ak), Some(an)) if an < ak => (Some((an, "net section yield")), String::new()),
        (Some(ak), _) => (Some((ak, "fracture toughness")), String::new()),
        (None, Some(an)) if an < amax => (Some((an, "net section yield")), String::new()),
        (None, _) => (None, format!("the toughness is not reached at the largest crack that the stress intensity solution covers ({} mm): the critical size is beyond the range of the correction.", n(amax * 1e3))),
    };
    // Is the Paris constant of a believable size? A mistake of a unit is a mistake of many powers of ten.
    let rate10 = k.c_si * 10f64.powf(k.m);
    let paris_ok = if (1e-13..=1e-4).contains(&rate10) { Ok(()) } else { Err(format!("with this C and exponent the crack grows {} m per cycle at dK = 10 MPa*sqrt(m); metals grow between 1e-13 and 1e-4. The units of C may be wrong.", n(rate10))) };
    let dk0 = kk(k.range, k.a0);
    let dk0 = if k.r < 0. { kk(smax, k.a0) } else { dk0 };
    let mut life_n = None;
    let mut why_no_life = String::new();
    let mut closed = None;
    let mut det_life = None;
    let mut interval = None;
    let past = |a: f64| a > amax;
    // The size where growth begins: the life starts there.
    let grows = |a: f64| match k.threshold {
        Some(th) => dk_stress * beta(k.case, w, a) * (pi * a).sqrt() > th,
        None => true,
    };
    let life_between = |a1: f64, a2: f64| -> f64 {
        if a1 >= a2 {
            0.
        } else if !grows(a1) {
            f64::INFINITY
        } else {
            life(k, dk_stress, a1, a2)
        }
    };
    match (&a_crit, &paris_ok) {
        (None, _) => why_no_life = why_no_crit.clone(),
        (_, Err(e)) => why_no_life = e.clone(),
        (Some((ac, _)), _) if past(k.a0) => {
            let _ = ac;
            why_no_life = format!("the initial size {} mm is beyond the range of the stress intensity solution ({} mm).", n(k.a0 * 1e3), n(amax * 1e3));
        }
        (Some((ac, _)), _) => {
            let l = life_between(k.a0, *ac);
            life_n = Some(l);
            if k.case == Case::Wide && l.is_finite() && l > 0. {
                let cf = closed_form(k, dk_stress, k.a0, *ac);
                closed = Some((cf, l));
                if (cf - l).abs() > 1e-6 * cf.abs() {
                    life_n = None;
                    why_no_life = format!("the integration ({} cycles) and the closed form ({} cycles) differ by more than 1e-6: the integration is not trusted.", n(l), n(cf));
                }
            }
            if let (Some(det), Some(sf)) = (k.detectable, k.scatter) {
                let start = det.max(k.a0);
                let dl = life_between(start, *ac);
                det_life = Some(dl);
                interval = Some(dl / sf);
            }
        }
    }
    // The checks.
    match &a_crit {
        None => checks.push(nc("initial crack below the critical size", why_no_crit.clone())),
        Some((ac, _)) if past(k.a0) => {
            let _ = ac;
            checks.push(nc("initial crack below the critical size", format!("the initial size is beyond the range of the stress intensity solution ({} mm).", n(amax * 1e3))));
        }
        Some((ac, by)) => {
            let m = ac / k.a0 - 1.;
            checks.push(Check { name: "initial crack below the critical size".into(), say: if m >= -TOL { Say::Pass } else { Say::Fail }, margin: Some(m), detail: format!("critical size {} mm by {by}, initial {} mm", n(ac * 1e3), n(k.a0 * 1e3)) });
        }
    }
    let mut residual = None;
    if let Some(rs) = k.residual {
        if past(rs) {
            checks.push(nc("residual strength", format!("the crack size {} mm is beyond the range of the stress intensity solution ({} mm).", n(rs * 1e3), n(amax * 1e3))));
        } else {
            let s_k = k.kc / (beta(k.case, w, rs) * (pi * rs).sqrt());
            let s_net = match (k.case, k.yield_) {
                (Case::Centre, Some(y)) => Some(y * (w - 2. * rs) / w),
                _ => None,
            };
            let allow = s_net.map_or(s_k, |s| s.min(s_k));
            residual = Some((s_k, allow, s_net));
            let m = allow / k.limit - 1.;
            let (say, by) = if k.case == Case::Edge {
                // The toughness alone is not enough: the ligament of an edge crack can collapse first.
                if m < -TOL { (Say::Fail, "toughness") } else { (Say::NotChecked, "toughness") }
            } else if s_net.is_some_and(|s| s < s_k) {
                (if m >= -TOL { Say::Pass } else { Say::Fail }, "net section yield")
            } else {
                (if m >= -TOL { Say::Pass } else { Say::Fail }, "toughness")
            };
            // Near yield the smaller of the two is too much: the strip yield model of `statics residual` has to carry the limit load too.
            let joint = k.yield_.filter(|_| k.case != Case::Edge).map(|yields| crate::residual::Plate { case: k.case, w, kc: k.kc, yields }.strength(rs));
            if let Some(s) = joint.filter(|s| say == Say::Pass && *s < k.limit) {
                checks.push(nc("residual strength at the named crack size", format!("allowable stress {} MPa by {by}, but toughness and yielding together give {} MPa, under the limit stress {} MPa. Use statics residual.", n(allow), n(s), n(k.limit))));
            } else {
                checks.push(Check {
                    name: "residual strength at the named crack size".into(),
                    say,
                    margin: Some(m),
                    detail: if say == Say::NotChecked { format!("allowable stress {} MPa by toughness gives margin {}, and net section collapse of an edge crack is not worked out here, so the margin may be less", n(allow), n(m)) } else { format!("allowable stress {} MPa by {by} against the limit stress {} MPa", n(allow), n(k.limit)) },
                });
            }
        }
    }
    if let Some(req) = k.required {
        match life_n {
            Some(l) => {
                let m = if l.is_finite() { l / req - 1. } else { f64::INFINITY };
                checks.push(Check { name: "growth life against the required life".into(), say: if m >= -TOL { Say::Pass } else { Say::Fail }, margin: Some(m), detail: if l.is_finite() { format!("life {} cycles, required {} cycles", n(l), n(req)) } else { "no growth: the stress intensity range is at or below the threshold".into() } });
            }
            None => checks.push(nc("growth life against the required life", why_no_life.clone())),
        }
    }
    if let Some(pl) = k.planned {
        match interval {
            Some(i) => {
                let m = if i.is_finite() { i / pl - 1. } else { f64::INFINITY };
                checks.push(Check { name: "inspection interval against the planned interval".into(), say: if m >= -TOL { Say::Pass } else { Say::Fail }, margin: Some(m), detail: if i.is_finite() { format!("interval {} cycles, planned {} cycles", n(i), n(pl)) } else { "no growth: the stress intensity range is at or below the threshold".into() } });
            }
            None => checks.push(nc("inspection interval against the planned interval", if why_no_life.is_empty() { "the interval was not worked out.".into() } else { why_no_life.clone() })),
        }
    }
    // Toughness alone gives too much where the tip yields: over 2/3 of yield the strength is on Feddersen's line, the tangent to the
    // toughness curve from yield at no crack (NISTIR 5661, "Residual Strength Diagram"). For s = K / sqrt(pi a) the slope is -s / 2a, so it
    // touches at s = 2/3 Y (size at), and the line is s = Y (1 - a / (3 at)). His second tangent, from 2a = W, is not under the curve with
    // the width in it that is used here.
    if k.case != Case::Edge {
        let name = "yielding at the crack tip";
        match (k.yield_, a_crit) {
            (None, _) => checks.push(nc(name, "enter the yield strength: near it the toughness alone gives too much.".into())),
            (Some(y), _) if k.limit > y => checks.push(Check { name: name.into(), say: Say::Fail, margin: Some(y / k.limit - 1.), detail: format!("the limit stress {} MPa is over the yield strength {} MPa", n(k.limit), n(y)) }),
            (Some(y), Some((ac, _))) if k.limit > 2. / 3. * y => {
                let s = 2. / 3. * y;
                let (mut lo, mut hi) = (0., if amax.is_finite() { amax } else { (k.kc / s).powi(2) / pi });
                for _ in 0..200 {
                    let mid = (lo + hi) / 2.;
                    if kk(s, mid) < k.kc { lo = mid } else { hi = mid }
                }
                let line = 3. * hi * (1. - k.limit / y);
                if ac > line * (1. + 1e-9) {
                    // The lives run to a size that is not reached, so they are no pass.
                    for c in checks.iter_mut().filter(|c| c.say == Say::Pass && (c.name.contains("life") || c.name.contains("interval") || (c.name.starts_with("initial") && k.a0 > line))) {
                        c.say = Say::NotChecked;
                        c.margin = None;
                        c.detail = format!("{}, but near yield the critical size is {} mm", c.detail, n(line * 1e3));
                    }
                    checks.push(nc(name, format!("the limit stress is over 2/3 of yield, where a crack of {} mm is already critical by Feddersen's line, and the sizes here go to {} mm. Use statics residual.", n(line * 1e3), n(ac * 1e3))));
                }
            }
            _ => {}
        }
    }
    if k.case == Case::Edge {
        checks.push(nc("net section collapse", "not worked out for an edge crack: the ligament bends, and a plain net section stress would not be safe.".into()));
    }
    let all = [dk0, smax, rate10];
    if !all.iter().all(|v| v.is_finite()) {
        return Err("the numbers are too large: the result is not a number.".into());
    }
    Ok(Answer { smax, dk_range_stress: dk_stress, a_max: amax, a_crit, why_no_crit, life: life_n, why_no_life, closed, det_life, interval, residual, rate10, checks, dk0 })
}

fn word(s: Say) -> &'static str {
    match s {
        Say::Pass => "PASS",
        Say::Fail => "FAIL",
        Say::NotChecked => "Not checked",
    }
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let bad = |m: String| (String::new(), format!("refused: {m}\n"), 2);
    let usage = "usage: statics crack FILE.crack [--json]\n";
    let js = args.iter().any(|a| a == "--json");
    let files: Vec<&String> = args.iter().filter(|a| *a != "--json").collect();
    let Some(file) = files.first().filter(|_| files.len() == 1).copied() else { return bad(format!("one file is needed.\n{usage}")) };
    if file.starts_with("--") {
        return bad(format!("{file} is not known.\n{usage}"));
    }
    let text = match quarter_report::read_file(file, crate::LARGEST_FILE) { Ok(b) => String::from_utf8_lossy(&b).into_owned(), Err(e) => return bad(format!("{file}: {e}")) };
    let k = match parse(&text) { Ok(k) => k, Err(e) => return bad(format!("{file}: {e}")) };
    let a = match work(&k) { Ok(a) => a, Err(e) => return bad(format!("{file}: {e}")) };
    let fails = a.checks.iter().filter(|c| c.say == Say::Fail).count();
    let open = a.checks.iter().filter(|c| c.say == Say::NotChecked).count();
    let code = if fails > 0 { 3 } else if open > 0 { 5 } else { 0 };
    let case_name = match k.case { Case::Wide => "through crack in a wide plate", Case::Centre => "centre crack in a plate of finite width", Case::Edge => "single edge crack" };
    let mut notes = vec![
        format!("Method: {case_name}, Paris law da/dN = C dK^m with C = {} ({}), m = {}, constant amplitude, no retardation, no region III.", n(k.c_typed), k.c_units, n(k.m)),
        format!("C in m per cycle and MPa*sqrt(m) is {}; the crack grows {} m per cycle at dK = 10 MPa*sqrt(m).", n(k.c_si), n(a.rate10)),
        format!("The stress intensity solution is used up to a crack size of {} (a choice of Statics for the centre crack; the edge polynomial is good to x = 0.6).", if a.a_max.is_finite() { format!("{} mm", n(a.a_max * 1e3)) } else { "any size: the plate is wide".into() }),
        "The toughness and the Paris constants were used as written: they belong to the material, thickness and R of your data.".into(),
    ];
    if k.r < 0. {
        notes.push("R is below 0: only the tension part of the cycle is counted, so dK comes from the largest stress.".into());
    }
    if k.yield_unused {
        notes.push("The yield strength is not used for this case.".into());
    }
    if k.threshold.is_none() {
        notes.push("No threshold was typed: growth is taken at any dK.".into());
    }
    if k.detectable.is_some_and(|d| d < k.a0) {
        notes.push("The detectable size is under the initial size: the interval is counted from the initial size.".into());
    }
    if js {
        let checks: Vec<_> = a.checks.iter().map(|c| json!({"check": c.name, "result": word(c.say), "margin": c.margin, "detail": c.detail})).collect();
        let v = json!({
            "result": if code == 0 { "pass" } else if code == 3 { "fail" } else { "not checked" }, "exit": code, "title": k.title,
            "case": case_name, "largest_stress_mpa": a.smax, "delta_k_initial_mpa_sqrt_m": a.dk0, "paris_c_si": k.c_si, "rate_at_dk10_m_per_cycle": a.rate10,
            "critical_size_m": a.a_crit.map(|c| c.0), "critical_size_by": a.a_crit.map(|c| c.1), "critical_size_not_found": if a.a_crit.is_none() { Some(a.why_no_crit.clone()) } else { None },
            "life_initial_to_critical_cycles": a.life, "life_not_worked_out": if a.life.is_none() { Some(a.why_no_life.clone()) } else { None },
            "closed_form_cycles": a.closed.map(|c| c.0), "integration_cycles": a.closed.map(|c| c.1),
            "life_detectable_to_critical_cycles": a.det_life, "inspection_interval_cycles": a.interval, "scatter_factor": k.scatter,
            "residual_size_m": k.residual, "residual_allowable_by_toughness_mpa": a.residual.map(|r| r.0), "residual_allowable_mpa": a.residual.map(|r| r.1), "residual_allowable_net_section_mpa": a.residual.and_then(|r| r.2),
            "checks": checks, "notes": notes,
        });
        return (format!("{}\n", serde_json::to_string_pretty(&v).unwrap()), String::new(), code);
    }
    let cyc = |v: f64| if v.is_finite() { format!("{} cycles", n(v)) } else { "no growth (at or below the threshold)".to_string() };
    let mut t = format!("Crack{}: {case_name}, initial size {} mm, stress range {} MPa at R {}, largest stress {} MPa, limit stress {} MPa\n", if k.title.is_empty() { String::new() } else { format!(" {}", k.title) }, n(k.a0 * 1e3), n(k.range), n(k.r), n(a.smax), n(k.limit));
    t += &format!("Stress intensity range at the initial size: {} MPa*sqrt(m)\n", n(a.dk0));
    match a.a_crit {
        Some((ac, by)) => t += &format!("Critical size at the limit stress: {} mm, by {by}\n", n(ac * 1e3)),
        None => t += &format!("Critical size: Not checked: {}\n", a.why_no_crit),
    }
    match a.life {
        Some(l) => t += &format!("Growth life from the initial size to the critical size: {}\n", cyc(l)),
        None => t += &format!("Growth life: Not checked: {}\n", a.why_no_life),
    }
    if let Some((cf, l)) = a.closed {
        t += &format!("Closed form for the wide plate: {} cycles, integration {} cycles, they agree (relative difference {})\n", n(cf), n(l), n((cf - l).abs() / cf));
    }
    if let (Some(d), Some(i)) = (a.det_life, a.interval) {
        t += &format!("From the detectable size {} mm to the critical size: {}; divided by the scatter factor {}: inspection interval {}\n", n(k.detectable.unwrap_or(0.) * 1e3), cyc(d), n(k.scatter.unwrap_or(1.)), cyc(i));
    }
    if let Some((s_k, allow, s_net)) = a.residual {
        t += &format!("Residual strength at {} mm: {} MPa by toughness{}, allowable {} MPa\n", n(k.residual.unwrap_or(0.) * 1e3), n(s_k), s_net.map_or(String::new(), |s| format!(", {} MPa by net section yield", n(s))), n(allow));
    }
    for c in &a.checks {
        let m = c.margin.map_or(String::new(), |m| if m.is_finite() { format!(", margin {}", n(m)) } else { ", no limit reached".into() });
        t += &format!("{}: {}{m}: {}\n", c.name, word(c.say), if c.say == Say::NotChecked { format!("Not checked: {}", c.detail) } else { c.detail.clone() });
    }
    notes.iter().for_each(|x| t += &format!("{x}\n"));
    (t, String::new(), code)
}
