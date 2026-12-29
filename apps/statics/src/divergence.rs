//! Row 208: torsional divergence and aileron reversal speed of a straight uniform cantilever wing: `statics divergence FILE.divergence`.
//!
//! ```text
//! Statics divergence 1
//! title = invented wing
//! semispan = 5 m
//! chord = 1.2 m
//! GJ = 40 kN·m2                        torsional stiffness, the same along the span
//! elastic axis = 40 percent            of the chord from the leading edge
//! aerodynamic centre = 25 percent
//! lift curve slope = 5.5               per radian
//! aileron lift = 3.0                   CL per radian of aileron
//! aileron moment = -0.6                Cm about the aerodynamic centre per radian of aileron (below 0 for a trailing edge aileron)
//! aileron from = 3 m                   from the root
//! aileron to = 5 m
//! density = 1.225 kg/m3
//! dive speed = 80 m/s
//! speed factor = 1.15                  both speeds have to be at least this many times the dive speed
//! end of the divergence
//! ```
//! Strip theory: GJ theta'' + q c (e a theta + (e CLd + c Cmd) delta) = 0, theta(0) = 0, theta'(s) = 0, e the elastic axis behind the
//! aerodynamic centre. Divergence: q = pi² GJ / (4 s² c e a) when e is above 0. Reversal: the smallest q at which the rolling moment of
//! the aileron, with the twist it causes, is 0; found by solving the twist equation and halving.

use std::f64::consts::PI;

use quarter_units::{number, Kind};
use serde_json::json;

use crate::field::{items, plain, pos, qty, Book};
use crate::roundout::{factor, one_file, Out};
use crate::verdict::{percent, Check};

const USAGE: &str = "usage: statics divergence FILE.divergence [--json]\n";
const KNOWN: &str = "title, semispan, chord, GJ, elastic axis, aerodynamic centre, lift curve slope, aileron lift, aileron moment, aileron from, aileron to, density, dive speed, speed factor";

struct Wing {
    s: f64,
    c: f64,
    gj: f64,
    e: f64,
    a: f64,
    cl: f64,
    cm: f64,
    y: (f64, f64),
}

impl Wing {
    /// The rolling moment of one radian of aileron at the dynamic pressure q, over q c.
    fn roll(&self, q: f64) -> f64 {
        let k = q * self.c / self.gj;
        // State: particular twist and slope, homogeneous twist and slope, and their moments about the root.
        let mut z = [0., 0., 0., 1., 0., 0.];
        let mut plain_part = 0.;
        for (y0, y1, on) in [(0., self.y.0, 0.), (self.y.0, self.y.1, 1.), (self.y.1, self.s, 0.)] {
            let steps = 400;
            let h = (y1 - y0) / f64::from(steps);
            if h <= 0. {
                continue;
            }
            let f = |y: f64, z: &[f64; 6]| [z[1], -k * (self.e * self.a * z[0] + on * (self.e * self.cl + self.c * self.cm)), z[3], -k * self.e * self.a * z[2], z[0] * y, z[2] * y];
            let add = |z: &[f64; 6], d: &[f64; 6], h: f64| std::array::from_fn(|i| z[i] + h * d[i]);
            for i in 0..steps {
                let y = y0 + f64::from(i) * h;
                let k1 = f(y, &z);
                let k2 = f(y + h / 2., &add(&z, &k1, h / 2.));
                let k3 = f(y + h / 2., &add(&z, &k2, h / 2.));
                let k4 = f(y + h, &add(&z, &k3, h));
                z = std::array::from_fn(|i| z[i] + h / 6. * (k1[i] + 2. * k2[i] + 2. * k3[i] + k4[i]));
            }
            plain_part += on * self.cl * (y1 * y1 - y0 * y0) / 2.;
        }
        let root_slope = -z[1] / z[3];
        plain_part + self.a * (z[4] + root_slope * z[5])
    }
}

