//! Row 125: performance requirements traced to the checks that show them:
//! `statics requirements REQUIREMENTS.csv [--json]`. Each requirement has a number, a limit with its unit and a direction, and it is tied
//! to a result of a Statics check, or to a typed result with its source. All values are typed by a person; nothing is copied from a standard.
//!
//! ```text
//! id,requirement,type,limit,file,pointer,result unit,typed value,source
//! R-1,tip deflection,max,5 mm,beam.json,/max_deflection_mm,mm,,
//! R-2,stress,max,250 MPa,,,,180 MPa,hand sum on page 4 of the notebook
//! end of the requirements
//! ```
//! `type` is `max` (the value has to be at most the limit) or `min`. A traced result is a number in a file that a command of Statics wrote with `--json`:
//! `file` is looked for beside the requirements file, `pointer` is a JSON pointer to the number (`/max_deflection_mm`, `/checks/0/margin`) and
//! `result unit` is the unit of that number. It may be left blank when the file names one beside the number (`unit`, `margin_unit`); the file's
//! unit is the one used, and a row that says a different one is no PASS. A typed result carries its unit in the cell and has to name
//! its `source`. A row has the one or the other, not both.
//! PASS with the margin (in the unit of the limit) when the value is on the right side, exactly at the limit too; FAIL when it is past it, and also
//! For the JSON of a calculation sheet, the verdict of the sheet counts: a limit or result that it did not pass, or held against
//! nothing, is not a PASS here, and what the sheet left out is added before the requirement is held. FAIL also
//! when the check behind it, any object around the number, says `"result": "fail"` (the value of a check that failed is not taken to show anything). Not checked, with the reason, when
//! no result is tied to the requirement, the file or the pointer is not there, the number is not a number, the check behind it says `"not checked"`, a
//! typed result names no source, or the unit of the result is of another kind than the limit (a mass against a length). Temperatures in C or F are
//! only held against a limit in the same unit. Two requirements with one number, a type that is not max or min, and a unit that is not known are refused.

use std::path::{Component, Path};

use quarter_units::{number, units, Kind};
use serde_json::{json, Value};

use crate::margins::Say;
use crate::tab;
use crate::verdict::{self, bad, parse_args, pretty, read_file, Check};

pub const END: &str = "end of the requirements";
const USAGE: &str = "usage: statics requirements REQUIREMENTS.csv [--json]\n";
const COLS: [(&str, &[&str]); 9] = [
    ("id", &["id", "number", "no", "req", "requirementnumber"]),
    ("name", &["requirement", "name", "text", "title"]),
    ("type", &["type", "direction", "kind"]),
    ("limit", &["limit"]),
    ("file", &["file", "resultfile", "checkoutput"]),
    ("pointer", &["pointer", "path", "field"]),
    ("unit", &["resultunit", "unit"]),
    ("typed", &["typedvalue", "typed", "value"]),
    ("source", &["source", "typedsource", "origin"]),
];

/// A number and its unit written together: the value in base units, the kind and the unit as it was written.
pub fn quantity(what: &str, text: &str) -> Result<(f64, f64, Kind, String), String> {
    let t = text.trim();
    if t.contains(',') { return Err(format!("{what} \"{t}\" has a comma. Write a point.")) }
    let end = t.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '+' | '-' | 'e' | 'E'))).unwrap_or(t.len());
    // "5e" at the end of a number belongs to a unit that begins with e: not in the units here, so "e" is only read when a digit follows.
    let end = if t[..end].ends_with(['e', 'E']) && !t[end..].starts_with(|c: char| c.is_ascii_digit()) && end < t.len() { end - 1 } else { end };
    let (n, u) = (t[..end].trim(), t[end..].trim());
    let v: f64 = n.parse().ok().filter(|x: &f64| x.is_finite()).ok_or_else(|| format!("{what} \"{t}\" does not begin with a number."))?;
    if u.is_empty() { return Err(format!("{what} \"{t}\" has no unit. Write the unit: nothing is taken for a missing one.")) }
    let (f, k) = units(u).ok_or_else(|| format!("{what} \"{t}\": the unit \"{u}\" is not known here."))?;
    Ok((v * f, f, k, u.to_string()))
}

