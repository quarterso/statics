//! Row 181: layup rules for a laminate and for each zone after its ply drops: `statics layup FILE.layup [--json]`.
//!
//! ```text
//! statics layup 1
//! laminate = 45/-45/0/90/0/0/90/0/-45/45     angles in degrees from the bottom ply up
//! ply thickness = 0.2 mm
//! drop = 3 8; 10 mm                          ply numbers of the first laminate, from the bottom, that end here; length of the step
//! symmetric = yes                            each rule is a limit of yours, or: not asked
//! balanced = yes
//! family min = 10 %                          the least share of plies at 0, 45, -45 and 90, each
//! same angle max = 3                         plies of one angle on top of each other
//! outer angles = 45 -45                      what the first and the last ply may be
//! cover plies min = 1                        outer plies on each side that run through all zones
//! dropped at once max = 2
//! taper ratio min = 20                       length of the step over the dropped thickness
//! source = company design manual, invented
//! end of the layup
//! ```
//! A rule that is not typed is Not checked. Every rule on the angles is held in every zone, the thinnest too.

use quarter_units::{number, Kind};

use crate::field::{self, bare, Book, Got};
use crate::hold::{ratio_in, ratio_pos, whole, yes};
use crate::job::{self, need_pos, segs, Job};
use crate::shop::{fail, pass};
use crate::verdict::Check;

pub const HEADER: &str = "statics layup 1";
pub const END: &str = "end of the layup";
const KNOWN: &str = "title, laminate, ply thickness, drop, symmetric, balanced, family min, same angle max, outer angles, cover plies min, dropped at once max, taper ratio min, source";

