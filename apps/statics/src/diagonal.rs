//! Row 162: a flat shear web that has buckled and carries its load in diagonal tension: `statics diagonal FILE.diagonal [--json]`.
//!
//! The theory of incomplete diagonal tension of Kuhn, as it is printed in NASA contractor report SID 66-135 (North American Aviation,
//! April 1966, pages 4 to 38). The part k = tanh(0.5 log10(shear / critical shear)) of the shear is diagonal tension and the rest is shear.
//! Upright: k tau tan a / (Aue / (d t) + 0.5 (1 - k)). Flange: k tau cot a / (2 Af / (h t) + 0.5 (1 - k)).
//! Angle: tan2 a = (e - ef) / (e - eu), with the strain e of the web along the folds. With k = 1 it is the angle of Wagner, and with rigid
//! flanges the one of the report.
//! The critical shear, the ratio of the largest to the mean stress of the upright (figure 17) and the constant of forced crippling are typed.

use std::f64::consts::PI;

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::hold::{knee, margin, need_ratio_in, need_ratio_pos, need_zero_up};
use crate::job::{self, need_pos, Job};
use crate::shop::fail;
use crate::verdict::Check;

pub const HEADER: &str = "statics diagonal 1";
pub const END: &str = "end of the web";
const KNOWN: &str = "title, ultimate shear, ultimate bending moment, web thickness, web height, upright spacing, critical shear stress, critical shear source, modulus, poisson ratio, web ultimate strength, web shear strength, hole factor, uprights, upright area, upright eccentricity, upright radius of gyration, upright thickness, upright yield strength, upright proportional limit, upright stress ratio, crippling constant, flange area, compression flange inertia, tension flange inertia, flange fibre distance, flange allowable stress";
const KSI: f64 = 6.894_757_293_168_36e6;

/// The factor of diagonal tension.
pub fn share(ratio: f64) -> f64 {
    if ratio > 1. { (0.5 * ratio.log10()).tanh() } else { 0. }
}

pub struct Web {
    pub tau: f64,
    pub k: f64,
    pub nu: f64,
    /// Effective upright area over d t, and twice the flange area over h t.
    pub up: f64,
    pub fl: f64,
}

impl Web {
    /// Upright and flange stress (pressure as +) at an angle of the folds.
    pub fn stresses(&self, a: f64) -> (f64, f64) {
        let wide = 0.5 * (1. - self.k);
        (self.k * self.tau * a.tan() / (self.up + wide), self.k * self.tau / a.tan() / (self.fl + wide))
    }

