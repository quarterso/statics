//! Row 182: composite allowables after hot-wet, open hole and impact damage, from your own coupon tests:
//! `statics composite-basis COUPONS.csv --environments "cold dry, room dry, hot wet" --states "unnotched, open hole, impact"
//! [--basis B] [--applied "compression=100 MPa"] [--factor 1.5] [--json]`.
//!
//! ```text
//! property,state,environment,batch,strength (MPa)
//! compression,open hole,hot wet,B1,231.4
//! ...
//! end of the coupons
//! ```
//! Each property is worked by itself. Every state in every environment that the command names needs its own group of coupons: the group
//! gets its basis value by the method and the tests of `statics basis`, and the lowest of them is the design allowable. Nothing is
//! multiplied together, so no effect is taken to act alone. A group that is missing, too small or not normal leaves the allowable
//! Not checked: the one that was not tested may be the lowest.

use quarter_units::{number, Kind};

use crate::basis::{work, Coupon, Options};
use crate::job::Job;
use crate::margins::Say;
use crate::tab;
use crate::verdict::{bad, parse_args, quantity, read_file, Args, Check};

const USAGE: &str = "usage: statics composite-basis COUPONS.csv --environments \"cold dry, hot wet\" --states \"open hole, impact\" [--basis A|B] [--min-coupons N] [--min-batches N] [--applied \"compression=100 MPa, tension=200 MPa\" --factor 1.5] [--json]\n";
const END: &str = "end of the coupons";
const COLUMNS: [(&str, &[&str]); 5] = [("property", &["property"]), ("state", &["state", "damage"]), ("environment", &["environment", "condition"]), ("batch", &["batch", "lot"]), ("strength", &["strength", "value", "result"])];
const STRESS: [Kind; 1] = [Kind::PRESSURE];

