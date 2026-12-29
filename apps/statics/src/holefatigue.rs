//! Row 189: fatigue at a fastener hole by the stress severity factor (Jarfall; Niu), from memory.
//!
//! Peak stress = hole x fill x (load transfer / (d t) x bearing factor x bearing distribution + bypass load / (W t) x bypass
//! factor); the severity factor is the peak over the reference stress (transfer + bypass) / (W t). The life is read from
//! your S-N curve of notched pieces at the stress peak / kt of the curve, straight in log-log and never extrapolated.

use quarter_units::{number, Kind};

use crate::field::{self, bare, pos, Book};
use crate::hold::{between_log, need_factor, need_ratio_in, need_ratio_pos, ratio, ratio_pos};
use crate::job::{self, need_pos, Job};
use crate::verdict::Check;

pub const HEADER: &str = "statics hole fatigue 1";
pub const END: &str = "end of the hole";
const KNOWN: &str = "title, bypass load, load transfer, stress ratio, plate width, plate thickness, hole diameter, bearing factor, bearing distribution, bypass factor, hole condition factor, hole fill factor, curve source, curve kt, curve stress ratio, sn point, required life, scatter factor";

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "hole fatigue")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let bypass = crate::hold::need_zero_up(&mut b, "bypass load", Kind::FORCE)?;
    let transfer = crate::hold::need_zero_up(&mut b, "load transfer", Kind::FORCE)?;
    if bypass + transfer <= 0. {
        return Err("the bypass load and the load transfer are both 0.".into());
    }
    let g = b.need("stress ratio", "Least over greatest load of the cycle, as in 0.1.")?;
    let r = ratio(&g.1, &g).map_err(|_| format!("line {}: the stress ratio \"{}\" is not a number.", g.0, g.1))?;
    if r >= 1. {
        return Err(format!("line {}: the stress ratio is under 1.", g.0));
    }
    let (w, t, d) = (need_pos(&mut b, "plate width", Kind::LENGTH)?, need_pos(&mut b, "plate thickness", Kind::LENGTH)?, need_pos(&mut b, "hole diameter", Kind::LENGTH)?);
    if d >= w {
        return Err("the hole is as wide as the plate.".into());
    }
    let ktb = need_ratio_pos(&mut b, "bearing factor", "The factor on the bearing stress from the chart for d / W.")?;
    let theta = need_ratio_in(&mut b, "bearing distribution", 1., 5., "1 for even bearing through the thickness (double shear), more for single shear.")?;
    let typed = b.once("bypass factor")?.map(|g| ratio_pos("bypass factor", &g)).transpose()?;
    let finish = need_ratio_in(&mut b, "hole condition factor", 0.3, 5., "1 for a standard drilled hole, less for a cold worked one, from your source.")?;
    let fill = need_ratio_in(&mut b, "hole fill factor", 0.3, 5., "1 for an open hole, less for a fastener that fills it, from your source.")?;
    let source = b.need("curve source", "Name where the S-N curve is from.")?;
    if crate::shop::says_nothing(&source.1) {
        return Err(format!("line {}: the curve source is empty or names nothing.", source.0));
    }
    let kc = need_ratio_in(&mut b, "curve kt", 1., 20., "The factor of the test pieces of the curve, on the stress that the curve shows. 1 for smooth pieces.")?;
    let g = b.need("curve stress ratio", "The stress ratio of the tests.")?;
    let rc = bare("curve stress ratio", g.0, &g.1)?;
    let mut curve: Vec<(f64, f64)> = vec![];
    for g in b.many("sn point") {
        let Some((n, s)) = g.1.split_once(',') else { return Err(format!("line {}: an sn point is cycles, a comma, and the greatest stress, as in 1e5, 300 MPa.", g.0)) };
        let (n, s) = (bare("cycles", g.0, n)?, pos("sn point", &(g.0, s.trim().to_string()), Kind::PRESSURE)?);
        if n < 1. {
            return Err(format!("line {}: the cycles are 1 or more.", g.0));
        }
        if curve.last().is_some_and(|l| n <= l.0 || s >= l.1) {
            return Err(format!("line {}: the points go from few cycles to many, with the stress falling at each step.", g.0));
        }
        curve.push((n, s));
    }
    if curve.len() < 2 {
        return Err("the S-N curve needs two sn point lines or more.".into());
    }
    let life = need_ratio_pos(&mut b, "required life", "In cycles.")?;
    let scatter = need_factor(&mut b, "scatter factor")?;
    b.finish(KNOWN)?;

    let mut j = Job::new(format!("Fatigue at a fastener hole {title}"));
    // Gross section: Heywood's fit for the net section over 1 - d / W.
    let kg = typed.unwrap_or_else(|| (2. + (1. - d / w).powi(3)) / (1. - d / w));
    let from_bearing = finish * fill * ktb * theta * transfer / (d * t);
    let from_bypass = finish * fill * kg * bypass / (w * t);
    let (peak, reference) = (from_bearing + from_bypass, (bypass + transfer) / (w * t));
    j.value("reference stress, gross", reference / 1e6, "MPa");
    j.value("bypass factor, gross", kg, "");
    j.value("peak stress from bearing", from_bearing / 1e6, "MPa");
    j.value("peak stress from bypass", from_bypass / 1e6, "MPa");
    j.value("stress severity factor", peak / reference, "");
    let s = peak / kc;
    j.value("stress to read the curve at", s / 1e6, "MPa");
    let need = life * scatter;
    let name = "fatigue life";
    let (first, last) = (curve[0], curve[curve.len() - 1]);
    let verdict = if (r - rc).abs() > 1e-9 {
        Check::not_checked(name, format!("the load has a stress ratio of {} and the curve {}. Enter a curve of the same ratio.", number(r), number(rc)))
    } else if s > first.1 * (1. + 1e-9) {
        if need >= first.0 {
            crate::shop::fail(name, format!("the stress is above the curve, so the life is under {} cycles, {} needed", number(first.0), number(need)))
        } else {
            Check::not_checked(name, format!("the stress is above the curve, whose first point is at {} cycles. Nothing is extrapolated.", number(first.0)))
        }
    } else if s < last.1 * (1. - 1e-9) {
        if need <= last.0 {
            crate::shop::pass(name, format!("the stress is below the curve, so the life is over {} cycles, {} needed", number(last.0), number(need)))
        } else {
            Check::not_checked(name, format!("the stress is below the curve, which ends at {} cycles, and {} are needed. Nothing is extrapolated.", number(last.0), number(need)))
        }
    } else {
        // The curve by its stress, rising.
        let turned: Vec<(f64, f64)> = curve.iter().rev().map(|p| (p.1, p.0)).collect();
        match between_log(&turned, s) {
            Some(n) => {
                j.value("mean life", n, "cycles");
                j.value("life over the scatter factor", n / scatter, "cycles");
                Check::with_margin(name, n / need - 1., 1., "of life", format!("{} cycles, {} x scatter factor {} needed", number(n), number(life), number(scatter)))
            }
            None => Check::not_checked(name, "the stress is not on the curve."),
        }
    };
    j.checks.push(verdict);
    j.notes.push(format!("S-N curve typed from: {}. It is not compared with that source here.", source.1));
    if typed.is_none() {
        j.notes.push("The bypass factor is Heywood's fit for an open hole in the middle of a plate, from memory.".into());
    }
    j.notes.push("One hole, constant loads, crack start and not crack growth. Secondary bending of a single lap, fretting and corrosion are not in this calculation: a curve from tests of the joint holds them.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("hole-fatigue", argv, run)
}
