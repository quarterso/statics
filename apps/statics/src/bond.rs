//! Row 183: a bonded lap joint as it is worked for aircraft: the shear and the peel along the overlap, with the adhesive yielding, in every
//! condition of temperature and moisture: `statics bond FILE.bond [--json]`.
//!
//! Double lap (one half of it, part 1 the inner half and part 2 one strap): elastic and then perfectly plastic adhesive, as Hart-Smith
//! works it. eta g'' = (1/E1t1 + 1/E2t2) tau(g), with yielded zones at the ends and an elastic trough between them, solved in closed form.
//! The peel is that of the strap as a beam on the adhesive, pushed at its end by the shear at half of its thickness.
//! Single lap of two equal parts: Goland and Reissner, elastic only, with the moment at the overlap relieved by the joint turning. A shear
//! over the yield shear is Not checked there.
//!
//! ```text
//! condition = hot wet: shear modulus 300 MPa, yield shear 20 MPa, strain limit 0.4, modulus 800 MPa, peel limit 30 MPa, temperature change -50 K
//! ```

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::hold::{margin, need_factor, need_ratio_in, ratio_in, ratio_pos};
use crate::job::{self, need_pos, opt_pos, Job};
use crate::roundout::{get_pos, named, need};
use crate::shop::fail;
use crate::verdict::Check;

pub const HEADER: &str = "statics bond 1";
pub const END: &str = "end of the bond";
const KNOWN: &str = "title, joint, load per width, factor, overlap, bond line, thickness 1, modulus 1, strength 1, expansion 1, thickness 2, modulus 2, strength 2, expansion 2, poisson ratio, trough share, condition";
const KEYS: [&str; 6] = ["shear modulus", "yield shear", "strain limit", "modulus", "peel limit", "temperature change"];

/// The shear strain along an overlap: a yielded zone of length `a` at the left, an elastic middle, and one of length `b` at the right.
#[derive(Debug, Clone, Copy)]
pub struct Lap {
    pub a: f64,
    pub b: f64,
    pub length: f64,
    lam: f64,
    /// The strain in the middle is p exp(-lam s) + q exp(-lam (e - s)), s from its left end and e its length.
    p: f64,
    q: f64,
    yields: f64,
    /// The second derivative of the strain where the adhesive has yielded.
    bend: f64,
}

impl Lap {
    /// `near` and `far`: the strains at the two ends of the elastic middle.
    fn made(length: f64, lam: f64, yields: f64, zones: (f64, f64), near: f64, far: f64) -> Lap {
        let e = (-lam * (length - zones.0 - zones.1)).exp();
        let d = 1. - e * e;
        Lap { a: zones.0, b: zones.1, length, lam, p: (near - far * e) / d, q: (far - near * e) / d, yields, bend: lam * lam * yields }
    }

    /// `left` and `right`: how steeply the strain falls from each end inwards. None when the whole overlap yields.
    pub fn solve(length: f64, lam: f64, yields: f64, left: f64, right: f64) -> Option<Lap> {
        let bend = lam * lam * yields;
        // 1 / tanh and 1 / sinh, with no overflow.
        let coth = |e: f64| 1. / (lam * e).tanh();
        let csch = |e: f64| 2. * (-lam * e).exp() / (1. - (-2. * lam * e).exp());
        let (n, f) = ((left * coth(length) + right * csch(length)) / lam, (right * coth(length) + left * csch(length)) / lam);
        if n.max(f) <= yields {
            return Some(Lap::made(length, lam, yields, (0., 0.), n, f));
        }
        if (left + right) / bend >= length {
            return None;
        }
        // Where a falling function is 0.
        let halve = |lo: f64, hi: f64, f: &dyn Fn(f64) -> f64| {
            let (mut lo, mut hi) = (lo, hi);
            for _ in 0..200 {
                let mid = 0.5 * (lo + hi);
                if f(mid) > 0. { lo = mid } else { hi = mid }
            }
            0.5 * (lo + hi)
        };
        // One end yields: at the start of the middle the strain is at yield, and its slope goes on without a step. The strain at the other end:
        let other = |e: f64, flat: f64| (flat / lam + yields * csch(e)) / coth(e);
        let (steep, flat) = (left.max(right), left.min(right));
        let zone = halve(0., (steep / bend).min(length * (1. - 1e-9)), &|z| {
            let e = length - z;
            steep - bend * z - lam * (yields * coth(e) - other(e, flat) * csch(e))
        });
        let end = other(length - zone, flat);
        if end <= yields * (1. + 1e-12) {
            return Some(if left >= right { Lap::made(length, lam, yields, (zone, 0.), yields, end) } else { Lap::made(length, lam, yields, (0., zone), end, yields) });
        }
        // Both ends: the middle is even about its own middle.
        let zones = |e: f64| {
            let slope = yields * lam * (lam * e / 2.).tanh();
            ((left - slope) / bend, (right - slope) / bend)
        };
        let e = halve(0., length, &|e| {
            let z = zones(e);
            length - z.0 - z.1 - e
        });
        Some(Lap::made(length, lam, yields, zones(e), yields, yields))
    }

