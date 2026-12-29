//! Row 69: an adhesive lap joint. A double lap joint by Volkersen's shear lag (stretching of the adherends only). A single
//! lap joint of two equal adherends by Goland and Reissner with the edge moment taken in full (k = 1, no relief from the
//! joint turning), which is an upper figure for shear and peel.

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::job::{need_pos, opt_pos, Job};
use crate::verdict::Check;

pub const HEADER: &str = "statics adhesive 1";
pub const END: &str = "end of the joint";

/// Volkersen: shear at x = 0 and x = l, adherend 1 entering at 0. Compliances c = 1 / (E t b).
pub fn volkersen(p: f64, b: f64, l: f64, gt: f64, c1: f64, c2: f64) -> (f64, f64) {
    let lam = (gt * b * (c1 + c2)).sqrt();
    let (coth, csch) = (1. / (lam * l).tanh(), 1. / (lam * l).sinh());
    let f = lam * p / (b * (c1 + c2));
    (f * (c2 * csch + c1 * coth), f * (c2 * coth + c1 * csch))
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "adhesive joint")?);
    let jt = b.need("joint", "Write joint = single lap, or joint = double lap.")?;
    let double = match jt.1.as_str() {
        "single lap" => false,
        "double lap" => true,
        o => return Err(format!("line {}: joint \"{o}\" is not known. It is single lap or double lap. A scarf or a butt joint is not worked.", jt.0)),
    };
    let p = need_pos(&mut b, "load", Kind::FORCE)?;
    let w = need_pos(&mut b, "width", Kind::LENGTH)?;
    let l = need_pos(&mut b, "overlap", Kind::LENGTH)?;
    let ta = need_pos(&mut b, "bond line", Kind::LENGTH)?;
    let ga = need_pos(&mut b, "adhesive shear modulus", Kind::PRESSURE)?;
    let ea = opt_pos(&mut b, "adhesive modulus", Kind::PRESSURE)?;
    let t1 = need_pos(&mut b, "thickness 1", Kind::LENGTH)?;
    let e1 = need_pos(&mut b, "modulus 1", Kind::PRESSURE)?;
    let t2 = need_pos(&mut b, "thickness 2", Kind::LENGTH)?;
    let e2 = need_pos(&mut b, "modulus 2", Kind::PRESSURE)?;
    let nu = b.once("poisson ratio")?.map(|g| field::plain("poisson ratio", &g).and_then(|v| if (0.0..0.5).contains(&v) { Ok(v) } else { Err(format!("line {}: Poisson's ratio is from 0 to under 0.5.", g.0)) })).transpose()?;
    let shear_allow = opt_pos(&mut b, "allowable shear", Kind::PRESSURE)?;
    let peel_allow = opt_pos(&mut b, "allowable peel", Kind::PRESSURE)?;
    let yield_ = opt_pos(&mut b, "adherend yield", Kind::PRESSURE)?;
    let factor = b.once("factor of safety")?.map(|g| crate::roundout::factor("factor of safety", &g)).transpose()?;
    b.finish("joint, load, width, overlap, bond line, adhesive shear modulus, adhesive modulus, thickness 1, modulus 1, thickness 2, modulus 2, poisson ratio, allowable shear, allowable peel, adherend yield, factor of safety")?;
    let same = !double && (t1 - t2).abs() < 1e-12 && (e1 - e2).abs() < 1.;

    let mut j = Job::new(if double { "Double lap adhesive joint" } else { "Single lap adhesive joint" });
    // Of a double lap, one half: half the load, half the middle part (1), one outer strap (2).
    let (load, inner) = if double { (p / 2., t1 / 2.) } else { (p, t1) };
    let (c1, c2) = (1. / (e1 * inner * w), 1. / (e2 * t2 * w));
    let (a, z) = volkersen(load, w, l, ga / ta, c1, c2);
    let average = load / (w * l);
    j.value("average shear", average / 1e6, "MPa");
    j.value("shear lag, peak at the loaded end of part 1", a / 1e6, "MPa");
    j.value("shear lag, peak at the loaded end of part 2", z / 1e6, "MPa");
    let mut peak = a.max(z);
    let mut peel = None;
    let mut adherend = (p / (w * t1)).max(if double { p / (2. * w * t2) } else { p / (w * t2) });
    let c = l / 2.;
    if same {
        // Goland and Reissner: τ = (P'/(8c)) [ (βc/t)(1+3k) coth(βc/t) + 3(1-k) ] with β² = 8 G t / (E ta), here k = 1.
        let x = (8. * ga * t1 / (e1 * ta)).sqrt() * c / t1;
        peak = (p / w) / (8. * c) * (4. * x / x.tanh());
        j.value("Goland-Reissner peak shear, upper figure", peak / 1e6, "MPa");
        adherend = p / (w * t1) * (1. + 3. * (t1 + ta) / t1);
        if let (Some(ea), Some(nu)) = (ea, nu) {
                // Peel: δ'''' + 4 β⁴ δ = 0 over the overlap, δ'' = M/D and δ''' = V/D at its ends (symmetric).
                let d = e1 * t1.powi(3) * w / (12. * (1. - nu * nu));
                let m = p * (t1 + ta) / 2.;
                // V = k' P t / c with k' = (k c / t) sqrt(3 (1 - ν²) P / (b t E)); k = 1, and t with the bond line, as for M.
                let v = p * (3. * (1. - nu * nu) * p / (w * t1 * e1)).sqrt() * (t1 + ta) / t1;
                let sigma = |m: f64, v: f64| {
                    let be = (ea * w / (2. * ta * d)).powf(0.25);
                    ea / ta * end_opening(be, c, m / d, v / d).abs()
                };
                peel = Some(sigma(m, 0.) + sigma(0., v));
        }
    }
    let fs = factor.unwrap_or(1.);
    let held = |j: &mut Job, name: &str, v: f64, allow: Option<f64>, what: &str| match allow {
        Some(al) => j.at_most(name, v / 1e6, Some(al / fs / 1e6), "MPa"),
        None => j.checks.push(Check::not_checked(name, format!("{} MPa. No {what} was typed.", number(v / 1e6)))),
    };
    if !double && !same {
        j.checks.push(Check::not_checked("peak shear", "a single lap of unequal parts bends in a way that is not worked here: the shear lag figures above are too low for it."));
        j.checks.push(Check::not_checked("peel", "not worked for a single lap of unequal parts."));
        j.checks.push(Check::not_checked("adherend stress", "the bending of unequal parts is not worked."));
    } else {
        held(&mut j, "peak shear", peak, shear_allow, "allowable shear");
        match peel {
            Some(s) => {
                j.value("peak peel, upper figure", s / 1e6, "MPa");
                held(&mut j, "peel", s, peel_allow, "allowable peel");
            }
            None if double => j.checks.push(Check::not_checked("peel", "the peel stress at the ends of a double lap joint is not worked here.")),
            None => j.checks.push(Check::not_checked("peel", "give adhesive modulus and poisson ratio (of the adherends) to work the peel.")),
        }
        j.value("greatest adherend stress", adherend / 1e6, "MPa");
        held(&mut j, "adherend stress", adherend, yield_, "adherend yield");
    }
    if factor.is_none() {
        j.notes.push("No factor of safety was typed, so the allowables are taken as they are.".into());
    }
    j.notes.push("Elastic adhesive. Yielding of the adhesive, temperature, cure stress, ageing, fatigue, surface preparation and flaws in the bond are not looked at. A lap shear figure from a data sheet is an average and is not a peak allowable.".into());
    Ok(j)
}

/// The opening at x = c of δ = A cosh bx cos bx + B sinh bx sin bx, with δ''(c) = m and δ'''(c) = v.
fn end_opening(b: f64, c: f64, m: f64, v: f64) -> f64 {
    let x = b * c;
    // Divided by cosh x, so that a long overlap does not overflow.
    let (t, s, co) = (x.tanh(), x.sin(), x.cos());
    // δ = A f + B g with f = ch co, g = sh s. f'' = -2b² sh s, g'' = 2b² ch co.
    let (a11, a12) = (-2. * b * b * t * s, 2. * b * b * co);
    // f''' = -2b³ (ch s + sh co), g''' = 2b³ (sh co - ch s).
    let (a21, a22) = (-2. * b.powi(3) * (s + t * co), 2. * b.powi(3) * (t * co - s));
    let det = a11 * a22 - a12 * a21;
    let (a, bb) = ((m * a22 - a12 * v) / det, (a11 * v - a21 * m) / det);
    a * co + bb * t * s
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    crate::job::one_file("adhesive", argv, run)
}
