//! Row 172: the critical load case at each location, from many cases, held against a limit per location:
//! `statics envelope CASES.csv --limits LIMITS.csv [--unit U] [--cases a,b,c] [--json]`.
//!
//! ```text
//! location,case,value (kN)          one row for each location in each case
//! beam 1,dead,12.5
//! beam 1,wind,-30.2
//! end of the cases
//!
//! location,minimum (kN),maximum (kN)     the limits: the value has to stay at or above the minimum and at or below the maximum
//! beam 1,-40,60
//! end of the limits
//! ```
//! The unit stands in the heading ("value (kN)") or is given once with `--unit U` for both files; a cell has no unit of its own, and no unit is
//! never taken for a unit. A column of the limits may be left out (no minimum, or no maximum); a blank cell is refused, because a blank is not "no
//! limit". For each location the smallest and the largest value over the cases are found and named with their case, and held against the limits of
//! that location: PASS with the margin of the one that is tighter, or FAIL.
//! A location that has no row in some case is Not checked, with the cases it lacks: the envelope may be larger than what was found. If the values
//! that are there already break a limit it fails all the same. A location without a limit, or a limit for a location that no case has, is Not
//! checked. Without `--cases` the cases are the ones that the file names; with `--cases a,b,c` those are the cases that every location has to have,
//! and a case in the file that is not in the list is refused. Names are compared without regard to capital letters. The same location in the same
//! case twice is refused with both lines.

use std::collections::BTreeMap;

use quarter_units::{number, units, Kind};
use serde_json::json;

use crate::field::bare;
use crate::margins::Say;
use crate::tab;
use crate::verdict::{self, bad, parse_args, pretty, read_file, Check};

pub const END_CASES: &str = "end of the cases";
pub const END_LIMITS: &str = "end of the limits";
const MOST_SHOWN: usize = 200;
static KINDS: [Kind; 7] = [Kind::PRESSURE, Kind::FORCE, Kind::MOMENT, Kind::LENGTH, Kind::NUMBER, Kind::ACCELERATION, Kind::LINE_LOAD];

#[derive(Debug, Clone)]
pub struct Place {
    pub name: String,
    pub min: f64,
    pub min_case: String,
    pub max: f64,
    pub max_case: String,
    pub present: Vec<String>,
    pub missing: Vec<String>,
    pub lower: Option<f64>,
    pub upper: Option<f64>,
    pub check: Check,
}

pub struct Answer {
    pub unit: String,
    pub cases: Vec<String>,
    pub places: Vec<Place>,
    pub unused_limits: Vec<(usize, String)>,
}

fn unit_factor(unit: &str, what: &str) -> Result<(f64, Kind), String> {
    let Some((f, k)) = units(unit) else { return Err(format!("the unit \"{unit}\" of the {what} is not known here.")) };
    if !KINDS.contains(&k) {
        return Err(format!("the unit \"{unit}\" of the {what} is not one that this command takes (stress, force, torque, length, acceleration, force per length or a plain number)."));
    }
    Ok((f, k))
}

/// The unit of a file: from its heading or from `--unit`, never both and never neither.
fn unit_of(heads: &[Option<String>], fallback: Option<&str>, what: &str) -> Result<String, String> {
    let mut found: Vec<&String> = heads.iter().flatten().collect();
    found.dedup();
    match (found.as_slice(), fallback) {
        ([], None) => Err(format!("the unit of the {what} is not said. Write it in the heading, as in \"value (kN)\", or give --unit. Nothing is taken for a missing unit.")),
        ([], Some(u)) => Ok(u.to_string()),
        ([u], None) => Ok((*u).clone()),
        ([_], Some(_)) => Err(format!("the {what} have a unit in the heading and --unit is given too. Which one counts is not known.")),
        _ => Err(format!("the columns of the {what} have different units in their headings. Use one unit.")),
    }
}