/// What the JSON of a calculation sheet (`statics check --json`) says of the number at `ptr`: `/limits/N/...` or
/// `/checks/N/results/M/...`. None when the sheet holds it as PASS. With it, the part that the neglected effects can add.
fn of_sheet(v: &Value, ptr: &str) -> (Option<(Say, String)>, f64) {
    let at: Vec<&str> = ptr.split('/').collect();
    let text = |x: &Value| x.as_str().unwrap_or("").to_string();
    let worse = |r: Option<&Value>| r.and_then(|r| r["worse_by"].as_f64()).unwrap_or(0.);
    let unknown = |why: &str| (Some((Say::NotChecked, why.to_string())), 0.);
    let limits = v["limits"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let checks = v["checks"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let verdict = |l: &Value| match l["verdict"].as_str() {
        Some("PASS") => None,
        Some("FAIL") => Some((Say::Fail, format!("{}: {}", text(&l["what"]), text(&l["why"])))),
        _ => Some((Say::NotChecked, format!("{}: {}", text(&l["what"]), text(&l["why"])))),
    };
    match at.as_slice() {
        ["", "limits", n, ..] => {
            let Some(l) = n.parse::<usize>().ok().and_then(|n| limits.get(n)) else { return (None, 0.) };
            if let Some(x) = verdict(l) { return (Some(x), 0.) }
            let Some(id) = l["id"].as_str() else { return unknown("the file does not say which result this limit is of. Write it again with statics check --json") };
            let check = checks.iter().find(|c| c["name"] == l["check"]);
            let r = check.and_then(|c| c["results"].as_array()).and_then(|r| r.iter().find(|r| r["id"] == id));
            (None, worse(r))
        }
        ["", "checks", n, "results", m, ..] => {
            let Some(check) = n.parse::<usize>().ok().and_then(|n| checks.get(n)) else { return (None, 0.) };
            let Some(r) = m.parse::<usize>().ok().and_then(|m| check["results"].get(m)) else { return (None, 0.) };
            if let Some(why) = check["why_not"].as_str().or(r["why_not"].as_str()) { return unknown(why) }
            let mine: Vec<&Value> = limits.iter().filter(|l| l["check"] == check["name"] && l["id"] == r["id"]).collect();
            if mine.is_empty() { return unknown("the sheet held this result against no limit of its own") }
            let said: Vec<(Say, String)> = mine.iter().filter_map(|l| verdict(l)).collect();
            (said.iter().find(|x| x.0 == Say::Fail).or(said.first()).cloned(), worse(Some(r)))
        }
        _ => unknown("no verdict of the sheet can be found for this number. Point to /limits/N/value or to /checks/N/results/M/value"),
    }
}

/// What the file says of the number at `ptr`, with its exit code. A number follows the "result" of the objects around it (a
/// check, a part of a margins table), a fail before a not checked. When none of them has one, it follows the "result" of the
/// whole file, or else its exit code: 3 a limit failed, 5 something was not checked.
fn verdict_of(v: &Value, ptr: &str) -> Option<(String, i64)> {
    let said = |x: &Value| x.get("result").and_then(Value::as_str).map(str::to_lowercase);
    let code = v.get("exit").and_then(Value::as_i64);
    let around: Vec<String> = ptr.char_indices().filter(|&(i, c)| c == '/' && i > 0).filter_map(|(i, _)| v.pointer(&ptr[..i]).and_then(said)).collect();
    let word = around
        .iter()
        .find(|r| r.as_str() == "fail")
        .or_else(|| around.iter().find(|r| r.as_str() == "not checked"))
        .or_else(|| around.last())
        .cloned()
        .or_else(|| said(v))
        .or_else(|| match code { Some(3) => Some("fail".into()), Some(5) => Some("not checked".into()), _ => None })?;
    Some((word, code.unwrap_or(-1)))
}

/// The unit that the file states for the number at `ptr`, when it states one.
fn unit_of<'a>(v: &'a Value, ptr: &str) -> Option<&'a str> {
    let (around, last) = ptr.rsplit_once('/')?;
    let key = match last { "value" | "least" | "most" => "unit", "margin" => "margin_unit", _ => return None };
    v.pointer(around)?.get(key)?.as_str().filter(|u| !u.is_empty())
}