    /// The angle of the folds, by halving: the two sides cross once between 1 and 89 degrees.
    pub fn angle(&self) -> f64 {
        let off = |a: f64| {
            let (u, f) = self.stresses(a);
            let s = (2. * a).sin();
            let web = self.tau * (2. * self.k / s + (1. + self.nu) * (1. - self.k) * s);
            a.tan().powi(2) - (web + f) / (web + u)
        };
        let (mut lo, mut hi) = (1f64.to_radians(), 89f64.to_radians());
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if off(mid) < 0. { lo = mid } else { hi = mid }
        }
        0.5 * (lo + hi)
    }
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "diagonal tension")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let s = need_pos(&mut b, "ultimate shear", Kind::FORCE)?;
    let m = need_zero_up(&mut b, "ultimate bending moment", Kind::MOMENT)?;
    let t = need_pos(&mut b, "web thickness", Kind::LENGTH)?;
    let h = need_pos(&mut b, "web height", Kind::LENGTH)?;
    let d = need_pos(&mut b, "upright spacing", Kind::LENGTH)?;
    let cr = need_pos(&mut b, "critical shear stress", Kind::PRESSURE)?;
    let source = b.need("critical shear source", "Name where the critical shear stress of the web is from.")?;
    if crate::shop::says_nothing(&source.1) {
        return Err(format!("line {}: the critical shear source is empty or names nothing.", source.0));
    }
    let e = need_pos(&mut b, "modulus", Kind::PRESSURE)?;
    let nu = need_ratio_in(&mut b, "poisson ratio", 0., 0.5, "Of the web.")?;
    let web_u = need_pos(&mut b, "web ultimate strength", Kind::PRESSURE)?;
    let web_s = crate::job::opt_pos(&mut b, "web shear strength", Kind::PRESSURE)?;
    let beta = need_ratio_in(&mut b, "hole factor", 0.1, 1., "1 less the hole diameter over the hole pitch, along the rivet line of the web. Write 1 for no holes.")?;
    let g = b.need("uprights", "Write one side or two sides.")?;
    let both = match g.1.as_str() {
        "two sides" => true,
        "one side" => false,
        o => return Err(format!("line {}: uprights are on one side or on two sides, not \"{o}\".", g.0)),
    };
    let au = need_pos(&mut b, "upright area", Kind::AREA)?;
    let ecc = need_zero_up(&mut b, "upright eccentricity", Kind::LENGTH)?;
    if both != (ecc == 0.) {
        return Err("the upright eccentricity is from the middle of the web to the centroid of the upright: 0 mm for two equal sides, and more than 0 for one side.".into());
    }
    let rho = need_pos(&mut b, "upright radius of gyration", Kind::LENGTH)?;
    let tu = need_pos(&mut b, "upright thickness", Kind::LENGTH)?;
    let uy = need_pos(&mut b, "upright yield strength", Kind::PRESSURE)?;
    let up = need_pos(&mut b, "upright proportional limit", Kind::PRESSURE)?;
    if up > uy {
        return Err("the upright proportional limit is over its yield strength.".into());
    }
    let peak = need_ratio_in(&mut b, "upright stress ratio", 1., 2., "The largest over the mean stress of the upright, from figure 17 of SID 66-135 at your k and d/h. The answer gives k.")?;
    let c = need_ratio_pos(&mut b, "crippling constant", "In ksi: 21 for 2024-T3 on two sides, 26 for 2024-T3 on one side and for 7075-T6 on two, 32.5 for 7075-T6 on one side.")?;
    let af = need_pos(&mut b, "flange area", Kind::AREA)?;
    let ic = need_pos(&mut b, "compression flange inertia", Kind::INERTIA)?;
    let it = need_pos(&mut b, "tension flange inertia", Kind::INERTIA)?;
    let y = need_pos(&mut b, "flange fibre distance", Kind::LENGTH)?;
    let fa = need_pos(&mut b, "flange allowable stress", Kind::PRESSURE)?;
    b.finish(KNOWN)?;

    let tau = s / (h * t);
    let ratio = tau / cr;
    let k = share(ratio);
    let aue = au / (1. + (ecc / rho).powi(2));
    let w = Web { tau, k, nu, up: aue / (d * t), fl: 2. * af / (h * t) };
    let mut j = Job::new(format!("Shear web in diagonal tension {title}"));
    j.value("web shear stress", tau / 1e6, "MPa");
    j.value("shear over critical shear", ratio, "");
    j.value("diagonal tension factor k", k, "");
    // Of the web before it buckles, the largest tension stands at 45 degrees.
    let a = if k > 0. { w.angle() } else { PI / 4. };
    let (su, sf) = w.stresses(a);
    let s2 = (2. * a).sin();
    let wd = 1.25 * d * a.sin() * (t / (h * (ic + it))).powf(0.25);
    let c1 = if wd < 1e-3 { 1. } else { wd / 2. * (wd.sinh() + wd.sin()) / (wd.cosh() - wd.cos()) };
    let web = tau / beta * ((1. - k) * s2 + c1 * 2. * k / s2);
    j.value("angle of the folds", a.to_degrees(), "deg");
    j.value("flange flexibility wd", wd, "");
    j.value("web stress factor C1", c1, "");
    j.value("largest web tension", web / 1e6, "MPa");
    j.value("effective upright area", aue * 1e6, "mm²");
    j.value("upright stress, mean", su / 1e6, "MPa");
    j.value("flange stress from the folds", sf / 1e6, "MPa");
    margin(&mut j, "web tension", web, Some(web_u), 1., 1e6, "MPa", "web ultimate strength");
    // A web that carries little by its folds breaks in shear, long before its tension reaches the ultimate strength.
    margin(&mut j, "web in shear", tau / beta, web_s, 1., 1e6, "MPa", "web shear strength, the ultimate shear stress of the web");
    if k == 0. {
        j.checks.push(Check::not_checked("uprights", "the web does not buckle, so there is no diagonal tension. The stiffness that uprights need to hold such a web flat is not worked here."));
    } else {
        // Two sides: the length that the folds leave to the column. One side: the mean stress over the whole section at half the slenderness.
        let (slender, held) = if both {
            let le = if d < 1.5 * h { h / (1. + k * k * (3. - 2. * d / h)).sqrt() } else { h };
            j.value("effective length of the upright", le * 1e3, "mm");
            (le / rho, su)
        } else {
            (h / (2. * rho), su * aue / au)
        };
        let column = knee(PI * PI * e / (slender * slender), uy);
        j.value("column strength of the upright", column / 1e6, "MPa");
        margin(&mut j, "upright as a column", held, Some(column), 1., 1e6, "MPa", "upright yield strength");
        margin(&mut j, "upright yield", su, Some(uy), 1., 1e6, "MPa", "upright yield strength");
        let forced = c * k.powf(2. / 3.) * (tu / t).cbrt() * KSI;
        let most = su * peak;
        j.value("upright stress, largest", most / 1e6, "MPa");
        j.value("forced crippling stress", forced / 1e6, "MPa");
        let name = "upright, forced crippling";
        if most > forced {
            j.checks.push(fail(name, format!("{} MPa is over the crippling stress {} MPa", number(most / 1e6), number(forced / 1e6))));
        } else if most > up {
            j.checks.push(Check::not_checked(name, format!("{} MPa is over the proportional limit {} MPa, where the crippling stress has to be brought down by the secant modulus. That is not worked here.", number(most / 1e6), number(up / 1e6))));
        } else {
            margin(&mut j, name, most, Some(forced.min(up)), 1., 1e6, "MPa", "crippling constant");
        }
    }
    // The folds bend the flange between the uprights: S d² tan a / (12 h) at an upright, with the whole shear and C3 = 1, both on the safe side.
    let bend = if k > 0. { s * d * d * a.tan() / (12. * h) } else { 0. };
    let second = bend * y / ic.min(it);
    let whole = m / (h * af) + sf + second;
    j.value("flange stress from bending of the beam", m / (h * af) / 1e6, "MPa");
    j.value("flange stress from bending between uprights, upper figure", second / 1e6, "MPa");
    margin(&mut j, "compression flange", whole, Some(fa), 1., 1e6, "MPa", "flange allowable stress");
    j.notes.push(format!("Critical shear stress from: {}. It is not worked here.", source.1));
    j.notes.push("Flat web, equal bays, web and uprights and flanges of one modulus, loads that are ultimate already. Rivets, end bays, cut-outs, crippling of legs away from the web, and loads out of the plane are not worked.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("diagonal", argv, run)
}
