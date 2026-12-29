//! Row 97: can it be assembled, and how well: `statics assembly-review PARTS.csv [--min-index "30 percent"] [--json]`.
//!
//! ```text
//! part,quantity,handling (s),insertion (s),moves,other material,separate,after,blocked by
//! base,1,2,1.5,no,no,yes,,
//! shaft,1,2,3,yes,no,no,base,cover
//! end of the parts
//! ```
//! `after` names the parts (divided by +) that have to be in place before this one; `blocked by` those that take away its way in, so this one goes
//! first. An order is built from them, or the parts that wait for each other are named. The three questions are those of Boothroyd and Dewhurst:
//! does the part move against the ones before it, has it to be of another material, has it to be separate so that others can go in or out. A part
//! with three times no could be made one with its neighbour. The index is 3 s x the least number of parts over the whole assembly time.
//! The times are yours, from your own tables or a stopwatch.

use quarter_units::number;

use crate::job::Job;
use crate::more_a::{names_cell, number_cell, yes_cell};
use crate::shop::{fail, pass};
use crate::tab;
use crate::verdict::{bad, parse_args, percent, read_file, Check};

pub const END: &str = "end of the parts";
const USAGE: &str = "usage: statics assembly-review PARTS.csv [--min-index \"30 percent\"] [--json]";
const COLUMNS: [(&str, &[&str]); 9] = [
    ("part", &["part", "name"]),
    ("quantity", &["quantity", "qty"]),
    ("handling", &["handling", "handlings"]),
    ("insertion", &["insertion", "insertions"]),
    ("moves", &["moves"]),
    ("other material", &["othermaterial"]),
    ("separate", &["separate"]),
    ("after", &["after"]),
    ("blocked by", &["blockedby"]),
];

struct Part {
    name: String,
    count: f64,
    time: Option<f64>,
    /// Some answer is yes; None when it is not known.
    needed: Option<bool>,
}

pub fn work(text: &str, least: Option<f64>) -> Result<Job, String> {
    let t = tab::read(text, END, "parts list", &COLUMNS)?;
    if t.at[0].is_none() || t.at[1].is_none() {
        return Err("the parts list needs the columns part and quantity.".into());
    }
    let mut parts: Vec<Part> = vec![];
    for r in &t.rows {
        let name = t.cell(r, 0).to_string();
        if name.is_empty() || parts.iter().any(|p| p.name.eq_ignore_ascii_case(&name)) {
            return Err(format!("line {}: the part \"{name}\" has no name or is there twice.", r.line));
        }
        let count = number_cell("quantity", r.line, t.cell(r, 1))?.filter(|c| *c >= 1. && c.fract() == 0.).ok_or_else(|| format!("line {}: the quantity is a whole number of 1 or more.", r.line))?;
        let (h, i) = (number_cell("handling time", r.line, t.cell(r, 2))?, number_cell("insertion time", r.line, t.cell(r, 3))?);
        let q = [yes_cell("moves", r.line, t.cell(r, 4))?, yes_cell("other material", r.line, t.cell(r, 5))?, yes_cell("separate", r.line, t.cell(r, 6))?];
        let needed = if q.contains(&Some(true)) { Some(true) } else if q.contains(&None) { None } else { Some(false) };
        parts.push(Part { name, count, time: h.zip(i).map(|(h, i)| h + i), needed });
    }
    if parts.is_empty() {
        return Err("the parts list has no part.".into());
    }
    let find = |n: &str, line: usize| parts.iter().position(|p| p.name.eq_ignore_ascii_case(n)).ok_or_else(|| format!("line {line}: \"{n}\" is no part of the list."));
    // before[i]: the parts that go in before part i.
    let mut before: Vec<Vec<usize>> = vec![vec![]; parts.len()];
    for (i, r) in t.rows.iter().enumerate() {
        for n in names_cell(t.cell(r, 7)) {
            let k = find(&n, r.line)?;
            before[i].push(k);
        }
        for n in names_cell(t.cell(r, 8)) {
            let k = find(&n, r.line)?;
            before[k].push(i);
        }
    }
    let mut j = Job::new("Assembly review");
    let mut placed: Vec<usize> = vec![];
    while let Some(next) = (0..parts.len()).find(|i| !placed.contains(i) && before[*i].iter().all(|b| placed.contains(b))) {
        placed.push(next);
    }
    placed.iter().enumerate().for_each(|(n, i)| j.lines.push(format!("{}. {} x {}", n + 1, parts[*i].name, number(parts[*i].count))));
    let order = "an order of assembly exists";
    if placed.len() < parts.len() {
        let stuck: Vec<String> = (0..parts.len()).filter(|i| !placed.contains(i)).map(|i| format!("{} waits for {}", parts[i].name, before[i].iter().filter(|b| !placed.contains(b)).map(|b| parts[*b].name.as_str()).collect::<Vec<_>>().join(" and "))).collect();
        j.checks.push(fail(order, format!("no way: {}", stuck.join("; "))));
    } else if t.at[7].is_none() || t.at[8].is_none() {
        j.checks.push(Check::not_checked(order, "the list needs the columns after and blocked by: without them nothing says what goes in first or closes a way."));
    } else {
        j.checks.push(pass(order, format!("{} steps, as listed", placed.len())));
    }
    let total = parts.iter().map(|p| p.time.map(|t| t * p.count)).sum::<Option<f64>>();
    let least_parts = parts.iter().map(|p| p.needed.map(|n| if n { p.count } else { 0. })).sum::<Option<f64>>().map(|n| n.max(1.));
    j.value("parts", parts.iter().map(|p| p.count).sum(), "");
    for p in parts.iter().filter(|p| p.needed == Some(false)) {
        j.lines.push(format!("[could go] {}: it does not move, needs no other material and need not be separate", p.name));
    }
    if let Some(t) = total {
        j.value("assembly time", t, "s");
    }
    if let Some(n) = least_parts {
        j.value("least number of parts", n, "");
    }
    let name = "assembly index";
    match (total, least_parts) {
        (Some(t), Some(n)) if t > 0. => {
            let index = 300. * n / t;
            j.value(name, index, "percent");
            j.at_least(name, index, least, "percent");
        }
        (Some(_), Some(_)) => j.checks.push(Check::not_checked(name, "the whole assembly time is 0.")),
        _ => j.checks.push(Check::not_checked(name, "a handling or insertion time, or an answer to one of the three questions, is blank.")),
    }
    j.notes.push("The order rests on what the list says of ways in and out: the shape of the parts, the reach of a tool and the forces were not looked at.".into());
    Ok(j)
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let done = || -> Result<_, String> {
        let a = parse_args(argv, USAGE, &["--min-index"])?;
        let least = a.get("--min-index").map(|s| percent("--min-index", 0, s)).transpose()?;
        Ok(work(&read_file(&a.file)?, least).map_err(|e| format!("{}: {e}", a.file))?.out(a.json))
    };
    done().unwrap_or_else(bad)
}