pub fn work(cases_text: &str, limits_text: Option<&str>, unit_opt: Option<&str>, expected: Option<Vec<String>>) -> Result<Answer, String> {
    let cols: [(&str, &[&str]); 3] = [("location", &["location", "place", "section", "station", "node", "point"]), ("case", &["case", "loadcase"]), ("value", &["value", "load", "force", "moment", "stress", "result"])];
    let t = tab::read_with(cases_text, END_CASES, "cases", &cols, |c| if c == "value" { &KINDS } else { &[] })?;
    for (k, c) in cols.iter().enumerate() {
        if t.at[k].is_none() {
            return Err(format!("the column \"{}\" is missing in the cases.", c.0));
        }
    }
    if t.rows.is_empty() {
        return Err("the cases have a heading and no row.".into());
    }
    let unit = unit_of(&t.units[2..3], unit_opt, "values")?;
    let (f, kind) = unit_factor(&unit, "values")?;
    let allowed: Option<Vec<String>> = match expected {
        Some(list) => {
            let mut seen: Vec<String> = vec![];
            for c in &list {
                let k = c.trim().to_lowercase();
                if k.is_empty() {
                    return Err("--cases has an empty name.".into());
                }
                if seen.contains(&k) {
                    return Err(format!("--cases names \"{}\" twice.", c.trim()));
                }
                seen.push(k);
            }
            Some(list.iter().map(|c| c.trim().to_string()).collect())
        }
        None => None,
    };
    let mut cases: Vec<String> = allowed.clone().unwrap_or_default();
    let mut place_names: Vec<String> = vec![];
    // location (lower case) -> (case (lower case) -> (value in SI, line))
    let mut by_place: BTreeMap<String, BTreeMap<String, (f64, usize)>> = BTreeMap::new();
    for r in &t.rows {
        let (loc, case, cell) = (t.cell(r, 0), t.cell(r, 1), t.cell(r, 2));
        if loc.is_empty() {
            return Err(format!("line {}: the location is blank.", r.line));
        }
        if case.is_empty() {
            return Err(format!("line {}: the case is blank.", r.line));
        }
        if cell.is_empty() {
            return Err(format!("line {}: the value of {loc} in case {case} is blank. A blank is not 0.", r.line));
        }
        let v = bare("value", r.line, cell)? * f;
        if !v.is_finite() {
            return Err(format!("line {}: the value \"{cell}\" is too large.", r.line));
        }
        let ck = case.to_lowercase();
        match &allowed {
            Some(list) => {
                if !list.iter().any(|a| a.to_lowercase() == ck) {
                    return Err(format!("line {}: the case \"{case}\" is not in --cases.", r.line));
                }
            }
            None => {
                if !cases.iter().any(|c| c.to_lowercase() == ck) {
                    cases.push(case.to_string());
                }
            }
        }
        let lk = loc.to_lowercase();
        if !by_place.contains_key(&lk) {
            place_names.push(loc.to_string());
        }
        let slot = by_place.entry(lk).or_default();
        if let Some((_, first)) = slot.insert(ck, (v, r.line)) {
            return Err(format!("line {}: {loc} in case {case} is there twice (line {first} and line {}). Nothing is summed or dropped.", r.line, r.line));
        }
    }
    // The limits, by location, in SI.
    let mut limits: BTreeMap<String, (Option<f64>, Option<f64>, usize)> = BTreeMap::new();
    if let Some(lt) = limits_text {
        let lcols: [(&str, &[&str]); 3] = [("location", &["location", "place", "section", "station", "node", "point"]), ("minimum", &["minimum", "min", "lower", "lowerlimit"]), ("maximum", &["maximum", "max", "upper", "upperlimit"])];
        let l = tab::read_with(lt, END_LIMITS, "limits", &lcols, |c| if c == "location" { &[] } else { &KINDS })?;
        if l.at[0].is_none() {
            return Err("the column \"location\" is missing in the limits.".into());
        }
        if l.at[1].is_none() && l.at[2].is_none() {
            return Err("the limits have neither a \"minimum\" nor a \"maximum\" column.".into());
        }
        if l.rows.is_empty() {
            return Err("the limits have a heading and no row.".into());
        }
        let lunit = unit_of(&l.units[1..3], unit_opt, "limits")?;
        let (lf, lkind) = unit_factor(&lunit, "limits")?;
        if lkind != kind {
            return Err(format!("the limits are in {lunit} ({}) and the values in {unit} ({}): they do not match.", lkind.word(), kind.word()));
        }
        for r in &l.rows {
            let loc = l.cell(r, 0);
            if loc.is_empty() {
                return Err(format!("line {}: the location of the limit is blank.", r.line));
            }
            let side = |k: usize, name: &str| -> Result<Option<f64>, String> {
                if l.at[k].is_none() {
                    return Ok(None);
                }
                let c = l.cell(r, k);
                if c.is_empty() {
                    return Err(format!("line {}: the {name} of {loc} is blank. A blank is not \"no limit\": leave the whole column out for that.", r.line));
                }
                Ok(Some(bare(name, r.line, c)? * lf))
            };
            let (lo, hi) = (side(1, "minimum")?, side(2, "maximum")?);
            if let (Some(a), Some(b)) = (lo, hi) {
                if a > b {
                    return Err(format!("line {}: the minimum of {loc} is above its maximum.", r.line));
                }
            }
            if let Some((_, _, first)) = limits.insert(loc.to_lowercase(), (lo, hi, r.line)) {
                return Err(format!("line {}: {loc} has two limit rows (line {first} and line {}).", r.line, r.line));
            }
        }
    }
    let show = |v: f64| number(v / f);
    let mut places = vec![];
    for name in &place_names {
        let lk = name.to_lowercase();
        let row = &by_place[&lk];
        let mut min: Option<(f64, String)> = None;
        let mut max: Option<(f64, String)> = None;
        let mut present = vec![];
        let mut missing = vec![];
        for c in &cases {
            match row.get(&c.to_lowercase()) {
                Some((v, _)) => {
                    present.push(c.clone());
                    if min.as_ref().map_or(true, |m| *v < m.0) {
                        min = Some((*v, c.clone()));
                    }
                    if max.as_ref().map_or(true, |m| *v > m.0) {
                        max = Some((*v, c.clone()));
                    }
                }
                None => missing.push(c.clone()),
            }
        }
        // Every location has at least one row, so there is a smallest and a largest value.
        let (Some(min), Some(max)) = (min, max) else { return Err(format!("{name} has no value in any case.")) };
        let lim = limits.get(&lk).cloned();
        let (lower, upper) = lim.map_or((None, None), |l| (l.0, l.1));
        let label = format!("location {name}");
        let mut text = format!("smallest {} {unit} (case {}), largest {} {unit} (case {})", show(min.0), min.1, show(max.0), max.1);
        if lower.is_some() || upper.is_some() {
            text += &format!("; limits {} to {} {unit}", lower.map_or("none".into(), show), upper.map_or("none".into(), show));
        }
        let mut sides: Vec<Check> = vec![];
        if let Some(l) = lower {
            sides.push(Check::at_least(&label, min.0 / f, l / f, &unit, ""));
        }
        if let Some(u) = upper {
            sides.push(Check::at_most(&label, max.0 / f, u / f, &unit, ""));
        }
        let tight = sides.iter().filter_map(|c| c.margin).fold(f64::INFINITY, f64::min);
        let failed = sides.iter().any(|c| c.say == Say::Fail);
        let lacks = if missing.is_empty() { String::new() } else { format!("; no value in case {}", missing.join(", ")) };
        let check = if failed {
            Check { name: label, say: Say::Fail, margin: Some(tight), unit: unit.clone(), detail: format!("{text}{lacks}") }
        } else if sides.is_empty() {
            let why = if limits_text.is_none() { "no limits were given (--limits).".to_string() } else { "this location has no row in the limits.".to_string() };
            Check::not_checked(label, format!("{text}. Not checked: {why}"))
        } else if !missing.is_empty() {
            Check::not_checked(label, format!("{text}. The location has no value in case {}, so the envelope may be larger than what was found.", missing.join(", ")))
        } else {
            Check { name: label, say: Say::Pass, margin: Some(tight), unit: unit.clone(), detail: text }
        };
        places.push(Place { name: name.clone(), min: min.0 / f, min_case: min.1, max: max.0 / f, max_case: max.1, present, missing, lower: lower.map(|v| v / f), upper: upper.map(|v| v / f), check });
    }
    let unused_limits: Vec<(usize, String)> = limits.iter().filter(|(k, _)| !by_place.contains_key(*k)).map(|(k, v)| (v.2, k.clone())).collect();
    Ok(Answer { unit, cases, places, unused_limits })
}