fn run(text: &str) -> Result<Out, String> {
    let mut b = Book::new(items(text, "Statics divergence 1", "end of the divergence", "divergence")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let need = |b: &mut Book, k: &str, kind: Kind| -> Result<f64, String> { pos(k, &b.need(k, "Write it with its unit.")?, kind) };
    let s = need(&mut b, "semispan", Kind::LENGTH)?;
    let c = need(&mut b, "chord", Kind::LENGTH)?;
    let gj = need(&mut b, "gj", Kind([1, 3, -2, 0, 0]))?;
    let at = |b: &mut Book, k: &str| -> Result<f64, String> {
        let g = b.need(k, "Write it in percent of the chord from the leading edge.")?;
        let v = percent(k, g.0, &g.1)?;
        if !(0. ..=100.).contains(&v) {
            return Err(format!("line {}: the {k} is from 0 to 100 percent.", g.0));
        }
        Ok(v / 100.)
    };
    let (ea, ac) = (at(&mut b, "elastic axis")?, at(&mut b, "aerodynamic centre")?);
    let a = need(&mut b, "lift curve slope", Kind::NUMBER)?;
    if !(0.5..=8.).contains(&a) {
        return Err("the lift curve slope is per radian: from 0.5 to 8.".into());
    }
    let cl = need(&mut b, "aileron lift", Kind::NUMBER)?;
    let g = b.need("aileron moment", "Write Cm per radian of aileron.")?;
    let cm = plain("aileron moment", &g)?;
    if cm > 0. {
        return Err(format!("line {}: the aileron moment of a trailing edge aileron is below 0. Check its sign.", g.0));
    }
    let y0 = qty("aileron from", &b.need("aileron from", "Write 0 m when it begins at the root.")?, Kind::LENGTH)?;
    let y1 = need(&mut b, "aileron to", Kind::LENGTH)?;
    if !(y0 >= 0. && y1 > y0 && y1 <= s * (1. + 1e-12)) {
        return Err("the aileron has to run from 0 or more to at most the semispan.".into());
    }
    let rho = need(&mut b, "density", Kind::DENSITY)?;
    let vd = need(&mut b, "dive speed", Kind::SPEED)?;
    let sf = factor("speed factor", &b.need("speed factor", "A factor is not taken to be 1.")?)?;
    b.finish(KNOWN)?;
    let w = Wing { s, c, gj, e: (ea - ac) * c, a, cl, cm, y: (y0, y1.min(s)) };
    let speed = |q: f64| (2. * q / rho).sqrt();
    let need_v = sf * vd;
    let q_need = 0.5 * rho * need_v * need_v;
    let mut o = Out { title: format!("Divergence and aileron reversal {title}"), ..Out::default() };
    let qd = (w.e > 0.).then(|| PI * PI * gj / (4. * s * s * c * w.e * a));
    o.put("required_speed_m_per_s", json!(need_v));
    match qd {
        Some(q) => {
            o.put("divergence_speed_m_per_s", json!(speed(q)));
            o.checks.push(Check::at_least("divergence speed", speed(q), need_v, "m/s", format!("{} m/s against at least {} m/s", number(speed(q)), number(need_v))));
        }
        None => o.checks.push(Check { name: "divergence speed".into(), say: crate::margins::Say::Pass, margin: None, unit: String::new(), detail: "the elastic axis is not behind the aerodynamic centre: a straight wing does not diverge".into() }),
    }
    // Walk up in q until the rolling moment turns, then halve.
    let top = qd.map_or(100. * q_need, |q| (100. * q_need).min(q * (1. - 1e-6)));
    let (mut lo, mut hi) = (0., None);
    for i in 1..=2000 {
        let q = top * f64::from(i) / 2000.;
        let r = w.roll(q);
        if !r.is_finite() {
            return Err("the numbers are too large: the twist is not a number.".into());
        }
        if r <= 0. {
            hi = Some(q);
            break;
        }
        lo = q;
    }
    match hi {
        Some(mut hi) => {
            for _ in 0..60 {
                let mid = 0.5 * (lo + hi);
                if w.roll(mid) <= 0. {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            o.put("reversal_speed_m_per_s", json!(speed(hi)));
            o.checks.push(Check::at_least("aileron reversal speed", speed(hi), need_v, "m/s", format!("{} m/s against at least {} m/s", number(speed(hi)), number(need_v))));
        }
        None if top >= q_need => o.checks.push(Check { name: "aileron reversal speed".into(), say: crate::margins::Say::Pass, margin: None, unit: String::new(), detail: format!("no reversal up to {} m/s{}", number(speed(top)), if qd.is_some_and(|q| top >= q * 0.999) { ", the divergence speed" } else { "" }) }),
        None => o.checks.push(Check::not_checked("aileron reversal speed", format!("searched only up to the divergence speed {} m/s, which is under the speed required.", number(speed(top))))),
    }
    o.notes.push("Strip theory, straight uniform wing, no sweep, no compressibility, rigid aileron, steady flow. This is a screen, not a flutter or aeroelastic clearance.".into());
    Ok(o)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    one_file(args, USAGE, run)
}
