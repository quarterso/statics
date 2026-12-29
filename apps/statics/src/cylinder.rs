//! Row 163: buckling of a thin cylinder under axial load and pressure, with knockdown factors: `statics cylinder FILE.cylinder [--json]`.
//!
//! ```text
//! Statics cylinder 1
//! title = invented tank
//! radius = 500 mm                 to the middle of the wall
//! length = 1000 mm                between the rings or ends that hold the wall round
//! column length = 6 m             optional: the whole tube between its pinned ends, never the ring spacing (free at one end: twice its length)
//! thickness = 1 mm
//! E = 70 GPa
//! nu = 0.33
//! axial load = 50 kN              compression as a positive number (0 when there is none)
//! pressure = 0 kPa                positive: inside pushes out; negative: outside pushes in
//! end pressure = yes              the pressure also acts on the ends (a closed vessel), or no
//! pressure knockdown = 0.75       on the external pressure result; needed when the pressure is outside
//! elastic limit = 250 MPa         the yield strength, or the proportional limit when the next line says so
//! elastic limit kind = yield      optional: yield (taken when the line is not there) or proportional
//! safety factor = 1.5             on the loads
//! end of the cylinder
//! ```
//! Axial: sigma = E t / (R sqrt(3 (1 - nu²))) times gamma = 1 - 0.901 (1 - exp(-phi)), phi = sqrt(R / t) / 16 (NASA SP-8007, from
//! memory). External pressure: the Donnell equation, p (n² + lambda²/2 if the ends are loaded) = E t / R [lambda⁴/(n² + lambda²)² +
//! t²/(12 R² (1 - nu²)) (n² + lambda²)²], lambda = pi R / L, the smallest over n; under 4 waves the equation reads too high and the
//! result is Not checked. Both together: Ra + Rp <= 1. Internal pressure is given no stabilising credit: only its end pull is taken
//! off, and without the safety factor, because a load that helps may not be larger than it is. The case with that pressure lost is worked too: when it
//! does not hold, the answer is Not checked.
//! The whole tube is also checked as a pin-ended column. There the pressure never helps: the fluid presses the bent tube sideways with p times the area
//! inside times the curvature, which takes away just what the end pull gives. With no end pull the inside pressure adds p pi R² to the load.
//! Outside pressure on closed ends is the same with the other sign: its push on the ends is no column load. The wall buckles in between, so the
//! column curve starts from the load at which the shell buckles, or from yield when that is less, as `statics panel` starts from crippling. Outside
//! pressure takes its part Rp of the wall first, so that load is the axial allowable times (1 - Rp):
//! top (1 - top / (4 s)) for an Euler stress s over half of the top.
//! A yield strength is not a proportional limit: over half of it every critical stress is taken down by Johnson's parabola, sy (1 - sy / (4 s)), as in
//! `statics panel`, and when the wall stress is over that half and all still holds, plastic buckling is Not checked: the parabola is a fit. That
//! is asked only when compression takes more than a twentieth of what the wall or the column carries: a vessel in hoop tension does not buckle.
//! A critical stress above the elastic limit is no doubt by itself: what counts is the stress that is there.

use std::f64::consts::PI;

use quarter_units::{number, Kind};
use serde_json::json;

use crate::field::{items, plain, pos, qty, Book};
use crate::roundout::{factor, one_file, Out};
use crate::verdict::Check;

/// The part of its buckling load under which compression is not what decides, a choice of Statics: near yield a metal keeps more than a
/// twentieth of its stiffness.
const LITTLE: f64 = 0.05;

const USAGE: &str = "usage: statics cylinder FILE.cylinder [--json]\n";
const KNOWN: &str = "title, radius, length, column length, thickness, E, nu, axial load, pressure, end pressure, pressure knockdown, elastic limit, elastic limit kind, safety factor";

