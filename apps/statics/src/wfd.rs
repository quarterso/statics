//! Row 195: widespread fatigue damage and the limit of validity of the maintenance programme: `statics wfd FILE.wfd [--json]`.
//!
//! ```text
//! statics wfd 1
//! unit = flights
//! limit of validity = 60000
//! inspection divisor = 3          yours, with their source: the average life over it is where inspections start
//! modification divisor = 2        the average life over it is where the structure has to be modified
//! source = invented programme
//! areas complete = yes            you say that every susceptible area is in the list
//! area = lap joint: average 150000, inspect from 45000, repeat 5000, crack growth 20000, growth divisor 3, found by inspection yes
//! area = frame: average 100000, modified at 45000, modified average 200000, inspect from 30000, repeat 4000, crack growth 9000, growth divisor 2, found by inspection yes
//! end of the wfd
//! ```
//! `average` is the life at which half of the fleet would have widespread fatigue damage in that area. Up to average / inspection divisor
//! nothing is asked. From there to average / modification divisor the area is inspected, if inspection can find the damage; past that
//! it has to be modified. After a modification the count begins again with the average life of the modified area.
//! The repeat interval is at most the life from a crack that can be found to a critical one, over its divisor.

use quarter_units::number;

use crate::field::{self, bare, plain, Book, Got};
use crate::hold::need_yes;
use crate::job::{self, Job};
use crate::roundout::{named, need};
use crate::shop::{fail, pass};
use crate::verdict::Check;

pub const HEADER: &str = "statics wfd 1";
pub const END: &str = "end of the wfd";
const KNOWN: &str = "title, unit, limit of validity, inspection divisor, modification divisor, source, areas complete, area";
const KEYS: [&str; 9] = ["average", "inspect from", "repeat", "crack growth", "growth divisor", "found by inspection", "modified at", "modified average", "note"];

