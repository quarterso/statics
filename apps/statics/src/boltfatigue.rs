//! Row 67: fatigue of a preloaded bolt under a load that goes from a least to a greatest value: the Goodman line, the
//! proof load and the separation of the joint (Shigley ch. 8, written from memory, not opened here).
//!
//! You type the stiffness factor C of the joint and the endurance strength of the bolt as it is made (it holds the
//! effect of the thread). A joint that separates leaves the formulas: fatigue is then Not checked.

use quarter_units::Kind;

use crate::field::{self, Book};
use crate::job::{self, need_pos, Job};
use crate::verdict::Check;

pub const HEADER: &str = "statics bolt fatigue 1";
pub const END: &str = "end of the bolt";

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "bolt fatigue")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let area = need_pos(&mut b, "stress area", Kind::AREA)?;
    let preload = need_pos(&mut b, "preload", Kind::FORCE)?;
    let cg = b.need("joint factor", "The share of the outside load that the bolt takes, between 0 and 1.")?;
    let c = field::plain("joint factor", &cg)?;
    if !(c > 0. && c < 1.) {
        return Err(format!("line {}: the joint factor is between 0 and 1.", cg.0));
    }
    let max = need_pos(&mut b, "load max", Kind::FORCE)?;
    let ming = b.need("load min", "Write 0 N if the load goes away.")?;
    let min = field::qty("load min", &ming, Kind::FORCE)?;
    if min < 0. || min > max {
        return Err(format!("line {}: the least load is from 0 up to the greatest load. A load that presses the joint is not in this sum.", ming.0));
    }
    let sut = need_pos(&mut b, "ultimate strength", Kind::PRESSURE)?;
    let se = need_pos(&mut b, "endurance strength", Kind::PRESSURE)?;
    let sp = need_pos(&mut b, "proof strength", Kind::PRESSURE)?;
    // The proof load of a bolt is under its ultimate load, and a changing stress takes less than one that stays: turned round, both factors grow.
    if sp >= sut {
        return Err(format!("the proof strength, {} MPa, has to be under the ultimate strength, {} MPa. Are the two changed round?", quarter_units::number(sp / 1e6), quarter_units::number(sut / 1e6)));
    }
    if se >= sut {
        return Err(format!("the endurance strength, {} MPa, has to be under the ultimate strength, {} MPa. Are the two changed round?", quarter_units::number(se / 1e6), quarter_units::number(sut / 1e6)));
    }
    let need = b.once("required factor")?.map(|g| crate::roundout::factor("required factor", &g)).transpose()?;
    b.finish("title, stress area, preload, joint factor, load max, load min, ultimate strength, endurance strength, proof strength, required factor")?;

    let mut j = Job::new(format!("Bolt fatigue {title}"));
    let si = preload / area;
    if si >= sut {
        return Err("the preload alone is at or above the ultimate strength of the bolt.".into());
    }
    let sa = c * (max - min) / (2. * area);
    let sm = si + c * (max + min) / (2. * area);
    j.value("preload stress", si / 1e6, "MPa");
    j.value("alternating stress", sa / 1e6, "MPa");
    j.value("mean stress", sm / 1e6, "MPa");
    let open = max * (1. - c) >= preload;
    let n0 = preload / (max * (1. - c));
    j.value("factor against separation", n0, "");
    j.at_least("separation factor", n0, need, "");
    // Once the joint has opened, the bolt carries the whole load.
    let np = sp * area / (c * max + preload).max(max);
    j.value("factor against proof load", np, "");
    j.at_least("proof factor", np, need, "");
    if open {
        j.checks.push(Check::with_margin("joint stays closed", preload - max * (1. - c), preload, "N", "the greatest load opens the joint: the bolt then takes the whole load"));
        j.checks.push(Check::not_checked("fatigue factor", "the joint separates, so the bolt stresses above are not true."));
    } else if sa == 0. {
        j.checks.push(Check::not_checked("fatigue factor", "the load does not change, so there is no fatigue."));
    } else {
        // Where the load line from the preload point meets the Goodman line.
        let nf = se * (sut - si) / (sut * sa + se * (sm - si));
        j.value("fatigue factor (Goodman)", nf, "");
        j.at_least("fatigue factor", nf, need, "");
    }
    j.notes.push("Goodman line with the load line through the preload stress, and the joint factor C you typed. Formulas from memory (Shigley ch. 8).".into());
    j.notes.push("Not in this sum: bending of the bolt, loss of preload, temperature, and the scatter of the tightening.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("bolt-fatigue", argv, run)
}
