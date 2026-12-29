//! Row 88: a mill certificate held against the order: `statics mill-certificate FILE.mill [--json]`.
//!
//! ```text
//! statics mill certificate 1
//! ordered grade = S355J2
//! certificate grade = S355J2
//! ordered document = 3.1                    the kind of document (EN 10204 names 2.1, 2.2, 3.1, 3.2)
//! certificate document = 3.1
//! heat on the certificate = 48213
//! heat on the piece = 48213
//! order = C: at most 0.20 %
//! order = yield strength: at least 355 MPa
//! order = elongation: 22 % to 35 %
//! certificate = C: 0.17 %
//! most carbon equivalent = 0.45             optional: C + Mn/6 + (Cr + Mo + V)/5 + (Ni + Cu)/15, the formula of the IIW
//! end of the certificate
//! ```
//! The limits are those of your order or its standard, and the values are typed from the paper. Whether the paper is genuine is not judged.

use quarter_units::{number, read, units};

use crate::field::{self, bare, Book};
use crate::job::{self, Job};
use crate::shop::{fail, pass, says_nothing};
use crate::verdict::Check;

/// The file of the help and of the guide.
pub const EXAMPLE: &str = "statics mill certificate 1
ordered grade = S355J2
certificate grade = S355J2
ordered document = 3.1
certificate document = 3.1
heat on the certificate = 48213
heat on the piece = 48213
order = C: at most 0.20 %
order = yield strength: at least 355 MPa
order = elongation: 22 % to 35 %
certificate = C: 0.17 %
certificate = yield strength: 379 MPa
certificate = elongation: 26 %
end of the certificate
";