    fn middle(&self) -> f64 {
        self.length - self.a - self.b
    }

    pub fn at(&self, x: f64) -> f64 {
        let e = self.middle();
        let far = (-self.lam * e).exp();
        if x < self.a {
            let z = self.a - x;
            self.yields + self.lam * (self.p - self.q * far) * z + self.bend * z * z / 2.
        } else if x > self.length - self.b {
            let z = x - (self.length - self.b);
            self.yields + self.lam * (self.q - self.p * far) * z + self.bend * z * z / 2.
        } else {
            let s = x - self.a;
            self.p * (-self.lam * s).exp() + self.q * (-self.lam * (e - s)).exp()
        }
    }

    /// The least strain, in the middle.
    pub fn trough(&self) -> f64 {
        let e = self.middle();
        let s = if self.p <= 0. { 0. } else if self.q <= 0. { e } else { (e / 2. + (self.p / self.q).ln() / (2. * self.lam)).clamp(0., e) };
        self.at(self.a + s)
    }
}

/// The opening d = A cosh cos + B sinh sin of b x, over the half overlap c, from d'' = m and d''' = v at its end.
fn opening(b: f64, c: f64, m: f64, v: f64) -> impl Fn(f64) -> f64 {
    let x = b * c;
    let (t, s, co) = (x.tanh(), x.sin(), x.cos());
    let (a11, a12) = (-2. * b * b * t * s, 2. * b * b * co);
    let (a21, a22) = (-2. * b.powi(3) * (s + t * co), 2. * b.powi(3) * (t * co - s));
    let det = a11 * a22 - a12 * a21;
    let (p, q) = ((m * a22 - a12 * v) / det, (a11 * v - a21 * m) / det);
    // Both were divided by cosh x, so that a long overlap does not overflow.
    move |y: f64| {
        let z = b * y;
        let (up, down) = ((z.abs() - x).exp(), (-z.abs() - x).exp());
        let under = 1. + (-2. * x).exp();
        p * (up + down) / under * z.cos() + q * (up - down) / under * z.abs().sin()
    }
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "bonded joint")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let g = b.need("joint", "Write double lap or single lap.")?;
    let double = match g.1.as_str() {
        "double lap" => true,
        "single lap" => false,
        o => return Err(format!("line {}: the joint is a double lap or a single lap, not \"{o}\".", g.0)),
    };
    let limit = need_pos(&mut b, "load per width", Kind::LINE_LOAD)?;
    let factor = need_factor(&mut b, "factor")?;
    let l = need_pos(&mut b, "overlap", Kind::LENGTH)?;
    let eta = need_pos(&mut b, "bond line", Kind::LENGTH)?;
    let (t1, e1) = (need_pos(&mut b, "thickness 1", Kind::LENGTH)?, need_pos(&mut b, "modulus 1", Kind::PRESSURE)?);
    let (t2, e2) = (need_pos(&mut b, "thickness 2", Kind::LENGTH)?, need_pos(&mut b, "modulus 2", Kind::PRESSURE)?);
    let (f1, f2) = (opt_pos(&mut b, "strength 1", Kind::PRESSURE)?, opt_pos(&mut b, "strength 2", Kind::PRESSURE)?);
    let mut expand = |k: &str| b.once(k)?.map(|g| field::qty(k, &g, Kind::EXPANSION)).transpose();
    let grow = match (expand("expansion 1")?, expand("expansion 2")?) {
        (Some(x), Some(y)) => Some(y - x),
        (None, None) => None,
        _ => return Err("give the expansion of both parts, or of neither.".into()),
    };
    let nu = need_ratio_in(&mut b, "poisson ratio", 0., 0.5, "Of the parts, for their bending.")?;
    let share = b.once("trough share")?.map(|g| ratio_in("trough share", &g, 0., 1.)).transpose()?;
    let conditions = b.many("condition");
    b.finish(KNOWN)?;
    if conditions.is_empty() {
        return Err("there is no condition: condition = room: shear modulus ..., yield shear ..., strain limit ..., modulus ..., peel limit ...".into());
    }
    let same = (t1 - t2).abs() <= 1e-9 * t1 && (e1 - e2).abs() <= 1e-9 * e1;
    if !double && !same {
        return Err("a single lap is worked for two equal parts only: another one bends in a way that is not known here.".into());
    }
    let mut j = Job::new(format!("Bonded {} {title}", if double { "double lap" } else { "single lap" }));
    let n = limit * factor;
    // Of a double lap one half is worked: half of the load, and half of part 1.
    let (n, inner) = if double { (n / 2., t1 / 2.) } else { (n, t1) };
    let (c1, c2) = (1. / (e1 * inner), 1. / (e2 * t2));
    let stiff = e1 * t1.powi(3) / (12. * (1. - nu * nu));
    let c = l / 2.;
    // Goland and Reissner: how much of N t / 2 is left as the moment at the end of the overlap.
    let u = (n / (8. * stiff)).sqrt() * c;
    let k = 1. / (1. + 8f64.sqrt() * u.tanh());
    if !double {
        j.value("moment factor k", k, "");
    }
    let mut names: Vec<String> = vec![];
    for g in &conditions {
        let (name, v) = named(g, &KEYS)?;
        if names.contains(&name) {
            return Err(format!("line {}: the condition \"{name}\" is there twice.", g.0));
        }
        let (ga, ty, ea) = (get_pos(&v, "shear modulus", g, Kind::PRESSURE)?, get_pos(&v, "yield shear", g, Kind::PRESSURE)?, get_pos(&v, "modulus", g, Kind::PRESSURE)?);
        let most = ratio_pos("strain limit", need(&v, "strain limit", g)?)?;
        let peel_limit = v.get("peel limit").map(|x| field::pos("peel limit", x, Kind::PRESSURE)).transpose()?;
        let ge = ty / ga;
        if most < ge {
            return Err(format!("line {}: the strain limit is under the strain at yield {}.", g.0, number(ge)));
        }
        let warm = match (grow, v.get("temperature change")) {
            (Some(a), Some(t)) => a * field::qty("temperature change", t, Kind::HEAT)?,
            (None, None) => 0.,
            _ => return Err(format!("line {}: a temperature change and the expansion of both parts belong together.", g.0)),
        };
        let shares = [0., 0.05, 0.1, 0.25, 0.5, 0.75, 0.9, 0.95, 1.];
        if double {
            let lam = (ga * (c1 + c2) / eta).sqrt();
            // The strain falls from each end by the stretch of the part that is loaded there, more or less the heat.
            let (left, right) = ((c1 * n - warm) / eta, (c2 * n + warm) / eta);
            if left < 0. || right < 0. {
                j.checks.push(Check::not_checked(format!("{name}, shear strain"), "the parts grow apart with heat by more than the load stretches them. That is not worked here."));
                names.push(name);
                continue;
            }
            let Some(lap) = Lap::solve(l, lam, ge, left, right) else {
                j.checks.push(fail(format!("{name}, shear strain"), format!("the whole overlap yields: it carries {} N/mm, and {} N/mm is on it", number(ty * l / 1e3), number(n / 1e3))));
                names.push(name);
                continue;
            };
            let tau = |x: f64| (ga * lap.at(x)).min(ty);
            let peak = lap.at(0.).max(lap.at(l));
            j.value(format!("{name}, largest shear strain"), peak, "");
            j.value(format!("{name}, yielded at the end of part 1"), lap.a * 1e3, "mm");
            j.value(format!("{name}, yielded at the end of part 2"), lap.b * 1e3, "mm");
            j.value(format!("{name}, least shear"), ga * lap.trough() / 1e6, "MPa");
            // The strap ends where part 1 comes in (left), and there its shear pushes it off: sigma = tau t2 (Ea / (4 eta D2))^(1/4).
            let d2 = e2 * t2.powi(3) / (12. * (1. - nu * nu));
            let be = (ea / (4. * eta * d2)).powf(0.25);
            let peel = tau(0.) * t2 * be;
            j.value(format!("{name}, largest peel"), peel / 1e6, "MPa");
            for s in shares {
                let z = be * l * s;
                j.lines.push(format!("{name}, {} mm: shear {} MPa, peel {} MPa", number(s * l * 1e3), number(tau(s * l) / 1e6), number(peel * (-z).exp() * z.cos() / 1e6)));
            }
            margin(&mut j, &format!("{name}, shear strain"), peak, Some(most), 1., 1., "", "strain limit");
            margin(&mut j, &format!("{name}, peel"), peel, peel_limit, 1., 1e6, "MPa", "peel limit");
            if let Some(s) = share {
                j.at_most(&format!("{name}, elastic trough"), ga * lap.trough() / ty, Some(s), "of the yield shear");
            }
        } else {
            // beta of Goland and Reissner times c / t.
            let x = (8. * ga * t1 / (e1 * eta)).sqrt() * c / t1;
            // Over sinh x: the plain functions overflow for a long overlap.
            let even = |y: f64| ((x * (y.abs() / c - 1.)).exp() + (x * (-y.abs() / c - 1.)).exp()) / (1. - (-2. * x).exp());
            let tau = |y: f64| n / (8. * c) * (x * (1. + 3. * k) * even(y) + 3. * (1. - k));
            let (m, q) = (k * n * t1 / 2., k * n * (3. * (1. - nu * nu) * n / (t1 * e1)).sqrt());
            let open = opening((ea / (2. * eta * stiff)).powf(0.25), c, m / stiff, q / stiff);
            let peel = |y: f64| ea / eta * open(y);
            j.value(format!("{name}, largest shear"), tau(c) / 1e6, "MPa");
            j.value(format!("{name}, largest peel"), peel(c) / 1e6, "MPa");
            for s in shares {
                let y = (2. * s - 1.) * c;
                j.lines.push(format!("{name}, {} mm: shear {} MPa, peel {} MPa", number(s * l * 1e3), number(tau(y) / 1e6), number(peel(y) / 1e6)));
            }
            if warm != 0. {
                j.checks.push(Check::not_checked(format!("{name}, heat"), "the two parts grow apart with heat, and a single lap is worked for its load alone."));
            }
            let label = format!("{name}, shear");
            j.checks.push(if tau(c) > ty {
                Check::not_checked(label, format!("{} MPa is over the yield shear {} MPa. A yielded single lap is not worked here.", number(tau(c) / 1e6), number(ty / 1e6)))
            } else {
                Check::with_margin(label, ty / tau(c) - 1., 1., "MS", format!("{} MPa against the yield shear {} MPa", number(tau(c) / 1e6), number(ty / 1e6)))
            });
            margin(&mut j, &format!("{name}, peel"), peel(c), peel_limit, 1., 1e6, "MPa", "peel limit");
        }
        names.push(name);
    }
    let bent = if double { 1. } else { 1. + 3. * k };
    margin(&mut j, "part 1", n / inner * bent, f1, 1., 1e6, "MPa", "strength 1");
    margin(&mut j, "part 2", n / t2 * bent, f2, 1., 1e6, "MPa", "strength 2");
    if double && share.is_none() {
        j.checks.push(Check::not_checked("elastic trough", "enter trough share, the largest part of the yield shear that may stand in the middle of the overlap for a long time (0.1 is common)."));
    }
    if grow.is_none() && (e1 - e2).abs() > 1e-6 * e1 {
        j.checks.push(Check::not_checked("stress from the cure", "the parts are of two materials. Enter expansion 1, expansion 2 and the temperature change of each condition."));
    }
    j.notes.push(format!("Load with its factor: {} N/mm. Pull along the joint. Peel inside a layered part, tapered ends, flaws, fatigue and surface preparation are not worked, and a bond cannot be shown sound by this answer.", number(limit * factor / 1e3)));
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("bond", argv, run)
}
