//! Row 225: prying and gapping of a tension fitting: a flange (T-stub or angle leg pair) bolted down beside the web that
//! pulls on it. One bolt and its strip of flange. Worked from equilibrium of that strip with plastic hinges at the web and
//! at the bolt line (the model of Struik and de Back, from memory; the edge distance counts up to 1.25 b).
//!
//! With b' = b - d/2, a' = min(a, 1.25 b) + d/2, M = F p t^2 / 4 and delta = 1 - hole / p:
//! T b' = M (1 + delta alpha), Q a' = delta alpha M, B = T + Q, alpha from 0 (no prying) to 1 (both hinges).

use quarter_units::{number, Kind};

use crate::field::{self, Book};
use crate::hold::{margin, need_factor, no_pass};
use crate::job::{self, need_pos, opt_pos, Job};
use crate::shop::pass;
use crate::verdict::Check;

pub const HEADER: &str = "statics prying 1";
pub const END: &str = "end of the fitting";
const KNOWN: &str = "title, tension per bolt, web to bolt line, bolt line to edge, strip width, bolt spacing, hole diameter, bolt diameter, flange thickness, flange strength, bolt tension allowable, safety factor, fitting factor, least preload, gapping limit, gapping factor";

pub fn run(text: &str) -> Result<Job, String> {
    let mut w = Book::new(field::items(text, HEADER, END, "prying")?);
    let title = w.once("title")?.map(|g| g.1).unwrap_or_default();
    let load = need_pos(&mut w, "tension per bolt", Kind::FORCE)?;
    let b = need_pos(&mut w, "web to bolt line", Kind::LENGTH)?;
    let a = need_pos(&mut w, "bolt line to edge", Kind::LENGTH)?;
    let p = need_pos(&mut w, "strip width", Kind::LENGTH)?;
    let g = w.need("bolt spacing", "From bolt to bolt along the web, or none for a single bolt.")?;
    if !g.1.eq_ignore_ascii_case("none") && p > field::pos("bolt spacing", &g, Kind::LENGTH)? * (1. + 1e-9) {
        return Err(format!("line {}: the strip width is more than the bolt spacing, so two bolts would share one strip.", g.0));
    }
    let hole = need_pos(&mut w, "hole diameter", Kind::LENGTH)?;
    let d = need_pos(&mut w, "bolt diameter", Kind::LENGTH)?;
    let t = need_pos(&mut w, "flange thickness", Kind::LENGTH)?;
    let strength = need_pos(&mut w, "flange strength", Kind::PRESSURE)?;
    let bolt = opt_pos(&mut w, "bolt tension allowable", Kind::FORCE)?;
    let fs = need_factor(&mut w, "safety factor")?;
    let ff = need_factor(&mut w, "fitting factor")?;
    let preload = opt_pos(&mut w, "least preload", Kind::FORCE)?;
    let limit = w.once("gapping limit")?;
    let fg = w.once("gapping factor")?.map(|g| crate::roundout::factor("gapping factor", &g)).transpose()?;
    w.finish(KNOWN)?;
    if hole < d {
        return Err("the hole is smaller than the bolt.".into());
    }
    if hole >= p {
        return Err("the strip width has to be more than the hole diameter.".into());
    }
    if b <= d / 2. || a <= hole / 2. {
        return Err("the bolt line is within half a diameter of the web or of the edge.".into());
    }

    let need = load * fs * ff;
    let (bp, ap) = (b - d / 2., a.min(1.25 * b) + d / 2.);
    let delta = 1. - hole / p;
    let m = strength * p * t * t / 4.;
    // The share of the hinge at the bolt line that the flange needs under the factored load.
    let alpha = ((need * bp / m - 1.) / delta).max(0.);
    let mut j = Job::new(format!("Prying of a tension fitting {title}"));
    j.value("factored tension per bolt", need / 1e3, "kN");
    j.value("b'", bp * 1e3, "mm");
    j.value("a'", ap * 1e3, "mm");
    j.value("flange capacity, both hinges", m * (1. + delta) / bp / 1e3, "kN");
    j.value("thickness with no prying", (4. * need * bp / (p * strength)).sqrt() * 1e3, "mm");
    margin(&mut j, "flange bending", load, Some(m * (1. + delta) / bp), fs * ff, 1e3, "kN", "");
    if alpha > 1. {
        j.checks.push(Check::not_checked("bolt tension with prying", "the flange fails first, so it has no equilibrium at this load."));
    } else {
        let q = delta * alpha * m / ap;
        j.value("alpha", alpha, "");
        j.value("prying force", q / 1e3, "kN");
        j.value("bolt tension with prying", (need + q) / 1e3, "kN");
        // The factors are in the load already.
        margin(&mut j, "bolt tension with prying", need + q, bolt, 1., 1e3, "kN", "the bolt tension allowable");
    }
    if p > 2. * b * (1. + 1e-9) {
        // The load spreads from the bolt to the web: a strip wider than that does not all bend.
        let why = "The strip is wider than twice the distance from web to bolt line (a spread of 45 degrees each way, from memory). Flange farther off is not counted on: enter a narrower strip.";
        no_pass(&mut j, "flange bending", why);
        no_pass(&mut j, "bolt tension with prying", why);
    }
    // A stiff flange that turns about its edge: the most that a lever can put on the bolt.
    j.value("bolt tension, flange as a rigid lever", need * (ap + bp) / ap / 1e3, "kN");

    let name = "gapping";
    match (preload, limit, fg) {
        (Some(pre), Some(g), Some(fg)) => {
            // At the web: the pressure of the preload less the load, straight over the width a + b, reaches 0 there.
            let e = a.min(1.25 * b);
            let heel = pre * (2. * e - b) / (2. * (e + b));
            // At the bolt line: the flange turns about its edge, T (a + b) = P a.
            let line = pre * e / (e + b);
            j.value("load per bolt that opens the joint at the web", heel / 1e3, "kN");
            j.value("load per bolt that opens the joint at the bolt line", line / 1e3, "kN");
            let limit = g.1.to_lowercase();
            let can = match limit.as_str() {
                "web" => heel,
                "bolt line" => line,
                o => return Err(format!("line {}: the gapping limit is web or bolt line, not \"{o}\".", g.0)),
            };
            if can <= 0. {
                j.checks.push(crate::shop::fail(name, "the edge distance is under half of the distance to the web: the preload alone leaves the joint open at the web"));
            } else {
                margin(&mut j, name, load, Some(can), fg, 1e3, "kN", "");
                if limit == "web" {
                    // A flange that bends presses less at the web than a rigid one, so this load is on the high side.
                    no_pass(&mut j, name, "This takes a rigid flange with straight pressure, and a real one opens at the web sooner. Show it by test or a contact model.");
                } else if load * fg * bp > strength * p.min(2. * b) * t * t / 6. {
                    no_pass(&mut j, name, "The flange bends past its elastic limit at this load, so it does not turn as a stiff one.");
                }
            }
        }
        _ => j.checks.push(Check::not_checked(name, "Enter the least preload, a gapping factor, and gapping limit = web (no gap at all) or bolt line.")),
    }
    if alpha == 0. && p <= 2. * b * (1. + 1e-9) {
        j.checks.push(pass("prying", format!("none is needed for equilibrium: the flange alone carries {} kN per bolt", number(m / bp / 1e3))));
    }
    j.notes.push("Equilibrium with plastic hinges in a ductile flange. The flange strength is your design stress for a full plastic section: use yield to have no lasting set. The rigid lever value is above it: use that one for fatigue or a brittle flange.".into());
    j.notes.push("Gapping takes a flat, stiff flange with straight pressure over a + b, with a up to 1.25 b. Uneven surfaces, a gasket and the bending of the bolt are not in this calculation. Each bolt has its strip of flange: strips do not overlap.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("prying", argv, run)
}