fn help() -> String {
    format!("usage: statics mill-certificate FILE [--json]

Holds the values of a mill certificate against the order. You type both from the paper. An example of FILE:

{EXAMPLE}
A line \"order\" is a limit: at most, at least, or two values with \"to\" between them. A line \"certificate\" is the value that was measured, with
the same name. most carbon equivalent = 0.45 may be added. What is ordered and not on the certificate stays Not checked.
")
}

pub const HEADER: &str = "statics mill certificate 1";
pub const END: &str = "end of the certificate";
const KNOWN: &str = "title, ordered grade, certificate grade, ordered document, certificate document, heat on the certificate, heat on the piece, order, certificate, most carbon equivalent";
const ELEMENTS: [(&str, f64); 7] = [("C", 1.), ("Mn", 6.), ("Cr", 5.), ("Mo", 5.), ("V", 5.), ("Ni", 15.), ("Cu", 15.)];

/// A value and its unit as written: "355 MPa", "0.20 %", "27 J".
fn quantity(what: &str, line: usize, s: &str) -> Result<(f64, String), String> {
    let s = s.trim();
    let at = s.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(s.len());
    let unit = s[at..].trim();
    if unit.starts_with(',') {
        return Err(format!("line {line}: {what} \"{s}\" has a comma. Write it with a point."));
    }
    if unit.is_empty() {
        return Err(format!("line {line}: {what} \"{s}\" has no unit. Write the unit: nothing is taken for a missing one."));
    }
    let v = bare(what, line, &s[..at])?;
    if v < 0. && unit == "%" {
        return Err(format!("line {line}: {what} \"{s}\" is under 0 %."));
    }
    Ok((v, unit.to_string()))
}

/// The value in the unit of the limit. The two may be written in units of one kind, such as ksi and MPa.
fn into(value: &(f64, String), unit: &str) -> Option<f64> {
    if value.1 == unit {
        return Some(value.0);
    }
    let (f, k) = units(unit)?;
    read(&format!("{} {}", value.0, value.1), k, "").ok().map(|v| v / f)
}

/// "C: at most 0.20 %": the name and what stands behind the colon.
fn part(g: &field::Got) -> Result<(String, String), String> {
    let (n, v) = g.1.split_once(':').ok_or_else(|| format!("line {}: write the property, a colon, and its value.", g.0))?;
    let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
    if n.is_empty() { Err(format!("line {}: the property has no name.", g.0)) } else { Ok((n, v.trim().to_string())) }
}

type Limit = Option<(f64, String)>;

/// The limits of an ordered property: the least and the most.
fn ordered(g: &field::Got, n: &str, v: &str) -> Result<(Limit, Limit), String> {
    let (lo, hi) = if let Some(s) = v.strip_prefix("at most ") {
        (None, Some(quantity(n, g.0, s)?))
    } else if let Some(s) = v.strip_prefix("at least ") {
        (Some(quantity(n, g.0, s)?), None)
    } else if let Some((a, z)) = v.split_once(" to ") {
        (Some(quantity(n, g.0, a)?), Some(quantity(n, g.0, z)?))
    } else {
        return Err(format!("line {}: the order of {n} is \"at most\", \"at least\", or two values with \"to\" between them.", g.0));
    };
    if let (Some(a), Some(z)) = (&lo, &hi) {
        if a.1 != z.1 || a.0 > z.0 {
            return Err(format!("line {}: {n} goes from the smaller to the larger value, both in one unit.", g.0));
        }
    }
    Ok((lo, hi))
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "mill certificate")?);
    // All that is missing or wrong comes in one answer.
    let mut errs = b.strays(KNOWN);
    let title = b.once("title").unwrap_or_else(|e| { errs.push(e); None }).map(|g| g.1).unwrap_or_default();
    let mut j = Job::new(format!("Mill certificate {title}").trim_end().to_string());
    let mut gone: Vec<&str> = vec![];
    for (name, a, c) in [("grade", "ordered grade", "certificate grade"), ("kind of document", "ordered document", "certificate document"), ("heat number", "heat on the certificate", "heat on the piece")] {
        let clean = |s: &str| s.split_whitespace().collect::<String>().to_uppercase();
        let mut line = |key: &'static str| {
            let g = b.once(key).unwrap_or_else(|e| { errs.push(e); None });
            if g.is_none() {
                gone.push(key);
            }
            g
        };
        let (x, y) = (line(a), line(c));
        j.checks.push(match (x, y) {
            (Some(x), Some(y)) if clean(&x.1).is_empty() || clean(&y.1).is_empty() => Check::not_checked(name, format!("{a} or {c} is blank.")),
            (Some(x), Some(y)) if says_nothing(&x.1) || says_nothing(&y.1) => Check::not_checked(name, format!("{a} is \"{}\" and {c} is \"{}\": that names nothing.", x.1, y.1)),
            (Some(x), Some(y)) if clean(&x.1) == clean(&y.1) => pass(name, x.1),
            (Some(x), Some(y)) => fail(name, format!("{a} is {}, {c} is {}", x.1, y.1)),
            _ => Check::not_checked(name, format!("enter {a} and {c}.")),
        });
    }
    let mut has: Vec<(String, (f64, String))> = vec![];
    for g in b.many("certificate") {
        let (n, v) = match part(&g) {
            Ok(p) => p,
            Err(e) => {
                errs.push(e);
                continue;
            }
        };
        if has.iter().any(|h| h.0.eq_ignore_ascii_case(&n)) {
            errs.push(format!("line {}: {n} is on the certificate twice. Enter each test as a property of its own name.", g.0));
            continue;
        }
        match quantity(&n, g.0, &v) {
            Ok(q) => has.push((n, q)),
            Err(e) => errs.push(e),
        }
    }
    let mut asked: Vec<String> = vec![];
    let orders = b.many("order");
    for g in &orders {
        let (n, v) = match part(g) {
            Ok(p) => p,
            Err(e) => {
                errs.push(e);
                continue;
            }
        };
        if asked.iter().any(|a| a.eq_ignore_ascii_case(&n)) {
            errs.push(format!("line {}: {n} is ordered twice.", g.0));
            continue;
        }
        asked.push(n.clone());
        let (lo, hi) = match ordered(g, &n, &v) {
            Ok(l) => l,
            Err(e) => {
                errs.push(e);
                continue;
            }
        };
        let Some(value) = has.iter().find(|h| h.0.eq_ignore_ascii_case(&n)).map(|h| &h.1) else {
            j.checks.push(Check::not_checked(n, "it is ordered and not on the certificate."));
            continue;
        };
        for (limit, most) in [(lo, false), (hi, true)] {
            let Some((l, u)) = limit else { continue };
            let label = format!("{n}, {} {} {u}", if most { "at most" } else { "at least" }, number(l));
            match into(value, &u) {
                None => j.checks.push(Check::not_checked(label, format!("the certificate says {} {}, which cannot be compared.", number(value.0), value.1))),
                Some(x) if most => j.at_most(&label, x, Some(l), &u),
                Some(x) => j.at_least(&label, x, Some(l), &u),
            }
        }
    }
    if orders.is_empty() {
        errs.push("there is no line order, so there is nothing to hold the certificate against. Write each limit of the order, as in order = C: at most 0.20 %.".into());
    }
    let most = b.once("most carbon equivalent").and_then(|g| g.map(|g| bare("most carbon equivalent", g.0, &g.1)).transpose()).unwrap_or_else(|e| { errs.push(e); None });
    if !errs.is_empty() {
        // A file that is refused says what else it lacks, so that the next try has all of it.
        if !b.has("certificate") {
            errs.push("there is no line certificate. Write each value from the paper, as in certificate = C: 0.17 %.".into());
        }
        errs.extend(gone.iter().filter(|k| !b.has(k)).map(|k| format!("the line \"{k}\" is missing.")));
        return Err(job::all_of(errs, "mill-certificate"));
    }
    if let Some(most) = most {
        let name = "carbon equivalent";
        let (mut sum, mut missing) = (0., vec![]);
        for (e, by) in ELEMENTS.iter() {
            match has.iter().find(|h| h.0.eq_ignore_ascii_case(e)) {
                Some(h) if h.1.1 == "%" => sum += h.1.0 / by,
                _ => missing.push(*e),
            }
        }
        if missing.is_empty() {
            j.value(name, sum, "%");
            j.at_most(name, sum, Some(most), "%");
        } else if sum > most {
            j.checks.push(fail(name, format!("{} % over {} % even without {}", number(sum), number(most), missing.join(", "))));
        } else {
            j.checks.push(Check::not_checked(name, format!("the certificate gives no percent of {}.", missing.join(", "))));
        }
    }
    for h in has.iter().filter(|h| !asked.iter().any(|a| a.eq_ignore_ascii_case(&h.0))) {
        j.lines.push(format!("[not ordered] {}: {} {}", h.0, number(h.1.0), h.1.1));
    }
    j.notes.push("The values are those typed from the paper. Whether the paper is genuine, whose stamp it carries, and the marking on every piece are for a person to see. Limits that the order takes from a standard have to be typed: none is built in.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    if job::asks_help(argv) {
        return (help(), String::new(), 0);
    }
    job::one_file("mill-certificate", argv, run)
}
