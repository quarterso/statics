//! Row 161: a stiffened panel in compression: buckling of the skin between stringers, crippling of the stringer, effective
//! skin width and column buckling of the stringer with its skin. The method of Bruhn and Niu, from memory.
//!
//! Skin: Fcr = k pi^2 E / (12 (1 - n^2)) (t / b)^2. Effective width: we = b sqrt(Fcr / F), at most b (von Karman).
//! Crippling by Needham: the stringer is cut into angles in the middle of its flats, and each angle has
//! Fcc = c sqrt(Fcy E) / (b / t)^0.75 with b the mean of its two legs. The 3/4 power, the mean leg, and the range up to about
//! 3/4 of yield are in NACA TN 3784 (Eqs. 36 and 52, opened); the scaling with sqrt(Fcy E) is from memory. The coefficients
//! rest on tests of formed angles by edge condition: you type them with their source. The stringer takes the mean by area. Column: Johnson's parabola from the crippling stress into Euler's curve, with
//! the section of stringer and effective skin, whose width goes with the stress: solved until both agree.

use std::f64::consts::PI;

use quarter_units::Kind;

use crate::field::{self, qty, Book};
use crate::hold::{margin, need_factor, need_ratio_in, need_ratio_pos, need_yes, no_pass, ratio_pos};
use crate::job::{self, need_pos, Job};
use crate::roundout::{get_pos, named, need};
use crate::verdict::Check;

pub const HEADER: &str = "statics stiffened panel 1";
pub const END: &str = "end of the panel";
const KNOWN: &str = "title, compression line load, skin thickness, stringer pitch, modulus, poisson ratio, compression yield, skin buckling factor, skin may buckle, stringer area, stringer inertia, stringer centroid, crippling stress, angle, coefficient source, stringer shape, twisting stress, frame pitch, end fixity, rivet pitch, rivet factor, safety factor";

pub struct Panel {
    pub e: f64,
    pub t: f64,
    pub b: f64,
    /// Buckling stress of the skin between stringers.
    pub skin: f64,
    pub area: f64,
    pub inertia: f64,
    /// From the middle of the skin to the centroid of the stringer.
    pub z: f64,
    pub cripple: f64,
    /// Frame pitch over the root of the fixity.
    pub length: f64,
}

impl Panel {
    pub fn width(&self, f: f64) -> f64 {
        self.b * (self.skin / f).sqrt().min(1.)
    }

    /// Radius of gyration of the stringer with its skin at the stress f.
    pub fn gyration(&self, f: f64) -> f64 {
        let s = self.width(f) * self.t;
        let a = self.area + s;
        let i = self.inertia + s * self.t * self.t / 12. + self.area * s / a * self.z * self.z;
        (i / a).sqrt()
    }

    pub fn column(&self, f: f64) -> f64 {
        let slender = self.length / self.gyration(f);
        if slender <= PI * (2. * self.e / self.cripple).sqrt() {
            self.cripple * (1. - self.cripple * slender * slender / (4. * PI * PI * self.e))
        } else {
            PI * PI * self.e / (slender * slender)
        }
    }