fn life(name: &str, g: &Got) -> Result<f64, String> {
    let v = bare(name, g.0, &g.1)?;
    if v <= 0. { Err(format!("line {}: the {name} has to be more than 0.", g.0)) } else { Ok(v) }
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "widespread fatigue damage")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let g = b.need("unit", "Write flights or hours.")?;
    if g.1 != "flights" && g.1 != "hours" {
        return Err(format!("line {}: the unit is flights or hours.", g.0));
    }
    let unit = g.1;
    let lov = life("limit of validity", &b.need("limit of validity", "The life up to which the programme is valid.")?)?;
    let mut divisor = |key: &str| -> Result<f64, String> {
        let g = b.need(key, "No divisor is taken for you.")?;
        let v = plain(key, &g)?;
        if v < 1. { Err(format!("line {}: the {key} is 1 or more.", g.0)) } else { Ok(v) }
    };
    let (di, dm) = (divisor("inspection divisor")?, divisor("modification divisor")?);
    if di < dm {
        return Err("the inspection divisor is smaller than the modification divisor: inspections would start after the modification.".into());
    }
    let source = b.need("source", "Name where the divisors and the average lives are from.")?;
    if crate::shop::says_nothing(&source.1) {
        return Err(format!("line {}: the source is empty or names nothing.", source.0));
    }
    let complete = need_yes(&mut b, "areas complete", "Say yes when every susceptible area is in the list, or no.")?;
    let areas = b.many("area");
    b.finish(KNOWN)?;
    if areas.is_empty() {
        return Err("there is no area: area = NAME: average 150000.".into());
    }
    let mut j = Job::new(format!("Widespread fatigue damage {title}"));
    let mut seen: Vec<String> = vec![];
    let mut bare_limit = f64::INFINITY;
    for g in &areas {
        let (name, v) = named(g, &KEYS)?;
        if seen.contains(&name) {
            return Err(format!("line {}: the area \"{name}\" is there twice.", g.0));
        }
        let num = |key: &str| v.get(key).map(|x| life(key, x)).transpose();
        let average = life("average", need(&v, "average", g)?)?;
        let findable = v.get("found by inspection").map(|x| crate::hold::yes("found by inspection", x)).transpose()?;
        let start = average / di;
        // Damage that no inspection finds has to be modified by the time inspections would start.
        let stop = if findable == Some(false) { start } else { average / dm };
        // A limit past the start of inspections rests on a yes that somebody typed.
        bare_limit = bare_limit.min(if findable == Some(true) { stop } else { start });
        j.value(format!("{name}, inspections start"), start, &unit);
        j.value(format!("{name}, modification at the latest"), stop, &unit);
        let modified = num("modified at")?;
        // What the area lives through before the end of the programme or its modification.
        let until = modified.map_or(lov, |m| m.min(lov));
        let label = format!("{name}, modification");
        j.checks.push(match modified {
            _ if lov <= stop => pass(label, format!("the limit of validity {} is not past {} {unit}", number(lov), number(stop))),
            None => fail(label, format!("the limit of validity {} is past {} {unit}, and no modification is planned", number(lov), number(stop))),
            Some(m) => Check::at_most(label, m, stop, &unit, format!("modified at {}, at the latest at {} {unit}", number(m), number(stop))),
        });
        let label = format!("{name}, inspection start");
        if until <= start {
            j.checks.push(pass(label, format!("none is needed up to {} {unit}", number(until))));
        } else if findable == Some(false) {
            j.checks.push(fail(label, format!("inspection does not find the damage, so the area has to be modified by {} {unit}", number(start))));
        } else {
            match findable {
                None => j.checks.push(Check::not_checked(format!("{name}, found by inspection"), "nothing says that an inspection finds this damage before it is critical. Enter found by inspection yes or no.")),
                Some(_) => j.checks.push(pass(format!("{name}, found by inspection"), "typed as yes")),
            }
            j.checks.push(match num("inspect from")? {
                Some(f) => Check::at_most(label, f, start, &unit, format!("from {}, at the latest from {} {unit}", number(f), number(start))),
                None => fail(label, format!("no inspection is planned, and it is needed from {} to {} {unit}", number(start), number(until))),
            });
            let label = format!("{name}, repeat interval");
            let grown = match (num("crack growth")?, v.get("growth divisor").map(|x| plain("growth divisor", x)).transpose()?) {
                (_, Some(d)) if d < 1. => return Err(format!("line {}: the growth divisor is 1 or more.", g.0)),
                (Some(c), Some(d)) => Some(c / d),
                _ => None,
            };
            j.checks.push(match (num("repeat")?, grown) {
                (Some(r), Some(m)) => Check::at_most(label, r, m, &unit, format!("every {}, at most {} {unit}", number(r), number(m))),
                (None, _) => Check::not_checked(label, "no repeat interval was typed."),
                (_, None) => Check::not_checked(label, "enter crack growth (from a crack that can be found to a critical one) and growth divisor."),
            });
        }
        if let Some(m) = modified.filter(|m| *m < lov) {
            let label = format!("{name}, after the modification");
            j.checks.push(match num("modified average")? {
                None => Check::not_checked(label, "no average life of the modified area was typed."),
                Some(a) if lov - m <= a / di => pass(label, format!("{} {unit} to go, and inspections would start after {}", number(lov - m), number(a / di))),
                Some(a) if lov - m <= a / dm => Check::not_checked(label, format!("{} {unit} to go: it needs inspections from {} {unit} after the modification, and they are not worked here.", number(lov - m), number(a / di))),
                Some(a) => fail(label, format!("{} {unit} to go, and the modified area has to be modified again after {}", number(lov - m), number(a / dm))),
            });
        } else if v.contains_key("modified average") && modified.is_none() {
            return Err(format!("line {}: a modified average needs modified at.", g.0));
        }
        if let Some(n) = v.get("note") {
            j.lines.push(format!("{name}: {}", n.1));
        }
        seen.push(name);
    }
    j.value("largest limit of validity with no modification", bare_limit, &unit);
    j.checks.push(if complete { pass("areas complete", "typed as yes; it is not compared with the structure here") } else { Check::not_checked("areas complete", "an area that is missing may set the limit.") });
    j.notes.push(format!("Average lives and divisors typed from: {}. They are not compared with that source here. The programme is approved by the authority, not by this answer.", source.1));
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("wfd", argv, run)
}
