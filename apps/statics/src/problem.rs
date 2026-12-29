//! Row 136: the record of a failure: what was found, how it was contained, its cause with evidence, the fix, the proof that the fix works,
//! and what keeps it from coming back (an NCR or 8D report). `statics problem FILE.problem [--json]`.
//!
//! An action is TEXT | OWNER | DUE | DONE, with DONE a date or the word open. An action that is open after its date fails; an open one
//! that is not due yet is Not checked. A cause without evidence is a guess and does not pass. The proof has to be later than the last fix.

use crate::field::{self, Book, Got};
use crate::job::{self, Job};
use crate::shared::date;
use crate::shop::{fail, pass};
use crate::verdict::Check;

pub const HEADER: &str = "statics problem 1";
pub const END: &str = "end of the problem";
const KNOWN: &str = "number, part, problem, found, as of, extent, containment, cause, escape cause, fix, proof, prevention, closed by";

/// The pieces of a line between the | signs: so many, and none empty.
fn pieces(g: &Got, shape: &[&str]) -> Result<Vec<String>, String> {
    let v: Vec<String> = g.1.split('|').map(|s| s.trim().to_string()).collect();
    if v.len() != shape.len() || v.iter().any(String::is_empty) {
        return Err(format!("line {}: this line is {}.", g.0, shape.join(" | ")));
    }
    Ok(v)
}

fn day(g: &Got, what: &str, s: &str) -> Result<i64, String> {
    date(what, s).map_err(|e| format!("line {}: {e}", g.0))
}

pub fn run(text: &str) -> Result<Job, String> {
    let mut b = Book::new(field::items(text, HEADER, END, "problem")?);
    let mut said = |key: &str, hint: &str| -> Result<Got, String> {
        let g = b.need(key, hint)?;
        if g.1.is_empty() { Err(format!("line {}: the {key} is empty.", g.0)) } else { Ok(g) }
    };
    let number = said("number", "The number of the report.")?.1;
    let part = said("part", "The part number and its revision.")?.1;
    let what = said("problem", "What is wrong, against which requirement.")?.1;
    let extent = said("extent", "How many parts have it, and where they are.")?.1;
    let g = said("found", "The date, as in 2026-12-01.")?;
    let found = day(&g, "date found", &g.1)?;
    let g = said("as of", "The date of this reading, as in 2026-12-24.")?;
    let today = day(&g, "date of this reading", &g.1)?;
    if today < found {
        return Err(format!("line {}: the reading is before the problem was found.", g.0));
    }
    let past = |g: &Got, what: &str, s: &str| -> Result<i64, String> {
        let d = day(g, what, s)?;
        if (found..=today).contains(&d) { Ok(d) } else { Err(format!("line {}: the {what} {s} is not between the day it was found and this reading.", g.0)) }
    };
    let mut j = Job::new(format!("Problem {number}: {part}"));
    j.lines.push(format!("Problem: {what}"));
    j.lines.push(format!("Extent: {extent}"));
    // The day of the last fix, when every fix is done.
    let mut fixed: Option<i64> = None;
    // The last day on which anything was done.
    let mut latest: Option<i64> = None;
    for (key, none) in [("containment", "nothing says how the bad parts are kept from use"), ("fix", "there is no fix"), ("prevention", "nothing keeps it from coming back")] {
        let all = b.many(key);
        if all.is_empty() {
            j.checks.push(Check::not_checked(key, format!("{none}. Write {key} = ACTION | OWNER | DUE | DONE or open.")));
        }
        let (mut last, mut open): (Option<i64>, bool) = (None, all.is_empty());
        for (n, g) in all.iter().enumerate() {
            let v = pieces(g, &["ACTION", "OWNER", "DUE", "DONE or open"])?;
            let name = if all.len() > 1 { format!("{key} {}", n + 1) } else { key.to_string() };
            let due = day(g, "due date", &v[2])?;
            j.checks.push(if v[3].eq_ignore_ascii_case("open") {
                open = true;
                if today > due { fail(name, format!("{} ({}): due {} and still open", v[0], v[1], v[2])) } else { Check::not_checked(name, format!("{} ({}): open, due {}", v[0], v[1], v[2])) }
            } else {
                last = last.max(Some(past(g, "date done", &v[3])?));
                pass(name, format!("{} ({}): done {}", v[0], v[1], v[3]))
            });
        }
        latest = latest.max(last);
        if key == "fix" && !open {
            fixed = last;
        }
    }
    for (key, none) in [("cause", "why it happened is not known"), ("escape cause", "why nobody saw it before is not known")] {
        let all = b.many(key);
        if all.is_empty() {
            j.checks.push(Check::not_checked(key, format!("{none}. Write {key} = CAUSE | EVIDENCE.")));
        }
        for (n, g) in all.iter().enumerate() {
            let v = pieces(g, &["CAUSE", "EVIDENCE or none"])?;
            let name = if all.len() > 1 { format!("{key} {}", n + 1) } else { key.to_string() };
            j.checks.push(if v[1].eq_ignore_ascii_case("none") { Check::not_checked(name, format!("{}: there is no evidence, so it is a guess", v[0])) } else { pass(name, format!("{}, shown by: {}", v[0], v[1])) });
        }
    }
    let proofs = b.many("proof");
    if proofs.is_empty() {
        j.checks.push(Check::not_checked("proof", "nothing shows that the fix works. Write proof = TEST | pass or fail | DATE."));
    }
    for (n, g) in proofs.iter().enumerate() {
        let v = pieces(g, &["TEST", "pass or fail", "DATE"])?;
        let name = if proofs.len() > 1 { format!("proof {}", n + 1) } else { "proof".to_string() };
        let on = past(g, "date of the proof", &v[2])?;
        latest = latest.max(Some(on));
        j.checks.push(match (v[1].to_lowercase().as_str(), fixed) {
            ("fail", _) => fail(name, format!("{} failed on {}", v[0], v[2])),
            ("pass", None) => Check::not_checked(name, format!("{} passed on {}, and the fix is not all done", v[0], v[2])),
            ("pass", Some(f)) if on < f => Check::not_checked(name, format!("{} passed on {}, before the last fix was done", v[0], v[2])),
            ("pass", Some(_)) => pass(name, format!("{} passed on {}", v[0], v[2])),
            (o, _) => return Err(format!("line {}: a proof is pass or fail, not \"{o}\".", g.0)),
        });
    }
    let done = j.code() == 0;
    match b.once("closed by")? {
        None => j.checks.push(Check::not_checked("closed", if done { "everything is done and nobody has closed it. Write closed by = NAME | DATE." } else { "the points above are open." })),
        Some(g) => {
            let v = pieces(&g, &["NAME", "DATE"])?;
            let on = past(&g, "date closed", &v[1])?;
            let early = !done || latest.is_some_and(|p| on < p);
            j.checks.push(if early { fail("closed", format!("closed by {} on {}, before everything was done", v[0], v[1])) } else { pass("closed", format!("by {} on {}", v[0], v[1])) });
        }
    }
    b.finish(KNOWN)?;
    j.notes.push("The record is read as typed: whether the cause is the true one, and who the names are, is for people to judge.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    job::one_file("problem", argv, run)
}