    /// The least stress at which the column formula gives back the stress that its width was worked out for.
    pub fn failure(&self) -> f64 {
        const STEPS: usize = 4000;
        let at = |i: usize| self.cripple * i as f64 / STEPS as f64;
        let first = (1..=STEPS).find(|i| self.column(at(*i)) <= at(*i)).unwrap_or(STEPS);
        let (mut lo, mut hi) = (at(first - 1), at(first));
        for _ in 0..100 {
            let m = 0.5 * (lo + hi);
            if self.column(m) > m { lo = m } else { hi = m }
        }
        0.5 * (lo + hi)
    }
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "stiffened panel")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let load = need_pos(&mut b, "compression line load", Kind::LINE_LOAD)?;
    let t = need_pos(&mut b, "skin thickness", Kind::LENGTH)?;
    let pitch = need_pos(&mut b, "stringer pitch", Kind::LENGTH)?;
    let e = need_pos(&mut b, "modulus", Kind::PRESSURE)?;
    let nu = need_ratio_in(&mut b, "poisson ratio", 0., 0.49, "As in 0.33.")?;
    let fcy = need_pos(&mut b, "compression yield", Kind::PRESSURE)?;
    if fcy >= e / 20. {
        return Err("the compression yield is over a twentieth of the modulus: check the units.".into());
    }
    let k = need_ratio_pos(&mut b, "skin buckling factor", "From your chart: 4 for a long plate with simply supported sides.")?;
    let may = need_yes(&mut b, "skin may buckle", "yes if the skin may buckle between stringers under the load.")?;
    let area = need_pos(&mut b, "stringer area", Kind::AREA)?;
    let inertia = need_pos(&mut b, "stringer inertia", Kind::INERTIA)?;
    let g = b.need("stringer centroid", "From the middle of the skin to the centroid of the stringer.")?;
    let z = qty("stringer centroid", &g, Kind::LENGTH)?.abs();
    let frames = need_pos(&mut b, "frame pitch", Kind::LENGTH)?;
    let fix = need_ratio_in(&mut b, "end fixity", 1., 4., "1 for hinged at the frames, 4 for clamped.")?;
    let fs = need_factor(&mut b, "safety factor")?;
    let one = b.once("crippling stress")?.map(|g| field::pos("crippling stress", &g, Kind::PRESSURE)).transpose()?;
    let angles = b.many("angle");
    let mut j = Job::new(format!("Stiffened panel in compression {title}"));
    let cripple = match (one, angles.is_empty()) {
        (Some(_), false) => return Err("enter the crippling stress or the angles of the stringer, not both.".into()),
        (None, true) => return Err("enter the crippling stress of the stringer, or cut it into angles: angle = NAME: leg 1, leg 2, thickness, coefficient.".into()),
        (Some(f), true) => f.min(fcy),
        (None, false) => {
            let source = b.need("coefficient source", "Name where the crippling coefficients are from, with their edge condition.")?;
            if crate::shop::says_nothing(&source.1) {
                return Err(format!("line {}: the coefficient source is empty or names nothing.", source.0));
            }
            j.notes.push(format!("Crippling coefficients typed from: {}. They have to be Needham's, for an angle and its mean leg, and are not compared with that source here.", source.1));
            let (mut sum, mut all) = (0., 0.);
            for g in &angles {
                let (name, m) = named(g, &["leg 1", "leg 2", "thickness", "coefficient"])?;
                let (w, s) = (get_pos(&m, "leg 1", g, Kind::LENGTH)? + get_pos(&m, "leg 2", g, Kind::LENGTH)?, get_pos(&m, "thickness", g, Kind::LENGTH)?);
                let c = ratio_pos("coefficient", need(&m, "coefficient", g)?)?;
                let f = (c * (fcy * e).sqrt() / (w / 2. / s).powf(0.75)).min(0.75 * fcy);
                j.value(format!("{name}, crippling stress"), f / 1e6, "MPa");
                sum += f * w * s;
                all += w * s;
            }
            // The angles have to be the stringer: a part left out would go unseen.
            if (all / area - 1.).abs() > 0.1 {
                return Err(format!("the angles add up to {} mm², and the stringer area is {} mm². They have to agree within 10 percent.", quarter_units::number(all * 1e6), quarter_units::number(area * 1e6)));
            }
            sum / all
        }
    };
    let plate = PI * PI * e / (12. * (1. - nu * nu));
    // Over half of the yield stress a plate buckles below the elastic figure (Johnson's parabola).
    let knee = |f: f64| crate::hold::knee(f, fcy);
    let skin = knee(k * plate * (t / pitch).powi(2));
    let p = Panel { e, t, b: pitch, skin, area, inertia, z, cripple, length: frames / fix.sqrt() };
    // The rivets have to keep the effective skin flat: a skin that buckles between them first ends the panel there.
    let rivets = "skin buckling between rivets";
    let factor = b.once("rivet factor")?.map(|g| ratio_pos("rivet factor", &g)).transpose()?;
    let fir = match (b.once("rivet pitch")?, factor) {
        (Some(g), _) if g.1.eq_ignore_ascii_case("none") => {
            j.notes.push("The skin and the stringer are one piece or bonded: no buckling between rivets.".into());
            None
        }
        (Some(g), Some(c)) => {
            let s = field::pos("rivet pitch", &g, Kind::LENGTH)?;
            let fir = knee(c * plate * (t / s).powi(2));
            j.value(rivets, fir / 1e6, "MPa");
            Some(fir)
        }
        _ => {
            j.checks.push(Check::not_checked(rivets, "Enter the rivet pitch and the rivet factor (the end fixity for your rivet head), or rivet pitch = none."));
            None
        }
    };
    let column = p.failure();
    let shape = b.need("stringer shape", "open (Z, J, angle, channel) or closed (hat, tube).")?;
    let open = match shape.1.to_lowercase().as_str() {
        "open" => true,
        "closed" => false,
        o => return Err(format!("line {}: the stringer shape is open or closed, not \"{o}\".", shape.0)),
    };
    let twist = b.once("twisting stress")?.map(|g| field::pos("twisting stress", &g, Kind::PRESSURE)).transpose()?;
    // The least of the ways to fail that are known.
    let f = [fir, twist].iter().flatten().fold(column, |m, x| m.min(*x));
    let we = p.width(f);
    let can = f * (area + we * t) / pitch;
    j.value("skin buckling stress", skin / 1e6, "MPa");
    j.value("stringer crippling stress", cripple / 1e6, "MPa");
    j.value("effective skin width at failure", we * 1e3, "mm");
    j.value("slenderness", p.length / p.gyration(f), "");
    j.value("stringer stress at failure", f / 1e6, "MPa");
    j.value("failure line load", can / 1e3, "N/mm");
    margin(&mut j, "panel failure", load, Some(can), fs, 1e3, "N/mm", "");
    if fir.is_none() && j.checks.iter().any(|c| c.name == rivets) {
        no_pass(&mut j, "panel failure", "Skin buckling between rivets is not checked and can come first.");
    }
    if open && twist.is_none() {
        let why = "An open stringer can twist before it bends or cripples. Enter its twisting stress, the torsional or flexural-torsional buckling stress on the skin, from your own calculation.";
        j.checks.push(Check::not_checked("stringer twisting", why));
        no_pass(&mut j, "panel failure", "Stringer twisting is not checked and can come first.");
    }
    let first = skin * (area / pitch + t);
    if may {
        j.value("line load at skin buckling", first / 1e3, "N/mm");
    } else {
        margin(&mut j, "skin buckling", load, Some(first), fs, 1e3, "N/mm", "");
    }
    b.finish(KNOWN)?;
    j.notes.push("Skin and stringer of one modulus, load through their common centroid, with Johnson's parabola over half of the yield stress.".into());
    j.notes.push("Not in this calculation: shear with compression, pressure on the panel, twisting of a closed stringer, the stiffness of the frames, and curvature of the skin.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("panel", argv, run)
}
