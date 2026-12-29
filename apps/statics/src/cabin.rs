//! Row 165: a round pressure cabin: hoop and long stress in the skin, and the load that frames and stringers take.
//!
//! Skin, stringers and frames stretch together (the frames and stringers spread over their pitch). Skin in two directions:
//! sx = E (ex + n eh) / (1 - n^2), sh = E (eh + n ex) / (1 - n^2). Balance: t sx + Es As/b ex = p r / 2 + N,
//! t sh + Ef Af/L eh = p r. Between frames the skin does not feel them, so the hoop stress is judged at p r / t.
//! A load N that squeezes and the pressure relieve each other, so each is also taken alone: the pressure for the pull in the skin and stringers, and
//! the load, which then is all compression, is held against the panel compression allowable that you type (without it: Not checked).
//! A pull N takes load off the frames too (the skin shrinks round), and alone it squeezes them, so the frames are judged for both together
//! and for each alone, with the same typed bending.

use quarter_units::Kind;

use crate::field::{self, Book};
use crate::hold::{margin, need_factor, need_ratio_in, no_pass};
use crate::job::{self, need_pos, opt_pos, Job};
use crate::verdict::Check;

pub const HEADER: &str = "statics pressure cabin 1";
pub const END: &str = "end of the cabin";
const KNOWN: &str = "title, pressure difference, radius, skin thickness, skin modulus, poisson ratio, axial line load, stringer area, stringer pitch, stringer modulus, frame area, frame pitch, frame modulus, frame joined to skin, safety factor, skin allowable, stringer allowable, frame allowable, frame bending stress, frame compression allowable, panel compression allowable";

pub struct Shell {
    pub t: f64,
    pub e: f64,
    pub nu: f64,
    /// Modulus times area over pitch, of the stringers and of the frames.
    pub long: f64,
    pub hoop: f64,
}

