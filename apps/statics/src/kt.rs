//! Row 63: a stress concentration factor from the curves of your handbook, or from a formula for a hole in a plate, and
//! the peak stress with it. No chart is supplied: you copy the points of the curves and name their source.
//!
//! Between two points of a curve the factor is straight in log-log; between two curves it is straight in the ratio of the
//! curves. Outside the points and curves the answer is Not checked: nothing is extrapolated.
//! Formulas: an elliptical hole in a wide plate 1 + 2 a / b (Inglis, exact); a round hole in a plate of width W
//! 2 + (1 - d / W)^3 on the net section (Heywood, a fit, from memory).
//! A stepped shaft in tension, bending or torsion: the fits of Peterson's charts as amesweb.info prints them (read on 24 December 2026),
//! K = C1 + C2 x + C3 x^2 + C4 x^3 with x = 2 h / D, on the small section. Each set of C adds up to 1 at x = 1 within a few percent, as it has to.
//! The page prints the square and the cube round C3 and C4 too, which cannot be: they are taken round x alone.
//! A shaft with a round-bottomed groove, a stepped flat bar and a hole across a round bar: the fits of Pilkey, Formulas for Stress, Strain, and Structural Matrices, as the same site prints them (read on
//! 24 December 2026). In the fit of the flat bar in bending up to h / r = 2 the page prints -0.200 as the last number of C4; the four sets add up to 1 at x = 1 only with +0.200, which is what is taken here.
//! An end-milled keyseat: 2.14 in bending and 3 in torsion at a bottom radius of 0.02 of the shaft, as Shigley's table gives them, from memory. A larger radius has less.

use quarter_units::{number, Kind};

use crate::field::{self, bare, Book};
use crate::hold::{between_log, margin, need_factor, points, ratio_in};
use crate::job::{self, need_pos, opt_pos, Job};
use crate::verdict::Check;

pub const HEADER: &str = "statics kt 1";
pub const END: &str = "end of the notch";
const KNOWN: &str = "title, shape, load, source, large size, small size, radius, curve, bore, hole across load, hole along load, width, hole diameter, nominal stress, nominal section, table section, allowable stress, safety factor, notch sensitivity, notch constant";

/// (the factor, the largest of the points around it)
fn from_curves(curves: &[(f64, Vec<(f64, f64)>)], outer: f64, inner: f64) -> Result<(f64, f64), String> {
    let at = |c: &(f64, Vec<(f64, f64)>)| {
        let k = between_log(&c.1, inner).ok_or_else(|| format!("radius / small size is {}, and the curve {} runs from {} to {}", number(inner), number(c.0), number(c.1[0].0), number(c.1[c.1.len() - 1].0)))?;
        let top = c.1.windows(2).find(|w| w[0].0 <= inner && inner <= w[1].0).map_or(k, |w| w[0].1.max(w[1].1));
        Ok::<(f64, f64), String>((k, top))
    };
    // A ratio worked out from two sizes meets a typed one to the last digits only.
    if let Some(c) = curves.iter().find(|c| (c.0 - outer).abs() <= 1e-9 * outer) {
        return at(c);
    }
    let Some(w) = curves.windows(2).find(|w| w[0].0 < outer && outer < w[1].0) else {
        return Err(format!("large size / small size is {}, and the curves run from {} to {}", number(outer), number(curves[0].0), number(curves[curves.len() - 1].0)));
    };
    let ((k1, t1), (k2, t2)) = (at(&w[0])?, at(&w[1])?);
    let f = (outer - w[0].0) / (w[1].0 - w[0].0);
    Ok((k1 + f * (k2 - k1), t1.max(t2)))
}

