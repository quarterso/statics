//! Row 177: creep and stress rupture at high temperature by the Larson-Miller parameter: `statics creep FILE.creep [--json]`.
//!
//! ```text
//! Statics creep 1
//! title = invented duct
//! parameter temperature = K        the temperature scale of your curve: K or R
//! C = 20                           the constant of your curve, time in hours
//! rupture point = 300 MPa | 20000  your curve: stress | LMP = T (C + log10 hours). Two points or more
//! rupture point = 100 MPa | 24000
//! creep point = 250 MPa | 19000    optional second curve: time to your creep strain limit
//! creep point = 80 MPa | 23000
//! step = hold: stress 150 MPa, temperature 600 C, hours 1000     every part of the service, one line each
//! stress factor = 1.25             on every stress
//! allowed damage = 0.5             the largest sum of hours / hours to rupture (and / hours to the strain)
//! end of the creep
//! ```
//! Between two points log10(stress) is a straight line in LMP. Outside the points nothing is extrapolated: Not checked. Damage is summed
//! by the life fraction rule over the steps.

use quarter_units::{number, Kind};
use serde_json::json;

use crate::field::{bare, items, plain, pos, qty, Book};
use crate::heat::temperature;
use crate::roundout::{factor, get_pos, named, need, one_file, Out};
use crate::verdict::Check;

const USAGE: &str = "usage: statics creep FILE.creep [--json]\n";
const KNOWN: &str = "title, parameter temperature, C, rupture point, creep point, step, stress factor, allowed damage";

/// The points of a curve, stress falling and LMP rising.
fn curve(b: &mut Book, key: &str) -> Result<Vec<(f64, f64)>, String> {
    let mut out = vec![];
    for g in b.many(key) {
        let Some((s, p)) = g.1.split_once('|') else { return Err(format!("line {}: a point is stress | LMP.", g.0)) };
        out.push((pos("stress", &(g.0, s.trim().into()), Kind::PRESSURE)?, bare("LMP", g.0, p)?));
    }
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    if out.len() == 1 || out.windows(2).any(|w| !(w[1].1 > w[0].1 && w[1].0 < w[0].0)) {
        return Err(format!("the {key}s need two or more points, with a lower stress at each larger LMP."));
    }
    Ok(out)
}

fn lmp(c: &[(f64, f64)], s: f64) -> Option<f64> {
    c.windows(2).find(|w| s <= w[0].0 * (1. + 1e-12) && s >= w[1].0 * (1. - 1e-12)).map(|w| w[0].1 + (w[1].1 - w[0].1) * (w[0].0 / s).log10() / (w[0].0 / w[1].0).log10())
}

fn run(text: &str) -> Result<Out, String> {
    let mut b = Book::new(items(text, "Statics creep 1", "end of the creep", "creep")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let g = b.need("parameter temperature", "Say K or R: the temperature scale of your curve.")?;
    let scale = match g.1.as_str() {
        "K" => 1.,
        "R" => 1.8,
        _ => return Err(format!("line {}: the parameter temperature is K or R.", g.0)),
    };
    let c = plain("C", &b.need("c", "The constant of the curve is not assumed.")?)?;
    // Over 0 for every metal, with the time in hours. At 0 or under, the hours to rupture come out some 10^20 times too long.
    if c <= 0. {
        return Err(format!("C is {}. It is more than 0, and near 20 for most metals.", number(c)));
    }
    let rupture = curve(&mut b, "rupture point")?;
    let creep = curve(&mut b, "creep point")?;
    if rupture.is_empty() {
        return Err("there is no rupture point.".into());
    }
    let sf = factor("stress factor", &b.need("stress factor", "A factor is not taken to be 1.")?)?;
    let g = b.need("allowed damage", "Write the largest damage sum that you accept, such as 0.5.")?;
    let allowed = plain("allowed damage", &g)?;
    if !(allowed > 0. && allowed <= 1.) {
        return Err(format!("line {}: the allowed damage is more than 0 and at most 1.", g.0));
    }
    let steps = b.many("step");
    b.finish(KNOWN)?;
    if steps.is_empty() {
        return Err("there is no step: write the stress, temperature and hours of the service.".into());
    }
    let mut o = Out { title: format!("Creep and stress rupture {title}"), ..Out::default() };
    let curves: Vec<(&str, &Vec<(f64, f64)>)> = [("rupture", &rupture), ("creep strain", &creep)].into_iter().filter(|c| !c.1.is_empty()).collect();
    let mut sums = vec![(0., true); curves.len()];
    let mut list = vec![];
    for g in &steps {
        let (name, m) = named(g, &["stress", "temperature", "hours"])?;
        let s = get_pos(&m, "stress", g, Kind::PRESSURE)? * sf;
        let tg = need(&m, "temperature", g)?;
        let t = temperature(&tg.1, None).map_err(|e| format!("line {}: {e}", g.0))? * scale;
        let hours = qty("hours", need(&m, "hours", g)?, Kind::NUMBER)?;
        if t <= 0. || hours <= 0. {
            return Err(format!("line {}: the temperature and the hours have to be more than 0.", g.0));
        }
        for (k, (what, cv)) in curves.iter().enumerate() {
            match lmp(cv, s) {
                Some(p) => {
                    let life = 10f64.powf(p / t - c);
                    sums[k].0 += hours / life;
                    o.lines.push(format!("{name}, {what}: {} MPa with the factor, LMP {}, {} hours to the limit, {} of {} hours used", number(s / 1e6), number(p), number(life), number(hours / life), number(hours)));
                    list.push(json!({"step": name, "curve": what, "lmp": p, "hours_to_limit": life, "damage": hours / life}));
                }
                None => {
                    sums[k].1 = false;
                    o.checks.push(Check::not_checked(format!("{name}, {what}"), format!("{} MPa is outside the {what} curve ({} to {} MPa): nothing is extrapolated.", number(s / 1e6), number(cv[cv.len() - 1].0 / 1e6), number(cv[0].0 / 1e6))));
                }
            }
        }
    }
    for (k, (what, _)) in curves.iter().enumerate() {
        let (d, full) = sums[k];
        let label = format!("{what} damage sum");
        // A sum over some of the steps can already be too large.
        if full || d > allowed {
            o.checks.push(Check::at_most(label, d, allowed, "", format!("{} against at most {}", number(d), number(allowed))));
        }
        o.put(&format!("{}_damage", what.replace(' ', "_")), json!(d));
        // A step that the curve does not reach is not in the sum.
        o.put(&format!("{}_damage_is_a_floor", what.replace(' ', "_")), json!(!full));
    }
    o.put("steps", json!(list));
    if creep.is_empty() {
        o.notes.push("No creep point was typed: only rupture was judged, not how far the part stretches.".into());
    }
    o.notes.push("Your own curve; no material data is built in. Uniaxial stress; no relaxation and no creep-fatigue.".into());
    Ok(o)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    one_file(args, USAGE, run)
}
