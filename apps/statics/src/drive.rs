//! Row 75: disc clutch or brake, band brake, pivoted long shoe (drum) brake, flywheel and bolted flange coupling.
//! The formulas are those of Shigley ch. 16, written from memory, not opened here. Friction and allowable pressure are
//! the values you type: none is assumed.

use std::f64::consts::PI;

use quarter_units::Kind;

use crate::field::{self, Book};
use crate::job::{self, need_pos, opt_pos, Job};
use crate::verdict::Check;

pub const HEADER: &str = "statics drive 1";
pub const END: &str = "end of the drive";

fn ratio(b: &mut Book, key: &str) -> Result<f64, String> {
    need_pos(b, key, Kind::NUMBER)
}

/// A coefficient of friction. Over 1 it is a percent without its sign: 35 for 0.35 would hold a hundred times the torque.
pub fn friction(b: &mut Book) -> Result<f64, String> {
    let f = ratio(b, "friction")?;
    if f > 1. {
        return Err(format!("the friction is {}. It is a share of the force, from 0 to 1: write 0.35, or 35 %.", quarter_units::number(f)));
    }
    Ok(f)
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "drive")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let kind = b.need("kind", "disc, band, drum, flywheel or coupling.")?;
    let mut j = Job::new(format!("{} {title}", kind.1));
    match kind.1.as_str() {
        "disc" => {
            let d_out = need_pos(&mut b, "outer diameter", Kind::LENGTH)?;
            let d_in = need_pos(&mut b, "inner diameter", Kind::LENGTH)?;
            if d_in >= d_out {
                return Err("the inner diameter is not less than the outer one.".into());
            }
            let f = friction(&mut b)?;
            let n = ratio(&mut b, "friction faces")?;
            if n.fract() != 0. {
                return Err("the number of friction faces is a whole number.".into());
            }
            let torque = need_pos(&mut b, "torque", Kind::MOMENT)?;
            let force = opt_pos(&mut b, "actuating force", Kind::FORCE)?;
            let pa_max = opt_pos(&mut b, "pressure limit", Kind::PRESSURE)?;
            let theory = b.need("theory", "uniform wear (a worn-in clutch) or uniform pressure (a new one).")?;
            let wear = match theory.1.as_str() {
                "uniform wear" => true,
                "uniform pressure" => false,
                _ => return Err(format!("line {}: the theory is uniform wear or uniform pressure.", theory.0)),
            };
            b.finish("title, kind, outer diameter, inner diameter, friction, friction faces, torque, actuating force, pressure limit, theory")?;
            let radius = if wear { (d_out + d_in) / 4. } else { (d_out.powi(3) - d_in.powi(3)) / (3. * (d_out * d_out - d_in * d_in)) };
            let need = torque / (f * n * radius);
            j.value("effective friction radius", radius * 1e3, "mm");
            j.value("force needed for the torque", need, "N");
            let used = force.unwrap_or(need);
            if let Some(fa) = force {
                j.value("torque it holds with the actuating force", f * fa * n * radius, "N·m");
                j.at_least("torque capacity", f * fa * n * radius, Some(torque), "N·m");
            } else {
                j.checks.push(Check::not_checked("torque capacity", "no actuating force was typed: only the force needed is told."));
            }
            let pa = if wear { 2. * used / (PI * d_in * (d_out - d_in)) } else { 4. * used / (PI * (d_out * d_out - d_in * d_in)) };
            j.value("greatest face pressure", pa / 1e6, "MPa");
            j.at_most("face pressure", pa / 1e6, pa_max.map(|p| p / 1e6), "MPa");
        }
        "band" => {
            let d = need_pos(&mut b, "drum diameter", Kind::LENGTH)?;
            let w = need_pos(&mut b, "band width", Kind::LENGTH)?;
            let f = friction(&mut b)?;
            let wrap = ratio(&mut b, "wrap angle")?;
            if wrap > 360. {
                return Err("the wrap angle is in degrees, and at most 360 here.".into());
            }
            let torque = need_pos(&mut b, "torque", Kind::MOMENT)?;
            let pa_max = opt_pos(&mut b, "pressure limit", Kind::PRESSURE)?;
            let t_max = opt_pos(&mut b, "band tension limit", Kind::FORCE)?;
            b.finish("title, kind, drum diameter, band width, friction, wrap angle, torque, pressure limit, band tension limit")?;
            let e = (f * wrap.to_radians()).exp();
            let p1 = 2. * torque / d * e / (e - 1.);
            j.value("tight side tension", p1, "N");
            j.value("slack side tension (the force that holds the band)", p1 / e, "N");
            let pa = 2. * p1 / (w * d);
            j.value("greatest band pressure", pa / 1e6, "MPa");
            j.at_most("band pressure", pa / 1e6, pa_max.map(|p| p / 1e6), "MPa");
            j.at_most("band tension", p1, t_max, "N");
        }
        "drum" => {
            let r = need_pos(&mut b, "drum radius", Kind::LENGTH)?;
            let w = need_pos(&mut b, "face width", Kind::LENGTH)?;
            let a = need_pos(&mut b, "pivot distance", Kind::LENGTH)?;
            let c = need_pos(&mut b, "force arm", Kind::LENGTH)?;
            let g1 = b.need("start angle", "From the pivot, in degrees.")?;
            let t1 = field::plain("start angle", &g1)?;
            let t2 = ratio(&mut b, "end angle")?;
            if !(t1 >= 0. && t1 < t2 && t2 <= 180.) {
                return Err("the angles from the pivot are from 0 to 180 degrees, the start below the end.".into());
            }
            let f = friction(&mut b)?;
            let force = need_pos(&mut b, "actuating force", Kind::FORCE)?;
            let shoe = b.need("shoe", "self-energizing or self-deenergizing.")?;
            let sign = match shoe.1.as_str() {
                "self-energizing" => -1.,
                "self-deenergizing" => 1.,
                _ => return Err(format!("line {}: the shoe is self-energizing or self-deenergizing.", shoe.0)),
            };
            let torque = opt_pos(&mut b, "torque", Kind::MOMENT)?;
            let pa_max = opt_pos(&mut b, "pressure limit", Kind::PRESSURE)?;
            b.finish("title, kind, drum radius, face width, pivot distance, force arm, start angle, end angle, friction, actuating force, shoe, torque, pressure limit")?;
            let (t1, t2) = (t1.to_radians(), t2.to_radians());
            // The pressure goes with the sine from the pivot: the greatest is at 90 degrees, or at the end of the shoe nearest to it.
            let sa = if t1 > PI / 2. { t1.sin() } else if t2 > PI / 2. { 1. } else { t2.sin() };
            // Moments about the pivot for a pressure of 1 Pa at the most loaded point.
            let mf = f * w * r / sa * (r * (t1.cos() - t2.cos()) - a / 2. * (t2.sin().powi(2) - t1.sin().powi(2)));
            let mn = w * r * a / sa * ((t2 - t1) / 2. - ((2. * t2).sin() - (2. * t1).sin()) / 4.);
            let m = mn + sign * mf;
            if m <= 0. {
                j.checks.push(crate::shop::fail("not self-locking", "friction alone holds the shoe on: it locks and grabs"));
                return Ok(j);
            }
            let pa = force * c / m;
            let t = f * pa * w * r * r * (t1.cos() - t2.cos()) / sa;
            j.value("greatest lining pressure", pa / 1e6, "MPa");
            j.value("braking torque of the shoe", t, "N·m");
            j.at_most("lining pressure", pa / 1e6, pa_max.map(|p| p / 1e6), "MPa");
            j.at_least("braking torque", t, torque, "N·m");
        }
        "flywheel" => {
            let energy = need_pos(&mut b, "energy swing", Kind::MOMENT)?;
            let speed = need_pos(&mut b, "mean speed", Kind::RATE)?;
            let cs = ratio(&mut b, "speed fluctuation")?;
            if cs >= 1. {
                return Err("the speed fluctuation is (fastest - slowest) / mean, under 1.".into());
            }
            let has = opt_pos(&mut b, "inertia", Kind::MASS.times(Kind::AREA, 1))?;
            let dia = opt_pos(&mut b, "rim diameter", Kind::LENGTH)?;
            let rho = opt_pos(&mut b, "rim density", Kind::DENSITY)?;
            let allow = opt_pos(&mut b, "allowable rim stress", Kind::PRESSURE)?;
            b.finish("title, kind, energy swing, mean speed, speed fluctuation, inertia, rim diameter, rim density, allowable rim stress")?;
            let w = 2. * PI * speed;
            let need = energy / (cs * w * w);
            j.value("inertia needed", need, "kg·m²");
            match has {
                Some(i) => {
                    j.value("speed fluctuation with the typed inertia", energy / (i * w * w), "");
                    j.at_least("inertia", i, Some(need), "kg·m²");
                }
                None => j.checks.push(Check::not_checked("inertia", "no inertia of a flywheel was typed: only what is needed is told.")),
            }
            match (dia, rho) {
                (Some(d), Some(rho)) => {
                    let v = w * (1. + cs / 2.) * d / 2.;
                    j.value("rim speed at the fastest", v, "m/s");
                    j.value("rim hoop stress", rho * v * v / 1e6, "MPa");
                    j.at_most("rim hoop stress", rho * v * v / 1e6, allow.map(|a| a / 1e6), "MPa");
                }
                _ => j.checks.push(Check::not_checked("rim hoop stress", "the rim diameter and rim density are not both typed.")),
            }
        }
        "coupling" => {
            let torque = need_pos(&mut b, "torque", Kind::MOMENT)?;
            let circle = need_pos(&mut b, "bolt circle diameter", Kind::LENGTH)?;
            let n = ratio(&mut b, "bolts")?;
            if n.fract() != 0. {
                return Err("the number of bolts is a whole number.".into());
            }
            let d = need_pos(&mut b, "bolt diameter", Kind::LENGTH)?;
            let t = need_pos(&mut b, "flange thickness", Kind::LENGTH)?;
            let shear = opt_pos(&mut b, "allowable bolt shear", Kind::PRESSURE)?;
            let bear = opt_pos(&mut b, "allowable bearing", Kind::PRESSURE)?;
            b.finish("title, kind, torque, bolt circle diameter, bolts, bolt diameter, flange thickness, allowable bolt shear, allowable bearing")?;
            let force = 2. * torque / (circle * n);
            let tau = force / (PI * d * d / 4.) / 1e6;
            let sb = force / (d * t) / 1e6;
            j.value("shear force on each bolt", force, "N");
            j.at_most("bolt shear stress", tau, shear.map(|x| x / 1e6), "MPa");
            j.at_most("bearing stress on the flange", sb, bear.map(|x| x / 1e6), "MPa");
            j.notes.push("The torque is shared equally by the bolts, carried in shear with no friction of the flanges and no fit play.".into());
        }
        other => return Err(format!("line {}: the kind \"{other}\" is not known: disc, band, drum, flywheel or coupling.", kind.0)),
    }
    j.notes.push("Formulas of Shigley ch. 16 from memory. Heat, wear life and shock are not in this sum.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("drive", argv, run)
}
