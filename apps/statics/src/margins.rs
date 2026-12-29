//! Rows 168 and 171: the margin of safety of every check of a table, and the lowest margin of each part and load case:
//! `statics margins TABLE.csv [--json]`.
//!
//! One check in a row: part, load case, applied, allowable, unit, factor of safety. MS = allowable / (FS · applied) - 1, and the check
//! passes at MS of 0 or more (a result that meets the limit to the 12th digit holds). Every row is judged and says so:
//! PASS, FAIL with its margin, or Not checked with its reason. A blank factor is not 1, a factor under 1 is not a factor, an
//! applied value of 0 or less has no margin (a 0 may mean that nobody entered it), and an allowable of 0 or less is no allowable.
//! The unit is a column or stands in each cell; applied and allowable may be in different units of the same kind and are converted
//! (a force against a stress is refused for that row). The table ends with the line `end of the table`.
//! `--cases a,b,c` names the load cases that every part has to have: a part with no row for one of them is Not checked, never fine
//! (a load case that is in no row at all is said too). Without it a part that lacks a case of the table is told in its line, not held against it.
//! The summary names the lowest margin of each part (with its load case) and of each load case (with its part), negative margins
//! first. A part or load case with a row that is not checked is never shown as fine.

use std::collections::BTreeMap;

use quarter_units::{number, read, Kind};
use serde_json::json;

use crate::tab;

pub const END: &str = "end of the table";
const TOL: f64 = 1e-12;
/// The lines of the text answer that list every check, the worst first. --json has all of them.
const MOST_SHOWN: usize = 200;

const COLUMNS: [(&str, &[&str]); 6] = [
    ("part", &["part", "item", "partnumber"]),
    ("load case", &["loadcase", "case"]),
    ("applied", &["applied", "appliedload", "load", "appliedstress", "demand"]),
    ("allowable", &["allowable", "allow", "allowed", "capacity"]),
    ("unit", &["unit", "units"]),
    ("factor of safety", &["factor", "fs", "factorofsafety", "safetyfactor"]),
];
static KINDS: [Kind; 9] = [Kind::PRESSURE, Kind::FORCE, Kind::MOMENT, Kind::LENGTH, Kind::NUMBER, Kind::LINE_LOAD, Kind::MASS, Kind::ACCELERATION, Kind::SPEED];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Say {
    Pass,
    Fail,
    NotChecked,
}

#[derive(Debug, Clone)]
pub struct Row {
    pub line: usize,
    pub part: String,
    pub case: String,
    pub applied: String,
    pub allowable: String,
    pub factor: String,
    pub margin: Option<f64>,
    pub say: Say,
    pub why: String,
}

/// A quantity in SI units and its kind. `plain` is the unit of the column.
fn quantity(text: &str, plain: &str) -> Result<(f64, Kind), String> {
    let mut first = None;
    for k in KINDS {
        match read(text, k, plain) {
            Ok(v) => return Ok((v, k)),
            Err(e) => { if first.is_none() { first = Some(e) } }
        }
    }
    let e = first.unwrap_or_default();
    if e.starts_with("This has to be") { Err(format!("\"{text}\" is in a unit that the table cannot judge (stress, force, torque, length, mass, acceleration, speed or a plain number).")) } else { Err(e) }
}

