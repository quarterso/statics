//! Row 186: a load spectrum from a flight profile, with the ground-air-ground cycle: `statics spectrum FILE.spectrum [--json]`.
//!
//! ```text
//! Statics spectrum 1
//! title = invented wing root
//! flights = 20000                                 in the life
//! segment = taxi: mean -20 MPa                    in flight order, with the steady stress of each
//! cycle = taxi: amplitude 10 MPa, per flight 15   the varying stress of a segment, any number of lines
//! segment = cruise: mean 60 MPa
//! quiet = cruise                                  a segment with no cycles has to say so
//! end of the spectrum
//! ```
//! The ground-air-ground cycle runs from the lowest to the highest stress that is reached once a flight on average: the peaks
//! (mean plus amplitude) are counted from the highest down until their numbers per flight add up to 1; a steady stress is reached every
//! flight. The same from the bottom. It is one more cycle a flight; the segment cycles are not reduced for it.

use quarter_units::{number, Kind};
use serde_json::json;

use crate::field::{bare, items, pos, Book};
use crate::roundout::{get, get_pos, named, need, one_file, Out};

const USAGE: &str = "usage: statics spectrum FILE.spectrum [--json]\n";

/// The furthest level up that is reached once a flight: `levels` are (level, times a flight).
fn once(mut levels: Vec<(f64, f64)>) -> f64 {
    levels.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut sum = 0.;
    for (l, n) in &levels {
        sum += n;
        if sum >= 1. - 1e-12 {
            return *l;
        }
    }
    levels.last().map_or(0., |l| l.0)
}

fn run(text: &str) -> Result<Out, String> {
    let mut b = Book::new(items(text, "Statics spectrum 1", "end of the spectrum", "spectrum")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let g = b.need("flights", "Write the flights in the life.")?;
    let flights = bare("flights", g.0, &g.1)?;
    let mut segs: Vec<(String, f64, Vec<(f64, f64)>, bool)> = vec![];
    for g in b.many("segment") {
        let (name, m) = named(&g, &["mean"])?;
        if segs.iter().any(|s| s.0 == name) {
            return Err(format!("line {}: the segment \"{name}\" is there twice.", g.0));
        }
        segs.push((name, get(&m, "mean", &g, Kind::PRESSURE)?, vec![], false));
    }
    for g in b.many("cycle") {
        let (name, m) = named(&g, &["amplitude", "per flight"])?;
        let amp = get_pos(&m, "amplitude", &g, Kind::PRESSURE)?;
        let n = need(&m, "per flight", &g)?;
        let n = pos("per flight", n, Kind::NUMBER)?;
        let Some(s) = segs.iter_mut().find(|s| s.0 == name) else { return Err(format!("line {}: there is no segment \"{name}\".", g.0)) };
        s.2.push((amp, n));
    }
    for g in b.many("quiet") {
        let Some(s) = segs.iter_mut().find(|s| s.0 == g.1) else { return Err(format!("line {}: there is no segment \"{}\".", g.0, g.1)) };
        s.3 = true;
    }
    b.finish("title, flights, segment, cycle, quiet")?;
    if flights <= 0. || segs.is_empty() {
        return Err("the flights and at least one segment are needed.".into());
    }
    for s in &segs {
        if s.2.is_empty() != s.3 {
            return Err(format!("the segment \"{}\" needs cycle lines, or the line quiet = {} when it has none (not both).", s.0, s.0));
        }
    }
    let peaks: Vec<(f64, f64)> = segs.iter().flat_map(|s| std::iter::once((s.1, 1.)).chain(s.2.iter().map(move |c| (s.1 + c.0, c.1)))).collect();
    let troughs: Vec<(f64, f64)> = segs.iter().flat_map(|s| std::iter::once((-s.1, 1.)).chain(s.2.iter().map(move |c| (c.0 - s.1, c.1)))).collect();
    let (hi, lo) = (once(peaks), -once(troughs));
    let mpa = |v: f64| number(v / 1e6);
    let mut o = Out { title: format!("Load spectrum {title}: {} flights", number(flights)), ..Out::default() };
    let mut blocks = vec![];
    let mut row = |o: &mut Out, seg: &str, max: f64, min: f64, per: f64| {
        let r = if max != 0. { Some(min / max) } else { None };
        o.lines.push(format!("{seg}: max {} MPa, min {} MPa, mean {} MPa, amplitude {} MPa, R {}; {} a flight, {} in the life", mpa(max), mpa(min), mpa((max + min) / 2.), mpa((max - min) / 2.), r.map_or("none".into(), number), number(per), number(per * flights)));
        blocks.push(json!({"segment": seg, "max_pa": max, "min_pa": min, "per_flight": per, "in_life": per * flights}));
    };
    for s in &segs {
        for c in &s.2 {
            row(&mut o, &s.0, s.1 + c.0, s.1 - c.0, c.1);
        }
    }
    row(&mut o, "ground-air-ground", hi, lo, 1.);
    let per: f64 = segs.iter().flat_map(|s| s.2.iter().map(|c| c.1)).sum::<f64>() + 1.;
    o.lines.push(format!("Cycles: {} a flight, {} in the life", number(per), number(per * flights)));
    o.put("blocks", json!(blocks));
    o.put("gag_max_pa", json!(hi));
    o.put("gag_min_pa", json!(lo));
    o.put("cycles_per_flight", json!(per));
    o.notes.push("Stresses and counts are yours. The order of loads within a flight is not kept. For damage, give these blocks to statics life --table.".into());
    Ok(o)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    one_file(args, USAGE, run)
}
