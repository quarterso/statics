//! Row 214: low cycle fatigue of a part that is loaded once or a few times in each start and stop, by the strain-life method:
//! `statics lcf FILE.lcf [--json]`.
//!
//! ```text
//! Statics lcf 1
//! title = invented disc hole
//! modulus = 200 GPa
//! cyclic strength coefficient = 1200 MPa       K' and n' of the cyclic stress-strain curve (your material data)
//! cyclic hardening exponent = 0.12
//! fatigue strength coefficient = 1400 MPa      sigma f', b, epsilon f', c of the strain-life curve
//! fatigue strength exponent = -0.09
//! fatigue ductility coefficient = 0.5
//! fatigue ductility exponent = -0.6
//! mean stress = morrow                         or swt. Neither is assumed.
//! cycle = start and stop: 0 MPa to 900 MPa, 1  elastic notch stress (your solver or hand sum with Kt), lowest to highest, times per start
//! starts = 5000                                the life that is needed
//! scatter factor = 3
//! end of the lcf
//! ```
//! Method (from memory, not checked against a book here): Neuber's rule, stress x strain = elastic stress² / E, on the curve
//! strain = s/E + (s/K')^(1/n') for the first loading to the largest stress, and on the doubled curve for the range.
//! Morrow: strain amplitude = (sf' - mean)/E (2N)^b + ef' (2N)^c. SWT: largest stress x amplitude = sf'²/E (2N)^2b + sf' ef' (2N)^(b+c).
//! Damage of one start = sum of times/N (Miner). The life has to be at least starts x scatter factor. Cycles of one kind are each closed
//! on their own about their own mean; how one kind sits inside another (rainflow) is not worked out here: give the cycles you counted.
//! A life over 5e11 reversals is taken as 5e11 reversals. Not in this: creep, dwell, temperature through the cycle and multiaxial stress.

use quarter_units::{number, Kind};
use serde_json::json;

use crate::field::{bare, items, plain, pos, qty, Book};
use crate::roundout::{factor, one_file, Out};
use crate::verdict::Check;

pub const HEADER: &str = "Statics lcf 1";
pub const END: &str = "end of the lcf";
const USAGE: &str = "usage: statics lcf FILE.lcf [--json]\n";
const KNOWN: &str = "title, modulus, cyclic strength coefficient, cyclic hardening exponent, fatigue strength coefficient, fatigue strength exponent, fatigue ductility coefficient, fatigue ductility exponent, mean stress, cycle, starts, scatter factor";
const MOST_REVERSALS: f64 = 1e12;

struct Metal {
    e: f64,
    k: f64,
    n: f64,
    sf: f64,
    b: f64,
    ef: f64,
    c: f64,
}

/// The stress that meets Neuber's rule for an elastic stress `se` (or range), on the curve (doubled for a range).
fn neuber(m: &Metal, se: f64, doubled: bool) -> f64 {
    if se == 0. {
        return 0.;
    }
    let product = se * se / m.e;
    let strain = |s: f64| if doubled { s / m.e + 2. * (s / (2. * m.k)).powf(1. / m.n) } else { s / m.e + (s / m.k).powf(1. / m.n) };
    let (mut lo, mut hi) = (0., se.abs());
    for _ in 0..200 {
        let mid = (lo + hi) / 2.;
        if mid * strain(mid) < product { lo = mid } else { hi = mid }
    }
    (lo + hi) / 2.
}

/// Reversals 2N at which the right side falls to `value`; None when even 1 reversal gives less.
fn reversals(value: f64, right: impl Fn(f64) -> f64) -> Option<f64> {
    if right(1.) < value {
        return None;
    }
    if right(MOST_REVERSALS) >= value {
        return Some(MOST_REVERSALS);
    }
    let (mut lo, mut hi) = (0., MOST_REVERSALS.ln());
    for _ in 0..200 {
        let mid = (lo + hi) / 2.;
        if right(mid.exp()) > value { lo = mid } else { hi = mid }
    }
    Some(((lo + hi) / 2.).exp())
}