fn judge(t: &tab::Table, r: &crate::csv::Record) -> Row {
    let get = |k: usize| t.cell(r, k).to_string();
    let (part, case, applied, allowable, unit, factor) = (get(0), get(1), get(2), get(3), get(4), get(5));
    // The unit of a cell without one: that of the unit column, or of the heading.
    let plain = |k: usize| t.units[k].as_deref().unwrap_or(&unit);
    let mut row = Row { line: r.line, part: if part.is_empty() { format!("(line {})", r.line) } else { part.clone() }, case: case.clone(), applied: applied.clone(), allowable: allowable.clone(), factor: factor.clone(), margin: None, say: Say::NotChecked, why: String::new() };
    let mut miss = |why: String| { row.why = why; row.clone() };
    if part.is_empty() { return miss("the part is blank.".into()) }
    if case.is_empty() { return miss("the load case is blank.".into()) }
    if applied.is_empty() { return miss("the applied value is blank.".into()) }
    if allowable.is_empty() { return miss("the allowable value is blank.".into()) }
    if factor.is_empty() { return miss("the factor of safety is blank. A blank is not 1: type the factor, 1 if it is 1.".into()) }
    let fs = match read(&factor, Kind::NUMBER, "") { Ok(v) => v, Err(e) => return miss(format!("the factor of safety \"{factor}\": {e}")) };
    if fs <= 0. { return miss(format!("the factor of safety is {}: it has to be more than 0.", number(fs))) }
    if fs < 1. { return miss(format!("the factor of safety is {}. Under 1 it raises the allowable value: a factor is 1 or more.", number(fs))) }
    let (a, kind) = match quantity(&applied, plain(2)) { Ok(x) => x, Err(e) => return miss(format!("applied: {e}")) };
    let al = match read(&allowable, kind, plain(3)) {
        Ok(v) => v,
        Err(e) if e.starts_with("This has to be") => return miss(format!("the units of applied (\"{applied}\") and allowable (\"{allowable}\") do not match: {e}")),
        Err(e) => return miss(format!("the allowable \"{allowable}\": {e}")),
    };
    if a <= 0. { return miss(format!("the applied value \"{applied}\" is 0 or negative, so there is no margin. A 0 may mean that nobody entered it.")) }
    if al <= 0. { return miss(format!("the allowable value \"{allowable}\" is 0 or negative. It is not an allowable.")) }
    let ms = al / (fs * a) - 1.;
    if !ms.is_finite() { return miss("the numbers are too large or too small: the margin is not a number.".into()) }
    row.margin = Some(ms);
    row.say = if ms >= -TOL { Say::Pass } else { Say::Fail };
    row.why = String::new();
    row
}

pub struct Group {
    pub name: String,
    /// The lowest margin of the rows that were checked, and the name of the other side (load case or part) where it stands.
    pub lowest: Option<(f64, String)>,
    pub not_checked: Vec<usize>,
    pub rows: usize,
    /// Load cases of the table (or of `--cases`) that this part has no row for. Counted against the part only when `--cases` is given.
    pub missing: Vec<String>,
    pub required: bool,
}

impl Group {
    pub fn say(&self) -> Say {
        match &self.lowest {
            Some((m, _)) if *m < -TOL => Say::Fail,
            _ if !self.not_checked.is_empty() || (self.required && !self.missing.is_empty()) => Say::NotChecked,
            _ => Say::Pass,
        }
    }
}

fn group(rows: &[Row], by_part: bool) -> Vec<Group> {
    let mut map: BTreeMap<String, Group> = BTreeMap::new();
    for r in rows {
        let (key, other) = if by_part { (&r.part, &r.case) } else { (&r.case, &r.part) };
        let g = map.entry(key.to_lowercase()).or_insert_with(|| Group { name: key.clone(), lowest: None, not_checked: vec![], rows: 0, missing: vec![], required: false });
        g.rows += 1;
        match r.margin {
            Some(m) => if g.lowest.as_ref().map_or(true, |l| m < l.0) { g.lowest = Some((m, other.clone())) },
            None => g.not_checked.push(r.line),
        }
    }
    let mut v: Vec<Group> = map.into_values().collect();
    // Negative margins first, then what is not checked, then the rest from the lowest.
    let rank = |g: &Group| match g.say() { Say::Fail => 0, Say::NotChecked => 1, Say::Pass => 2 };
    v.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.lowest.as_ref().map_or(f64::INFINITY, |l| l.0).total_cmp(&b.lowest.as_ref().map_or(f64::INFINITY, |l| l.0))));
    v
}

pub fn table(text: &str) -> Result<Vec<Row>, String> {
    let t = tab::read_with(text, END, "table", &COLUMNS, |c| if c == "applied" || c == "allowable" { &KINDS } else { &[] })?;
    if t.at[4].is_some() && (t.units[2].is_some() || t.units[3].is_some()) { return Err("the table has a unit column, and a heading with a unit too. Which one counts is not known.".into()) }
    for (k, c) in COLUMNS.iter().enumerate() {
        // A unit column may be left out when the cells carry their units.
        if t.at[k].is_none() && c.0 != "unit" { return Err(format!("the column \"{}\" is missing.", c.0)) }
    }
    if t.rows.is_empty() { return Err("the table has a heading and no check.".into()) }
    Ok(t.rows.iter().map(|r| judge(&t, r)).collect())
}