/// The same fibre direction from over -90 to 90 degrees.
fn turned(a: f64) -> f64 {
    let r = a.rem_euclid(180.);
    if r > 90. { r - 180. } else { r }
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

enum Rule {
    Untyped,
    NotAsked,
    Typed(Got),
}

fn rule(b: &mut Book, key: &str) -> Result<Rule, String> {
    Ok(match b.once(key)? {
        None => Rule::Untyped,
        Some(g) if g.1.eq_ignore_ascii_case("not asked") => Rule::NotAsked,
        Some(g) => Rule::Typed(g),
    })
}

/// The typed rule read, or None with the check that says it was not typed.
fn typed<T>(j: &mut Job, key: &str, r: Rule, read: impl Fn(&Got) -> Result<T, String>) -> Result<Option<T>, String> {
    match r {
        Rule::Typed(g) => read(&g).map(Some),
        Rule::NotAsked => {
            j.notes.push(format!("{key}: not asked."));
            Ok(None)
        }
        Rule::Untyped => {
            j.checks.push(Check::not_checked(key, format!("the rule was not typed. Enter {key}, or {key} = not asked.")));
            Ok(None)
        }
    }
}

fn judge(name: String, ok: bool, good: String, wrong: String) -> Check {
    if ok { pass(name, good) } else { fail(name, wrong) }
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "layup")?);
    let title = b.once("title")?.map(|g| g.1).unwrap_or_default();
    let g = b.need("laminate", "The angles in degrees from the bottom ply up, with / between them.")?;
    let base = g.1.split('/').map(|s| bare("angle", g.0, s).map(turned)).collect::<Result<Vec<f64>, _>>()?;
    if base.len() < 2 || base.len() > 400 {
        return Err(format!("line {}: a laminate has from 2 to 400 plies here.", g.0));
    }
    let t = need_pos(&mut b, "ply thickness", Kind::LENGTH)? * 1e3;
    // The plies that are left in each zone, by their number in the first laminate.
    let mut zones: Vec<Vec<usize>> = vec![(0..base.len()).collect()];
    let mut steps: Vec<(usize, f64)> = vec![];
    for g in b.many("drop") {
        let s = segs(&g.1);
        let [plies, length] = s[..] else { return Err(format!("line {}: a drop is the ply numbers; the length of the step, as in 3 8; 10 mm.", g.0)) };
        let mut left = zones[zones.len() - 1].clone();
        let mut n = 0;
        for w in plies.split_whitespace() {
            let k = whole("ply number", &(g.0, w.to_string()), 1, base.len())?;
            let Some(at) = left.iter().position(|x| *x == k - 1) else { return Err(format!("line {}: ply {k} has ended already.", g.0)) };
            left.remove(at);
            n += 1;
        }
        if n == 0 || left.is_empty() {
            return Err(format!("line {}: a drop ends one ply or more and leaves one or more.", g.0));
        }
        steps.push((n, field::pos("length of the step", &(g.0, length.to_string()), Kind::LENGTH)? * 1e3));
        zones.push(left);
    }
    let mut j = Job::new(format!("Layup rules {title}"));
    let r = rule(&mut b, "symmetric")?;
    let symmetric = typed(&mut j, "symmetric", r, |g| yes("symmetric", g))?;
    let r = rule(&mut b, "balanced")?;
    let balanced = typed(&mut j, "balanced", r, |g| yes("balanced", g))?;
    let r = rule(&mut b, "family min")?;
    let family = typed(&mut j, "family min", r, |g| ratio_in("family min", g, 0.001, 0.25))?;
    let r = rule(&mut b, "same angle max")?;
    let stack = typed(&mut j, "same angle max", r, |g| whole("same angle max", g, 1, 400))?;
    let r = rule(&mut b, "outer angles")?;
    let outer = typed(&mut j, "outer angles", r, |g| {
        let v = g.1.split_whitespace().map(|s| bare("outer angle", g.0, s).map(turned)).collect::<Result<Vec<f64>, _>>()?;
        if v.is_empty() { Err(format!("line {}: no outer angle is given.", g.0)) } else { Ok(v) }
    })?;
    let (r1, r2, r3) = (rule(&mut b, "cover plies min")?, rule(&mut b, "dropped at once max")?, rule(&mut b, "taper ratio min")?);
    let source = b.need("source", "Name where the rules are from.")?;
    if crate::shop::says_nothing(&source.1) {
        return Err(format!("line {}: the source is empty or names nothing.", source.0));
    }
    b.finish(KNOWN)?;
    // The rules of a drop are not asked of a laminate that has none.
    let (cover, once, taper) = if steps.is_empty() {
        j.notes.push("No drop was typed, so the rules of ply drops were not used.".into());
        (None, None, None)
    } else {
        (typed(&mut j, "cover plies min", r1, |g| whole("cover plies min", g, 1, 200))?, typed(&mut j, "dropped at once max", r2, |g| whole("dropped at once max", g, 1, 400))?, typed(&mut j, "taper ratio min", r3, |g| ratio_pos("taper ratio min", g))?)
    };
    for (k, z) in zones.iter().enumerate() {
        let a: Vec<f64> = z.iter().map(|i| base[*i]).collect();
        let n = a.len();
        let zone = format!("zone {}", k + 1);
        j.value(format!("{zone} thickness"), n as f64 * t, "mm");
        j.lines.push(format!("{zone}: {}", a.iter().map(|x| number(*x)).collect::<Vec<_>>().join("/")));
        if symmetric == Some(true) {
            let off = (0..n / 2).find(|i| !same(a[*i], a[n - 1 - i]));
            j.checks.push(judge(format!("{zone} symmetric"), off.is_none(), "the plies mirror about the middle".into(), off.map_or(String::new(), |i| format!("ply {} is {}° and its mirror, ply {}, is {}°", z[i] + 1, number(a[i]), z[n - 1 - i] + 1, number(a[n - 1 - i])))));
        }
        let count = |x: f64| a.iter().filter(|v| same(**v, x)).count();
        if balanced == Some(true) {
            let off = a.iter().find(|x| !same(**x, 0.) && !same(**x, 90.) && count(**x) != count(-**x));
            j.checks.push(judge(format!("{zone} balanced"), off.is_none(), "each angle has as many plies at its opposite".into(), off.map_or(String::new(), |x| format!("{} plies at {}° and {} at {}°", count(*x), number(*x), count(-*x), number(-*x)))));
        }
        if let Some(f) = family {
            let name = format!("{zone} least family");
            if let Some(x) = a.iter().find(|x| ![0., 45., -45., 90.].iter().any(|f| same(**x, *f))) {
                j.checks.push(Check::not_checked(name, format!("a ply at {}° is in none of the families 0, 45, -45 and 90.", number(*x))));
            } else {
                let (x, c) = [0., 45., -45., 90.].map(|x| (x, count(x))).into_iter().min_by_key(|v| v.1).unwrap_or((0., 0));
                j.checks.push(Check::at_least(name, c as f64 / n as f64 * 100., f * 100., "%", format!("{c} of {n} plies at {}°, at least {} %", number(x), number(f * 100.))));
            }
        }
        if let Some(most) = stack {
            let (mut run, mut longest) = (1, 1);
            for w in a.windows(2) {
                run = if same(w[0], w[1]) { run + 1 } else { 1 };
                longest = longest.max(run);
            }
            j.checks.push(Check::at_most(format!("{zone} plies of one angle together"), longest as f64, most as f64, "plies", format!("{longest}, at most {most}")));
        }
        if let Some(o) = &outer {
            let off = [a[0], a[n - 1]].into_iter().find(|x| !o.iter().any(|y| same(*x, *y)));
            j.checks.push(judge(format!("{zone} outer plies"), off.is_none(), "both are of an allowed angle".into(), off.map_or(String::new(), |x| format!("an outer ply is at {}°", number(x)))));
        }
    }
    if let Some(c) = cover {
        let last = &zones[zones.len() - 1];
        // Plies from each face that never end.
        let below = (0..base.len()).take_while(|i| last.contains(i)).count();
        let above = (0..base.len()).rev().take_while(|i| last.contains(i)).count();
        j.checks.push(Check::at_least("cover plies", below.min(above) as f64, c as f64, "plies", format!("{below} at the bottom and {above} at the top run through, at least {c} on each side")));
    }
    for (k, (n, length)) in steps.iter().enumerate() {
        let name = format!("drop {}", k + 1);
        if let Some(most) = once {
            j.checks.push(Check::at_most(format!("{name} plies at once"), *n as f64, most as f64, "plies", format!("{n}, at most {most}")));
        }
        if let Some(min) = taper {
            let ratio = length / (*n as f64 * t);
            j.checks.push(Check::at_least(format!("{name} taper ratio"), ratio, min, "", format!("{} mm over {} mm, 1 in {}, at least 1 in {}", number(*length), number(*n as f64 * t), number(ratio), number(min))));
        }
    }
    j.notes.push(format!("Rules typed from: {}. They are not compared with that source here. All plies have one thickness. Strength is worked by statics laminate.", source.1));
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("layup", argv, run)
}