pub fn run(text: &str) -> Result<Out, String> {
    let mut b = Book::new(items(text, HEADER, END, "low cycle fatigue")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_else(|| "low cycle fatigue".into());
    let press = |b: &mut Book, key: &str| -> Result<f64, String> { let g = b.need(key, "It is material data that you have.")?; pos(key, &g, Kind::PRESSURE) };
    let number_of = |b: &mut Book, key: &str, lo: f64, hi: f64| -> Result<f64, String> {
        let g = b.need(key, "It is material data that you have.")?;
        let v = plain(key, &g)?;
        if !(v > lo && v < hi) {
            return Err(format!("line {}: the {key} is {}, outside {} to {}.", g.0, number(v), number(lo), number(hi)));
        }
        Ok(v)
    };
    let m = Metal {
        e: press(&mut b, "modulus")?,
        k: press(&mut b, "cyclic strength coefficient")?,
        n: number_of(&mut b, "cyclic hardening exponent", 0., 1.)?,
        sf: press(&mut b, "fatigue strength coefficient")?,
        b: number_of(&mut b, "fatigue strength exponent", -1., 0.)?,
        ef: number_of(&mut b, "fatigue ductility coefficient", 0., 10.)?,
        c: number_of(&mut b, "fatigue ductility exponent", -1.5, 0.)?,
    };
    let g = b.need("mean stress", "Say morrow or swt.")?;
    let swt = match g.1.to_lowercase().as_str() {
        "swt" => true,
        "morrow" => false,
        other => return Err(format!("line {}: mean stress \"{other}\" is not known: morrow or swt.", g.0)),
    };
    let mut cycles = vec![];
    for g in b.many("cycle") {
        let shape = || format!("line {}: a cycle is name: lowest to highest stress, times per start.", g.0);
        let (name, rest) = g.1.split_once(':').ok_or_else(shape)?;
        let (range, per) = rest.split_once(',').ok_or_else(shape)?;
        let (lo, hi) = range.split_once(" to ").ok_or_else(shape)?;
        let lo = qty("lowest stress", &(g.0, lo.trim().to_string()), Kind::PRESSURE)?;
        let hi = qty("highest stress", &(g.0, hi.trim().to_string()), Kind::PRESSURE)?;
        let per = bare("times per start", g.0, per)?;
        if !(hi > lo && per > 0.) {
            return Err(format!("line {}: the highest stress is above the lowest, and the times per start above 0.", g.0));
        }
        cycles.push((name.trim().to_string(), lo, hi, per));
    }
    if cycles.is_empty() {
        return Err("give at least one cycle = ...".into());
    }
    let g = b.need("starts", "Type the starts that the part has to take.")?;
    let starts = bare("starts", g.0, &g.1)?;
    if starts <= 0. {
        return Err(format!("line {}: starts has to be more than 0.", g.0));
    }
    let g = b.need("scatter factor", "Type it.")?;
    let scatter = factor("scatter factor", &g)?;
    b.finish(KNOWN)?;
    let mut o = Out { title, ..Out::default() };
    let mut damage = 0.;
    let mut list = vec![];
    let mut broken = vec![];
    for (name, lo, hi, per) in &cycles {
        // The first loading goes to the stress of largest size, then the range comes back from it.
        let up = hi.abs() >= lo.abs();
        let first = if up { *hi } else { *lo };
        let s1 = neuber(&m, first.abs(), false) * first.signum();
        let ds = neuber(&m, hi - lo, true);
        let (smax, smin) = if up { (s1, s1 - ds) } else { (s1 + ds, s1) };
        let mean = (smax + smin) / 2.;
        let de = ds / m.e + 2. * (ds / (2. * m.k)).powf(1. / m.n);
        let ea = de / 2.;
        let two_n = if swt {
            if smax <= 0. {
                o.checks.push(Check::not_checked(name, "SWT says nothing about a cycle that never goes into tension."));
                continue;
            }
            reversals(smax * ea, |x| m.sf * m.sf / m.e * x.powf(2. * m.b) + m.sf * m.ef * x.powf(m.b + m.c))
        } else {
            if mean >= m.sf {
                broken.push(format!("{name}: the mean stress is at the fatigue strength coefficient"));
                continue;
            }
            reversals(ea, |x| (m.sf - mean) / m.e * x.powf(m.b) + m.ef * x.powf(m.c))
        };
        let Some(two_n) = two_n else {
            broken.push(format!("{name}: the strain is over what one reversal takes"));
            continue;
        };
        let life = two_n / 2.;
        damage += per / life;
        o.lines.push(format!("{name}: stress {} to {} MPa, mean {} MPa, strain amplitude {}, life {} cycles.", number(smin * 1e-6), number(smax * 1e-6), number(mean * 1e-6), number(ea), number(life)));
        list.push(json!({"cycle": name, "max_mpa": smax * 1e-6, "min_mpa": smin * 1e-6, "strain_amplitude": ea, "life_cycles": life, "times_per_start": per}));
    }
    o.put("cycles", json!(list));
    let need = starts * scatter;
    if !broken.is_empty() {
        for why in broken {
            o.checks.push(Check::with_margin("life in starts", -1., 1., "MS", why));
        }
    } else if o.checks.is_empty() && damage > 0. {
        let life = 1. / damage;
        o.lines.push(format!("Life: {} starts. Needed: {} starts x {} = {}.", number(life), number(starts), number(scatter), number(need)));
        o.put("life_starts", json!(life));
        o.checks.push(Check::with_margin("life in starts", life / need - 1., 1., "MS", format!("{} starts against {} needed with the scatter factor", number(life), number(need))));
    } else if damage * need > 1. {
        // A cycle that was not checked can only add damage, so a life that is too short already stays too short.
        let life = 1. / damage;
        o.checks.push(Check::with_margin("life in starts", life / need - 1., 1., "MS", format!("the cycles that could be checked leave at most {} starts, against {} needed with the scatter factor", number(life), number(need))));
    }
    o.notes.push("Neuber with Masing curves, formulas from memory. Creep, dwell and multiaxial stress are not in this.".into());
    Ok(o)
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    one_file(args, USAGE, run)
}