fn word(s: Say) -> &'static str {
    match s { Say::Pass => "PASS", Say::Fail => "FAIL", Say::NotChecked => "Not checked" }
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let bad = |m: String| (String::new(), format!("refused: {m}\n"), 2);
    let usage = "usage: statics margins TABLE.csv [--cases a,b,c] [--json]\n";
    let mut js = false;
    let mut want_cases: Option<String> = None;
    let mut files: Vec<&String> = vec![];
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => js = true,
            "--cases" => match it.next() { Some(_) if want_cases.is_some() => return bad(format!("--cases is there twice.\n{usage}")), Some(v) => want_cases = Some(v.clone()), None => return bad(format!("--cases needs a list of load cases.\n{usage}")) },
            _ => files.push(a),
        }
    }
    let Some(file) = files.first().filter(|_| files.len() == 1).copied() else { return bad(format!("one file is needed.\n{usage}")) };
    if file.starts_with("--") { return bad(format!("{file} is not known.\n{usage}")) }
    let text = match quarter_report::read_file(file, crate::LARGEST_FILE) { Ok(b) => String::from_utf8_lossy(&b).into_owned(), Err(e) => return bad(format!("{file}: {e}")) };
    let rows = match table(&text) { Ok(r) => r, Err(e) => return bad(format!("{file}: {e}")) };
    let (fails, open) = (rows.iter().filter(|r| r.say == Say::Fail).count(), rows.iter().filter(|r| r.say == Say::NotChecked).count());
    let (mut parts, cases) = (group(&rows, true), group(&rows, false));
    // Which load cases every part has to have: those of --cases, or else those of the table, told but not held against the part.
    let required = want_cases.is_some();
    let mut all: Vec<String> = match &want_cases {
        Some(c) => c.split(',').map(|x| x.trim().to_string()).collect(),
        None => cases.iter().map(|g| g.name.clone()).collect(),
    };
    if required && all.iter().any(|c| c.is_empty()) { return bad(format!("--cases has a blank name.\n{usage}")) }
    all.retain(|c| !c.is_empty());
    let mut dup = all.iter().map(|c| c.to_lowercase()).collect::<Vec<_>>();
    dup.sort();
    if dup.windows(2).any(|w| w[0] == w[1]) { return bad(format!("--cases names a load case twice.\n{usage}")) }
    let known: Vec<String> = cases.iter().map(|g| g.name.to_lowercase()).collect();
    let unknown: Vec<String> = all.iter().filter(|c| !known.contains(&c.to_lowercase())).cloned().collect();
    for g in parts.iter_mut() {
        g.required = required;
        let has: Vec<String> = rows.iter().filter(|r| r.part.to_lowercase() == g.name.to_lowercase()).map(|r| r.case.to_lowercase()).collect();
        g.missing = all.iter().filter(|c| !has.contains(&c.to_lowercase())).cloned().collect();
    }
    parts.sort_by(|a, b| { let rank = |g: &Group| match g.say() { Say::Fail => 0, Say::NotChecked => 1, Say::Pass => 2 }; rank(a).cmp(&rank(b)).then_with(|| a.lowest.as_ref().map_or(f64::INFINITY, |l| l.0).total_cmp(&b.lowest.as_ref().map_or(f64::INFINITY, |l| l.0))) });
    let gaps = parts.iter().filter(|g| required && !g.missing.is_empty()).count();
    let code = if fails > 0 || parts.iter().any(|g| g.say() == Say::Fail) { 3 } else if open > 0 || gaps > 0 || (required && !unknown.is_empty()) { 5 } else { 0 };
    // A part and a load case that come twice are both judged, and said.
    let mut seen: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut repeated: Vec<String> = vec![];
    for r in &rows {
        if r.part.starts_with("(line ") || r.case.is_empty() { continue }
        if let Some(first) = seen.insert((r.part.to_lowercase(), r.case.to_lowercase()), r.line) { repeated.push(format!("{} in load case {} is in line {first} and in line {}. Both rows are judged, and the lower margin counts.", r.part, r.case, r.line)) }
    }
    let mut order: Vec<&Row> = rows.iter().collect();
    let rank = |r: &Row| match r.say { Say::Fail => 0, Say::NotChecked => 1, Say::Pass => 2 };
    order.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.margin.unwrap_or(f64::INFINITY).total_cmp(&b.margin.unwrap_or(f64::INFINITY))).then(a.line.cmp(&b.line)));
    if js {
        let g = |v: &[Group]| -> Vec<serde_json::Value> { v.iter().map(|g| json!({"name": g.name, "result": word(g.say()), "lowest_margin": g.lowest.as_ref().map(|l| l.0), "at": g.lowest.as_ref().map(|l| l.1.clone()), "rows": g.rows, "not_checked_lines": g.not_checked, "missing_cases": g.missing, "missing_cases_counted": g.required})).collect() };
        let r: Vec<_> = order.iter().map(|r| json!({"line": r.line, "part": r.part, "load_case": r.case, "applied": r.applied, "allowable": r.allowable, "factor_of_safety": r.factor, "margin": r.margin, "result": word(r.say), "not_checked": if r.say == Say::NotChecked { Some(r.why.clone()) } else { None }})).collect();
        let v = json!({"rows": rows.len(), "fail": fails, "not_checked": open, "pass": rows.len() - fails - open, "by_part": g(&parts), "by_load_case": g(&cases), "checks": r, "repeated": repeated, "cases_required": required, "cases_not_in_table": unknown, "exit": code});
        return (format!("{}\n", serde_json::to_string_pretty(&v).unwrap()), String::new(), code);
    }
    let show = |g: &Group| -> String {
        let low = g.lowest.as_ref().map_or(String::new(), |l| format!(", lowest margin {} at {}", number(l.0), l.1));
        let gap = if g.missing.is_empty() { String::new() } else { format!("; no row for load case {}{}", g.missing.join(", "), if g.required { " (it was asked for: not checked)" } else { " (told only: say --cases to hold it against the part)" }) };
        let miss = if g.not_checked.is_empty() { String::new() } else { format!("; {} row{} not checked (line {})", g.not_checked.len(), if g.not_checked.len() == 1 { "" } else { "s" }, g.not_checked.iter().take(5).map(|n| n.to_string()).collect::<Vec<_>>().join(", ")) };
        format!("  {}  {}{low}{miss}{gap}\n", word(g.say()), g.name)
    };
    let mut t = format!("Margin of safety MS = allowable / (FS x applied) - 1. A check passes at 0 or more.\n{} checks: {fails} fail, {open} not checked, {} pass\n", rows.len(), rows.len() - fails - open);
    t += "Lowest margin of each part, negative margins first:\n";
    parts.iter().for_each(|g| t += &show(g));
    t += "Lowest margin of each load case:\n";
    cases.iter().for_each(|g| t += &show(g));
    t += "Every check:\n";
    for r in order.iter().take(MOST_SHOWN) {
        let m = r.margin.map_or(String::new(), |m| format!(", margin {}", number(m)));
        let w = if r.say == Say::NotChecked { format!(" Not checked: {}", r.why) } else { String::new() };
        t += &format!("  line {}: {} / {}: applied {}, allowable {}, factor {}{m}: {}{w}\n", r.line, r.part, r.case, r.applied, r.allowable, r.factor, word(r.say));
    }
    if order.len() > MOST_SHOWN { t += &format!("  and {} more: use --json for all of them\n", order.len() - MOST_SHOWN) }
    repeated.iter().take(20).for_each(|x| t += &format!("Note: {x}\n"));
    if repeated.len() > 20 { t += &format!("Note: and {} more repeated rows\n", repeated.len() - 20) }
    for c in &unknown { t += &format!("Not checked: the load case {c} was asked for and is in no row of the table.\n") }
    if open > 0 { t += "A part or load case with a row that is not checked is not called fine, whatever the other rows say.\n" }
    (t, String::new(), code)
}