/// For each load: from h / r, to h / r, and the three numbers of C1 to C4 (plain, by sqrt(h / r), by h / r).
type Fit = (&'static str, f64, f64, [[f64; 3]; 4]);
const SHAFT: [Fit; 5] = [
    ("tension", 0.1, 2., [[0.926, 1.157, -0.099], [0.012, -3.036, 0.961], [-0.302, 3.977, -1.744], [0.365, -2.098, 0.878]]),
    ("tension", 2., 20., [[1.200, 0.860, -0.022], [-1.805, -0.346, -0.038], [2.198, -0.486, 0.165], [-0.593, -0.028, -0.106]]),
    ("bending", 0.1, 2., [[0.947, 1.206, -0.131], [0.022, -3.405, 0.915], [0.869, 1.777, -0.555], [-0.810, 0.422, -0.260]]),
    ("bending", 2., 20., [[1.232, 0.832, -0.008], [-3.813, 0.968, -0.260], [7.423, -4.868, 0.869], [-3.839, 3.070, -0.600]]),
    ("torsion", 0.25, 4., [[0.905, 0.783, -0.075], [-0.437, -1.969, 0.553], [1.557, 1.073, -0.578], [-1.061, 0.171, 0.086]]),
];

const GROOVE: [Fit; 6] = [
    ("tension", 0.1, 2., [[0.89, 2.208, -0.094], [-0.923, -6.678, 1.638], [2.893, 6.448, -2.516], [-1.912, -1.944, 0.963]]),
    ("tension", 2., 50., [[1.037, 1.967, 0.002], [-2.679, -2.980, -0.053], [3.090, 2.124, 0.165], [-0.424, -1.153, -0.106]]),
    ("bending", 0.25, 2., [[0.594, 2.958, -0.520], [0.422, -10.545, 2.692], [0.501, 14.375, -4.486], [-0.613, -6.573, 2.177]]),
    ("bending", 2., 50., [[0.965, 1.926, 0.], [-2.773, -4.414, -0.017], [4.785, 4.681, 0.096], [-1.995, -2.241, -0.074]]),
    ("torsion", 0.25, 2., [[0.966, 1.056, -0.022], [-0.192, -4.037, 0.674], [0.808, 5.321, -1.231], [-0.567, -2.364, 0.566]]),
    ("torsion", 2., 50., [[1.089, 0.924, 0.018], [-1.504, -2.141, -0.047], [2.486, 2.289, 0.091], [-1.056, -1.104, -0.059]]),
];
const FLAT_BAR: [Fit; 4] = [
    ("tension", 0.1, 2., [[1.006, 1.008, -0.044], [-0.115, -0.584, 0.315], [0.245, -1.006, -0.257], [-0.135, 0.582, -0.017]]),
    ("tension", 2., 20., [[1.020, 1.009, -0.048], [-0.065, -0.165, -0.007], [-3.459, 1.266, -0.016], [3.505, -2.109, 0.069]]),
    ("bending", 0.1, 2., [[1.006, 0.967, 0.013], [-0.270, -2.372, 0.708], [0.662, 1.157, -0.908], [-0.405, 0.249, 0.200]]),
    ("bending", 2., 20., [[1.058, 1.002, -0.038], [-3.652, 1.639, -0.436], [6.170, -5.687, 1.175], [-2.558, 3.046, -0.701]]),
];

fn stepped(fits: &[Fit], load: &str, big: f64, small: f64, r: f64) -> Result<f64, String> {
    let h = (big - small) / 2.;
    let (t, x) = (h / r, 2. * h / big);
    let near = 1e-9;
    let fit = fits.iter().find(|f| f.0 == load && f.1 * (1. - near) <= t && t <= f.2 * (1. + near)).ok_or_else(|| {
        let ends: Vec<&Fit> = fits.iter().filter(|f| f.0 == load).collect();
        format!("step height / radius is {}, and the fit for {load} goes from {} to {}", number(t), number(ends[0].1), number(ends[ends.len() - 1].2))
    })?;
    let c = fit.3.map(|c| c[0] + c[1] * t.sqrt() + c[2] * t);
    Ok((c[0] + c[1] * x + c[2] * x * x + c[3] * x * x * x).max(1.))
}

/// A round hole across a round bar or tube, on the section without the hole: b is the bore and w the hole, over the outside.
fn across(bending: bool, b: f64, w: f64) -> Result<f64, String> {
    let most = if bending { 0.4 } else { 0.45 };
    if b > 0.9 || w > most * (1. + 1e-9) {
        return Err(format!("the bore is {} and the hole {} of the outside, and the fit goes to 0.9 and {}", number(b), number(w), number(most)));
    }
    let c: [f64; 3] = if bending {
        [-6.250 - 0.585 * b + 3.115 * b * b, 41. - 1.071 * b - 6.746 * b * b, -45. + 1.389 * b + 13.889 * b * b]
    } else {
        [0.427 - 6.770 * b + 22.698 * b * b - 16.670 * b * b * b, 11.357 + 15.665 * b - 60.929 * b * b + 41.501 * b * b * b, 0.]
    };
    Ok(3. + c[0] * w + c[1] * w * w + c[2] * w * w * w)
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "stress concentration")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let shape = b.need("shape", "curves, stepped shaft, grooved shaft, stepped flat bar, hole across a shaft, keyseat, elliptical hole or hole in a plate.")?;
    let mut j = Job::new(format!("Stress concentration {title}"));
    // Which section the factor belongs to. `turn` is what takes a stress on the other section to this one.
    let (kt, section, turn, radius): (Result<f64, String>, String, f64, f64) = match shape.1.to_lowercase().as_str() {
        "curves" => {
            let source = b.need("source", "Name the handbook, its edition and the chart.")?;
            if crate::shop::says_nothing(&source.1) {
                return Err(format!("line {}: the source is empty or names nothing. Name the handbook, its edition and the chart.", source.0));
            }
            let (large, small, r) = (need_pos(&mut b, "large size", Kind::LENGTH)?, need_pos(&mut b, "small size", Kind::LENGTH)?, need_pos(&mut b, "radius", Kind::LENGTH)?);
            if large <= small {
                return Err("the large size has to be more than the small size.".into());
            }
            let mut curves: Vec<(f64, Vec<(f64, f64)>)> = vec![];
            for g in b.many("curve") {
                let Some((o, pts)) = g.1.split_once(':') else { return Err(format!("line {}: a curve is its ratio, a colon, and its points, as in 1.5: 0.05 2.1, 0.1 1.7.", g.0)) };
                let o = bare("ratio of the curve", g.0, o)?;
                let pts = points("curve", g.0, pts)?;
                if o <= 1. {
                    return Err(format!("line {}: the ratio large size / small size of a curve is more than 1.", g.0));
                }
                if pts.iter().any(|p| p.1 < 1.) {
                    return Err(format!("line {}: a stress concentration factor is 1 or more. The points are radius / small size, then the factor.", g.0));
                }
                if curves.iter().any(|c| c.0 == o) {
                    return Err(format!("line {}: the curve {} is there twice.", g.0, number(o)));
                }
                curves.push((o, pts));
            }
            if curves.is_empty() {
                return Err("there is no curve. Enter one as curve = 1.5: 0.05 2.1, 0.1 1.7.".into());
            }
            curves.sort_by(|a, c| a.0.total_cmp(&c.0));
            let g = b.need("table section", "net if the chart divides by the small section, gross if by the large one.")?;
            let section = g.1.to_lowercase();
            if !["net", "gross"].contains(&section.as_str()) {
                return Err(format!("line {}: the table section is net or gross.", g.0));
            }
            j.value("large size / small size", large / small, "");
            j.value("radius / small size", r / small, "");
            let k = from_curves(&curves, large / small, r / small);
            if let Ok((_, top)) = &k {
                j.value("largest point around it", *top, "");
            }
            j.notes.push(format!("Curves typed from: {}. They are not compared with that source here.", source.1));
            // The size alone does not say how the nominal stress changes with the section, so no change is made.
            (k.map(|k| k.0), section, f64::NAN, r)
        }
        form @ ("stepped shaft" | "grooved shaft" | "stepped flat bar") => {
            let fits: &[Fit] = match form { "stepped shaft" => &SHAFT, "grooved shaft" => &GROOVE, _ => &FLAT_BAR };
            let loads = if form == "stepped flat bar" { "tension or bending" } else { "tension, bending or torsion" };
            let load = b.need("load", &format!("{loads}."))?;
            let kind = load.1.to_lowercase();
            if !fits.iter().any(|f| f.0 == kind) {
                return Err(format!("line {}: the load is {loads}, not \"{}\".", load.0, load.1));
            }
            let (large, small, r) = (need_pos(&mut b, "large size", Kind::LENGTH)?, need_pos(&mut b, "small size", Kind::LENGTH)?, need_pos(&mut b, "radius", Kind::LENGTH)?);
            if large <= small {
                return Err("the large size has to be more than the small size.".into());
            }
            if r > (large - small) / 2. * (1. + 1e-9) && kind != "torsion" {
                j.notes.push("The radius is larger than the step is high, so the round does not end square to the shoulder.".into());
            }
            let what = match form { "stepped shaft" => "A shoulder of a round shaft", "grooved shaft" => "A groove with a round bottom about a shaft", _ => "Shoulders on both sides of a flat bar, bent in its plane, with a long wide part (a short one has less)," };
            j.notes.push(format!("{what} in {kind}: a fit of Peterson's chart. Read off the chart itself it can differ by about 5 %. The nominal stress is the one of the small {}{}.", if form == "stepped flat bar" { "width" } else { "diameter" }, if kind == "torsion" { ", in shear, and so is the peak stress" } else { "" }));
            (stepped(fits, &kind, large, small, r), "net".into(), f64::NAN, r)
        }
        "hole across a shaft" => {
            let load = b.need("load", "tension or bending.")?;
            let bending = match load.1.to_lowercase().as_str() {
                "tension" => false,
                "bending" => true,
                o => return Err(format!("line {}: the load is tension or bending, not \"{o}\".", load.0)),
            };
            let (large, d) = (need_pos(&mut b, "large size", Kind::LENGTH)?, need_pos(&mut b, "hole diameter", Kind::LENGTH)?);
            let bore = opt_pos(&mut b, "bore", Kind::LENGTH)?.unwrap_or(0.);
            if bore >= large || d >= large {
                return Err("the bore and the hole are smaller than the large size.".into());
            }
            j.notes.push("A round hole square through a round bar or tube, on the section without the hole, bent so that the ends of the hole are pulled and pressed the most. The bar is solid unless a bore is typed.".into());
            (across(bending, bore / large, d / large), "gross".into(), f64::NAN, d / 2.)
        }
        "keyseat" => {
            let load = b.need("load", "bending or torsion.")?;
            let k: f64 = match load.1.to_lowercase().as_str() {
                "bending" => 2.14,
                "torsion" => 3.,
                o => return Err(format!("line {}: the load is bending or torsion, not \"{o}\".", load.0)),
            };
            let (large, r) = (need_pos(&mut b, "large size", Kind::LENGTH)?, need_pos(&mut b, "radius", Kind::LENGTH)?);
            j.notes.push("A keyseat cut with an end mill: the table value for a radius of 0.02 of the shaft, from memory of Shigley. A larger radius has less, so it is on the safe side there. The nominal stress is the one of the whole shaft, without the keyseat. The key that presses on its side is not in it.".into());
            (if r / large >= 0.02 * (1. - 1e-9) { Ok(k) } else { Err(format!("the radius is {} of the shaft, and the table begins at 0.02", number(r / large))) }, "gross".into(), f64::NAN, r)
        }
        "elliptical hole" => {
            let (across, along) = (need_pos(&mut b, "hole across load", Kind::LENGTH)?, need_pos(&mut b, "hole along load", Kind::LENGTH)?);
            j.notes.push("An elliptical hole in a plate that is wide against it: 1 + 2 x half size across / half size along the load.".into());
            // The radius at the end of the axis across the load.
            (Ok(1. + 2. * across / along), "gross".into(), f64::NAN, (along / 2.).powi(2) / (across / 2.))
        }
        "hole in a plate" => {
            let (w, d) = (need_pos(&mut b, "width", Kind::LENGTH)?, need_pos(&mut b, "hole diameter", Kind::LENGTH)?);
            if d >= w {
                return Err("the hole is as wide as the plate.".into());
            }
            j.notes.push("A round hole in the middle of a plate in tension: 2 + (1 - d / W)^3 on the net section, a fit by Heywood, from memory. It is a few percent off the exact curve.".into());
            (Ok(2. + (1. - d / w).powi(3)), "net".into(), w / (w - d), d / 2.)
        }
        o => return Err(format!("line {}: the shape is curves, stepped shaft, grooved shaft, stepped flat bar, hole across a shaft, keyseat, elliptical hole or hole in a plate, not \"{o}\".", shape.0)),
    };
    let nominal = opt_pos(&mut b, "nominal stress", Kind::PRESSURE)?;
    let on = b.once("nominal section")?;
    let allow = opt_pos(&mut b, "allowable stress", Kind::PRESSURE)?;
    let fs = need_factor(&mut b, "safety factor")?;
    let q = b.once("notch sensitivity")?.map(|g| ratio_in("notch sensitivity", &g, 0., 1.)).transpose()?;
    let a = opt_pos(&mut b, "notch constant", Kind::LENGTH)?;
    b.finish(KNOWN)?;
    if q.is_some() && a.is_some() {
        return Err("enter the notch sensitivity or the notch constant, not both.".into());
    }
    let name = "peak stress";
    let kt = match kt {
        Ok(k) => k,
        Err(why) => {
            j.checks.push(Check::not_checked("stress concentration factor", format!("{why}. Nothing is extrapolated.")));
            j.checks.push(Check::not_checked(name, "there is no factor for these sizes."));
            return Ok(j);
        }
    };
    j.value(format!("stress concentration factor, {section} section"), kt, "");
    // Peterson: q = 1 / (1 + a / r).
    if let Some(q) = q.or_else(|| a.map(|a| 1. / (1. + a / radius))) {
        j.value("notch sensitivity", q, "");
        j.value("fatigue factor", 1. + q * (kt - 1.), "");
    }
    match (nominal, on) {
        (Some(s), Some(g)) => {
            let have = g.1.to_lowercase();
            if !["net", "gross"].contains(&have.as_str()) {
                return Err(format!("line {}: the nominal section is net or gross.", g.0));
            }
            let s = if have == section { Some(s) } else if turn.is_finite() { Some(s * turn) } else { None };
            match s {
                Some(s) => {
                    j.value("peak stress", kt * s / 1e6, "MPa");
                    margin(&mut j, name, kt * s, allow, fs, 1e6, "MPa", "the allowable stress at the notch");
                }
                None => j.checks.push(Check::not_checked(name, format!("the factor is for the {section} section and the nominal stress is on the {have} section. Enter the stress on the {section} section."))),
            }
        }
        (Some(_), None) => j.checks.push(Check::not_checked(name, "Enter nominal section = net, or nominal section = gross.")),
        _ => j.checks.push(Check::not_checked(name, "no nominal stress was entered.")),
    }
    j.notes.push("Elastic stress at one notch alone. A peak stress over yield is not a real stress.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("kt", argv, run)
}