pub fn cli(argv: &[String]) -> (String, String, i32) {
    let usage = "usage: statics envelope CASES.csv --limits LIMITS.csv [--unit U] [--cases a,b,c] [--json]\n";
    let a = match parse_args(argv, usage, &["--limits", "--unit", "--cases"]) {
        Ok(a) => a,
        Err(e) => return bad(e),
    };
    let text = match read_file(&a.file) {
        Ok(t) => t,
        Err(e) => return bad(e),
    };
    let limits = match a.get("--limits") {
        Some(f) => match read_file(f) {
            Ok(t) => Some(t),
            Err(e) => return bad(e),
        },
        None => None,
    };
    let expected = a.get("--cases").map(|s| s.split(',').map(|c| c.to_string()).collect::<Vec<_>>());
    let ans = match work(&text, limits.as_deref(), a.get("--unit"), expected) {
        Ok(x) => x,
        Err(e) => return bad(format!("{}: {e}", a.file)),
    };
    let mut checks: Vec<Check> = ans.places.iter().map(|p| p.check.clone()).collect();
    for (line, loc) in &ans.unused_limits {
        checks.push(Check::not_checked(format!("limit for {loc}"), format!("line {line} of the limits is for a location that no case has.")));
    }
    let code = verdict::code(&checks);
    let rank = |c: &Check| match c.say {
        Say::Fail => 0,
        Say::NotChecked => 1,
        Say::Pass => 2,
    };
    let mut order: Vec<&Check> = checks.iter().collect();
    order.sort_by(|x, y| rank(x).cmp(&rank(y)).then(x.margin.unwrap_or(f64::INFINITY).total_cmp(&y.margin.unwrap_or(f64::INFINITY))));
    let notes = vec![
        "Method: the smallest and the largest value of each location over the cases, each held against the limit of that location. Nothing is combined or factored: the cases are as you typed them.".to_string(),
        "A location that lacks a case is Not checked, never left out: the case it lacks may be the critical one.".to_string(),
    ];
    if a.json {
        let places: Vec<_> = ans.places.iter().map(|p| json!({"location": p.name, "smallest": p.min, "smallest_case": p.min_case, "largest": p.max, "largest_case": p.max_case, "cases_present": p.present, "cases_missing": p.missing, "minimum_limit": p.lower, "maximum_limit": p.upper, "result": verdict::word(p.check.say), "margin": p.check.margin, "detail": p.check.detail, "not_checked": if p.check.say == Say::NotChecked { Some(p.check.detail.clone()) } else { None }})).collect();
        let v = json!({"result": verdict::result_word(code), "exit": code, "unit": ans.unit, "cases": ans.cases, "locations": places, "limits_without_location": ans.unused_limits.iter().map(|u| json!({"line": u.0, "location": u.1})).collect::<Vec<_>>(), "notes": notes});
        return pretty(&v, code);
    }
    let (fails, open) = (checks.iter().filter(|c| c.say == Say::Fail).count(), checks.iter().filter(|c| c.say == Say::NotChecked).count());
    let mut t = format!("Envelope of {} cases ({}) at {} locations, in {}: {fails} fail, {open} not checked, {} pass\n", ans.cases.len(), ans.cases.join(", "), ans.places.len(), ans.unit, checks.len() - fails - open);
    for c in order.iter().take(MOST_SHOWN) {
        t += &verdict::check_line(c);
    }
    if order.len() > MOST_SHOWN {
        t += &format!("and {} more: use --json for all of them\n", order.len() - MOST_SHOWN);
    }
    notes.iter().for_each(|n| t += &format!("{n}\n"));
    (t, String::new(), code)
}