fn run(text: &str) -> Result<Out, String> {
    let mut b = Book::new(items(text, "Statics cylinder 1", "end of the cylinder", "cylinder")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let len = |b: &mut Book, k: &str| -> Result<f64, String> { pos(k, &b.need(k, "Write it with its unit.")?, Kind::LENGTH) };
    let (r, l, t) = (len(&mut b, "radius")?, len(&mut b, "length")?, len(&mut b, "thickness")?);
    let tall = match b.once("column length")? {
        Some(g) => {
            let v = pos("column length", &g, Kind::LENGTH)?;
            if v < l * (1. - 1e-9) {
                return Err(format!("line {}: the column length is under the length between the rings. It is that of the whole tube.", g.0));
            }
            Some(v)
        }
        None => None,
    };
    let e = pos("E", &b.need("e", "Write the modulus.")?, Kind::PRESSURE)?;
    let g = b.need("nu", "Write the Poisson ratio.")?;
    let nu = plain("nu", &g)?;
    if !(0. ..0.5).contains(&nu) {
        return Err(format!("line {}: nu is from 0 to under 0.5.", g.0));
    }
    let g = b.need("axial load", "Write it; 0 N when there is none.")?;
    let load = qty("axial load", &g, Kind::FORCE)?;
    if load < 0. {
        return Err(format!("line {}: the axial load is compression and is written positive. Tension is not a buckling load.", g.0));
    }
    let p = qty("pressure", &b.need("pressure", "Write it; 0 kPa when there is none.")?, Kind::PRESSURE)?;
    let g = b.need("end pressure", "Say yes or no.")?;
    let ends = match g.1.to_lowercase().as_str() {
        "yes" => true,
        "no" => false,
        _ => return Err(format!("line {}: end pressure is yes or no.", g.0)),
    };
    let knock = match b.once("pressure knockdown")? {
        Some(g) => {
            let k = plain("pressure knockdown", &g)?;
            if !(k > 0. && k <= 1.) {
                return Err(format!("line {}: the pressure knockdown is more than 0 and at most 1.", g.0));
            }
            Some(k)
        }
        None => None,
    };
    let lim = pos("elastic limit", &b.need("elastic limit", "Write the yield or proportional limit.")?, Kind::PRESSURE)?;
    let yields = crate::hold::limit_is_yield(&mut b)?;
    let real = |s: f64| if yields { crate::hold::knee(s, lim) } else { s };
    let sf = factor("safety factor", &b.need("safety factor", "A factor is not taken to be 1.")?)?;
    b.finish(KNOWN)?;
    if load == 0. && p == 0. {
        return Err("there is no load: give an axial load, a pressure or both.".into());
    }
    let mut o = Out { title: format!("Cylinder {title}: R {} mm, L {} mm, t {} mm", number(r * 1e3), number(l * 1e3), number(t * 1e3)), ..Out::default() };
    let rt = r / t;
    let gamma = 1. - 0.901 * (1. - (-(rt.sqrt()) / 16.).exp());
    let classical = e / (rt * (3. * (1. - nu * nu)).sqrt());
    let allow = gamma * classical;
    // Compression in the wall: the load, and the end pressure (pull inside, push outside).
    let from_load = load / (2. * PI * r * t);
    let from_ends = if ends { -p * r / (2. * t) } else { 0. };
    let axial = from_load + from_ends;
    // What squeezes takes the factor, what relieves does not.
    let design = from_load * sf + if from_ends > 0. { from_ends * sf } else { from_ends };
    let hoop = p * r / t;
    o.put("knockdown_axial", json!(gamma));
    o.put("axial_classical_pa", json!(classical));
    o.put("axial_allowable_pa", json!(allow));
    o.put("axial_applied_pa", json!(axial));
    o.put("axial_design_pa", json!(design));
    o.lines.push(format!("Axial: classical {} MPa x knockdown {} = {} MPa; wall compression {} MPa", number(classical / 1e6), number(gamma), number(allow / 1e6), number(axial / 1e6)));
    if from_ends < 0. && load > 0. {
        o.lines.push(format!("The load gives {} MPa and takes the factor {}; the pull of the inside pressure, {} MPa, is taken off without it: {} MPa to hold", number(from_load / 1e6), number(sf), number(-from_ends / 1e6), number(design / 1e6)));
    }
    let thin = (10. ..=1500.).contains(&rt);
    if !thin {
        o.checks.push(Check::not_checked("wall", format!("R / t is {}: the knockdown holds from 10 to 1500.", number(rt))));
    }
    if real(allow) < allow {
        o.lines.push(format!("{} MPa is over half of the yield strength: Johnson's parabola takes it down to {} MPa", number(allow / 1e6), number(real(allow) / 1e6)));
    }
    let ra = design.max(0.) / real(allow);
    // The hoop stress at which the outside pressure buckles the wall.
    let mut rp = Some(0.);
    if p < 0. {
        let lam = PI * r / l;
        let best = (2..=2000)
            .map(|n| {
                let n2 = f64::from(n * n);
                let s = n2 + lam * lam;
                let v = e * t / r * (lam.powi(4) / (s * s) + t * t * s * s / (12. * r * r * (1. - nu * nu))) / (n2 + if ends { lam * lam / 2. } else { 0. });
                (v, n)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((f64::NAN, 0));
        o.put("external_critical_pa", json!(best.0));
        o.put("waves", json!(best.1));
        match knock {
            None => {
                rp = None;
                o.checks.push(Check::not_checked("external pressure", "no \"pressure knockdown\" was typed."));
            }
            Some(_) if best.1 < 4 => {
                rp = None;
                o.checks.push(Check::not_checked("external pressure", format!("the smallest pressure has {} waves round: a long cylinder, where this equation reads too high.", best.1)));
            }
            Some(k) => {
                o.put("external_allowable_pa", json!(k * best.0));
                o.lines.push(format!("External pressure: {} kPa with {} waves x {} = {} kPa; applied {} kPa", number(best.0 / 1e3), best.1, number(k), number(k * best.0 / 1e3), number(-p / 1e3)));
                rp = Some(-hoop * sf / real(k * best.0 * r / t));
            }
        }
    }
    let why = format!("Ra = {} (axial), Rp = {} (pressure), with the factor {}", number(ra), rp.map_or("not known".into(), number), number(sf));
    match rp {
        _ if !thin => {}
        Some(rp) => o.checks.push(Check::at_most("shell buckling, Ra + Rp", ra + rp, 1., "", why)),
        None if ra > 1. => o.checks.push(Check::at_most("shell buckling, axial alone", ra, 1., "", why)),
        None => o.checks.push(Check::not_checked("shell buckling", why)),
    }
    if from_ends < 0. && load > 0. {
        let alone = from_load * sf / real(allow);
        o.put("axial_ratio_without_pressure", json!(alone));
        let name = "shell buckling with the pressure lost";
        if !thin {
            o.checks.push(Check::not_checked(name, "the knockdown does not hold for this wall."));
        } else if alone > 1. {
            o.checks.push(Check::not_checked(name, format!("Ra = {}: without the inside pressure this cylinder buckles. Show that the pressure is there, at its lowest value, whenever the load is.", number(alone))));
        } else {
            o.checks.push(Check::at_most(name, alone, 1., "", format!("Ra = {} with the load alone", number(alone))));
        }
    }
    // Stresses against the elastic limit (von Mises of the wall stresses): both loads, and each alone, because one can relieve the other.
    let mises = [(1f64, 1f64), (1., 0.), (0., 1.)].into_iter().map(|(a, b)| {
        let (sx, sh) = (-(a * from_load + b * from_ends), b * hoop);
        (sx * sx - sx * sh + sh * sh).sqrt()
    }).fold(0., f64::max) * sf;
    o.checks.push(Check::at_most("wall stress against the elastic limit", mises / 1e6, lim / 1e6, "MPa", format!("von Mises with the factor {} MPa against {} MPa", number(mises / 1e6), number(lim / 1e6))));
    // The column takes no help and no harm from the pressure on closed ends (see the head of this file).
    let bow = from_load + if ends { 0. } else { p.max(0.) * r / (2. * t) };
    let mut share = (ra + rp.unwrap_or(1.)).max(from_load * sf / real(allow));
    if let (true, None) = (bow > 0., tall) {
        o.checks.push(Check::not_checked("column buckling, pinned ends", "no \"column length\" was typed. It is the length of the whole tube between its pinned ends; the length above is only that between the rings."));
    }
    if let (true, Some(tall)) = (bow > 0., tall) {
        let elastic = PI * PI * e * r * r / (2. * tall * tall);
        // What the outside pressure leaves of the wall, by Ra + Rp <= 1. Where Rp is not known, all of it: then a column can fail here and not pass.
        let left = 1. - rp.unwrap_or(0.);
        // The column stress at which the wall buckles or yields, `more` being what the column has over the wall.
        let curve = |more: f64| { let top = (real(allow) * left + more).max(0.); crate::hold::knee(elastic, if yields { top.min(lim) } else { top }) };
        let can = curve(bow * sf - design);
        share = share.max(bow * sf / can);
        if rp.is_none() && bow * sf <= can {
            o.checks.push(Check::not_checked("column buckling, pinned ends", "the outside pressure takes a part of what the wall carries, and that part is not known."));
        } else {
            o.put("column_critical_pa", json!(can));
            o.checks.push(Check::at_most("column buckling, pinned ends", bow * sf / 1e6, can / 1e6, "MPa", format!("{} MPa with the factor against the Euler stress{} {} MPa", number(bow * sf / 1e6), if can < elastic { " taken down by Johnson's parabola from where the wall buckles or yields," } else { "" }, number(can / 1e6))));
        }
        let alone = curve(0.);
        if from_ends < 0. && bow * sf <= can && from_load * sf > alone {
            o.checks.push(Check::not_checked("column buckling with the pressure lost", format!("without the inside pressure the column carries {} MPa and has {} MPa. Show that the pressure is there whenever the load is.", number(alone / 1e6), number(from_load * sf / 1e6))));
        }
    }
    if yields && mises > lim / 2. && share > LITTLE {
        o.checks.push(Check::not_checked("plastic buckling", "the wall stress with the factor is over half of the yield strength, where metals leave the elastic line, and Johnson's parabola is a fit and no proof. Type the proportional limit, with \"elastic limit kind = proportional\"."));
    }
    o.notes.push("Thin unstiffened isotropic wall. The formulas and the knockdown are from memory (NASA SP-8007, Donnell), not checked against the documents. No bending, torsion, joints or cut-outs.".into());
    Ok(o)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    one_file(args, USAGE, run)
}