fn small(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// A list with commas between its names.
fn names(a: &Args, key: &str) -> Result<Vec<String>, String> {
    let s = a.get(key).ok_or_else(|| format!("{key} is missing. Name every one that the part has to stand.\n{USAGE}"))?;
    let v: Vec<String> = s.split(',').map(small).collect();
    if v.iter().any(|x| x.is_empty()) || (1..v.len()).any(|i| v[..i].contains(&v[i])) {
        return Err(format!("{key} \"{s}\" has a blank name or one twice."));
    }
    Ok(v)
}

fn count(a: &Args, key: &str, none: usize, least: usize) -> Result<usize, String> {
    a.get(key).map_or(Ok(none), |s| s.trim().parse::<usize>().ok().filter(|n| *n >= least).ok_or_else(|| format!("{key} \"{s}\" has to be a whole number from {least}.")))
}

struct Row {
    property: String,
    state: String,
    environment: String,
    coupon: Coupon,
}

fn read(text: &str) -> Result<Vec<Row>, String> {
    let t = tab::read_with(text, END, "coupon list", &COLUMNS, |c| if c == "strength" { &STRESS } else { &[] })?;
    if let Some(k) = (0..COLUMNS.len()).find(|k| t.at[*k].is_none()) {
        return Err(format!("the column \"{}\" is missing.", COLUMNS[k].0));
    }
    let unit = t.units[4].clone().ok_or("the heading of the strengths has no unit. Write it as in \"strength (MPa)\".")?;
    let one = quarter_units::units(&unit).map_or(1., |u| u.0);
    let mut out = vec![];
    for r in &t.rows {
        let word = |k: usize| {
            let s = small(t.cell(r, k));
            if s.is_empty() { Err(format!("line {}: the {} is blank.", r.line, COLUMNS[k].0)) } else { Ok(s) }
        };
        let v = crate::field::bare("strength", r.line, t.cell(r, 4))?;
        if v <= 0. {
            return Err(format!("line {}: the strength has to be more than 0. Write a compression strength without its sign.", r.line));
        }
        out.push(Row { property: word(0)?, state: word(1)?, environment: word(2)?, coupon: Coupon { line: r.line, batch: word(3)?, value: v * one / 1e6 } });
    }
    if out.is_empty() {
        return Err("the list has a heading and no coupon.".into());
    }
    Ok(out)
}

fn run(text: &str, a: &Args) -> Result<Job, String> {
    let rows = read(text)?;
    let (environments, states) = (names(a, "--environments")?, names(a, "--states")?);
    let grade_a = match a.get("--basis").unwrap_or("B") {
        "A" => true,
        "B" => false,
        o => return Err(format!("--basis \"{o}\" is A or B.")),
    };
    let grade = if grade_a { "A" } else { "B" };
    let opt = Options { unit: None, min_coupons: count(a, "--min-coupons", 18, 3)?, min_batches: count(a, "--min-batches", 3, 1)?, require_b: None, require_a: None };
    let mut properties: Vec<String> = vec![];
    for r in &rows {
        if !properties.contains(&r.property) {
            properties.push(r.property.clone());
        }
    }
    let mut applied: Vec<(String, f64)> = vec![];
    if let Some(s) = a.get("--applied") {
        for p in s.split(',') {
            let Some((n, v)) = p.split_once('=') else { return Err(format!("--applied \"{}\" has to be a property, =, and a stress with its unit.", p.trim())) };
            let n = small(n);
            if !properties.contains(&n) || applied.iter().any(|x| x.0 == n) {
                return Err(format!("--applied: the property \"{n}\" is not in the coupons, or is there twice."));
            }
            let v = quantity("--applied", v, Kind::PRESSURE)? / 1e6;
            if v <= 0. {
                return Err("--applied: a stress has to be more than 0. Write a compression without its sign.".into());
            }
            applied.push((n, v));
        }
    }
    let factor = a.number("--factor")?;
    if factor.is_some_and(|f| f < 1.) {
        return Err("--factor is 1 or more.".into());
    }
    if factor.is_none() && !applied.is_empty() {
        return Err("--applied needs --factor. Give 1 if the stress is an ultimate one.".into());
    }
    let mut j = Job::new(format!("Composite allowables, {grade}-basis"));
    for p in &properties {
        let mut least: Option<(f64, String)> = None;
        let mut open = false;
        for s in &states {
            for e in &environments {
                let name = format!("{p}, {s}, {e}");
                let c: Vec<Coupon> = rows.iter().filter(|r| r.property == *p && r.state == *s && r.environment == *e).map(|r| r.coupon.clone()).collect();
                if c.is_empty() {
                    open = true;
                    j.checks.push(Check::not_checked(name, "no coupon was tested."));
                    continue;
                }
                let w = work(&c, &opt)?;
                j.value(format!("{name}, mean"), w.mean, "MPa");
                let found = if grade_a { w.a } else { w.b };
                match found {
                    Some(v) if v > 0. => {
                        j.value(format!("{name}, {grade}-basis"), v, "MPa");
                        if least.as_ref().is_none_or(|l| v < l.0) {
                            least = Some((v, name));
                        }
                    }
                    Some(_) => {
                        open = true;
                        j.checks.push(Check::not_checked(name, "the scatter is so large that the basis value is not above 0."));
                    }
                    None => {
                        open = true;
                        j.checks.push(Check::not_checked(name, w.why.join(" ")));
                    }
                }
            }
        }
        let name = format!("{p} allowable");
        let Some((v, at)) = least else {
            j.checks.push(Check::not_checked(name, "no group has a basis value."));
            continue;
        };
        j.value(if open { format!("{p}, lowest of the groups that were worked out") } else { name.clone() }, v, "MPa");
        j.lines.push(format!("{p}: the lowest is {at}, {} MPa", number(v)));
        match (applied.iter().find(|x| x.0 == *p), factor) {
            (Some((_, s)), Some(f)) => {
                let c = Check::with_margin(name.clone(), v / (f * s) - 1., 1., "MS", format!("{} MPa x factor {}, allowable {} MPa ({at})", number(*s), number(f), number(v)));
                // One group that is too weak is enough to fail. To pass, all of them have to be there.
                j.checks.push(if open && c.say != Say::Fail { Check::not_checked(name, format!("{}. A group above has no basis value and may be lower.", c.detail)) } else { c });
            }
            _ => j.checks.push(Check::not_checked(name, format!("{} MPa. No applied stress was typed.", number(v)))),
        }
    }
    let left: Vec<String> = rows.iter().filter(|r| !states.contains(&r.state) || !environments.contains(&r.environment)).map(|r| format!("{}, {}", r.state, r.environment)).fold(vec![], |mut v, s| {
        if !v.contains(&s) {
            v.push(s);
        }
        v
    });
    if !left.is_empty() {
        j.notes.push(format!("Coupons not used, because the command does not name them: {}.", left.join("; ")));
    }
    j.notes.push("Each group is a normal basis value by the tests of statics basis. The states and environments are the ones you named: whether the list, the moisture, the hole size and the impact energy stand for the part is for you to judge.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let a = match parse_args(argv, USAGE, &["--environments", "--states", "--basis", "--min-coupons", "--min-batches", "--applied", "--factor"]) {
        Ok(a) => a,
        Err(e) => return bad(e),
    };
    match read_file(&a.file).and_then(|t| run(&t, &a).map_err(|e| format!("{}: {e}", a.file))) {
        Ok(j) => j.out(a.json),
        Err(e) => bad(e),
    }
}