/// Whether two units are one. K and C are steps of the same size and not one temperature.
pub(crate) fn same_unit(a: &str, b: &str) -> bool {
    match (units(a), units(b)) {
        (Some((x, k)), Some((y, l))) => k == l && (x - y).abs() <= 1e-12 * x.abs() && (k != Kind::HEAT || a.trim_start_matches('°') == b.trim_start_matches('°')),
        _ => a == b,
    }
}

pub fn cli(args: &[String]) -> (String, String, i32) {
    let a = match parse_args(args, USAGE, &[]) { Ok(a) => a, Err(e) => return bad(e) };
    let run = || -> Result<(String, Value, i32), String> {
        let t = tab::read_with(&read_file(&a.file)?, END, "requirements list", &COLS, |_| &[]).map_err(|e| format!("{}: {e}", a.file))?;
        for k in [0, 2, 3] {
            if t.at[k].is_none() { return Err(format!("{}: the requirements list needs the columns id, type and limit.", a.file)) }
        }
        if t.rows.is_empty() { return Err(format!("{}: the requirements list has a heading and no requirement.", a.file)) }
        let dir = Path::new(&a.file).parent().unwrap_or(Path::new("")).to_path_buf();
        let mut ids: Vec<(String, usize)> = vec![];
        let mut checks: Vec<Check> = vec![];
        let mut trace: Vec<Value> = vec![];
        for r in &t.rows {
            let at = |m: String| format!("{}: line {}: {m}", a.file, r.line);
            let id = t.cell(r, 0);
            if id.is_empty() { return Err(at("the requirement number is blank.".into())) }
            if let Some(p) = ids.iter().find(|p| p.0.eq_ignore_ascii_case(id)) { return Err(at(format!("the requirement \"{id}\" is in line {} too.", p.1))) }
            ids.push((id.to_string(), r.line));
            let upper = match t.cell(r, 2).to_lowercase().as_str() {
                "max" => true,
                "min" => false,
                o => return Err(at(format!("the type \"{o}\" is not max or min."))),
            };
            let (limit, lf, lk, lu) = quantity("the limit", t.cell(r, 3)).map_err(&at)?;
            let what = if t.cell(r, 1).is_empty() { id.to_string() } else { format!("{id} {}", t.cell(r, 1)) };
            let name = format!("requirement {what}");
            let (file, ptr, runit, typed, source) = (t.cell(r, 4), t.cell(r, 5), t.cell(r, 6), t.cell(r, 7), t.cell(r, 8));
            // Where does the value come from?
            let mut via = String::new();
            let mut from_check: Option<(String, i64)> = None;
            // What a calculation sheet says of the number, and the part of it that its neglected effects can add.
            let mut held: Option<(Say, String)> = None;
            let mut part = 0.;
            // The row says a unit that is not the one of the file.
            let mut conflict: Option<String> = None;
            let value: Result<(f64, f64, Kind, String), String> = if !typed.is_empty() && !file.is_empty() {
                Err("the row has a file and a typed value: it needs the one or the other".into())
            } else if !typed.is_empty() {
                if source.is_empty() { Err("a typed result has to name its source (the column source is blank)".into()) } else {
                    via = format!("typed, source: {source}");
                    quantity("the typed value", typed)
                }
            } else if !file.is_empty() {
                if file.contains("..") || Path::new(file).components().any(|c| matches!(c, Component::Prefix(_) | Component::RootDir)) { return Err(at(format!("the file \"{file}\" has to be a name beside the requirements file."))) }
                let needs = "a traced result needs a pointer and the unit of the number it points to";
                if ptr.is_empty() { Err(needs.into()) } else {
                    via = format!("{file}{ptr}");
                    match quarter_report::read_file(dir.join(file), crate::LARGEST_FILE) {
                        Err(_) => Err(format!("the file {file} is not there")),
                        Ok(b) => match serde_json::from_slice::<Value>(&b) {
                            Err(e) => Err(format!("the file {file} is not JSON: {e}")),
                            Ok(v) => {
                                from_check = verdict_of(&v, ptr);
                                if v.get("made_by").is_some() && v["checks"].is_array() && v["limits"].is_array() { (held, part) = of_sheet(&v, ptr) }
                                match v.pointer(ptr).and_then(Value::as_f64).filter(|x| x.is_finite()) {
                                    None => Err(format!("{ptr} in {file} is not a number, or is not there")),
                                    Some(n) => {
                                        let unit = match unit_of(&v, ptr) {
                                            Some(u) if !runit.is_empty() && same_unit(runit, u) => runit,
                                            Some(u) => {
                                                if !runit.is_empty() { conflict = Some(format!("the row says the result is in {runit}, and {file} says {u}")) }
                                                u
                                            }
                                            None => runit,
                                        };
                                        if unit.is_empty() { Err(needs.into()) } else { quantity("the result", &format!("{n:e} {unit}")) }
                                    }
                                }
                            }
                        },
                    }
                }
            } else {
                Err("no result is tied to it: no file and no typed value".into())
            };
            trace.push(json!({"requirement": id, "via": via}));
            // The check behind it: a failed one fails the requirement whatever its number says.
            if let Some((res, code)) = &from_check {
                if res == "fail" {
                    checks.push(Check { name, say: Say::Fail, margin: None, unit: String::new(), detail: format!("the check behind it ({via}) failed: result fail, exit {code}; the number of a failed check shows nothing") });
                    continue;
                }
                if res == "not checked" {
                    checks.push(Check::not_checked(name, format!("the check behind it ({via}) was not checked itself, exit {code}")));
                    continue;
                }
            }
            if let Some((say, why)) = &held {
                if *say == Say::Fail {
                    checks.push(Check { name, say: Say::Fail, margin: None, unit: String::new(), detail: format!("the sheet behind it ({via}) says FAIL: {why}") });
                    continue;
                }
            }
            if let Some((Say::NotChecked, why)) = &held {
                checks.push(Check::not_checked(name, format!("the sheet behind it ({via}) does not show it: {why}")));
                continue;
            }
            let (v, vf, vk, vu) = match value {
                Ok(x) => x,
                Err(why) => { checks.push(Check::not_checked(name, why)); continue }
            };
            if vk != lk {
                checks.push(Check::not_checked(name, format!("the limit is {} ({lu}) and the result is {} ({vu}): they cannot be held against each other", lk.word(), vk.word())));
                continue;
            }
            if lk == Kind::HEAT && !lu.eq_ignore_ascii_case(&vu) {
                checks.push(Check::not_checked(name, format!("a temperature in {vu} is not held against a limit in {lu}: write both in one unit")));
                continue;
            }
            let (shown_v, shown_l) = (v / lf, limit / lf);
            let detail = format!("{} {vu} against {} {} {lu} ({via})", number(v / vf), if upper { "at most" } else { "at least" }, number(shown_l));
            // Inside the limit as written, and past it with what the sheet left out: not shown.
            let worse = shown_v + if upper { part * shown_v.abs() } else { -part * shown_v.abs() };
            let past = |x: f64| if upper { x > shown_l } else { x < shown_l };
            if part > 5e-3 && !past(shown_v) && past(worse) {
                checks.push(Check::not_checked(name, format!("{detail}; with what the sheet left out it is {} {lu}, which is past the limit", number(worse))));
                continue;
            }
            let detail = conflict.as_ref().map_or(detail.clone(), |c| format!("{detail}; {c}"));
            let held = if upper { Check::at_most(name.clone(), shown_v, shown_l, &lu, detail.clone()) } else { Check::at_least(name.clone(), shown_v, shown_l, &lu, detail.clone()) };
            // A FAIL in the file's own unit stands. A PASS is not shown while the two units differ.
            checks.push(if conflict.is_some() && held.say == Say::Pass { Check::not_checked(name, detail) } else { held });
        }
        let code = verdict::code(&checks);
        let n = |s: crate::margins::Say| checks.iter().filter(|c| c.say == s).count();
        let mut o = format!("Requirements traced to checks: {} requirements, {} pass, {} fail, {} not checked\n", checks.len(), n(Say::Pass), n(Say::Fail), n(Say::NotChecked));
        o += &verdict::checks_text(&checks);
        o += &format!("Result: {}\n", verdict::result_word(code));
        let j = json!({"result": verdict::result_word(code), "exit": code, "requirements": checks.len(), "trace": trace, "checks": verdict::checks_json(&checks)});
        Ok((o, j, code))
    };
    match run() {
        Ok((t, j, code)) => if a.json { pretty(&j, code) } else { (t, String::new(), code) },
        Err(e) => bad(e),
    }
}