impl Shell {
    /// Long and hoop strain, then long and hoop skin stress, under the line loads nx and nh.
    pub fn solve(&self, nx: f64, nh: f64) -> [f64; 4] {
        let q = self.e / (1. - self.nu * self.nu);
        let (a, b, d) = (self.t * q + self.long, self.t * q * self.nu, self.t * q + self.hoop);
        let det = a * d - b * b;
        let (ex, eh) = ((nx * d - b * nh) / det, (a * nh - b * nx) / det);
        [ex, eh, q * (ex + self.nu * eh), q * (eh + self.nu * ex)]
    }
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "pressure cabin")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let p = need_pos(&mut b, "pressure difference", Kind::PRESSURE)?;
    let r = need_pos(&mut b, "radius", Kind::LENGTH)?;
    let t = need_pos(&mut b, "skin thickness", Kind::LENGTH)?;
    let e = need_pos(&mut b, "skin modulus", Kind::PRESSURE)?;
    let nu = need_ratio_in(&mut b, "poisson ratio", 0., 0.49, "As in 0.33.")?;
    let g = b.need("axial line load", "The load along the cabin for each length round it, from bending and thrust. Tension is positive. Enter 0 N/mm for pressure alone.")?;
    let n = field::qty("axial line load", &g, Kind::LINE_LOAD)?;
    let (sa, sp, se) = (need_pos(&mut b, "stringer area", Kind::AREA)?, need_pos(&mut b, "stringer pitch", Kind::LENGTH)?, need_pos(&mut b, "stringer modulus", Kind::PRESSURE)?);
    let (fa, fp, fe) = (need_pos(&mut b, "frame area", Kind::AREA)?, need_pos(&mut b, "frame pitch", Kind::LENGTH)?, need_pos(&mut b, "frame modulus", Kind::PRESSURE)?);
    let tied = crate::hold::need_yes(&mut b, "frame joined to skin", "yes if shear ties join each frame to the skin all round, no if it floats on the stringers.")?;
    let fs = need_factor(&mut b, "safety factor")?;
    let (skin, stringer, frame) = (opt_pos(&mut b, "skin allowable", Kind::PRESSURE)?, opt_pos(&mut b, "stringer allowable", Kind::PRESSURE)?, opt_pos(&mut b, "frame allowable", Kind::PRESSURE)?);
    let bend = match b.once("frame bending stress")? {
        Some(_) => Some(crate::hold::need_zero_up(&mut b, "frame bending stress", Kind::PRESSURE)?),
        None => None,
    };
    let squeeze = opt_pos(&mut b, "frame compression allowable", Kind::PRESSURE)?;
    // What the skin with its stringers carries in compression for each length round, from `statics panel` or a test.
    let panel = opt_pos(&mut b, "panel compression allowable", Kind::LINE_LOAD)?;
    b.finish(KNOWN)?;
    if t > r / 20. {
        return Err("the skin is thicker than a twentieth of the radius: this is not a thin shell. Use the tube calculation.".into());
    }
    if sp > 2. * std::f64::consts::PI * r {
        return Err("the stringer pitch is more than the way round the cabin.".into());
    }
    let (nh, nx) = (p * r, p * r / 2. + n);
    let far = Shell { t, e, nu, long: se * sa / sp, hoop: 0. };
    let near = Shell { t, e, nu, long: se * sa / sp, hoop: fe * fa / fp };
    // Between two frames, and with the frames spread over the skin.
    let (bay, all) = (far.solve(nx, nh), near.solve(nx, nh));
    let mut j = Job::new(format!("Pressure cabin {title}"));
    j.value("hoop line load", nh / 1e3, "N/mm");
    j.value("long line load", nx / 1e3, "N/mm");
    j.value("skin hoop stress between frames", bay[3] / 1e6, "MPa");
    if tied {
        j.value("skin hoop stress, frames spread out", all[3] / 1e6, "MPa");
    }
    let long = if tied && all[2].abs() > bay[2].abs() { all[2] } else { bay[2] };
    j.value("skin long stress", long / 1e6, "MPa");
    let ex = if tied && all[0].abs() > bay[0].abs() { all[0] } else { bay[0] };
    j.value("stringer stress", se * ex / 1e6, "MPa");
    j.value("stringer load", se * ex * sa / 1e3, "kN");
    margin(&mut j, "skin hoop stress", bay[3], skin, fs, 1e6, "MPa", "the skin allowable in tension");
    // With a panel allowable the compression is judged below, on the load alone, which is the larger one.
    if long < 0. {
        if panel.is_none() {
            j.checks.push(Check::not_checked("skin long stress", "it is compression: buckling decides, see `statics panel`."));
        }
    } else {
        margin(&mut j, "skin long stress", long, skin, fs, 1e6, "MPa", "the skin allowable in tension");
    }
    if ex < 0. {
        if panel.is_none() {
            j.checks.push(Check::not_checked("stringer stress", "it is compression: crippling and buckling decide, see `statics panel`."));
        }
    } else {
        margin(&mut j, "stringer stress", se * ex, stringer, fs, 1e6, "MPa", "the stringer allowable");
    }
    if n < 0. {
        // The load relieves the pull of the pressure, and may not be there when the pressure is.
        let alone = [far.solve(p * r / 2., nh), near.solve(p * r / 2., nh)];
        let most = |k: usize| if tied { alone[0][k].max(alone[1][k]) } else { alone[0][k] };
        margin(&mut j, "skin long stress, pressure alone", most(2), skin, fs, 1e6, "MPa", "the skin allowable in tension");
        margin(&mut j, "stringer stress, pressure alone", se * most(0), stringer, fs, 1e6, "MPa", "the stringer allowable");
        let lost = "the load with the pressure lost";
        if panel.is_some() {
            margin(&mut j, lost, -n, panel, fs, 1e3, "N/mm", "");
        } else {
            j.checks.push(Check::not_checked(lost, format!("without the pressure the skin and stringers carry {} N/mm in compression: buckling decides, see `statics panel`. Enter the panel compression allowable.", quarter_units::number(-n / 1e3))));
        }
    }
    if tied {
        j.value("frame stress", fe * all[1] / 1e6, "MPa");
        j.value("frame hoop load", fe * all[1] * fa / 1e3, "kN");
        let mean = fe * all[1];
        let more = bend.unwrap_or(0.);
        // Both together, and each alone where that is worse: one can relieve the other, and may not be there.
        let mut cases = vec![("", mean)];
        if n != 0. {
            cases.push((", pressure alone", fe * near.solve(p * r / 2., nh)[1]));
            cases.push((", load alone", fe * near.solve(n, 0.)[1]));
        }
        for (k, (when, s)) in cases.into_iter().enumerate() {
            // The two edges of the frame: the mean with its bending added, and taken off.
            let (pull, push) = (format!("frame stress{when}"), format!("frame in compression{when}"));
            if s + more > 0. && (k == 0 || s > mean) {
                margin(&mut j, &pull, s + more, frame, fs, 1e6, "MPa", "the frame allowable in tension");
            }
            if s - more < 0. && (k == 0 || s < mean) {
                margin(&mut j, &push, s - more, squeeze, fs, 1e6, "MPa", "the frame compression allowable, with crippling and buckling in it");
            }
            if bend.is_none() {
                let why = "This is the mean stress. Enter the frame bending stress from your own calculation, 0 MPa if there is none.";
                no_pass(&mut j, &pull, why);
                no_pass(&mut j, &push, why);
            }
        }
    } else {
        j.checks.push(Check::not_checked("frame stress", "a frame that floats on the stringers takes its load by their bending, which is not worked out here."));
    }
    j.notes.push("A round cabin, elastic, away from doors, windows, joints and bulkheads. The bending of a frame (its eccentricity to the skin, a floor beam) is the number that you type. The bending of the skin beside a frame is not in this calculation.".into());
    j.notes.push("The hoop line load is what a lap joint has to carry. The pressure times its factor for the pressure vessel alone, fatigue and a crack have checks of their own.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("cabin", argv, run)
}
